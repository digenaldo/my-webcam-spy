//! Map a request path to a route. Segment names are validated here, which is
//! the single defense against path traversal into the segment directory.

/// A resolved request target. `path` must already have its query stripped.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    /// The HTML viewer page.
    Index,
    /// The bundled hls.js player library (public, no key needed).
    Player,
    /// The live HLS playlist.
    Playlist,
    /// A single HLS media segment, e.g. `seg00007.ts`.
    Segment(String),
    /// Browser favicon probe; answered with no content.
    Favicon,
    /// Anything else.
    NotFound,
}

/// A segment file name is `seg` + at least one digit + `.ts`, nothing else.
/// Rejecting everything else keeps `..`, slashes and dotfiles out.
pub fn is_valid_segment(name: &str) -> bool {
    let Some(digits) = name.strip_prefix("seg").and_then(|s| s.strip_suffix(".ts")) else {
        return false;
    };
    !digits.is_empty() && digits.len() <= 12 && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Route a query-stripped path.
pub fn route(path: &str) -> Route {
    match path {
        "/" => Route::Index,
        "/hls.js" => Route::Player,
        "/live.m3u8" => Route::Playlist,
        "/favicon.ico" => Route::Favicon,
        _ => match path.strip_prefix('/') {
            Some(name) if is_valid_segment(name) => Route::Segment(name.to_string()),
            _ => Route::NotFound,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_paths() {
        assert_eq!(route("/"), Route::Index);
        assert_eq!(route("/hls.js"), Route::Player);
        assert_eq!(route("/live.m3u8"), Route::Playlist);
        assert_eq!(route("/favicon.ico"), Route::Favicon);
    }

    #[test]
    fn valid_segments() {
        assert_eq!(route("/seg00001.ts"), Route::Segment("seg00001.ts".into()));
        assert_eq!(route("/seg7.ts"), Route::Segment("seg7.ts".into()));
    }

    #[test]
    fn path_traversal_is_rejected() {
        for p in [
            "/../etc/passwd",
            "/seg/../secret",
            "/seg00001.ts/../x",
            "/..%2fseg.ts",
            "/segabc.ts",
            "/seg.ts",
            "/seg00001.mp4",
            "/live.m3u8.bak",
            "/foo",
        ] {
            assert_eq!(route(p), Route::NotFound, "should reject {p}");
        }
    }

    #[test]
    fn segment_validator_is_strict() {
        assert!(is_valid_segment("seg0.ts"));
        assert!(!is_valid_segment("seg.ts"));
        assert!(!is_valid_segment("seg-1.ts"));
        assert!(!is_valid_segment("../seg0.ts"));
        assert!(!is_valid_segment("seg0.ts "));
        assert!(!is_valid_segment("seg999999999999999.ts")); // too long
    }
}
