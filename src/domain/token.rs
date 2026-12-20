//! Access key: a URL-safe secret that gates every request.
//!
//! Pure domain logic — generation of randomness lives in the infrastructure
//! layer, so this module can be tested deterministically from fixed bytes.

/// RFC 4648 "URL and filename safe" base64 alphabet (no padding).
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Encode bytes as unpadded base64url.
pub fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for &b in bytes {
        acc = (acc << 8) | u32::from(b);
        bits += 8;
        while bits >= 6 {
            bits -= 6;
            out.push(ALPHABET[((acc >> bits) & 0x3f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((acc << (6 - bits)) & 0x3f) as usize] as char);
    }
    out
}

/// Constant-time byte comparison, so verifying a key never leaks how many
/// leading characters were correct through timing.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// A secret access key. Compare candidates with [`AccessKey::verify`].
#[derive(Clone, Debug)]
pub struct AccessKey(String);

impl AccessKey {
    /// Build a key from raw entropy (18 bytes -> 24 chars is the default).
    pub fn from_bytes(bytes: &[u8]) -> Self {
        AccessKey(base64url(bytes))
    }

    /// The key as it appears in a URL.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True iff `candidate` equals this key (constant time).
    pub fn verify(&self, candidate: &str) -> bool {
        constant_time_eq(self.0.as_bytes(), candidate.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_known_vectors() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"\x00"), "AA");
        assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn base64url_is_url_safe() {
        // 0xFB,0xFF encodes to the two special chars of the URL alphabet.
        let s = base64url(&[0xfb, 0xff]);
        assert!(s.contains('-') || s.contains('_'));
        assert!(!s.contains('+') && !s.contains('/') && !s.contains('='));
    }

    #[test]
    fn eighteen_bytes_make_twenty_four_chars() {
        assert_eq!(AccessKey::from_bytes(&[0u8; 18]).as_str().len(), 24);
    }

    #[test]
    fn verify_accepts_itself_and_rejects_others() {
        let key = AccessKey::from_bytes(b"super-secret-entropy");
        let s = key.as_str().to_string();
        assert!(key.verify(&s));
        assert!(!key.verify(""));
        assert!(!key.verify("wrong"));
        assert!(!key.verify(&s[..s.len() - 1])); // truncated
        assert!(!key.verify(&(s.clone() + "x"))); // extended
    }

    #[test]
    fn constant_time_eq_basics() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(constant_time_eq(b"", b""));
    }
}
