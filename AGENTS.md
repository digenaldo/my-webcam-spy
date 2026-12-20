# AGENTS.md

Guidance for AI coding assistants working in this repository. Two jobs are
covered: **running** the tool for a user, and **developing** it.

## What this is

A small Rust binary that streams the local webcam as HLS over an authenticated
HTTP server and (optionally) a Cloudflare quick tunnel, then prints the viewer
URL and a QR code. It drives two external programs — `ffmpeg` and `cloudflared`
— and contains no camera or network protocol code of its own.

## Run it for a user ("install and give me a URL")

Follow these steps in order. Stop and report if a step fails.

1. **Check dependencies.**
   - `ffmpeg -version` and `cloudflared --version`.
   - If either is missing, install it (`brew install ffmpeg cloudflared` on
     macOS; `apt install ffmpeg` + the Cloudflare download page on Linux;
     `winget install Gyan.FFmpeg Cloudflare.cloudflared` on Windows), or run with
     `--lan-only` if only local access is needed and `cloudflared` is absent.
2. **Build:** `cargo build --release` (produces `target/release/my-webcam-spy`).
3. **Run it in the background** so you can read its output, e.g. redirect to a
   log file. Do **not** block your shell on it.
4. **Read the URL from stdout** — the lines under `== From anywhere ==`
   (or `== On this network ==` with `--lan-only`). Hand that full URL, including
   the `?k=…` key, to the user. Re-run `my-webcam-spy --help` for flags.
5. **A quick-tunnel hostname can take a few seconds** to resolve in DNS after
   startup; if the first request fails, wait and retry before concluding it is
   broken.

Notes:
- The key and the public URL change on every run.
- The camera turns on only when a viewer connects, so the light staying off
  until someone opens the page is expected.
- Never paste the key into a third-party service or commit it.

## Develop it

### Hard rules

- **TDD is mandatory.** Write a failing test first, then the code to pass it.
  Every change to `src/domain/` ships with unit tests in the same file.
- **Keep the layers clean.**
  - `src/domain/` is pure: no `std::process`, `std::net`, `std::fs`, no clock,
    no globals. Everything here is unit-tested in a `#[cfg(test)] mod tests`.
  - `src/infra/` holds all I/O (ffmpeg, cloudflared, sockets, filesystem). It
    depends on `domain`, never the reverse.
  - `src/main.rs` only wires them together.
- **The build must stay green and clean** (commands below). No warnings.

### Commands

```sh
cargo test                                  # all unit tests, no hardware needed
cargo fmt --check                           # formatting gate
cargo clippy --all-targets -- -D warnings   # lint gate (warnings are errors)
cargo build --release
```

CI (`.github/workflows/ci.yml`) runs the same four on Linux, macOS and Windows.
A pull request is not done until all pass.

### Where things live

| Concern | File |
|---|---|
| Access key (generate/verify, base64url, constant-time) | `domain/token.rs` |
| Request authorization (query/cookie) | `domain/auth.rs` |
| Path → route, segment-name validation (path-traversal guard) | `domain/router.rs` |
| HLS playlist key rewriting | `domain/playlist.rs` |
| Parse the tunnel hostname from cloudflared output | `domain/tunnel.rs` |
| Per-OS ffmpeg argument building | `domain/media_args.rs` |
| CLI flag parsing | `domain/config.rs` |
| ffmpeg process + idle shutoff + temp dir | `infra/media.rs` |
| cloudflared process | `infra/tunnel.rs` |
| HTTP server | `infra/http.rs` |
| Dependency discovery + install hints | `infra/deps.rs` |
| Kill children with the parent (PDEATHSIG) | `infra/child.rs` |
| Viewer page + bundled player | `web/index.html`, `web/hls.js` |

### Adding a feature (example: a new CLI flag)

1. Add the field and a parsing test to `domain/config.rs`; watch it fail.
2. Implement the parse; the test passes.
3. Thread the value through `main.rs` into the relevant `infra`/`domain` call.
4. Run the four commands above.

### Gotchas

- `web/index.html` and `web/hls.js` are embedded at compile time
  (`include_str!` / `include_bytes!`); rebuild after editing them.
- HLS over the Cloudflare tunnel is why audio+video are muxed into segments
  rather than a raw MJPEG/continuous stream — a plain continuous stream is
  buffered by the tunnel. Keep the HLS path.
- `web/hls.js` is vendored and pinned (see `web/VENDOR.txt`); update
  deliberately, not casually.
