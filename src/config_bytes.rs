//! Basic bounds for configuration transport, not a TOML parser.

pub const MAX_BYTES: usize = 4 * 1024 * 1024;

pub fn valid(bytes: &[u8]) -> bool {
    bytes.len() <= MAX_BYTES
        && !bytes.contains(&0)
        && std::str::from_utf8(bytes).is_ok_and(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_binary_and_oversized_input() {
        assert!(!valid(b""));
        assert!(!valid(b" \n"));
        assert!(!valid(b"a\0b"));
        assert!(!valid(&[0xff]));
        assert!(!valid(&vec![b'a'; MAX_BYTES + 1]));
        assert!(valid(b"[endpoint]\n"));
    }
}
