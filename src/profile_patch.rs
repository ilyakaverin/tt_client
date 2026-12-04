//! Apply a narrow endpoint patch without reconstructing the configuration.
use std::io;

use toml::{Table, Value};

pub const MAX_PATCH_BYTES: usize = 16 * 1024;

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
    for (key, value) in &patch {
        let valid = match key.as_str() {
            "hostname" | "username" | "password" => value
                .as_str()
                .is_some_and(|text| !text.trim().is_empty() && !text.contains('\0')),
            "addresses" => value.as_array().is_some_and(|items| {
                !items.is_empty()
                    && items.iter().all(|item| {
                        item.as_str().is_some_and(|text| {
                            !text.trim().is_empty() && !text.chars().any(char::is_control)
                        })
                    })
            }),
            "upstream_protocol" => matches!(value.as_str(), Some("http2" | "http3" | "auto")),
            _ => false,
        };
        if !valid {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    crate::config_bytes::validate(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let text = std::str::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let mut document = text
        .parse::<Table>()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let endpoint = document
        .get_mut("endpoint")
        .and_then(Value::as_table_mut)
        .ok_or(io::ErrorKind::InvalidData)?;
    for (key, value) in patch {
        endpoint.insert(key, value);
    }
    let text = toml::to_string(&document).map_err(|_| io::ErrorKind::InvalidData)?;
    crate::config_bytes::validate(text.as_bytes()).map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "killswitch_enabled = false",
            "[listener.tun]\nmtu_size = 9000",
        ] {
            assert!(apply(original, patch).is_err());
        }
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
