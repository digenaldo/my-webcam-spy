//! Parse command-line flags into [`Settings`]. Kept pure so every flag,
//! default and error message is unit-tested without touching the process args.

/// Runtime configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub port: u16,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub audio: bool,
    pub lan_only: bool,
    pub video_device: Option<String>,
    pub audio_device: Option<String>,
    pub show_help: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            port: 8090,
            width: 1280,
            height: 720,
            fps: 15,
            audio: true,
            lan_only: false,
            video_device: None,
            audio_device: None,
            show_help: false,
        }
    }
}

/// Human-readable usage text.
pub const USAGE: &str = "\
my-webcam-spy — stream your webcam to your phone with a private URL

USAGE:
    my-webcam-spy [OPTIONS]

OPTIONS:
    --port <PORT>          HTTP port (default 8090)
    --size <WxH>           Capture size, e.g. 1280x720 (default) or 640x480
    --fps <N>              Frames per second (default 15)
    --no-audio             Video only; do not open the microphone
    --lan-only             Do not start the Cloudflare tunnel (home network only)
    --video-device <ID>    Override the camera (OS specific)
    --audio-device <ID>    Override the microphone (OS specific)
    -h, --help             Show this help
";

fn parse_size(v: &str) -> Result<(u32, u32), String> {
    let (w, h) = v
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("--size expects WxH, got '{v}'"))?;
    let w = w.parse().map_err(|_| format!("bad width in '{v}'"))?;
    let h = h.parse().map_err(|_| format!("bad height in '{v}'"))?;
    if w == 0 || h == 0 {
        return Err(format!("--size must be non-zero, got '{v}'"));
    }
    Ok((w, h))
}

fn next(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("{flag} needs a value"))
}

/// Parse an iterator of arguments (excluding the program name).
pub fn parse<I>(args: I) -> Result<Settings, String>
where
    I: IntoIterator<Item = String>,
{
    let mut s = Settings::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => s.show_help = true,
            "--no-audio" => s.audio = false,
            "--lan-only" => s.lan_only = true,
            "--port" => {
                s.port = next(&mut it, "--port")?
                    .parse()
                    .map_err(|_| "--port must be a number 1-65535".to_string())?;
                if s.port == 0 {
                    return Err("--port must be 1-65535".into());
                }
            }
            "--fps" => {
                s.fps = next(&mut it, "--fps")?
                    .parse()
                    .map_err(|_| "--fps must be a positive number".to_string())?;
                if s.fps == 0 {
                    return Err("--fps must be at least 1".into());
                }
            }
            "--size" => {
                let (w, h) = parse_size(&next(&mut it, "--size")?)?;
                s.width = w;
                s.height = h;
            }
            "--video-device" => s.video_device = Some(next(&mut it, "--video-device")?),
            "--audio-device" => s.audio_device = Some(next(&mut it, "--audio-device")?),
            other => return Err(format!("unknown option '{other}' (try --help)")),
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_vec(args: &[&str]) -> Result<Settings, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn defaults_are_sensible() {
        let s = parse_vec(&[]).unwrap();
        assert_eq!(s.port, 8090);
        assert_eq!((s.width, s.height, s.fps), (1280, 720, 15));
        assert!(s.audio && !s.lan_only && !s.show_help);
    }

    #[test]
    fn parses_all_flags() {
        let s = parse_vec(&[
            "--port",
            "9000",
            "--size",
            "640x480",
            "--fps",
            "30",
            "--no-audio",
            "--lan-only",
            "--video-device",
            "/dev/video2",
            "--audio-device",
            "mic",
        ])
        .unwrap();
        assert_eq!(s.port, 9000);
        assert_eq!((s.width, s.height, s.fps), (640, 480, 30));
        assert!(!s.audio && s.lan_only);
        assert_eq!(s.video_device.as_deref(), Some("/dev/video2"));
        assert_eq!(s.audio_device.as_deref(), Some("mic"));
    }

    #[test]
    fn help_flag() {
        assert!(parse_vec(&["--help"]).unwrap().show_help);
        assert!(parse_vec(&["-h"]).unwrap().show_help);
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse_vec(&["--port", "abc"]).is_err());
        assert!(parse_vec(&["--port", "0"]).is_err());
        assert!(parse_vec(&["--fps", "0"]).is_err());
        assert!(parse_vec(&["--size", "1280"]).is_err());
        assert!(parse_vec(&["--size", "0x480"]).is_err());
        assert!(parse_vec(&["--port"]).is_err()); // missing value
        assert!(parse_vec(&["--wat"]).is_err()); // unknown
    }
}
