//! Apply narrow endpoint and routing patches without reconstructing the configuration.
use std::io;

use toml::{Table, Value};

pub const MAX_PATCH_BYTES: usize = 128 * 1024;

fn tokens(value: &Value, allow_empty: bool) -> bool {
    value.as_array().is_some_and(|items| {
        (allow_empty || !items.is_empty())
            && items.iter().all(|item| {
                item.as_str().is_some_and(|text| {
                    !text.is_empty()
                        && !text.chars().any(char::is_whitespace)
                        && !text.chars().any(char::is_control)
                })
            })
    })
}

fn cidr(text: &str) -> bool {
    let Some((address, prefix)) = text.split_once('/') else {
        return false;
    };
    let Ok(address) = address.parse::<std::net::IpAddr>() else {
        return false;
    };
    let Ok(prefix) = prefix.parse::<u8>() else {
        return false;
    };
    prefix <= if address.is_ipv4() { 32 } else { 128 }
}

fn routes(value: &Value, allow_empty: bool) -> bool {
    tokens(value, allow_empty)
        && value
            .as_array()
            .is_some_and(|items| items.iter().all(|item| item.as_str().is_some_and(cidr)))
}

fn hex_value(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text.len().is_multiple_of(2)
        && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_random(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    match text.split_once('/') {
        Some((prefix, mask)) => hex_value(prefix) && hex_value(mask) && prefix.len() == mask.len(),
        None => hex_value(text),
    }
}

fn valid_certificate(text: &str) -> bool {
    if text.len() > 64 * 1024 {
        return false;
    }
    let mut rest = text.trim();
    while !rest.is_empty() {
        let Some(body) = rest.strip_prefix("-----BEGIN CERTIFICATE-----") else {
            return false;
        };
        let Some((encoded, tail)) = body.split_once("-----END CERTIFICATE-----") else {
            return false;
        };
        if encoded.trim().is_empty()
            || !encoded.bytes().all(|byte| {
                byte.is_ascii_alphanumeric()
                    || byte.is_ascii_whitespace()
                    || matches!(byte, b'+' | b'/' | b'=')
            })
        {
            return false;
        }
        rest = tail.trim();
    }
    true
}

// Only the fields shown in the editor, not a raw configuration export.
// Existing passwords and authentication keys remain in root-owned storage.
pub fn snapshot(bytes: &[u8]) -> io::Result<Table> {
    crate::config_bytes::validate(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let text = std::str::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let document = text
        .parse::<Table>()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let mut result = Table::new();
    let endpoint = document
        .get("endpoint")
        .and_then(Value::as_table)
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut copy = |source: &Table, keys: &[&str]| {
        for &key in keys {
            if let Some(value) = source.get(key) {
                let safe = match key {
                    "name" | "hostname" | "username" | "upstream_protocol" | "vpn_mode"
                    | "tls_profile" | "custom_sni" => value.as_str().is_some(),
                    "killswitch_enabled"
                    | "change_system_dns"
                    | "exclusions_tcp_early_ack_enabled"
                    | "has_ipv6" => value.as_bool().is_some(),
                    _ => value
                        .as_array()
                        .is_some_and(|items| items.iter().all(|item| item.as_str().is_some())),
                };
                if safe {
                    result.insert(key.into(), value.clone());
                }
            }
        }
    };
    copy(
        endpoint,
        &[
            "name",
            "hostname",
            "username",
            "addresses",
            "upstream_protocol",
            "dns_upstreams",
            "tls_profile",
            "custom_sni",
            "has_ipv6",
        ],
    );
    copy(
        &document,
        &[
            "vpn_mode",
            "exclusions",
            "killswitch_enabled",
            "exclusions_tcp_early_ack_enabled",
        ],
    );
    if let Some(tun) = document
        .get("listener")
        .and_then(Value::as_table)
        .and_then(|listener| listener.get("tun"))
        .and_then(Value::as_table)
    {
        copy(
            tun,
            &["included_routes", "excluded_routes", "change_system_dns"],
        );
    }
    for key in ["certificate", "client_random", "client_random_auth_key"] {
        let present = endpoint
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty());
        result.insert(format!("has_{key}"), Value::Boolean(present));
    }
    Ok(result)
}

pub fn apply(bytes: &[u8], patch: &str) -> io::Result<Vec<u8>> {
    if patch.len() > MAX_PATCH_BYTES {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let patch = patch
        .parse::<Table>()
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    if patch.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    crate::config_bytes::validate(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let text = std::str::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let mut document = text
        .parse::<Table>()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    for (key, value) in patch {
        let valid = match key.as_str() {
            "name" => value.as_str().is_some_and(|text| {
                !text.trim().is_empty()
                    && text.chars().count() <= 120
                    && !text.chars().any(char::is_control)
            }),
            "hostname" | "username" | "password" => value
                .as_str()
                .is_some_and(|text| !text.trim().is_empty() && !text.contains('\0')),
            "tls_profile" => matches!(
                value.as_str(),
                Some(
                    "chrome"
                        | "chrome_canary"
                        | "safari"
                        | "firefox"
                        | "okhttp"
                        | "openssl"
                        | "boringssl"
                )
            ),
            "custom_sni" => value.as_str().is_some_and(|text| {
                text.len() <= 253
                    && !text.chars().any(char::is_whitespace)
                    && !text.chars().any(char::is_control)
            }),
            "certificate" => value.as_str().is_some_and(valid_certificate),
            "client_random" => value.as_str().is_some_and(valid_random),
            "client_random_auth_key" => value
                .as_str()
                .is_some_and(|text| text.is_empty() || hex_value(text)),
            "has_ipv6" => value.as_bool().is_some(),
            "addresses" => tokens(&value, false),
            "upstream_protocol" => matches!(value.as_str(), Some("http2" | "http3" | "auto")),
            "vpn_mode" => matches!(value.as_str(), Some("general" | "selective")),
            "killswitch_enabled" | "change_system_dns" | "exclusions_tcp_early_ack_enabled" => {
                value.as_bool().is_some()
            }
            "exclusions" | "dns_upstreams" => tokens(&value, true),
            "included_routes" => routes(&value, false),
            "excluded_routes" => routes(&value, true),
            _ => false,
        };
        if !valid {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let target = match key.as_str() {
            "vpn_mode"
            | "killswitch_enabled"
            | "exclusions"
            | "exclusions_tcp_early_ack_enabled" => &mut document,
            "included_routes" | "excluded_routes" | "change_system_dns" => document
                .get_mut("listener")
                .and_then(Value::as_table_mut)
                .and_then(|listener| listener.get_mut("tun"))
                .and_then(Value::as_table_mut)
                .ok_or(io::ErrorKind::InvalidInput)?,
            _ => document
                .get_mut("endpoint")
                .and_then(Value::as_table_mut)
                .ok_or(io::ErrorKind::InvalidData)?,
        };
        target.insert(key, value);
    }
    let text = toml::to_string(&document).map_err(|_| io::ErrorKind::InvalidData)?;
    crate::config_bytes::validate(text.as_bytes()).map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_returns_editable_values_without_password() {
        let original = crate::config_bytes::EXAMPLE.replace(
            "password = \"test\"",
            "password = \"secret\"\nclient_random_auth_key = \"private\"",
        );
        let view = snapshot(original.as_bytes()).unwrap();
        assert_eq!(view["hostname"].as_str(), Some("vpn.example.com"));
        assert_eq!(view["username"].as_str(), Some("test"));
        assert!(!view.contains_key("password"));
        assert!(!view.contains_key("client_random_auth_key"));
        let bytes = apply(original.as_bytes(), "name = 'Renamed'").unwrap();
        let document = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        assert_eq!(document["endpoint"]["name"].as_str(), Some("Renamed"));
        assert_eq!(document["endpoint"]["password"].as_str(), Some("secret"));
    }

    #[test]
    fn tls_edits_are_bounded_and_preserve_other_values() {
        let original = crate::config_bytes::EXAMPLE.as_bytes();
        let bytes = apply(
            original,
            "tls_profile = 'firefox'\ncustom_sni = 'example.org'\nhas_ipv6 = false\nclient_random = 'aabb/ffff'",
        )
        .unwrap();
        let view = snapshot(&bytes).unwrap();
        assert_eq!(view["tls_profile"].as_str(), Some("firefox"));
        assert_eq!(view["has_ipv6"].as_bool(), Some(false));
        assert_eq!(view["has_client_random"].as_bool(), Some(true));
        assert!(!view.contains_key("client_random"));
        for patch in [
            "certificate = '/etc/shadow'",
            "client_random_auth_key = 'zz'",
            "client_random = 'aabb/ff'",
            "tls_profile = 'unknown'",
            "custom_sni = 'bad name'",
            "has_ipv6 = 1",
        ] {
            assert!(apply(original, patch).is_err());
        }
    }

    #[test]
    fn preserves_unedited_values() {
        let original = crate::config_bytes::EXAMPLE.replace(
            "[listener.tun]",
            "[listener.tun]\nexcluded_routes = ['10.0.0.0/8']",
        );
        let bytes = apply(original.as_bytes(), "upstream_protocol = 'http3'").unwrap();
        let mut expected = original.parse::<Table>().unwrap();
        expected["endpoint"]
            .as_table_mut()
            .unwrap()
            .insert("upstream_protocol".into(), Value::String("http3".into()));
        let actual = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn rejects_invalid_or_unrelated_changes() {
        let original = crate::config_bytes::EXAMPLE.as_bytes();
        for patch in [
            "",
            "addresses = []",
            "upstream_protocol = 'unknown'",
            "password = 123",
            "hostname = ''",
            "killswitch_enabled = 1",
            "vpn_mode = 'unknown'",
            "included_routes = []",
            "excluded_routes = ['10.0.0.0/33']",
            "excluded_routes = ['2001:db8::/129']",
            "exclusions = ['two domains']",
            "[listener.tun]\nmtu_size = 9000",
        ] {
            assert!(apply(original, patch).is_err());
        }
    }

    #[test]
    fn routing_patch_preserves_endpoint_and_unedited_routes() {
        let original = crate::config_bytes::EXAMPLE.replace(
            "[listener.tun]",
            "[listener.tun]\nincluded_routes = ['0.0.0.0/0']",
        );
        let changes = r#"
vpn_mode = "general"
exclusions = ["*.ru", "example.org"]
excluded_routes = ["10.0.0.0/8", "2001:db8::/32"]
dns_upstreams = ["tls://1.1.1.1"]
killswitch_enabled = true
change_system_dns = true
"#;
        let bytes = apply(original.as_bytes(), changes).unwrap();
        let actual = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        let before = original.parse::<Table>().unwrap();
        assert_eq!(
            actual["endpoint"]["password"],
            before["endpoint"]["password"]
        );
        assert_eq!(
            actual["listener"]["tun"]["included_routes"],
            before["listener"]["tun"]["included_routes"]
        );
        assert_eq!(actual["vpn_mode"].as_str(), Some("general"));
        assert_eq!(actual["exclusions"].as_array().unwrap().len(), 2);
        assert_eq!(
            actual["endpoint"]["dns_upstreams"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            actual["listener"]["tun"]["excluded_routes"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(actual["killswitch_enabled"].as_bool(), Some(true));
    }

    #[test]
    fn explicit_clear_is_distinct_from_no_change() {
        let original = format!(
            "exclusions = ['example.org']\n{}",
            crate::config_bytes::EXAMPLE
        );
        let bytes = apply(original.as_bytes(), "exclusions = []").unwrap();
        let actual = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        assert!(actual["exclusions"].as_array().unwrap().is_empty());
    }

    #[test]
    fn rejects_tun_changes_on_socks_profile() {
        let original = crate::config_bytes::EXAMPLE.replace(
            "[listener.tun]",
            "[listener.socks]\naddress = '127.0.0.1:1080'",
        );
        assert!(apply(original.as_bytes(), "change_system_dns = false").is_err());
    }

    #[test]
    fn accepts_credentials_with_escaped_characters() {
        let mut patch = Table::new();
        patch.insert("password".into(), Value::String("a\"b\\c".into()));
        let text = toml::to_string(&patch).unwrap();
        let bytes = apply(crate::config_bytes::EXAMPLE.as_bytes(), &text).unwrap();
        let actual = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        assert_eq!(actual["endpoint"]["password"].as_str(), Some("a\"b\\c"));
    }
}
