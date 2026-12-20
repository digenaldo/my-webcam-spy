//! Locate the external programs this tool drives — ffmpeg and cloudflared —
//! and, when one is missing, return an OS-aware hint on how to install it.

use crate::domain::media_args::Os;
use std::path::PathBuf;

/// Find an executable on `PATH` (and, on Windows, with a `.exe` suffix).
pub fn find(program: &str) -> Option<PathBuf> {
    let candidates: &[String] = &if cfg!(target_os = "windows") {
        vec![format!("{program}.exe"), program.to_string()]
    } else {
        vec![program.to_string()]
    };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for name in candidates {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

/// Short instruction for installing a missing dependency.
pub fn install_hint(program: &str, os: Os) -> String {
    match (program, os) {
        ("ffmpeg", Os::Linux) => "install it: sudo apt install ffmpeg  (or your package manager)",
        ("ffmpeg", Os::MacOs) => "install it: brew install ffmpeg",
        ("ffmpeg", Os::Windows) => "install it: winget install Gyan.FFmpeg",
        ("cloudflared", Os::Linux) => {
            "install it: https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/  (or run with --lan-only)"
        }
        ("cloudflared", Os::MacOs) => "install it: brew install cloudflared  (or run with --lan-only)",
        ("cloudflared", Os::Windows) => {
            "install it: winget install Cloudflare.cloudflared  (or run with --lan-only)"
        }
        _ => "install it and make sure it is on your PATH",
    }
    .to_string()
}

/// Verify ffmpeg is present, returning its path or a ready-to-print error.
pub fn require_ffmpeg(os: Os) -> Result<PathBuf, String> {
    find("ffmpeg").ok_or_else(|| format!("ffmpeg not found — {}", install_hint("ffmpeg", os)))
}

/// Verify cloudflared is present (only needed for remote access).
pub fn require_cloudflared(os: Os) -> Result<PathBuf, String> {
    find("cloudflared").ok_or_else(|| {
        format!(
            "cloudflared not found — {}",
            install_hint("cloudflared", os)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_mention_the_tool() {
        assert!(install_hint("ffmpeg", Os::Linux).contains("ffmpeg"));
        assert!(install_hint("ffmpeg", Os::MacOs).contains("brew"));
        assert!(install_hint("cloudflared", Os::Windows).contains("cloudflared"));
        assert!(install_hint("cloudflared", Os::Linux).contains("lan-only"));
    }

    #[test]
    fn find_locates_a_known_program() {
        // `sh` on unix, `cmd` on windows — something always on PATH.
        let probe = if cfg!(target_os = "windows") {
            "cmd"
        } else {
            "sh"
        };
        assert!(find(probe).is_some());
        assert!(find("definitely-not-a-real-program-xyz").is_none());
    }
}
