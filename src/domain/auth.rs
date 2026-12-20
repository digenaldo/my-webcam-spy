//! Authorization: extract the `k` parameter from a query string or `Cookie`
//! header and check it against the access key. Pure string logic.

use crate::domain::token::AccessKey;

/// Value of parameter `name` in a `&`-separated query string, if present.
pub fn query_param(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == name).then(|| v.to_string())
    })
}

/// Value of cookie `name` in a `Cookie` header value, if present.
pub fn cookie_value(header: &str, name: &str) -> Option<String> {
    header.split(';').find_map(|pair| {
        let (k, v) = pair.trim().split_once('=')?;
        (k == name).then(|| v.to_string())
    })
}

/// A request is authorized if the key appears in the query (`?k=...`) or in
/// the `k` cookie. The query is checked first so a fresh link always works.
pub fn is_authorized(query: &str, cookie_header: &str, key: &AccessKey) -> bool {
    if let Some(v) = query_param(query, "k") {
        if key.verify(&v) {
            return true;
        }
    }
    cookie_value(cookie_header, "k").is_some_and(|v| key.verify(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> AccessKey {
        AccessKey::from_bytes(b"entropy-for-tests!")
    }

    #[test]
    fn query_param_finds_value() {
        assert_eq!(query_param("k=abc&t=9", "k").as_deref(), Some("abc"));
        assert_eq!(query_param("t=9&k=abc", "k").as_deref(), Some("abc"));
        assert_eq!(query_param("t=9", "k"), None);
        assert_eq!(query_param("", "k"), None);
    }

    #[test]
    fn cookie_value_finds_value() {
        assert_eq!(cookie_value("k=abc; other=1", "k").as_deref(), Some("abc"));
        assert_eq!(cookie_value("other=1; k=abc", "k").as_deref(), Some("abc"));
        assert_eq!(cookie_value("other=1", "k"), None);
        assert_eq!(cookie_value("", "k"), None);
    }

    #[test]
    fn authorized_via_query_or_cookie() {
        let k = key();
        let good = k.as_str();
        assert!(is_authorized(&format!("k={good}"), "", &k));
        assert!(is_authorized("t=1", &format!("k={good}"), &k));
    }

    #[test]
    fn rejected_without_or_with_wrong_key() {
        let k = key();
        assert!(!is_authorized("", "", &k));
        assert!(!is_authorized("k=nope", "", &k));
        assert!(!is_authorized("t=1", "k=nope", &k));
    }

    #[test]
    fn query_key_takes_precedence_over_bad_cookie() {
        let k = key();
        let good = k.as_str();
        assert!(is_authorized(&format!("k={good}"), "k=stale", &k));
    }
}
