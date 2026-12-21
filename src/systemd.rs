//! Dedicated systemd service integration. Unit state is not tunnel readiness.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};
use std::time::Duration;

use crate::state::{Operation, ServiceState};
use gtk::gio::{self, prelude::*};
use gtk::glib::{self, variant::ObjectPath, variant::ToVariant};

const UNIT: &str = "trusttunnel.service";
const DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const UNIT_PATH: &str = "/org/freedesktop/systemd1/unit/trusttunnel_2eservice";
const UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";
const SERVICE_INTERFACE: &str = "org.freedesktop.systemd1.Service";

/// One run of the unit: journald stamps its records with both values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub id: String,
    pub pid: u32,
}

fn decode_invocation(id: &glib::Variant, pid: &glib::Variant) -> Option<Invocation> {
    let id = id.get::<Vec<u8>>()?;
    let pid = pid.get::<u32>()?;
    if id.len() != 16 || id.iter().all(|byte| *byte == 0) || pid == 0 {
        return None;
    }
    Some(Invocation {
        id: id.iter().map(|byte| format!("{byte:02x}")).collect(),
        pid,
    })
}

async fn unit_property(
    bus: &gio::DBusConnection,
    interface: &str,
    name: &str,
) -> Result<glib::Variant, glib::Error> {
    let reply = bus
        .call_future(
            Some(DESTINATION),
            UNIT_PATH,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&(interface, name).to_variant()),
            Some(glib::VariantTy::new("(v)").expect("valid type")),
            gio::DBusCallFlags::NONE,
            5_000,
        )
        .await?;
    reply
        .child_value(0)
        .as_variant()
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::InvalidData, "Unexpected reply"))
}

/// The running invocation, or None when the unit has no main process.
pub async fn invocation() -> Result<Option<Invocation>, glib::Error> {
    let bus = gio::bus_get_future(gio::BusType::System).await?;
    let id = unit_property(&bus, UNIT_INTERFACE, "InvocationID").await?;
    let pid = unit_property(&bus, SERVICE_INTERFACE, "MainPID").await?;
    Ok(decode_invocation(&id, &pid))
}

// ListUnitsByPatterns returns a(ssssssouso) without loading units.
type UnitRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    ObjectPath,
    u32,
    String,
    ObjectPath,
);

fn decode_status(reply: &glib::Variant) -> Result<Option<ServiceState>, glib::Error> {
    let (rows,) = reply.get::<(Vec<UnitRow>,)>().ok_or_else(|| {
        glib::Error::new(gio::IOErrorEnum::InvalidData, "Unexpected systemd reply")
    })?;

    Ok(rows
        .into_iter()
        .find(|row| row.0 == UNIT)
        .map(|row| ServiceState::from_unit(&row.2, &row.3, row.7, &row.8)))
}

async fn read_status(bus: &gio::DBusConnection, destination: &str) -> Status {
    // ListUnitsByNames loads even missing units, which can trigger UnitNew
    // and UnitRemoved repeatedly. Query only loaded units, then unit files.
    let parameters = (Vec::<String>::new(), vec![UNIT]).to_variant();
    let reply = bus
        .call_future(
            Some(destination),
            MANAGER_PATH,
            MANAGER,
            "ListUnitsByPatterns",
            Some(&parameters),
            None,
            gio::DBusCallFlags::NONE,
            5_000,
        )
        .await?;

    if let Some(state) = decode_status(&reply)? {
        return Ok(state);
    }

    let files = bus
        .call_future(
            Some(destination),
            MANAGER_PATH,
            MANAGER,
            "ListUnitFilesByPatterns",
            Some(&parameters),
            None,
            gio::DBusCallFlags::NONE,
            5_000,
        )
        .await?;
    decode_unit_files(&files)
}

fn decode_unit_files(reply: &glib::Variant) -> Result<ServiceState, glib::Error> {
    let (files,) = reply.get::<(Vec<(String, String)>,)>().ok_or_else(|| {
        glib::Error::new(gio::IOErrorEnum::InvalidData, "Unexpected unit file reply")
    })?;
    Ok(files
        .iter()
        .find(|(path, _)| path.rsplit('/').next() == Some(UNIT))
        .map_or(ServiceState::Missing, |(_, state)| match state.as_str() {
            "enabled" | "enabled-runtime" | "disabled" | "static" | "indirect" | "linked"
            | "linked-runtime" | "generated" => ServiceState::Inactive,
            _ => ServiceState::Unavailable,
        }))
}

type Status = Result<ServiceState, glib::Error>;

pub async fn current_state() -> Result<ServiceState, glib::Error> {
    let bus = gio::bus_get_future(gio::BusType::System).await?;
    read_status(&bus, DESTINATION).await
}

#[derive(Default)]
struct JobEvents {
    completed: VecDeque<(ObjectPath, String)>,
    waiter: Option<Waker>,
}

impl JobEvents {
    fn record(&mut self, path: ObjectPath, result: String) {
        // Bound the buffer for unrelated jobs completed before the method reply.
        if self.completed.len() >= 32 {
            self.completed.pop_front();
        }
        self.completed.push_back((path, result));
        if let Some(waiter) = self.waiter.take() {
            waiter.wake();
        }
    }

    fn take_result(&mut self, path: &ObjectPath) -> Option<String> {
        let index = self.completed.iter().position(|(job, _)| job == path)?;
        self.completed.remove(index).map(|(_, result)| result)
    }
}

fn job_result(result: &str) -> Result<(), glib::Error> {
    if result == "done" {
        Ok(())
    } else {
        Err(glib::Error::new(
            gio::IOErrorEnum::Failed,
            &format!("systemd job result: {result}"),
        ))
    }
}

impl Operation {
    fn method(self) -> &'static str {
        match self {
            Self::Start => "StartUnit",
            Self::Stop => "StopUnit",
        }
    }
}

// No arbitrary unit names, job modes or interactive authorization.
pub async fn request(operation: Operation) -> Result<(), glib::Error> {
    let bus = gio::bus_get_future(gio::BusType::System).await?;
    // The window's monitor already called Manager.Subscribe on this shared bus.
    // Listen before issuing the request so fast jobs cannot be missed.
    let events = Rc::new(RefCell::new(JobEvents::default()));
    let signal_events = events.clone();
    let _subscription = bus.subscribe_to_signal(
        Some(DESTINATION),
        Some(MANAGER),
        Some("JobRemoved"),
        Some(MANAGER_PATH),
        None,
        gio::DBusSignalFlags::NONE,
        move |signal| {
            if let Some((_, path, unit, result)) =
                signal.parameters.get::<(u32, ObjectPath, String, String)>()
                && unit == UNIT
            {
                signal_events.borrow_mut().record(path, result);
            }
        },
    );
    // Flush AddMatch before issuing the method call.
    bus.flush_future().await?;

    let parameters = (UNIT, "fail").to_variant();
    let reply = bus
        .call_future(
            Some(DESTINATION),
            MANAGER_PATH,
            MANAGER,
            operation.method(),
            Some(&parameters),
            None,
            gio::DBusCallFlags::NONE,
            15_000,
        )
        .await?;
    let (job,) = reply
        .get::<(ObjectPath,)>()
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::InvalidData, "Unexpected job reply"))?;
    let mut timeout = glib::timeout_future(Duration::from_secs(60));
    poll_fn(|cx| {
        let mut events = events.borrow_mut();
        if let Some(result) = events.take_result(&job) {
            return Poll::Ready(job_result(&result));
        }
        if timeout.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(glib::Error::new(
                gio::IOErrorEnum::TimedOut,
                "No job completion received; service outcome is unknown",
            )));
        }
        events.waiter = Some(cx.waker().clone());
        Poll::Pending
    })
    .await
}

#[derive(Default)]
struct Refresh {
    dirty: Cell<bool>,
    waiter: RefCell<Option<Waker>>,
}

impl Refresh {
    fn request(&self) {
        self.dirty.set(true);
        if let Some(waiter) = self.waiter.take() {
            waiter.wake();
        }
    }

    async fn wait(&self) {
        poll_fn(|cx| {
            if self.dirty.get() {
                Poll::Ready(())
            } else {
                self.waiter.replace(Some(cx.waker().clone()));
                Poll::Pending
            }
        })
        .await;
    }
}

#[derive(Default)]
struct OwnerTask(RefCell<Option<glib::JoinHandle<()>>>);

impl OwnerTask {
    fn cancel(&self) {
        if let Some(task) = self.0.take() {
            task.abort();
        }
    }
}

impl Drop for OwnerTask {
    fn drop(&mut self) {
        self.cancel();
    }
}

struct OwnerSubscription {
    proxy: gio::DBusProxy,
    handler: Option<glib::SignalHandlerId>,
    task: Rc<OwnerTask>,
}

impl Drop for OwnerSubscription {
    fn drop(&mut self) {
        if let Some(handler) = self.handler.take() {
            self.proxy.disconnect(handler);
        }
        self.task.cancel();
    }
}

/// Follow the manager's owner on the system bus without periodic polling.
pub async fn monitor(on_status: impl Fn(Status) + 'static) {
    let proxy = gio::DBusProxy::for_bus_future(
        gio::BusType::System,
        gio::DBusProxyFlags::DO_NOT_AUTO_START
            | gio::DBusProxyFlags::DO_NOT_LOAD_PROPERTIES
            | gio::DBusProxyFlags::DO_NOT_CONNECT_SIGNALS,
        None,
        DESTINATION,
        MANAGER_PATH,
        MANAGER,
    )
    .await;
    let proxy = match proxy {
        Ok(proxy) => proxy,
        Err(error) => {
            on_status(Err(error));
            return;
        }
    };
    let on_status: Rc<dyn Fn(Status)> = Rc::new(on_status);
    let task = Rc::new(OwnerTask::default());
    let update = {
        let task = task.clone();
        let previous = RefCell::new(None);
        move |proxy: &gio::DBusProxy| {
            let owner = proxy.name_owner();
            if previous.borrow().as_ref() == Some(&owner) {
                return;
            }
            previous.replace(Some(owner.clone()));
            let replacing = task.0.borrow().is_some();
            task.cancel();
            if replacing || owner.is_none() {
                on_status(Err(glib::Error::new(
                    gio::IOErrorEnum::NotConnected,
                    "systemd manager is unavailable",
                )));
            }
            if let Some(owner) = owner {
                task.0
                    .replace(Some(glib::MainContext::default().spawn_local(
                        monitor_owner(proxy.connection(), owner, on_status.clone()),
                    )));
            }
        }
    };
    update(&proxy);
    let handler = proxy.connect_notify_local(Some("g-name-owner"), move |proxy, _| update(proxy));
    let _subscription = OwnerSubscription {
        proxy,
        handler: Some(handler),
        task,
    };
    std::future::pending::<()>().await;
}

async fn monitor_owner(
    bus: gio::DBusConnection,
    owner: glib::GString,
    on_status: Rc<dyn Fn(Status)>,
) {
    let refresh = Rc::new(Refresh::default());
    let mut subscriptions = Vec::new();
    for member in ["UnitNew", "UnitRemoved"] {
        let refresh = refresh.clone();
        subscriptions.push(bus.subscribe_to_signal(
            Some(&owner),
            Some(MANAGER),
            Some(member),
            Some(MANAGER_PATH),
            Some(UNIT),
            gio::DBusSignalFlags::NONE,
            move |_| refresh.request(),
        ));
    }

    // Unit file changes and manager reload can change the unloaded state.
    for member in ["UnitFilesChanged", "Reloading"] {
        let refresh = refresh.clone();
        subscriptions.push(bus.subscribe_to_signal(
            Some(&owner),
            Some(MANAGER),
            Some(member),
            Some(MANAGER_PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |_| refresh.request(),
        ));
    }

    // External job changes can affect controls even without an ActiveState change.
    for member in ["JobNew", "JobRemoved"] {
        let refresh = refresh.clone();
        subscriptions.push(bus.subscribe_to_signal(
            Some(&owner),
            Some(MANAGER),
            Some(member),
            Some(MANAGER_PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                if signal.parameters.child_value(2).str() == Some(UNIT) {
                    refresh.request();
                }
            },
        ));
    }

    let on_change = refresh.clone();
    subscriptions.push(bus.subscribe_to_signal(
        Some(&owner),
        Some("org.freedesktop.DBus.Properties"),
        Some("PropertiesChanged"),
        Some(UNIT_PATH),
        Some(UNIT_INTERFACE),
        gio::DBusSignalFlags::NONE,
        move |_| on_change.request(),
    ));

    // systemd requires an explicit Subscribe call to enable its signals.
    if let Err(error) = bus
        .call_future(
            Some(&owner),
            MANAGER_PATH,
            MANAGER,
            "Subscribe",
            None,
            None,
            gio::DBusCallFlags::NONE,
            5_000,
        )
        .await
        && gio::DBusError::remote_error(&error).as_deref()
            != Some("org.freedesktop.systemd1.AlreadySubscribed")
    {
        on_status(Err(error));
        return;
    }

    loop {
        refresh.dirty.set(false);
        let result = read_status(&bus, &owner).await;
        // Discard an outdated reply when a new event arrived during this read.
        if !refresh.dirty.get() {
            on_status(result);
        }
        refresh.wait().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_matches_only_the_requested_job() {
        let mut events = JobEvents::default();
        let other = ObjectPath::try_from("/job/1").unwrap();
        let target = ObjectPath::try_from("/job/2").unwrap();
        events.record(other.clone(), "done".to_owned());
        events.record(target.clone(), "failed".to_owned());
        assert_eq!(events.take_result(&target).as_deref(), Some("failed"));
        assert_eq!(events.take_result(&target), None);
        assert_eq!(events.take_result(&other).as_deref(), Some("done"));
    }

    #[test]
    fn only_done_is_success() {
        assert!(job_result("done").is_ok());
        for result in ["failed", "canceled", "timeout", "dependency", "skipped"] {
            assert!(job_result(result).is_err());
        }
    }

    #[test]
    fn job_buffer_is_bounded() {
        let mut events = JobEvents::default();
        for index in 0..64 {
            let path = ObjectPath::try_from(format!("/job/{index}").as_str()).unwrap();
            events.record(path, "done".to_owned());
        }
        assert_eq!(events.completed.len(), 32);
    }

    #[test]
    fn invocation_requires_an_id_and_a_main_process() {
        let id: Vec<u8> = (1..=16).collect();
        let invocation = decode_invocation(&id.to_variant(), &42u32.to_variant()).unwrap();
        assert_eq!(invocation.id, "0102030405060708090a0b0c0d0e0f10");
        assert_eq!(invocation.pid, 42);
        assert!(decode_invocation(&id.to_variant(), &0u32.to_variant()).is_none());
        assert!(decode_invocation(&vec![0u8; 16].to_variant(), &42u32.to_variant()).is_none());
        assert!(decode_invocation(&vec![1u8; 15].to_variant(), &42u32.to_variant()).is_none());
        assert!(decode_invocation(&"id".to_variant(), &42u32.to_variant()).is_none());
    }

    #[test]
    fn empty_result_is_not_a_connected_tunnel() {
        let reply = (Vec::<UnitRow>::new(),).to_variant();
        assert_eq!(decode_status(&reply).unwrap(), None);
    }

    #[test]
    fn unexpected_reply_is_an_error() {
        let reply = ("unexpected",).to_variant();
        assert!(decode_status(&reply).is_err());
    }

    #[test]
    fn active_unit_is_reported_as_service_state_only() {
        let path = ObjectPath::try_from("/").unwrap();
        let row: UnitRow = (
            UNIT.to_owned(),
            "TrustTunnel".to_owned(),
            "loaded".to_owned(),
            "active".to_owned(),
            "running".to_owned(),
            String::new(),
            path.clone(),
            0,
            String::new(),
            path,
        );
        let reply = (vec![row],).to_variant();
        assert_eq!(
            decode_status(&reply).unwrap(),
            Some(ServiceState::RunningUnverified)
        );
    }

    #[test]
    fn unloaded_unit_files_distinguish_missing_inactive_and_masked() {
        let empty = (Vec::<(String, String)>::new(),).to_variant();
        assert_eq!(decode_unit_files(&empty).unwrap(), ServiceState::Missing);
        for (state, expected) in [
            ("disabled", ServiceState::Inactive),
            ("static", ServiceState::Inactive),
            ("masked", ServiceState::Unavailable),
        ] {
            let files = (vec![(format!("/usr/lib/systemd/system/{UNIT}"), state)],).to_variant();
            assert_eq!(decode_unit_files(&files).unwrap(), expected);
        }
    }
}
