//! Render a URL as a QR code for the terminal, so the phone can scan it.

use qrcode::render::unicode;
use qrcode::QrCode;

/// A scannable QR code as a block of Unicode half-blocks, or an empty string if
/// the data is too long to encode.
pub fn terminal_qr(data: &str) -> String {
    match QrCode::new(data.as_bytes()) {
        Ok(code) => code
            .render::<unicode::Dense1x2>()
            .dark_color(unicode::Dense1x2::Light)
            .light_color(unicode::Dense1x2::Dark)
            .quiet_zone(true)
            .build(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_non_empty_output() {
        let qr = terminal_qr("https://example.trycloudflare.com/?k=abc");
        assert!(!qr.is_empty());
        assert!(qr.lines().count() > 10);
    }
}
