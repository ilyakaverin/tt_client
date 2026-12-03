//! Dedicated systemd service integration. Unit state is not tunnel readiness.

use std::cell::Cell;
use std::rc::Rc;

use gtk::gio;
use gtk::glib::{self, variant::ObjectPath, variant::ToVariant};

const UNIT: &str = "trusttunnel.service";
const DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const UNIT_PATH: &str = "/org/freedesktop/systemd1/unit/trusttunnel_2eservice";
const UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";

// ListUnitsByNames returns a(ssssssouso).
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

fn decode_status(reply: &glib::Variant) -> Result<Option<String>, glib::Error> {
    let (rows,) = reply.get::<(Vec<UnitRow>,)>().ok_or_else(|| {
        glib::Error::new(gio::IOErrorEnum::InvalidData, "Unexpected systemd reply")
    })?;

    Ok(rows
        .into_iter()
        .find(|row| row.0 == UNIT)
        .map(|row| format!("{} / {}", row.2, row.3)))
}

async fn read_status(bus: &gio::DBusConnection) -> Result<Option<String>, glib::Error> {
    let parameters = (vec![UNIT],).to_variant();
    let reply = bus
        .call_future(
            Some(DESTINATION),
            MANAGER_PATH,
            MANAGER,
            "ListUnitsByNames",
            Some(&parameters),
            None,
            gio::DBusCallFlags::NONE,
            5_000,
        )
        .await?;

    decode_status(&reply)
}

type Status = Result<Option<String>, glib::Error>;

#[derive(Clone, Copy)]
pub enum Operation {
    Start,
    Stop,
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
    let (_job,) = reply
        .get::<(ObjectPath,)>()
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::InvalidData, "Unexpected job reply"))?;
    // Acceptance of the job is not proof of completion or tunnel readiness.
    Ok(())
}

pub fn available_controls(state: Option<&str>) -> (bool, bool) {
    match state {
        Some("loaded / inactive" | "loaded / failed") => (true, false),
        Some("loaded / active" | "loaded / activating" | "loaded / reloading") => (false, true),
        _ => (false, false),
    }
}

/// Listen for changes to the dedicated service without periodic polling.
/// Dropping the monitor future releases the local signal subscriptions.
pub async fn monitor(on_status: impl Fn(Status) + 'static) {
    let bus = match gio::bus_get_future(gio::BusType::System).await {
        Ok(bus) => bus,
        Err(error) => {
            on_status(Err(error));
            return;
        }
    };

    let on_status = Rc::new(on_status);
    let refresh = {
        let bus = bus.clone();
        let on_status = on_status.clone();
        let busy = Rc::new(Cell::new(false));
        let dirty = Rc::new(Cell::new(false));
        Rc::new(move || {
            dirty.set(true);
            if busy.replace(true) {
                return;
            }
            let bus = bus.clone();
            let busy = busy.clone();
            let dirty = dirty.clone();
            let on_status = on_status.clone();
            glib::MainContext::default().spawn_local(async move {
                while dirty.replace(false) {
                    let result = read_status(&bus).await;
                    // A newer event arrived during the request: refresh again.
                    if !dirty.get() {
                        on_status(result);
                    }
                }
                busy.set(false);
            });
        })
    };

    let mut subscriptions = Vec::new();
    for member in ["UnitNew", "UnitRemoved"] {
        let refresh = refresh.clone();
        subscriptions.push(bus.subscribe_to_signal(
            Some(DESTINATION),
            Some(MANAGER),
            Some(member),
            Some(MANAGER_PATH),
            Some(UNIT),
            gio::DBusSignalFlags::NONE,
            move |_| refresh(),
        ));
    }

    let on_change = refresh.clone();
    subscriptions.push(bus.subscribe_to_signal(
        Some(DESTINATION),
        Some("org.freedesktop.DBus.Properties"),
        Some("PropertiesChanged"),
        Some(UNIT_PATH),
        Some(UNIT_INTERFACE),
        gio::DBusSignalFlags::NONE,
        move |_| on_change(),
    ));

    // systemd requires an explicit Subscribe call to enable its signals.
    if let Err(error) = bus
        .call_future(
            Some(DESTINATION),
            MANAGER_PATH,
            MANAGER,
            "Subscribe",
            None,
            None,
            gio::DBusCallFlags::NONE,
            5_000,
        )
        .await
    {
        on_status(Err(error));
        return;
    }

    refresh();
    // Keep the RAII subscriptions alive until the window closes.
    std::future::pending::<()>().await;
    drop(subscriptions);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_follow_known_service_states() {
        assert_eq!(available_controls(None), (false, false));
        assert_eq!(available_controls(Some("loaded / inactive")), (true, false));
        assert_eq!(available_controls(Some("loaded / failed")), (true, false));
        assert_eq!(available_controls(Some("loaded / active")), (false, true));
        assert_eq!(
            available_controls(Some("loaded / deactivating")),
            (false, false)
        );
        assert_eq!(
            available_controls(Some("not-found / inactive")),
            (false, false)
        );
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
            decode_status(&reply).unwrap().as_deref(),
            Some("loaded / active")
        );
    }
}
