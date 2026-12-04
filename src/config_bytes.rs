//! Shared bounded TOML parsing and basic TrustTunnel client structure checks.

use toml::{Table, Value};

pub const MAX_BYTES: usize = 4 * 1024 * 1024;

pub fn validate(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err("Configuration exceeds the 4 MiB limit.");
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| "Configuration must contain valid UTF-8 text.")?;
    if text.trim().is_empty() || bytes.contains(&0) {
        return Err("Configuration must be non-empty text without NUL bytes.");
    }
    // Never expose parser diagnostics: they can include credentials.
    let document = text.parse::<Table>().map_err(|_| "Invalid TOML syntax.")?;
    let endpoint = document
        .get("endpoint")
        .and_then(Value::as_table)
        .ok_or("TrustTunnel configuration requires an [endpoint] table.")?;
    if !nonempty_string(endpoint.get("hostname")) {
        return Err("endpoint.hostname must be a non-empty string.");
    }
    let addresses = endpoint
        .get("addresses")
        .and_then(Value::as_array)
        .ok_or("endpoint.addresses must be an array of strings.")?;
    if addresses.is_empty() || !addresses.iter().all(|value| nonempty_string(Some(value))) {
        return Err("endpoint.addresses must contain non-empty strings.");
    }
    for key in ["username", "password"] {
        if endpoint.get(key).and_then(Value::as_str).is_none() {
            return Err("endpoint.username and endpoint.password must be strings.");
        }
    }
    if !matches!(
        endpoint.get("upstream_protocol").and_then(Value::as_str),
        Some("http2" | "http3" | "auto")
    ) {
        return Err("endpoint.upstream_protocol must be http2, http3 or auto.");
    }
    let listener = document
        .get("listener")
        .and_then(Value::as_table)
        .ok_or("TrustTunnel configuration requires a [listener] table.")?;
    match (listener.get("tun"), listener.get("socks")) {
        (Some(Value::Table(tun)), None) => {
            if tun.get("use_existing").and_then(Value::as_bool) == Some(true)
                && !nonempty_string(tun.get("device_name"))
            {
                return Err("listener.tun.use_existing requires a device_name.");
            }
        }
        (None, Some(Value::Table(socks))) => {
            if !nonempty_string(socks.get("address")) {
                return Err("listener.socks.address must be a non-empty string.");
            }
        }
        _ => return Err("Specify exactly one [listener.tun] or [listener.socks] table."),
    }
    Ok(())
}

// The same fixed routing defaults are used by the GUI and privileged save.
pub fn generated_config(endpoint: Table) -> Table {
    // Match the reviewed upstream wizard defaults for system-wide TUN.
    let mut tun = Table::new();
    tun.insert(
        "included_routes".into(),
        strings(&["0.0.0.0/0".into(), "2000::/3".into()]),
    );
    tun.insert(
        "excluded_routes".into(),
        strings(&[
            "0.0.0.0/8".into(),
            "10.0.0.0/8".into(),
            "169.254.0.0/16".into(),
            "172.16.0.0/12".into(),
            "192.168.0.0/16".into(),
            "224.0.0.0/3".into(),
        ]),
    );
    tun.insert("change_system_dns".into(), Value::Boolean(true));
    tun.insert("mtu_size".into(), Value::Integer(1350));
    let mut listener = Table::new();
    listener.insert("tun".into(), Value::Table(tun));

    let mut config = Table::new();
    config.insert("loglevel".into(), Value::String("info".into()));
    config.insert("vpn_mode".into(), Value::String("general".into()));
    config.insert("killswitch_enabled".into(), Value::Boolean(true));
    config.insert("exclusions".into(), Value::Array(Vec::new()));
    config.insert("endpoint".into(), Value::Table(endpoint));
    config.insert("listener".into(), Value::Table(listener));
    config
}

fn strings(values: &[String]) -> Value {
    Value::Array(values.iter().cloned().map(Value::String).collect())
}

// Do not let the passwordless operation install arbitrary TOML options.
// Re-serialize the accepted document before publishing to the system path.
pub fn normalize_generated(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    validate(bytes)?;
    let text = std::str::from_utf8(bytes).map_err(|_| "Invalid profile text.")?;
    let document = text.parse::<Table>().map_err(|_| "Invalid TOML syntax.")?;
    let endpoint = document
        .get("endpoint")
        .and_then(Value::as_table)
        .ok_or("Missing endpoint.")?;
    for (key, value) in endpoint {
        let valid = match key.as_str() {
            "name"
            | "hostname"
            | "username"
            | "password"
            | "upstream_protocol"
            | "tls_profile"
            | "custom_sni"
            | "certificate"
            | "client_random"
            | "client_random_auth_key" => value.as_str().is_some(),
            "addresses" | "dns_upstreams" => value
                .as_array()
                .is_some_and(|items| items.iter().all(|item| item.as_str().is_some())),
            "has_ipv6" | "skip_verification" | "anti_dpi" => value.as_bool().is_some(),
            _ => false,
        };
        if !valid {
            return Err("Unsupported endpoint field or type.");
        }
    }
    if !matches!(
        endpoint.get("tls_profile").and_then(Value::as_str),
        None | Some(
            "chrome" | "chrome_canary" | "safari" | "firefox" | "okhttp" | "openssl" | "boringssl"
        )
    ) {
        return Err("Unsupported TLS profile.");
    }
    if document != generated_config(endpoint.clone()) {
        return Err("Only the editor's standard routing settings are allowed.");
    }
    let normalized = toml::to_string(&document).map_err(|_| "Cannot generate configuration.")?;
    validate(normalized.as_bytes())?;
    Ok(normalized.into_bytes())
}

fn nonempty_string(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| !text.trim().is_empty())
}

#[cfg(test)]
pub const EXAMPLE: &str = r#"
[endpoint]
hostname = "vpn.example.com"
addresses = ["192.0.2.1:443"]
username = "test"
password = "test"
upstream_protocol = "http2"

[listener.tun]
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_binary_and_oversized_input() {
        assert!(validate(b"").is_err());
        assert!(validate(b" \n").is_err());
        assert!(validate(b"a\0b").is_err());
        assert!(validate(&[0xff]).is_err());
        assert!(validate(&vec![b'a'; MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn rejects_invalid_toml_and_unrelated_documents() {
        assert_eq!(
            validate(b"not a TOML document"),
            Err("Invalid TOML syntax.")
        );
        assert!(validate(b"x = 1\nx = 2").is_err());
        assert!(validate(b"[other]\nvalue = 123").is_err());
        assert!(validate(b"[endpoint]\n").is_err());
    }

    #[test]
    fn accepts_basic_client_configuration() {
        assert!(validate(EXAMPLE.as_bytes()).is_ok());
        let socks = EXAMPLE.replace(
            "[listener.tun]",
            "[listener.socks]\naddress = '127.0.0.1:1080'",
        );
        assert!(validate(socks.as_bytes()).is_ok());
    }

    #[test]
    fn generated_save_rejects_extra_system_options() {
        let document = EXAMPLE.parse::<Table>().unwrap();
        let endpoint = document["endpoint"].as_table().unwrap().clone();
        let mut generated = generated_config(endpoint);
        let text = toml::to_string(&generated).unwrap();
        assert!(normalize_generated(text.as_bytes()).is_ok());
        generated.insert("unexpected".into(), Value::Boolean(true));
        let text = toml::to_string(&generated).unwrap();
        assert!(normalize_generated(text.as_bytes()).is_err());
    }

    #[test]
    fn generated_save_rejects_unknown_endpoint_fields() {
        let document = EXAMPLE.parse::<Table>().unwrap();
        let mut endpoint = document["endpoint"].as_table().unwrap().clone();
        endpoint.insert("unexpected".into(), Value::Boolean(true));
        let text = toml::to_string(&generated_config(endpoint)).unwrap();
        assert!(normalize_generated(text.as_bytes()).is_err());
    }

    #[test]
    fn rejects_wrong_types_and_missing_listener() {
        for (original, replacement) in [
            ("hostname = \"vpn.example.com\"", "hostname = 123"),
            ("addresses = [\"192.0.2.1:443\"]", "addresses = []"),
            ("username = \"test\"", "username = true"),
            ("password = \"test\"", ""),
            (
                "upstream_protocol = \"http2\"",
                "upstream_protocol = \"unknown\"",
            ),
            ("[listener.tun]", ""),
            (
                "[listener.tun]",
                "[listener.tun]\n[listener.socks]\naddress = '127.0.0.1:1080'",
            ),
            ("[listener.tun]", "[listener.tun]\nuse_existing = true"),
        ] {
            assert!(validate(EXAMPLE.replace(original, replacement).as_bytes()).is_err());
        }
    }
}
