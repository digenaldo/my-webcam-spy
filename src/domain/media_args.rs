//! Build the ffmpeg command line that turns a webcam (and optional microphone)
//! into a live HLS stream, with the per-OS capture flags isolated here.
//!
//! HLS (not raw MJPEG) is used on purpose: it survives the Cloudflare quick
//! tunnel, plays natively in mobile Safari, and keeps audio and video in sync.

/// Host operating system, which selects the ffmpeg capture backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Linux,
    MacOs,
    Windows,
}

impl Os {
    /// The OS this binary was compiled for.
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    /// Default capture device identifier for this OS.
    pub fn default_video_device(self) -> &'static str {
        match self {
            Os::Linux => "/dev/video0",
            Os::MacOs => "0",
            Os::Windows => "Integrated Camera",
        }
    }

    /// Default microphone identifier for this OS.
    pub fn default_audio_device(self) -> &'static str {
        match self {
            Os::Linux => "default",
            Os::MacOs => "0",
            Os::Windows => "Microphone",
        }
    }
}

/// What to capture and at what quality.
#[derive(Clone, Debug)]
pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub audio: bool,
    pub video_device: String,
    pub audio_device: String,
}

fn s(v: &str) -> String {
    v.to_string()
}

/// Input flags: the OS-specific half of the command.
pub fn input_args(os: Os, c: &Capture) -> Vec<String> {
    let size = format!("{}x{}", c.width, c.height);
    let fps = c.fps.to_string();
    match os {
        Os::Linux => {
            let mut a = vec![
                s("-f"),
                s("v4l2"),
                s("-framerate"),
                fps,
                s("-video_size"),
                size,
                s("-i"),
                c.video_device.clone(),
            ];
            if c.audio {
                a.extend([s("-f"), s("pulse"), s("-i"), c.audio_device.clone()]);
            }
            a
        }
        Os::MacOs => {
            // avfoundation takes one combined "video:audio" input.
            let device = if c.audio {
                format!("{}:{}", c.video_device, c.audio_device)
            } else {
                format!("{}:none", c.video_device)
            };
            vec![
                s("-f"),
                s("avfoundation"),
                s("-framerate"),
                fps,
                s("-video_size"),
                size,
                s("-i"),
                device,
            ]
        }
        Os::Windows => {
            let device = if c.audio {
                format!("video={}:audio={}", c.video_device, c.audio_device)
            } else {
                format!("video={}", c.video_device)
            };
            vec![
                s("-f"),
                s("dshow"),
                s("-framerate"),
                fps,
                s("-video_size"),
                size,
                s("-i"),
                device,
            ]
        }
    }
}

/// Encoding + HLS muxing flags: identical on every OS.
pub fn output_args(c: &Capture, segment_pattern: &str, playlist_path: &str) -> Vec<String> {
    let mut a = vec![
        s("-c:v"),
        s("libx264"),
        s("-preset"),
        s("veryfast"),
        s("-tune"),
        s("zerolatency"),
        s("-pix_fmt"),
        s("yuv420p"),
        s("-g"),
        (c.fps * 2).max(2).to_string(),
    ];
    if c.audio {
        a.extend([s("-c:a"), s("aac"), s("-b:a"), s("64k")]);
    } else {
        a.push(s("-an"));
    }
    a.extend([
        s("-f"),
        s("hls"),
        s("-hls_time"),
        s("1"),
        s("-hls_list_size"),
        s("6"),
        s("-hls_flags"),
        s("delete_segments+omit_endlist+temp_file"),
        s("-hls_segment_type"),
        s("mpegts"),
        s("-hls_segment_filename"),
        segment_pattern.to_string(),
        playlist_path.to_string(),
    ]);
    a
}

/// The full argument vector (without the leading `ffmpeg`).
pub fn command(os: Os, c: &Capture, segment_pattern: &str, playlist_path: &str) -> Vec<String> {
    let mut a = vec![s("-hide_banner"), s("-loglevel"), s("error"), s("-y")];
    a.extend(input_args(os, c));
    a.extend(output_args(c, segment_pattern, playlist_path));
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cap(audio: bool) -> Capture {
        Capture {
            width: 1280,
            height: 720,
            fps: 15,
            audio,
            video_device: "VID".into(),
            audio_device: "AUD".into(),
        }
    }

    fn joined(v: &[String]) -> String {
        v.join(" ")
    }

    #[test]
    fn linux_uses_v4l2_and_pulse() {
        let a = input_args(Os::Linux, &cap(true));
        let j = joined(&a);
        assert!(j.contains("-f v4l2"));
        assert!(j.contains("-video_size 1280x720"));
        assert!(j.contains("-framerate 15"));
        assert!(j.contains("-i VID"));
        assert!(j.contains("-f pulse -i AUD"));
    }

    #[test]
    fn linux_without_audio_has_no_pulse() {
        let j = joined(&input_args(Os::Linux, &cap(false)));
        assert!(!j.contains("pulse"));
        assert!(!j.contains("AUD"));
    }

    #[test]
    fn macos_uses_avfoundation_combined_device() {
        assert!(joined(&input_args(Os::MacOs, &cap(true)))
            .contains("-f avfoundation -framerate 15 -video_size 1280x720 -i VID:AUD"));
        assert!(joined(&input_args(Os::MacOs, &cap(false))).contains("-i VID:none"));
    }

    #[test]
    fn windows_uses_dshow() {
        assert!(joined(&input_args(Os::Windows, &cap(true))).contains("-f dshow"));
        assert!(joined(&input_args(Os::Windows, &cap(true))).contains("-i video=VID:audio=AUD"));
        assert!(joined(&input_args(Os::Windows, &cap(false))).contains("-i video=VID"));
    }

    #[test]
    fn output_is_hls_h264() {
        let j = joined(&output_args(&cap(true), "seg%05d.ts", "live.m3u8"));
        assert!(j.contains("-c:v libx264"));
        assert!(j.contains("-c:a aac"));
        assert!(j.contains("-f hls"));
        assert!(j.contains("-hls_segment_filename seg%05d.ts"));
        assert!(j.ends_with("live.m3u8"));
    }

    #[test]
    fn output_without_audio_disables_it() {
        let j = joined(&output_args(&cap(false), "seg%05d.ts", "live.m3u8"));
        assert!(j.contains("-an"));
        assert!(!j.contains("aac"));
    }

    #[test]
    fn full_command_has_input_before_output() {
        let c = cap(true);
        let full = command(Os::Linux, &c, "seg%05d.ts", "live.m3u8");
        let j = joined(&full);
        let in_pos = j.find("v4l2").unwrap();
        let out_pos = j.find("libx264").unwrap();
        assert!(in_pos < out_pos);
        assert!(j.starts_with("-hide_banner"));
    }
}
