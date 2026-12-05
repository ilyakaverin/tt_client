//! Reusable destination rules and their projection to TrustTunnel CLI 1.3.

use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv6Addr, SocketAddr};

use toml::{Table, Value};

const MAX_RULES: usize = 256;
const MAX_PROFILES: usize = 128;
const MAX_CONNECTIONS: usize = 128;
pub const MAX_DOCUMENT_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DefaultRoute {
    Vpn,
    Direct,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ruleset {
    pub name: String,
    pub default_route: DefaultRoute,
    pub vpn: Vec<String>,
    pub bypass: Vec<String>,
}

impl Ruleset {
    fn validate(&self) -> Result<(), Error> {
        if self.name.trim().is_empty()
            || self.name.trim() != self.name
            || self.name.chars().count() > 120
            || self.name.chars().any(char::is_control)
        {
            return Err(Error::InvalidName);
        }
        for rules in [&self.vpn, &self.bypass] {
            if rules.len() > MAX_RULES {
                return Err(Error::Limit);
            }
            let mut unique = HashSet::new();
            for rule in rules {
                if !valid_destination(rule) || !unique.insert(rule.as_str()) {
                    return Err(Error::InvalidRule);
                }
            }
        }
        Ok(())
    }

    pub fn from_table(mut fields: Table) -> Result<Self, Error> {
        let name = fields
            .remove("name")
            .and_then(|value| value.as_str().map(str::to_owned))
            .ok_or(Error::InvalidDocument)?;
        let default_route = match fields.remove("default").as_ref().and_then(Value::as_str) {
            Some("vpn") => DefaultRoute::Vpn,
            Some("direct") => DefaultRoute::Direct,
            _ => return Err(Error::InvalidDocument),
        };
        let vpn = strings(fields.remove("vpn"))?;
        let bypass = strings(fields.remove("bypass"))?;
        if !fields.is_empty() {
            return Err(Error::InvalidDocument);
        }
        let ruleset = Self {
            name,
            default_route,
            vpn,
            bypass,
        };
        ruleset.validate()?;
        Ok(ruleset)
    }

    pub fn to_table(&self) -> Table {
        Table::from_iter([
            ("name".into(), self.name.clone().into()),
            (
                "default".into(),
                match self.default_route {
                    DefaultRoute::Vpn => "vpn",
                    DefaultRoute::Direct => "direct",
                }
                .into(),
            ),
            ("vpn".into(), self.vpn.clone().into()),
            ("bypass".into(), self.bypass.clone().into()),
        ])
    }

    pub fn effective(&self) -> Effective<'_> {
        match self.default_route {
            DefaultRoute::Vpn => Effective {
                mode: "general",
                exclusions: &self.bypass,
            },
            DefaultRoute::Direct => Effective {
                mode: "selective",
                exclusions: &self.vpn,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effective<'a> {
    pub mode: &'static str,
    pub exclusions: &'a [String],
}

impl Effective<'_> {
    pub fn patch(self) -> Table {
        let mut patch = Table::new();
        patch.insert("vpn_mode".into(), self.mode.into());
        patch.insert(
            "exclusions".into(),
            Value::Array(self.exclusions.iter().cloned().map(Value::String).collect()),
        );
        patch
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Assignment {
    // Missing assignments preserve the routing already present in the config.
    Custom,
    Default,
    Named(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidDocument,
    InvalidId,
    InvalidName,
    InvalidRule,
    Limit,
    NotFound,
    InUse,
    Stale,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Catalog {
    revision: i64,
    selected: Option<String>,
    rulesets: BTreeMap<String, Ruleset>,
    assignments: BTreeMap<String, Assignment>,
}

impl Catalog {
    pub fn revision(&self) -> i64 {
        self.revision
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn set_selected(&mut self, selected: Option<String>) -> Result<(), Error> {
        if selected.as_deref().is_some_and(|id| !valid_id(id)) {
            return Err(Error::InvalidId);
        }
        self.selected = selected;
        Ok(())
    }

    pub fn rulesets(&self) -> &BTreeMap<String, Ruleset> {
        &self.rulesets
    }

    pub fn assignment(&self, id: &str) -> &Assignment {
        self.assignments.get(id).unwrap_or(&Assignment::Custom)
    }

    pub fn selected_assignment(&self) -> &Assignment {
        self.selected()
            .map_or(&Assignment::Custom, |id| self.assignment(id))
    }

    pub fn effective(&self, id: &str) -> Option<Effective<'_>> {
        match self.assignment(id) {
            Assignment::Custom => None,
            Assignment::Default => Some(Effective {
                mode: "general",
                exclusions: &[],
            }),
            Assignment::Named(id) => self.rulesets.get(id).map(Ruleset::effective),
        }
    }

    pub fn put_ruleset(&mut self, id: String, ruleset: Ruleset) -> Result<(), Error> {
        if !valid_id(&id) {
            return Err(Error::InvalidId);
        }
        ruleset.validate()?;
        if !self.rulesets.contains_key(&id) && self.rulesets.len() >= MAX_PROFILES {
            return Err(Error::Limit);
        }
        let name = ruleset.name.to_lowercase();
        if matches!(name.as_str(), "default" | "custom")
            || self
                .rulesets
                .iter()
                .any(|(key, saved)| *key != id && saved.name.to_lowercase() == name)
        {
            return Err(Error::InvalidName);
        }
        self.rulesets.insert(id, ruleset);
        Ok(())
    }

    pub fn remove_ruleset(&mut self, id: &str) -> Result<(), Error> {
        if self
            .assignments
            .values()
            .any(|assignment| matches!(assignment, Assignment::Named(reference) if reference == id))
        {
            return Err(Error::InUse);
        }
        self.rulesets.remove(id).ok_or(Error::NotFound)?;
        Ok(())
    }

    pub fn assign(&mut self, connection: String, assignment: Assignment) -> Result<(), Error> {
        if !valid_id(&connection) {
            return Err(Error::InvalidId);
        }
        if let Assignment::Named(id) = &assignment
            && !self.rulesets.contains_key(id)
        {
            return Err(Error::NotFound);
        }
        if assignment == Assignment::Custom {
            self.assignments.remove(&connection);
            return Ok(());
        }
        if !self.assignments.contains_key(&connection) && self.assignments.len() >= MAX_CONNECTIONS
        {
            return Err(Error::Limit);
        }
        self.assignments.insert(connection, assignment);
        Ok(())
    }

    pub fn next_revision(&mut self, expected: i64) -> Result<(), Error> {
        if self.revision != expected {
            return Err(Error::Stale);
        }
        self.revision = self.revision.checked_add(1).ok_or(Error::Limit)?;
        Ok(())
    }

    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Limit);
        }
        let mut table = text.parse::<Table>().map_err(|_| Error::InvalidDocument)?;
        if table.remove("schema").and_then(|value| value.as_integer()) != Some(1) {
            return Err(Error::InvalidDocument);
        }
        let revision = table
            .remove("revision")
            .and_then(|value| value.as_integer())
            .filter(|value| *value >= 0)
            .ok_or(Error::InvalidDocument)?;
        let mut catalog = Self {
            revision,
            ..Self::default()
        };
        if let Some(selected) = table.remove("selected") {
            catalog.set_selected(Some(
                selected.as_str().ok_or(Error::InvalidDocument)?.into(),
            ))?;
        }
        for (id, raw) in as_table(table.remove("rulesets"))? {
            let ruleset = Ruleset::from_table(as_table(Some(raw))?)?;
            catalog.put_ruleset(id, ruleset)?;
        }
        for (id, raw) in as_table(table.remove("assignments"))? {
            let assignment = match raw.as_str().ok_or(Error::InvalidDocument)? {
                "default" => Assignment::Default,
                target => Assignment::Named(target.into()),
            };
            catalog.assign(id, assignment)?;
        }
        if !table.is_empty() {
            return Err(Error::InvalidDocument);
        }
        Ok(catalog)
    }

    pub fn serialize(&self) -> Result<String, Error> {
        let mut table = Table::new();
        table.insert("schema".into(), 1.into());
        table.insert("revision".into(), self.revision.into());
        if let Some(id) = &self.selected {
            table.insert("selected".into(), id.clone().into());
        }
        let rulesets = self
            .rulesets
            .iter()
            .map(|(id, ruleset)| (id.clone(), Value::Table(ruleset.to_table())))
            .collect();
        table.insert("rulesets".into(), Value::Table(rulesets));
        let assignments = self
            .assignments
            .iter()
            .filter_map(|(id, target)| {
                let target = match target {
                    Assignment::Default => "default",
                    Assignment::Named(target) => target,
                    Assignment::Custom => return None,
                };
                Some((id.clone(), target.into()))
            })
            .collect();
        table.insert("assignments".into(), Value::Table(assignments));
        let document = toml::to_string(&table).map_err(|_| Error::InvalidDocument)?;
        if document.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Limit);
        }
        Ok(document)
    }
}

fn as_table(raw: Option<Value>) -> Result<Table, Error> {
    match raw {
        Some(Value::Table(table)) => Ok(table),
        _ => Err(Error::InvalidDocument),
    }
}

fn strings(raw: Option<Value>) -> Result<Vec<String>, Error> {
    let Some(Value::Array(items)) = raw else {
        return Err(Error::InvalidDocument);
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or(Error::InvalidDocument)
        })
        .collect()
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn valid_destination(rule: &str) -> bool {
    if rule.is_empty() || rule.len() > 253 || !rule.is_ascii() {
        return false;
    }
    if let Some((prefix, length)) = rule.split_once('/') {
        return match (prefix.parse::<IpAddr>(), length.parse::<u8>()) {
            (Ok(IpAddr::V4(_)), Ok(length)) => length <= 32,
            (Ok(IpAddr::V6(_)), Ok(length)) => length <= 128,
            _ => false,
        };
    }
    if rule.parse::<IpAddr>().is_ok()
        || rule
            .parse::<SocketAddr>()
            .is_ok_and(|address| address.port() != 0)
    {
        return true;
    }
    if let Some(address) = rule
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
    {
        return address.parse::<Ipv6Addr>().is_ok();
    }
    if let Some(port) = rule.strip_prefix("*:") {
        return port.parse::<u16>().is_ok_and(|port| port != 0);
    }
    let name = rule.strip_prefix("*.").unwrap_or(rule);
    name.bytes().any(|byte| byte.is_ascii_alphabetic())
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

// RFC 3492 punycode for internationalized domain labels, so users can type
// `*.рф` instead of `*.xn--p1ai`. The core and the helper keep ASCII rules.
const BASE: u32 = 36;
const T_MIN: u32 = 1;
const T_MAX: u32 = 26;

fn adapt(mut delta: u32, points: u32, first: bool) -> u32 {
    delta /= if first { 700 } else { 2 };
    delta += delta / points;
    let mut k = 0;
    while delta > ((BASE - T_MIN) * T_MAX) / 2 {
        delta /= BASE - T_MIN;
        k += BASE;
    }
    k + (BASE - T_MIN + 1) * delta / (delta + 38)
}

fn threshold(k: u32, bias: u32) -> u32 {
    k.saturating_sub(bias).clamp(T_MIN, T_MAX)
}

fn digit(value: u32) -> char {
    char::from(if value < 26 {
        b'a' + value as u8
    } else {
        b'0' + (value - 26) as u8
    })
}

fn punycode_encode(label: &[char]) -> Option<String> {
    let mut output: String = label.iter().filter(|c| c.is_ascii()).collect();
    let basic = output.len() as u32;
    let mut handled = basic;
    if basic > 0 {
        output.push('-');
    }
    let (mut n, mut delta, mut bias) = (128u32, 0u32, 72u32);
    while (handled as usize) < label.len() {
        let next = label.iter().map(|&c| c as u32).filter(|&c| c >= n).min()?;
        delta = delta.checked_add((next - n).checked_mul(handled + 1)?)?;
        n = next;
        for &c in label {
            let c = c as u32;
            if c < n {
                delta = delta.checked_add(1)?;
            }
            if c == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = threshold(k, bias);
                    if q < t {
                        break;
                    }
                    output.push(digit(t + (q - t) % (BASE - t)));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                output.push(digit(q));
                bias = adapt(delta, handled + 1, handled == basic);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta.checked_add(1)?;
        n = n.checked_add(1)?;
    }
    Some(output)
}

fn punycode_decode(input: &str) -> Option<String> {
    let (basic, encoded) = input.rsplit_once('-').unwrap_or(("", input));
    if !basic.is_ascii() {
        return None;
    }
    let mut output: Vec<char> = basic.chars().collect();
    let (mut n, mut i, mut bias) = (128u32, 0u32, 72u32);
    let mut digits = encoded.bytes().peekable();
    while digits.peek().is_some() {
        let old = i;
        let mut weight = 1u32;
        let mut k = BASE;
        loop {
            let value = match digits.next()? {
                byte @ b'a'..=b'z' => u32::from(byte - b'a'),
                byte @ b'A'..=b'Z' => u32::from(byte - b'A'),
                byte @ b'0'..=b'9' => u32::from(byte - b'0') + 26,
                _ => return None,
            };
            i = i.checked_add(value.checked_mul(weight)?)?;
            let t = threshold(k, bias);
            if value < t {
                break;
            }
            weight = weight.checked_mul(BASE - t)?;
            k += BASE;
        }
        let length = output.len() as u32 + 1;
        bias = adapt(i - old, length, old == 0);
        n = n.checked_add(i / length)?;
        i %= length;
        if n < 128 {
            return None;
        }
        output.insert(i as usize, char::from_u32(n)?);
        i += 1;
    }
    Some(output.into_iter().collect())
}

/// Converts Unicode domain labels to ASCII (`*.рф` → `*.xn--p1ai`).
/// ASCII input is returned unchanged; validation happens separately.
pub fn destination_to_ascii(rule: &str) -> Option<String> {
    if rule.is_ascii() {
        return Some(rule.to_owned());
    }
    let normalized: String = rule
        .chars()
        .map(|c| match c {
            '\u{3002}' | '\u{ff0e}' | '\u{ff61}' => '.',
            c => c,
        })
        .collect();
    let labels = normalized
        .split('.')
        .map(|label| {
            if label.is_ascii() {
                return Some(label.to_owned());
            }
            let lower: Vec<char> = label.to_lowercase().chars().collect();
            if lower.iter().any(|c| c.is_whitespace() || c.is_control()) {
                return None;
            }
            punycode_encode(&lower).map(|encoded| format!("xn--{encoded}"))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(labels.join("."))
}

/// Shows `xn--` labels as Unicode for editing; other text is unchanged.
pub fn destination_for_display(rule: &str) -> String {
    if !rule.contains("xn--") && !rule.contains("XN--") {
        return rule.to_owned();
    }
    let labels: Option<Vec<String>> = rule
        .split('.')
        .map(|label| match label.get(..4) {
            Some(prefix) if prefix.eq_ignore_ascii_case("xn--") => {
                let decoded = punycode_decode(&label[4..])?;
                // Display only labels that encode back to the stored form.
                (destination_to_ascii(&decoded)?.eq_ignore_ascii_case(label)).then_some(decoded)
            }
            _ => Some(label.to_owned()),
        })
        .collect();
    labels.map_or_else(|| rule.to_owned(), |labels| labels.join("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUTE: &str = "12345678-1234-1234-1234-123456789abc";
    const CONNECTION: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

    fn ruleset(default_route: DefaultRoute) -> Ruleset {
        Ruleset {
            name: "Work".into(),
            default_route,
            vpn: vec!["vpn.example".into(), "2001:db8::/32".into()],
            bypass: vec!["*.office.example".into(), "192.0.2.1:443".into()],
        }
    }

    #[test]
    fn maps_only_effective_list_and_preserves_both_across_mode_changes() {
        let mut ruleset = ruleset(DefaultRoute::Vpn);
        assert_eq!(ruleset.effective().mode, "general");
        assert_eq!(ruleset.effective().exclusions, ruleset.bypass);
        ruleset.default_route = DefaultRoute::Direct;
        assert_eq!(ruleset.effective().mode, "selective");
        assert_eq!(ruleset.effective().exclusions, ruleset.vpn);
        ruleset.default_route = DefaultRoute::Vpn;
        assert_eq!(
            ruleset.effective().exclusions,
            ["*.office.example", "192.0.2.1:443"]
        );
    }

    #[test]
    fn catalog_round_trip_and_builtin_modes() {
        let mut catalog = Catalog::default();
        assert_eq!(catalog.effective(CONNECTION), None);
        catalog
            .assign(CONNECTION.into(), Assignment::Default)
            .unwrap();
        assert_eq!(
            catalog.effective(CONNECTION),
            Some(Effective {
                mode: "general",
                exclusions: &[]
            })
        );
        catalog
            .put_ruleset(ROUTE.into(), ruleset(DefaultRoute::Direct))
            .unwrap();
        catalog
            .assign(CONNECTION.into(), Assignment::Named(ROUTE.into()))
            .unwrap();
        catalog.set_selected(Some(CONNECTION.into())).unwrap();
        catalog.next_revision(0).unwrap();
        assert_eq!(Catalog::parse(&catalog.serialize().unwrap()), Ok(catalog));
    }

    #[test]
    fn refuses_missing_referenced_duplicate_and_stale_profiles() {
        let mut catalog = Catalog::default();
        assert_eq!(
            catalog.assign(CONNECTION.into(), Assignment::Named(ROUTE.into())),
            Err(Error::NotFound)
        );
        assert_eq!(
            catalog.set_selected(Some("current".into())),
            Err(Error::InvalidId)
        );
        let rule = ruleset(DefaultRoute::Vpn);
        catalog.put_ruleset(ROUTE.into(), rule.clone()).unwrap();
        assert_eq!(
            catalog.put_ruleset(CONNECTION.into(), rule),
            Err(Error::InvalidName)
        );
        catalog
            .assign(CONNECTION.into(), Assignment::Named(ROUTE.into()))
            .unwrap();
        assert_eq!(catalog.remove_ruleset(ROUTE), Err(Error::InUse));
        catalog
            .assign(CONNECTION.into(), Assignment::Custom)
            .unwrap();
        assert!(catalog.remove_ruleset(ROUTE).is_ok());
        assert_eq!(catalog.next_revision(1), Err(Error::Stale));
        assert_eq!(catalog.revision(), 0);
    }

    #[test]
    fn validates_document_and_documented_destination_syntax() {
        for destination in [
            "example.org",
            "*.example.org",
            "192.0.2.1:443",
            "[2001:db8::1]",
            "[2001:db8::1]:443",
            "2001:db8::1",
            "192.0.2.0/24",
            "2001:db8::/32",
            "*:80",
        ] {
            assert!(valid_destination(destination), "{destination}");
        }
        for destination in [
            "",
            "*",
            "*:0",
            "*.bad..example",
            "-bad.example",
            "bad.example/path",
            "bad.example,example.org",
            "a.example b.example",
            "192.0.2.1/33",
            "2001:db8::/129",
            "[::1]:65536",
            "999.2.2.1",
        ] {
            assert!(!valid_destination(destination), "{destination}");
        }
        let document = Catalog::default().serialize().unwrap();
        assert!(Catalog::parse(&document.replace("schema = 1", "schema = 2")).is_err());
        assert!(Catalog::parse(&format!("unknown = true\n{document}")).is_err());
        assert!(Catalog::parse(&document.replace("revision = 0", "revision = -1")).is_err());
        assert_eq!(
            Catalog::parse(&" ".repeat(MAX_DOCUMENT_BYTES + 1)),
            Err(Error::Limit)
        );
    }

    #[test]
    fn converts_internationalized_domains_both_ways() {
        for (unicode, ascii) in [
            ("*.рф", "*.xn--p1ai"),
            ("*.РФ", "*.xn--p1ai"),
            ("пример.испытание", "xn--e1afmkfd.xn--80akhbyknj4f"),
            ("bücher.example", "xn--bcher-kva.example"),
            ("münchen.de", "xn--mnchen-3ya.de"),
            ("сайт。рф", "xn--80aswg.xn--p1ai"),
        ] {
            let converted = destination_to_ascii(unicode).unwrap();
            assert_eq!(converted, ascii, "{unicode}");
            assert!(valid_destination(&converted), "{converted}");
        }
        assert_eq!(destination_for_display("*.xn--p1ai"), "*.рф");
        assert_eq!(
            destination_for_display("xn--bcher-kva.example"),
            "bücher.example"
        );
        for unchanged in ["example.org", "192.0.2.0/24", "*:80", "xn--zz-$.example"] {
            assert_eq!(destination_to_ascii(unchanged).unwrap(), unchanged);
            assert_eq!(destination_for_display(unchanged), unchanged);
        }
        assert_eq!(destination_to_ascii("bad\u{7}рф"), None);
    }
}
