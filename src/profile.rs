//! Profile construction from manual fields or the official static deep-link codec.
use toml::{Table, Value};

pub struct Profile {
    pub name: String,
    pub hostname: String,
    pub addresses: Vec<String>,
    pub username: String,
    pub password: String,
    pub protocol: String,
    pub tls_profile: String,
    pub custom_sni: String,
    pub dns: Vec<String>,
    pub certificate: String,
    pub client_random: String,
    pub auth_key: String,
    pub ipv6: bool,
    pub skip_verification: bool,
    pub anti_dpi: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            hostname: String::new(),
            addresses: Vec::new(),
            username: String::new(),
            password: String::new(),
            protocol: "http2".into(),
            tls_profile: "chrome".into(),
            custom_sni: String::new(),
            dns: Vec::new(),
            certificate: String::new(),
            client_random: String::new(),
            auth_key: String::new(),
            ipv6: true,
            skip_verification: false,
            anti_dpi: false,
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        for secret in [
            &mut self.password,
            &mut self.client_random,
            &mut self.auth_key,
        ] {
            crate::secret::wipe_string(secret);
        }
    }
}

impl Profile {
    pub fn from_link(link: &str) -> Result<Self, &'static str> {
        if link.len() > crate::config_bytes::MAX_BYTES {
            return Err("Link is too large.");
        }
        let config =
            trusttunnel_deeplink::decode(link.trim()).map_err(|_| "Invalid TrustTunnel link.")?;
        if config.subscription_url.is_some() {
            return Err("Subscription links are not supported yet.");
        }
        let certificate = match config.certificate.as_deref() {
            Some(der) if !der.is_empty() => trusttunnel_deeplink::cert::der_to_pem(der)
                .map_err(|_| "Invalid certificate in link.")?,
            _ => String::new(),
        };
        Ok(Self {
            name: config.name.unwrap_or_default(),
            hostname: config.hostname.unwrap_or_default(),
            addresses: config.addresses,
            username: config.username.unwrap_or_default(),
            password: config.password.unwrap_or_default(),
            protocol: config.upstream_protocol.to_string(),
            tls_profile: config
                .tls_profile
                .map_or_else(|| "chrome".into(), |profile| profile.to_string()),
            custom_sni: config.custom_sni.unwrap_or_default(),
            dns: config.dns_upstreams,
            certificate,
            client_random: config.client_random_prefix.unwrap_or_default(),
            auth_key: config.client_random_auth_key.unwrap_or_default(),
            ipv6: config.has_ipv6,
            skip_verification: config.skip_verification,
            anti_dpi: config.anti_dpi,
        })
    }

    pub fn to_config(&self) -> Result<Vec<u8>, &'static str> {
        if self.username.is_empty() || self.password.is_empty() {
            return Err("Enter a username and password.");
        }
        let mut endpoint = Table::new();
        let name = if self.name.trim().is_empty() {
            self.hostname.trim()
        } else {
            self.name.trim()
        };
        for (key, value) in [
            ("name", name),
            ("hostname", self.hostname.trim()),
            ("username", self.username.as_str()),
            ("password", self.password.as_str()),
            ("upstream_protocol", self.protocol.as_str()),
            ("tls_profile", self.tls_profile.as_str()),
            ("custom_sni", self.custom_sni.trim()),
            ("certificate", self.certificate.trim()),
            ("client_random", self.client_random.trim()),
            ("client_random_auth_key", self.auth_key.trim()),
        ] {
            endpoint.insert(key.into(), Value::String(value.into()));
        }
        endpoint.insert("addresses".into(), strings(&self.addresses));
        endpoint.insert("dns_upstreams".into(), strings(&self.dns));
        for (key, value) in [
            ("has_ipv6", self.ipv6),
            ("skip_verification", self.skip_verification),
            ("anti_dpi", self.anti_dpi),
        ] {
            endpoint.insert(key.into(), Value::Boolean(value));
        }

        let mut config = crate::config_bytes::generated_config(endpoint);
        let text = toml::to_string(&config);
        crate::secret::wipe_table(&mut config);
        let mut text = text.map_err(|_| "Cannot generate configuration.")?;
        let result = crate::config_bytes::normalize_generated(text.as_bytes());
        crate::secret::wipe_string(&mut text);
        result
    }
}

fn strings(values: &[String]) -> Value {
    Value::Array(values.iter().cloned().map(Value::String).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_link_round_trip_preserves_credentials() {
        let link = trusttunnel_deeplink::DeepLinkConfig::builder()
            .hostname("vpn.example.com".into())
            .addresses(vec!["192.0.2.1:443".into()])
            .username("test".into())
            .password("quote\" and slash\\".into())
            .build()
            .unwrap();
        let uri = trusttunnel_deeplink::encode(&link).unwrap();
        let profile = Profile::from_link(&uri).unwrap();
        let bytes = profile.to_config().unwrap();
        let table = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        assert_eq!(
            table["endpoint"]["password"].as_str(),
            Some("quote\" and slash\\")
        );
    }

    #[test]
    fn rejects_invalid_link_and_incomplete_form() {
        assert!(Profile::from_link("not a link").is_err());
        assert!(Profile::default().to_config().is_err());
    }

    #[test]
    fn rejects_subscription_instead_of_dropping_it() {
        let link = trusttunnel_deeplink::DeepLinkConfig::builder()
            .subscription_url(Some("https://example.com/sub".into()))
            .build()
            .unwrap();
        let uri = trusttunnel_deeplink::encode(&link).unwrap();
        assert!(Profile::from_link(&uri).is_err());
    }
}
