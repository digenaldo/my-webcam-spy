//! Entry point: parse flags, check dependencies, start the camera stream and
//! (unless `--lan-only`) the public tunnel, then print the URLs and QR codes.

use my_webcam_spy::domain::config::{self, Settings, USAGE};
use my_webcam_spy::domain::media_args::{Capture, Os};
use my_webcam_spy::domain::url;
use my_webcam_spy::infra::{deps, http, media::MediaServer, net, qr, tunnel::Tunnel};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::thread;

fn main() -> ExitCode {
    let settings = match config::parse(std::env::args().skip(1)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    if settings.show_help {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run(settings) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(settings: Settings) -> Result<(), String> {
    let os = Os::current();
    let ffmpeg = deps::require_ffmpeg(os)?;
    let port = settings.port;
    let lan_only = settings.lan_only;

    let capture = Capture {
        width: settings.width,
        height: settings.height,
        fps: settings.fps,
        audio: settings.audio,
        video_device: settings
            .video_device
            .unwrap_or_else(|| os.default_video_device().to_string()),
        audio_device: settings
            .audio_device
            .unwrap_or_else(|| os.default_audio_device().to_string()),
    };

    let key = Arc::new(net::generate_key());
    let media = MediaServer::new(ffmpeg, os, capture).map_err(|e| e.to_string())?;

    // The tunnel lives for the whole run; dropping it closes the tunnel. It is
    // held behind an Arc<Mutex> so the signal handler can tear it down too.
    let tunnel: Arc<Mutex<Option<Tunnel>>> = Arc::new(Mutex::new(None));
    let remote_host = if lan_only {
        None
    } else {
        let cloudflared = deps::require_cloudflared(os)?;
        let (t, host) = Tunnel::start(&cloudflared, port)?;
        *tunnel.lock().unwrap() = Some(t);
        Some(host)
    };

    install_signal_handler(Arc::clone(&media), Arc::clone(&tunnel));
    announce(port, &net::lan_ip(), key.as_str(), remote_host.as_deref());

    let handle = thread::spawn({
        let key = Arc::clone(&key);
        let media = Arc::clone(&media);
        move || http::serve(port, key, media)
    });
    handle
        .join()
        .map_err(|_| "server thread panicked".to_string())?
}

/// Clean up child processes on Ctrl-C / SIGTERM so the camera is released and
/// the tunnel is closed before we exit.
fn install_signal_handler(media: Arc<MediaServer>, tunnel: Arc<Mutex<Option<Tunnel>>>) {
    let result = ctrlc::set_handler(move || {
        eprintln!("\nstopping — releasing camera…");
        media.shutdown();
        if let Ok(mut guard) = tunnel.lock() {
            guard.take(); // dropping the Tunnel kills cloudflared
        }
        std::process::exit(0);
    });
    if let Err(e) = result {
        eprintln!("warning: could not install signal handler: {e}");
    }
}

fn announce(port: u16, lan_ip: &str, key: &str, remote_host: Option<&str>) {
    println!("\n  my-webcam-spy is live\n");
    println!(
        "  Camera turns on only while someone is watching. Press Ctrl-C to stop.\n  Anyone with a link below can watch — keep it private.\n"
    );

    if let Some(host) = remote_host {
        let remote = url::remote_url(host, key);
        println!("  == From anywhere (mobile data / 5G) ==");
        println!("  {remote}\n");
        print!("{}", qr::terminal_qr(&remote));
        println!();
    } else {
        println!("  (--lan-only: no public URL; home Wi-Fi only)\n");
    }

    let lan = url::lan_url(lan_ip, port, key);
    println!("  == On this network (Wi-Fi) ==");
    println!("  {lan}\n");
    print!("{}", qr::terminal_qr(&lan));
    println!();
}
