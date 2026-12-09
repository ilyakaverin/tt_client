//! Best-effort wiping of credential copies owned by the GUI process.
//! GTK, GLib and parser-internal copies are outside its reach.
use std::sync::atomic::{Ordering, compiler_fence};

use toml::{Table, Value};

/// Overwrite the whole allocation, including spare capacity, then clear.
pub fn wipe_bytes(bytes: &mut Vec<u8>) {
    let pointer = bytes.as_mut_ptr();
    for index in 0..bytes.capacity() {
        // SAFETY: `index` is below the capacity of the live allocation, and
        // writing a `u8` is valid even for uninitialized spare capacity.
        unsafe { pointer.add(index).write_volatile(0) };
    }
    compiler_fence(Ordering::SeqCst);
    bytes.clear();
}

pub fn wipe_string(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    wipe_bytes(&mut bytes);
}

/// Wipe every string value; keys are field names, not secrets.
pub fn wipe_table(table: &mut Table) {
    for (_, value) in table.iter_mut() {
        wipe_value(value);
    }
}

fn wipe_value(value: &mut Value) {
    match value {
        Value::String(text) => wipe_string(text),
        Value::Array(items) => items.iter_mut().for_each(wipe_value),
        Value::Table(table) => wipe_table(table),
        _ => {}
    }
}

/// Helper input handed to GLib; wiped when GLib releases the bytes.
pub struct SecretBytes(pub Vec<u8>);

impl AsRef<[u8]> for SecretBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        wipe_bytes(&mut self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipes_nested_string_values() {
        let mut table = "password = 'secret'\n[endpoint]\nkeys = ['a', 'b']\nport = 1"
            .parse::<Table>()
            .unwrap();
        wipe_table(&mut table);
        assert_eq!(table["password"].as_str(), Some(""));
        assert_eq!(table["endpoint"]["keys"][0].as_str(), Some(""));
        assert_eq!(table["endpoint"]["port"].as_integer(), Some(1));
    }

    #[test]
    fn wipe_clears_buffers() {
        let mut text = String::from("secret");
        wipe_string(&mut text);
        assert!(text.is_empty());
        let mut bytes = Vec::with_capacity(16);
        bytes.extend_from_slice(b"secret");
        wipe_bytes(&mut bytes);
        assert!(bytes.is_empty());
    }
}
