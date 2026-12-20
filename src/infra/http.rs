//! The HTTP surface: a tiny threaded server that applies the domain's auth and
//! routing to each request and serves the viewer page, the player library and
//! the HLS stream.

use crate::domain::router::{self, Route};
use crate::domain::token::AccessKey;
use crate::domain::{auth, playlist};
use crate::infra::media::MediaServer;
use std::sync::Arc;
use std::thread;
use tiny_http::{Header, Request, Response, Server};

const INDEX_HTML: &str = include_str!("../../web/index.html");
const HLS_JS: &[u8] = include_bytes!("../../web/hls.js");
const WORKERS: usize = 8;

/// Bind the port and serve forever. Blocks the calling thread.
pub fn serve(port: u16, key: Arc<AccessKey>, media: Arc<MediaServer>) -> Result<(), String> {
    let server =
        Server::http(("0.0.0.0", port)).map_err(|e| format!("cannot bind port {port}: {e}"))?;
    let server = Arc::new(server);

    let mut handles = Vec::new();
    for _ in 0..WORKERS {
        let server = Arc::clone(&server);
        let key = Arc::clone(&key);
        let media = Arc::clone(&media);
        handles.push(thread::spawn(move || {
            while let Ok(request) = server.recv() {
                handle(request, &key, &media);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    Ok(())
}

fn handle(request: Request, key: &AccessKey, media: &MediaServer) {
    let url = request.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
    let route = router::route(path);

    // Public assets need no key.
    match route {
        Route::Favicon => {
            let _ = request.respond(Response::empty(204));
            return;
        }
        Route::Player => return respond_bytes(request, 200, HLS_JS, "application/javascript"),
        _ => {}
    }

    let cookie = header_value(&request, "Cookie").unwrap_or_default();
    if !auth::is_authorized(query, &cookie, key) {
        return text(
            request,
            403,
            "Access denied. Open the link that includes the key (?k=...).",
        );
    }

    match route {
        Route::Index => {
            let html = INDEX_HTML.replace("__KEY__", key.as_str());
            let cookie = format!(
                "k={}; Max-Age=31536000; Path=/; HttpOnly; SameSite=Lax",
                key.as_str()
            );
            let resp = Response::from_string(html)
                .with_header(ctype("text/html; charset=utf-8"))
                .with_header(mk(b"Cache-Control", b"no-store"))
                .with_header(mk(b"Set-Cookie", cookie.as_bytes()));
            let _ = request.respond(resp);
        }
        Route::Playlist => match media.playlist() {
            Ok(text) => {
                let body = playlist::with_key(&text, key.as_str());
                let resp = Response::from_string(body)
                    .with_header(ctype("application/vnd.apple.mpegurl"))
                    .with_header(mk(b"Cache-Control", b"no-store"));
                let _ = request.respond(resp);
            }
            Err(e) => text(request, 503, &e),
        },
        Route::Segment(name) => match media.segment(&name) {
            Some(bytes) => respond_bytes(request, 200, &bytes, "video/mp2t"),
            None => text(request, 404, "segment not found"),
        },
        _ => text(request, 404, "not found"),
    }
}

fn header_value(request: &Request, name: &str) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
}

fn mk(name: &[u8], value: &[u8]) -> Header {
    Header::from_bytes(name, value).expect("valid static header")
}

fn ctype(value: &str) -> Header {
    mk(b"Content-Type", value.as_bytes())
}

fn text(request: Request, code: u16, body: &str) {
    let resp = Response::from_string(body)
        .with_status_code(code)
        .with_header(ctype("text/plain; charset=utf-8"))
        .with_header(mk(b"Cache-Control", b"no-store"));
    let _ = request.respond(resp);
}

fn respond_bytes(request: Request, code: u16, body: &[u8], content_type: &str) {
    let resp = Response::from_data(body.to_vec())
        .with_status_code(code)
        .with_header(ctype(content_type))
        .with_header(mk(b"Cache-Control", b"no-store"));
    let _ = request.respond(resp);
}
