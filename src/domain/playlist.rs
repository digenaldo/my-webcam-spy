//! Rewrite an HLS playlist so every media segment carries the access key.
//! ffmpeg writes bare `segNNN.ts` URIs; the viewer must send `?k=KEY` for each
//! one, because a media player does not forward the page's cookie.

/// Append `?k=<key>` to every segment URI line (lines that are neither blank
/// nor a `#` tag). Idempotent is *not* required: ffmpeg never emits a query.
pub fn with_key(playlist: &str, key: &str) -> String {
    let mut out = String::with_capacity(playlist.len() + 32);
    for line in playlist.lines() {
        if line.is_empty() || line.starts_with('#') {
            out.push_str(line);
        } else {
            out.push_str(line);
            out.push_str("?k=");
            out.push_str(key);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_key_only_to_segment_lines() {
        let m3u8 =
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:1.0,\nseg00000.ts\n#EXTINF:1.0,\nseg00001.ts\n";
        let out = with_key(m3u8, "KEY");
        assert!(out.contains("seg00000.ts?k=KEY"));
        assert!(out.contains("seg00001.ts?k=KEY"));
        assert!(out.contains("#EXTM3U\n"));
        assert!(out.contains("#EXTINF:1.0,\n"));
        // Tags must stay untouched.
        assert!(!out.contains("#EXTINF:1.0,?k=KEY"));
    }

    #[test]
    fn empty_lines_untouched() {
        assert_eq!(with_key("\n", "K"), "\n");
    }

    #[test]
    fn segment_count_matches() {
        let m3u8 = "#EXTM3U\nseg0.ts\nseg1.ts\nseg2.ts\n";
        let out = with_key(m3u8, "Z");
        assert_eq!(out.matches("?k=Z").count(), 3);
    }
}
