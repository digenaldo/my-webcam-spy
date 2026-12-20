//! Runs a single shared ffmpeg process that publishes the webcam as HLS into a
//! private temp directory. The camera is opened on the first viewer request and
//! released a few seconds after the last one, so its light is on only while
//! someone is actually watching.

use crate::domain::media_args::{command, Capture, Os};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const IDLE_STOP: Duration = Duration::from_secs(10);
const PLAYLIST_TIMEOUT: Duration = Duration::from_secs(12);
const STDERR_CAP: usize = 4096;

struct State {
    child: Option<Child>,
    last_access: Instant,
    stderr: Arc<Mutex<String>>,
}

/// Owns the ffmpeg process and the directory it writes segments to.
pub struct MediaServer {
    ffmpeg: PathBuf,
    os: Os,
    capture: Capture,
    dir: PathBuf,
    playlist_path: PathBuf,
    seg_pattern: String,
    state: Mutex<State>,
}

impl MediaServer {
    /// Create the server and start the idle-watcher thread. ffmpeg is not run
    /// until the first [`MediaServer::playlist`] call.
    pub fn new(ffmpeg: PathBuf, os: Os, capture: Capture) -> std::io::Result<Arc<Self>> {
        let base = std::env::temp_dir();
        sweep_stale(&base);
        let dir = base.join(format!("my-webcam-spy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        restrict_permissions(&dir);
        let server = Arc::new(MediaServer {
            ffmpeg,
            os,
            capture,
            playlist_path: dir.join("live.m3u8"),
            seg_pattern: dir.join("seg%05d.ts").to_string_lossy().into_owned(),
            dir,
            state: Mutex::new(State {
                child: None,
                last_access: Instant::now(),
                stderr: Arc::new(Mutex::new(String::new())),
            }),
        });
        let watcher = Arc::clone(&server);
        thread::spawn(move || watcher.idle_loop());
        Ok(server)
    }

    /// Return the current HLS playlist text, starting ffmpeg if needed.
    pub fn playlist(&self) -> Result<String, String> {
        self.ensure_running();
        let deadline = Instant::now() + PLAYLIST_TIMEOUT;
        let mut last = String::new();
        loop {
            if let Ok(text) = fs::read_to_string(&self.playlist_path) {
                if count_segments(&text) >= 2 {
                    return Ok(text);
                }
                last = text;
            }
            if self.exited() {
                return Err(self.failure_message());
            }
            if Instant::now() >= deadline {
                return if count_segments(&last) >= 1 {
                    Ok(last)
                } else {
                    Err(self.failure_message())
                };
            }
            thread::sleep(Duration::from_millis(150));
        }
    }

    /// Return the bytes of a media segment, or `None` if it is not available.
    pub fn segment(&self, name: &str) -> Option<Vec<u8>> {
        self.ensure_running();
        fs::read(self.dir.join(name)).ok()
    }

    /// Stop ffmpeg and release the camera (the stream can restart on demand).
    pub fn stop(&self) {
        let mut st = self.state.lock().unwrap();
        kill(&mut st.child);
    }

    /// Stop ffmpeg and delete the segment directory. For final shutdown.
    pub fn shutdown(&self) {
        self.stop();
        let _ = fs::remove_dir_all(&self.dir);
    }

    // --- internals ---

    fn ensure_running(&self) {
        let mut st = self.state.lock().unwrap();
        st.last_access = Instant::now();
        let alive = match st.child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        };
        if !alive {
            kill(&mut st.child);
            match self.spawn() {
                Ok((child, stderr)) => {
                    st.child = Some(child);
                    st.stderr = stderr;
                }
                Err(e) => {
                    *st.stderr.lock().unwrap() = format!("could not start ffmpeg: {e}");
                }
            }
        }
    }

    fn spawn(&self) -> std::io::Result<(Child, Arc<Mutex<String>>)> {
        let args = command(
            self.os,
            &self.capture,
            &self.seg_pattern,
            &self.playlist_path.to_string_lossy(),
        );
        let mut cmd = Command::new(&self.ffmpeg);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        crate::infra::child::die_with_parent(&mut cmd);
        let mut child = cmd.spawn()?;
        let buf = Arc::new(Mutex::new(String::new()));
        if let Some(err) = child.stderr.take() {
            let sink = Arc::clone(&buf);
            thread::spawn(move || {
                let mut reader = BufReader::new(err);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    let mut g = sink.lock().unwrap();
                    g.push_str(&line);
                    if g.len() > STDERR_CAP {
                        let cut = g.len() - STDERR_CAP;
                        *g = g.split_off(cut);
                    }
                    line.clear();
                }
            });
        }
        Ok((child, buf))
    }

    fn exited(&self) -> bool {
        let mut st = self.state.lock().unwrap();
        match st.child.as_mut() {
            Some(c) => !matches!(c.try_wait(), Ok(None)),
            None => true,
        }
    }

    fn failure_message(&self) -> String {
        let st = self.state.lock().unwrap();
        let err = st.stderr.lock().unwrap().trim().to_string();
        if err.is_empty() {
            "camera did not start (no output from ffmpeg)".to_string()
        } else {
            format!("camera did not start:\n{err}")
        }
    }

    fn idle_loop(self: Arc<Self>) {
        loop {
            thread::sleep(Duration::from_secs(2));
            if Arc::strong_count(&self) == 1 {
                return; // nobody else holds the server; shut the watcher down
            }
            let mut st = self.state.lock().unwrap();
            let idle = st.last_access.elapsed() > IDLE_STOP;
            if idle && st.child.is_some() {
                kill(&mut st.child);
            }
        }
    }
}

impl Drop for MediaServer {
    fn drop(&mut self) {
        if let Ok(mut st) = self.state.lock() {
            kill(&mut st.child);
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn kill(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

fn count_segments(playlist: &str) -> usize {
    playlist.matches("#EXTINF").count()
}

/// Remove `my-webcam-spy-<pid>` directories left behind by instances that are
/// no longer running (e.g. after a `SIGKILL`), so stale webcam frames do not
/// linger in the temp directory.
fn sweep_stale(base: &std::path::Path) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        if let Some(pid) = stale_dir_pid(&entry.file_name().to_string_lossy()) {
            if !crate::infra::child::process_alive(pid) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Parse the pid out of a `my-webcam-spy-<pid>` directory name.
fn stale_dir_pid(name: &str) -> Option<i32> {
    name.strip_prefix("my-webcam-spy-")?.parse().ok()
}

#[cfg(unix)]
fn restrict_permissions(dir: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn restrict_permissions(_dir: &std::path::Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_segments_in_playlist() {
        assert_eq!(
            count_segments("#EXTM3U\n#EXTINF:1,\na.ts\n#EXTINF:1,\nb.ts\n"),
            2
        );
        assert_eq!(count_segments("#EXTM3U\n"), 0);
    }

    #[test]
    fn kill_handles_absent_child() {
        let mut none: Option<Child> = None;
        kill(&mut none); // must not panic
        assert!(none.is_none());
    }

    #[test]
    fn parses_stale_dir_pid() {
        assert_eq!(stale_dir_pid("my-webcam-spy-12345"), Some(12345));
        assert_eq!(stale_dir_pid("my-webcam-spy-xyz"), None);
        assert_eq!(stale_dir_pid("something-else"), None);
    }
}
