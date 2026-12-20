//! Small network/entropy helpers used when wiring the server together.

use crate::domain::token::AccessKey;
use std::net::UdpSocket;

/// Generate a fresh 18-byte (24-char) access key from the OS CSPRNG.
pub fn generate_key() -> AccessKey {
    let mut bytes = [0u8; 18];
    getrandom::getrandom(&mut bytes).expect("OS random source unavailable");
    AccessKey::from_bytes(&bytes)
}

/// Best-effort LAN IPv4 address of this machine.
///
/// Opens a UDP socket "towards" a public address — no packet is sent — and
/// reads back which local interface the OS would route through. Falls back to
/// loopback if there is no network.
pub fn lan_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.168.1.1:9")?;
            Ok(s.local_addr()?.ip().to_string())
        })
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_24_chars_and_unique() {
        let a = generate_key();
        let b = generate_key();
        assert_eq!(a.as_str().len(), 24);
        assert_ne!(a.as_str(), b.as_str());
    }

    #[test]
    fn lan_ip_is_an_ipv4() {
        let ip = lan_ip();
        assert_eq!(ip.split('.').count(), 4, "got {ip}");
    }
}
