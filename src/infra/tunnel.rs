//! Drive `cloudflared` to expose the local HTTP server on a public
//! `*.trycloudflare.com` URL, with no account or router configuration.

use crate::domain::tunnel::parse_hostname;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// A running quick tunnel. Dropping it tears the tunnel down.
pub struct Tunnel {
    child: Child,
}

impl Tunnel {
    /// Start a quick tunnel to `127.0.0.1:<local_port>` and wait for the public
    /// hostname to appear (up to ~30s).
    pub fn start(cloudflared: &Path, local_port: u16) -> Result<(Tunnel, String), String> {
        let mut cmd = Command::new(cloudflared);
        cmd.args([
            "tunnel",
            "--no-autoupdate",
            "--url",
            &format!("http://127.0.0.1:{local_port}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        crate::infra::child::die_with_parent(&mut cmd);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("could not start cloudflared: {e}"))?;

        let stderr = child.stderr.take().expect("stderr was piped");
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                let _ = tx.send(line.clone());
                line.clear();
            }
        });

        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(line) => {
                    if let Some(host) = parse_hostname(&line) {
                        return Ok((Tunnel { child }, host));
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Ok(Some(_)) = child.try_wait() {
                        break; // cloudflared exited early
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();
        Err("cloudflared did not report a public URL (try --lan-only)".to_string())
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
