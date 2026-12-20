//! Parse the public hostname out of `cloudflared`'s log output.

/// Extract a `*.trycloudflare.com` host from one line of cloudflared output.
/// cloudflared prints the URL inside a boxed banner, e.g.
/// `|  https://foo-bar.trycloudflare.com  |`.
pub fn parse_hostname(line: &str) -> Option<String> {
    let start = line.find("https://")? + "https://".len();
    let rest = &line[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '|' || c == '"')
        .unwrap_or(rest.len());
    let host = rest[..end].trim_end_matches('/');
    host.ends_with(".trycloudflare.com")
        .then(|| host.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_from_banner_line() {
        let line =
            "2026-12-19T14:44 INF |  https://flux-emails-striking-rounds.trycloudflare.com  |";
        assert_eq!(
            parse_hostname(line).as_deref(),
            Some("flux-emails-striking-rounds.trycloudflare.com")
        );
    }

    #[test]
    fn extracts_plain_url() {
        assert_eq!(
            parse_hostname("https://abc-def.trycloudflare.com/").as_deref(),
            Some("abc-def.trycloudflare.com")
        );
    }

    #[test]
    fn ignores_unrelated_lines() {
        assert_eq!(parse_hostname("Registered tunnel connection"), None);
        assert_eq!(parse_hostname("https://example.com/foo"), None);
        assert_eq!(parse_hostname("no url here"), None);
    }
}
