//! Root-owned catalog and roll-forward transactions under the profile lock.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use toml::{Table, Value};
use trusttunnel_gui::routing::{Catalog, MAX_DOCUMENT_BYTES, valid_id};

use super::{config_bytes, verify_selection_file};

use super::profile_store::{ROUTING_CATALOG as CATALOG, ROUTING_PENDING as PENDING};
const STAGING: &str = ".routing-stage";
const MAX_CHANGES: usize = 4;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Target {
    Current,
    Catalog,
    Saved(String),
}

impl Target {
    fn name(&self) -> &str {
        match self {
            Self::Current => "current",
            Self::Catalog => "catalog",
            Self::Saved(id) => id,
        }
    }

    fn parse(name: &str) -> io::Result<Self> {
        match name {
            "current" => Ok(Self::Current),
            "catalog" => Ok(Self::Catalog),
            id if valid_id(id) => Ok(Self::Saved(id.into())),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    fn limit(&self) -> usize {
        match self {
            Self::Catalog => MAX_DOCUMENT_BYTES,
            _ => config_bytes::MAX_BYTES,
        }
    }
}

pub struct Change {
    pub target: Target,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}

pub struct Store<'a> {
    pub directory: &'a Path,
    pub profiles: &'a Path,
    pub owner: u32,
}

impl Store<'_> {
    fn path(&self, target: &Target) -> PathBuf {
        match target {
            Target::Current => self.directory.join("client.toml"),
            Target::Catalog => self.directory.join(CATALOG),
            Target::Saved(id) => self.profiles.join(format!("{id}.toml")),
        }
    }

    pub fn read(&self, target: &Target) -> io::Result<Option<Vec<u8>>> {
        self.read_file(&self.path(target), target.limit())
    }

    fn read_file(&self, path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
        match verify_selection_file(path, self.owner) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
        let mut bytes = Vec::new();
        File::open(path)?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(bytes))
    }

    pub fn catalog(&self) -> io::Result<(Catalog, Option<Vec<u8>>)> {
        let bytes = self.read(&Target::Catalog)?;
        let catalog = match bytes.as_deref() {
            Some(bytes) => {
                Catalog::parse(std::str::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?)
                    .map_err(|_| io::ErrorKind::InvalidData)?
            }
            None => Catalog::default(),
        };
        Ok((catalog, bytes))
    }

    fn private_directory_exists(&self, path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(meta)
                if meta.is_dir() && meta.uid() == self.owner && meta.mode() & 0o7777 == 0o700 =>
            {
                Ok(true)
            }
            Ok(_) => Err(io::ErrorKind::PermissionDenied.into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn clear_staging(&self) -> io::Result<()> {
        let staging = self.directory.join(STAGING);
        if self.private_directory_exists(&staging)? {
            fs::remove_dir_all(staging)?;
            File::open(self.directory)?.sync_all()?;
        }
        Ok(())
    }

    pub fn commit(
        &self,
        changes: &[Change],
        stopped: impl Fn() -> io::Result<bool>,
    ) -> io::Result<()> {
        self.check_changes(changes, false)?;
        if changes
            .iter()
            .any(|change| change.target == Target::Current)
            && !stopped()?
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let pending = self.directory.join(PENDING);
        if self.private_directory_exists(&pending)? {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.clear_staging()?;
        let staging = self.directory.join(STAGING);
        fs::DirBuilder::new().mode(0o700).create(&staging)?;
        let mut manifest = Table::new();
        let mut targets = Vec::with_capacity(changes.len());
        for (index, change) in changes.iter().enumerate() {
            targets.push(Value::Table(Table::from_iter([
                ("name".into(), change.target.name().into()),
                ("before".into(), change.before.is_some().into()),
                ("after".into(), change.after.is_some().into()),
            ])));
            for (kind, data) in [("before", &change.before), ("after", &change.after)] {
                if let Some(data) = data {
                    write_new(&staging.join(format!("{index}-{kind}")), data)?;
                }
            }
        }
        manifest.insert("targets".into(), Value::Array(targets));
        let manifest = toml::to_string(&manifest).map_err(|_| io::ErrorKind::InvalidData)?;
        write_new(&staging.join("manifest"), manifest.as_bytes())?;
        File::open(&staging)?.sync_all()?;
        fs::rename(staging, &pending)?;
        File::open(self.directory)?.sync_all()?;
        self.finish(&pending, changes, stopped)
    }

    pub fn has_pending(&self) -> io::Result<bool> {
        self.private_directory_exists(&self.directory.join(PENDING))
    }

    pub fn recover(&self, stopped: impl Fn() -> io::Result<bool>) -> io::Result<()> {
        let pending = self.directory.join(PENDING);
        if !self.private_directory_exists(&pending)? {
            return self.clear_staging();
        }
        let manifest = self
            .read_file(&pending.join("manifest"), 1024)?
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut table = std::str::from_utf8(&manifest)
            .map_err(|_| io::ErrorKind::InvalidData)?
            .parse::<Table>()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        let Some(Value::Array(targets)) = table.remove("targets") else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        if !table.is_empty() || targets.is_empty() || targets.len() > MAX_CHANGES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut changes = Vec::new();
        for (index, raw) in targets.iter().enumerate() {
            let fields = raw
                .as_table()
                .filter(|fields| fields.len() == 3)
                .ok_or(io::ErrorKind::InvalidData)?;
            let target = Target::parse(
                fields
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or(io::ErrorKind::InvalidData)?,
            )?;
            let read_image = |kind| -> io::Result<Option<Vec<u8>>> {
                let exists = fields
                    .get(kind)
                    .and_then(Value::as_bool)
                    .ok_or(io::ErrorKind::InvalidData)?;
                let data =
                    self.read_file(&pending.join(format!("{index}-{kind}")), target.limit())?;
                if data.is_some() != exists {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                Ok(data)
            };
            changes.push(Change {
                before: read_image("before")?,
                after: read_image("after")?,
                target,
            });
        }
        self.finish(&pending, &changes, stopped)
    }

    fn check_changes(&self, changes: &[Change], recover: bool) -> io::Result<()> {
        if changes.is_empty() || changes.len() > MAX_CHANGES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut targets = std::collections::HashSet::new();
        for change in changes {
            if !targets.insert(&change.target) || change.before == change.after {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let actual = self.read(&change.target)?;
            if actual != change.before && !(recover && actual == change.after) {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        Ok(())
    }

    fn finish(
        &self,
        pending: &Path,
        changes: &[Change],
        stopped: impl Fn() -> io::Result<bool>,
    ) -> io::Result<()> {
        self.check_changes(changes, true)?;
        // Recheck before any recovery that still needs to publish client.toml.
        for change in changes {
            let actual = self.read(&change.target)?;
            if actual == change.after {
                continue;
            }
            if actual != change.before {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let path = self.path(&change.target);
            if let Some(after) = &change.after {
                // Publish a separate inode so later edits cannot change the journal.
                let publish = path
                    .parent()
                    .ok_or(io::ErrorKind::InvalidData)?
                    .join(".routing-publish");
                match fs::remove_file(&publish) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
                write_new(&publish, after)?;
                if change.target == Target::Current && !stopped()? {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
                fs::rename(publish, &path)?;
            } else {
                if change.target == Target::Current && !stopped()? {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
                fs::remove_file(&path)?;
            }
            File::open(path.parent().ok_or(io::ErrorKind::InvalidData)?)?.sync_all()?;
        }
        // Both directories may need syncing again after a crash between rename and fsync.
        File::open(self.profiles)?.sync_all()?;
        File::open(self.directory)?.sync_all()?;
        fs::rename(pending, self.directory.join(STAGING))?;
        File::open(self.directory)?.sync_all()?;
        self.clear_staging()
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(bytes)?;
    file.sync_all()
}

use trusttunnel_gui::routing::{Assignment, Error, Ruleset};

use super::{new_id, profile_patch};

fn invalid(_: Error) -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn required(data: Option<Vec<u8>>) -> io::Result<Vec<u8>> {
    data.ok_or_else(|| io::ErrorKind::NotFound.into())
}

fn changes_catalog(before: Option<Vec<u8>>, catalog: &Catalog) -> io::Result<Change> {
    Ok(Change {
        target: Target::Catalog,
        before,
        after: Some(catalog.serialize().map_err(invalid)?.into_bytes()),
    })
}

fn project(bytes: &[u8], catalog: &Catalog, id: &str) -> io::Result<Vec<u8>> {
    let Some(effective) = catalog.effective(id) else {
        return Ok(bytes.to_vec());
    };
    let patch = effective.patch();
    let current = profile_patch::snapshot(bytes)?;
    if patch
        .iter()
        .all(|(key, value)| current.get(key) == Some(value))
    {
        return Ok(bytes.to_vec());
    }
    let patch = toml::to_string(&patch).map_err(|_| io::ErrorKind::InvalidData)?;
    profile_patch::apply(bytes, &patch)
}

fn take_string(fields: &mut Table, key: &str) -> io::Result<String> {
    match fields.remove(key) {
        Some(Value::String(value)) => Ok(value),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

fn take_revision(fields: &mut Table, catalog: &mut Catalog) -> io::Result<bool> {
    let Some(Value::Integer(revision)) = fields.remove("revision") else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    match catalog.next_revision(revision) {
        Ok(()) => Ok(true),
        Err(Error::Stale) => Ok(false),
        Err(error) => Err(invalid(error)),
    }
}

pub fn change_ruleset(
    store: &Store<'_>,
    mut request: Table,
    stopped: impl Fn() -> io::Result<bool>,
) -> io::Result<u8> {
    let (mut catalog, before_catalog) = store.catalog()?;
    if !take_revision(&mut request, &mut catalog)? {
        return Ok(8);
    }
    let operation = take_string(&mut request, "operation")?;
    let id = take_string(&mut request, "id")?;
    if (!id.is_empty() && !valid_id(&id))
        || (!id.is_empty() && !catalog.rulesets().contains_key(&id))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let current_id = catalog.selected().map(str::to_owned);
    let edits_current = current_id.as_ref().is_some_and(|current| {
        matches!(catalog.assignment(current), Assignment::Named(reference) if reference == &id)
    });
    let old_effective = edits_current.then(|| catalog.rulesets()[&id].effective().patch());
    match operation.as_str() {
        "put" => {
            let new_id = if id.is_empty() {
                let generated = new_id()?;
                if catalog.rulesets().contains_key(&generated) {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                generated
            } else {
                id
            };
            let ruleset = Ruleset::from_table(request).map_err(invalid)?;
            catalog.put_ruleset(new_id, ruleset).map_err(invalid)?;
        }
        "delete" if !id.is_empty() && request.is_empty() => match catalog.remove_ruleset(&id) {
            Ok(()) => {}
            Err(Error::InUse) => return Ok(7),
            Err(error) => return Err(invalid(error)),
        },
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    let mut changes = Vec::new();
    if let (Some(current), Some(old_effective)) = (current_id, old_effective)
        && catalog.effective(&current).map(|rules| rules.patch()) != Some(old_effective.clone())
    {
        let before = required(store.read(&Target::Current)?)?;
        require_effective(&before, &old_effective)?;
        let after = project(&before, &catalog, &current)?;
        if before != after {
            changes.push(Change {
                target: Target::Current,
                before: Some(before),
                after: Some(after),
            });
        }
    }
    changes.push(changes_catalog(before_catalog, &catalog)?);
    store.commit(&changes, stopped)?;
    Ok(0)
}

fn require_effective(bytes: &[u8], expected: &Table) -> io::Result<()> {
    let snapshot = profile_patch::snapshot(bytes)?;
    if expected
        .iter()
        .any(|(key, value)| snapshot.get(key) != Some(value))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn assignment(value: &str) -> io::Result<Assignment> {
    match value {
        "custom" => Ok(Assignment::Custom),
        "default" => Ok(Assignment::Default),
        id if valid_id(id) => Ok(Assignment::Named(id.into())),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

pub fn edit_assignment(
    store: &Store<'_>,
    profile: &str,
    mut patch: Table,
    stopped: impl Fn() -> io::Result<bool>,
) -> io::Result<u8> {
    let (mut catalog, before_catalog) = store.catalog()?;
    let target = Target::parse(profile)?;
    if target == Target::Catalog {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let selected = catalog.selected().map(str::to_owned);
    let active = target == Target::Current;
    if active && take_string(&mut patch, "routing_selected")? != selected.as_deref().unwrap_or("") {
        return Ok(8);
    }
    let value = take_string(&mut patch, "routing_assignment")?;
    let revision = patch
        .remove("routing_revision")
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut fields = Table::from_iter([("revision".into(), revision)]);
    if !take_revision(&mut fields, &mut catalog)? {
        return Ok(8);
    }
    let id = match target {
        Target::Current => {
            let id = match selected {
                Some(id) => id,
                None => new_id()?,
            };
            catalog.set_selected(Some(id.clone())).map_err(invalid)?;
            id
        }
        Target::Saved(ref id) => id.clone(),
        Target::Catalog => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let before = required(store.read(&target)?)?;
    let assignment = assignment(&value)?;
    catalog.assign(id.clone(), assignment).map_err(invalid)?;
    let mut after = before.clone();
    if !patch.is_empty() {
        let patch = toml::to_string(&patch).map_err(|_| io::ErrorKind::InvalidInput)?;
        after = profile_patch::apply(&after, &patch)?;
    }
    if active {
        after = project(&after, &catalog, &id)?;
        if !stopped()? {
            return Ok(6);
        }
    }
    let mut changes = Vec::new();
    if before != after {
        changes.push(Change {
            target,
            before: Some(before),
            after: Some(after),
        });
    }
    changes.push(changes_catalog(before_catalog, &catalog)?);
    store.commit(&changes, stopped)?;
    Ok(0)
}

pub fn select(
    store: &Store<'_>,
    id: &str,
    mut catalog: Catalog,
    before_catalog: Option<Vec<u8>>,
    stopped: impl Fn() -> io::Result<bool>,
) -> io::Result<u8> {
    if !valid_id(id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if !stopped()? {
        return Ok(6);
    }
    if catalog.selected() == Some(id) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let source = Target::Saved(id.into());
    let incoming = required(store.read(&source)?)?;
    config_bytes::validate(&incoming).map_err(|_| io::ErrorKind::InvalidData)?;
    let old = store.read(&Target::Current)?;
    let projected = project(&incoming, &catalog, id)?;
    let mut changes = Vec::new();
    if let Some(bytes) = &old {
        let previous_id = match catalog.selected() {
            Some(id) => id.to_owned(),
            None => new_id()?,
        };
        if let Some(expected) = catalog.effective(&previous_id)
            && require_effective(bytes, &expected.patch()).is_err()
        {
            catalog
                .assign(previous_id.clone(), Assignment::Custom)
                .map_err(invalid)?;
        }
        let backup = Target::Saved(previous_id);
        if store.read(&backup)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        changes.push(Change {
            target: backup,
            before: None,
            after: Some(bytes.clone()),
        });
    } else if catalog.selected().is_some() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if old.as_deref() != Some(projected.as_slice()) {
        changes.push(Change {
            target: Target::Current,
            before: old,
            after: Some(projected),
        });
    }
    catalog.set_selected(Some(id.into())).map_err(invalid)?;
    catalog.next_revision(catalog.revision()).map_err(invalid)?;
    changes.push(changes_catalog(before_catalog, &catalog)?);
    changes.push(Change {
        target: source,
        before: Some(incoming),
        after: None,
    });
    store.commit(&changes, stopped)?;
    Ok(0)
}

pub fn delete(
    store: &Store<'_>,
    id: &str,
    mut catalog: Catalog,
    before_catalog: Option<Vec<u8>>,
    stopped: impl Fn() -> io::Result<bool>,
) -> io::Result<u8> {
    let target = Target::parse(id)?;
    let connection = match &target {
        Target::Current => {
            let current = catalog.selected().map(str::to_owned);
            catalog.set_selected(None).map_err(invalid)?;
            current
        }
        Target::Saved(id) => Some(id.clone()),
        Target::Catalog => return Err(io::ErrorKind::InvalidInput.into()),
    };
    if let Some(id) = connection {
        catalog.assign(id, Assignment::Custom).map_err(invalid)?;
    }
    let before = required(store.read(&target)?)?;
    catalog.next_revision(catalog.revision()).map_err(invalid)?;
    store.commit(
        &[
            Change {
                target,
                before: Some(before),
                after: None,
            },
            changes_catalog(before_catalog, &catalog)?,
        ],
        stopped,
    )?;
    Ok(0)
}

pub fn save(
    store: &Store<'_>,
    bytes: Vec<u8>,
    mut catalog: Catalog,
    before_catalog: Option<Vec<u8>>,
    selection: Option<(&str, i64)>,
    stopped: impl Fn() -> io::Result<bool>,
) -> io::Result<u8> {
    let revision = selection.map_or(catalog.revision(), |(_, revision)| revision);
    match catalog.next_revision(revision) {
        Ok(()) => {}
        Err(Error::Stale) => return Ok(8),
        Err(error) => return Err(invalid(error)),
    }
    let id = new_id()?;
    let first = store.read(&Target::Current)?.is_none();
    let saved_limit = super::profile_store::MAX_PROFILES - 1 - usize::from(!first);
    for (index, entry) in super::profile_store::saved_profiles(store.profiles)?.enumerate() {
        entry?;
        if index >= saved_limit {
            return Ok(11);
        }
    }
    let target = if first {
        if catalog.selected().is_some() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        catalog.set_selected(Some(id.clone())).map_err(invalid)?;
        Target::Current
    } else {
        Target::Saved(id.clone())
    };
    catalog
        .assign(
            id.clone(),
            assignment(selection.map_or("default", |(id, _)| id))?,
        )
        .map_err(invalid)?;
    let bytes = if first {
        project(&bytes, &catalog, &id)?
    } else {
        bytes
    };
    store.commit(
        &[
            Change {
                target,
                before: None,
                after: Some(bytes),
            },
            changes_catalog(before_catalog, &catalog)?,
        ],
        stopped,
    )?;
    Ok(if first { 0 } else { 3 })
}

#[cfg(test)]
mod tests {
    use super::super::tests::TestDirectory;
    use super::*;
    use std::cell::Cell;

    const RULESET: &str = "11111111-1111-1111-1111-111111111111";
    const SAVED: &str = "22222222-2222-2222-2222-222222222222";

    fn available() -> io::Result<bool> {
        Ok(true)
    }
    fn running() -> io::Result<bool> {
        Ok(false)
    }

    fn seed(dir: &Path, owner: u32) -> Store<'_> {
        Store {
            directory: dir,
            profiles: dir,
            owner,
        }
    }

    fn test_rules(bypass: &str) -> Ruleset {
        Ruleset {
            name: "Shared".into(),
            default_route: trusttunnel_gui::routing::DefaultRoute::Vpn,
            vpn: vec!["via.example".into()],
            bypass: vec![bypass.into()],
        }
    }

    fn update_request(catalog: &Catalog, bypass: &str) -> Table {
        let mut request = test_rules(bypass).to_table();
        request.insert("operation".into(), "put".into());
        request.insert("id".into(), RULESET.into());
        request.insert("revision".into(), catalog.revision().into());
        request
    }

    #[test]
    fn save_rejects_an_extra_profile_even_without_routing_assignments() {
        let fixture = TestDirectory::new();
        let store = seed(&fixture.0, fixture.owner());
        let bytes = config_bytes::EXAMPLE.as_bytes();
        write_new(&store.path(&Target::Current), bytes).unwrap();
        for index in 0..127 {
            let id = format!("12345678-1234-4234-8234-{index:012x}");
            write_new(&store.path(&Target::Saved(id)), bytes).unwrap();
        }

        let result = save(
            &store,
            bytes.to_vec(),
            Catalog::default(),
            None,
            None,
            available,
        );
        assert_eq!(result.unwrap(), 11);
        assert!(store.read(&Target::Catalog).unwrap().is_none());
        assert!(!store.has_pending().unwrap());
    }

    #[test]
    fn shared_rules_apply_on_selection_and_connection_ids_survive_switches() {
        let fixture = TestDirectory::new();
        let store = seed(&fixture.0, fixture.owner());
        let original = config_bytes::EXAMPLE.replace(
            "[listener.tun]",
            "[listener.tun]\nexcluded_routes = ['10.0.0.0/8']",
        );
        let mut catalog = Catalog::default();
        catalog
            .put_ruleset(RULESET.into(), test_rules("old.example"))
            .unwrap();
        store
            .commit(&[changes_catalog(None, &catalog).unwrap()], available)
            .unwrap();
        let (catalog, previous) = store.catalog().unwrap();
        save(
            &store,
            original.as_bytes().to_vec(),
            catalog,
            previous,
            Some((RULESET, 0)),
            available,
        )
        .unwrap();
        let (mut catalog, previous) = store.catalog().unwrap();
        let first_id = catalog.selected().unwrap().to_owned();
        catalog
            .assign(SAVED.into(), Assignment::Named(RULESET.into()))
            .unwrap();
        store
            .commit(
                &[
                    Change {
                        target: Target::Saved(SAVED.into()),
                        before: None,
                        after: Some(original.as_bytes().to_vec()),
                    },
                    changes_catalog(previous, &catalog).unwrap(),
                ],
                available,
            )
            .unwrap();
        let request = update_request(&catalog, "new.example");
        assert_eq!(
            change_ruleset(&store, request.clone(), running)
                .unwrap_err()
                .kind(),
            io::ErrorKind::WouldBlock
        );
        assert!(!store.has_pending().unwrap());
        assert_eq!(
            change_ruleset(&store, request.clone(), available).unwrap(),
            0
        );
        assert_eq!(change_ruleset(&store, request, available).unwrap(), 8);
        let (catalog, previous) = store.catalog().unwrap();
        let before = store.read(&Target::Current).unwrap().unwrap();
        let snapshot = profile_patch::snapshot(&before).unwrap();
        assert_eq!(
            snapshot["exclusions"].as_array().unwrap()[0].as_str(),
            Some("new.example")
        );
        assert_eq!(
            snapshot["excluded_routes"].as_array().unwrap()[0].as_str(),
            Some("10.0.0.0/8")
        );
        assert_eq!(
            select(&store, SAVED, catalog, previous, available).unwrap(),
            0
        );
        let (catalog, previous) = store.catalog().unwrap();
        assert_eq!(catalog.selected(), Some(SAVED));
        assert_eq!(
            catalog.assignment(&first_id),
            &Assignment::Named(RULESET.into())
        );
        assert_eq!(
            store.read(&Target::Saved(first_id.clone())).unwrap(),
            Some(before)
        );
        assert_eq!(
            select(&store, &first_id, catalog, previous, available).unwrap(),
            0
        );
        let (catalog, _) = store.catalog().unwrap();
        assert_eq!(catalog.selected(), Some(first_id.as_str()));
        assert_eq!(
            catalog.assignment(SAVED),
            &Assignment::Named(RULESET.into())
        );
        let deletion = Table::from_iter([
            ("operation".into(), "delete".into()),
            ("id".into(), RULESET.into()),
            ("revision".into(), catalog.revision().into()),
        ]);
        assert_eq!(change_ruleset(&store, deletion, available).unwrap(), 7);
    }

    #[test]
    fn legacy_profile_stays_custom_until_explicit_assignment() {
        let fixture = TestDirectory::new();
        let store = seed(&fixture.0, fixture.owner());
        let original = format!(
            "vpn_mode = 'selective'\nexclusions = ['legacy.example']\ncustom_flag = true\n{}",
            config_bytes::EXAMPLE
        );
        write_new(&fixture.0.join("client.toml"), original.as_bytes()).unwrap();
        let (catalog, _) = store.catalog().unwrap();
        assert_eq!(catalog.selected(), None);
        assert!(catalog.effective("current").is_none());

        let mut request = update_request(&catalog, "shared.example");
        request.insert("id".into(), "".into());
        assert_eq!(change_ruleset(&store, request, running).unwrap(), 0);
        assert_eq!(
            store.read(&Target::Current).unwrap(),
            Some(original.into_bytes())
        );

        let (catalog, _) = store.catalog().unwrap();
        let route = catalog.rulesets().keys().next().unwrap().clone();
        let patch = Table::from_iter([
            ("routing_assignment".into(), route.clone().into()),
            ("routing_revision".into(), catalog.revision().into()),
            ("routing_selected".into(), "".into()),
            ("name".into(), "Renamed while assigning".into()),
        ]);
        assert_eq!(
            edit_assignment(&store, "current", patch.clone(), running).unwrap(),
            6
        );
        assert_eq!(
            edit_assignment(&store, "current", patch.clone(), available).unwrap(),
            0
        );
        assert_eq!(
            edit_assignment(&store, "current", patch, available).unwrap(),
            8
        );
        let (catalog, _) = store.catalog().unwrap();
        assert_eq!(
            catalog.assignment(catalog.selected().unwrap()),
            &Assignment::Named(route)
        );
        let current = store.read(&Target::Current).unwrap().unwrap();
        let document = std::str::from_utf8(&current)
            .unwrap()
            .parse::<Table>()
            .unwrap();
        assert_eq!(document["vpn_mode"].as_str(), Some("general"));
        assert_eq!(
            document["exclusions"].as_array().unwrap()[0].as_str(),
            Some("shared.example")
        );
        assert_eq!(document["custom_flag"].as_bool(), Some(true));
        assert_eq!(
            document["endpoint"]["name"].as_str(),
            Some("Renamed while assigning")
        );
    }

    #[test]
    fn interrupted_transaction_recovers_only_when_safe_and_refuses_missing_image() {
        let fixture = TestDirectory::new();
        let store = seed(&fixture.0, fixture.owner());
        let before = config_bytes::EXAMPLE.as_bytes().to_vec();
        let after = config_bytes::EXAMPLE.replace("test", "other").into_bytes();
        write_new(&fixture.0.join("client.toml"), &before).unwrap();
        let check = Cell::new(0);
        let commit = store.commit(
            &[
                Change {
                    target: Target::Saved(SAVED.into()),
                    before: None,
                    after: Some(before.clone()),
                },
                Change {
                    target: Target::Current,
                    before: Some(before.clone()),
                    after: Some(after.clone()),
                },
            ],
            || {
                check.set(check.get() + 1);
                Ok(check.get() == 1)
            },
        );
        assert_eq!(commit.unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert!(store.has_pending().unwrap());
        assert_eq!(
            store.read(&Target::Saved(SAVED.into())).unwrap(),
            Some(before.clone())
        );
        assert_eq!(
            store.recover(running).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        let image = fixture.0.join(PENDING).join("1-after");
        fs::remove_file(&image).unwrap();
        assert_eq!(
            store.recover(available).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(store.read(&Target::Current).unwrap(), Some(before));
        write_new(&image, &after).unwrap();
        store.recover(available).unwrap();
        store.recover(available).unwrap();
        assert!(!store.has_pending().unwrap());
        assert_eq!(store.read(&Target::Current).unwrap(), Some(after));
        assert!(!fixture.0.join(".routing-publish").exists());
    }
}
