//! Read-only systemd integration. Unit state is not tunnel readiness.

use gtk::gio;
use gtk::glib::{self, variant::ObjectPath, variant::ToVariant};

const UNIT: &str = "trusttunnel.service";
const DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";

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

pub async fn read_status() -> Result<Option<String>, glib::Error> {
    let bus = gio::bus_get_future(gio::BusType::System).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
