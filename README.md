# my-webcam-spy

Stream your own webcam to your phone with a single command and a private,
unguessable URL — over your home Wi-Fi, or from anywhere over mobile data.
No account, no router setup, no app to install on the phone.

```
$ my-webcam-spy

  == From anywhere (mobile data / 5G) ==
  https://calm-forest-1234.trycloudflare.com/?k=Xr7…

  [ QR CODE ]
```

Scan the QR code, or open the link, and the stream plays in the browser.

## Features

- **One command.** Prints a ready-to-open URL and a QR code.
- **Private by default.** Every URL carries a 144-bit key; without it the server
  returns `403`. The camera light is on only while someone is watching, and the
  stream stops a few seconds after the last viewer leaves.
- **Works anywhere.** A [Cloudflare quick tunnel][tunnel] exposes the stream over
  mobile data with no port forwarding. `--lan-only` keeps it on your network.
- **Any phone, any browser.** Video and audio are delivered as HLS, which plays
  natively on iOS Safari and via a bundled player everywhere else.
- **Cross-platform.** Linux, macOS and Windows — a single self-contained binary
  that drives `ffmpeg` and `cloudflared`.

## Requirements

- [`ffmpeg`](https://ffmpeg.org/download.html) — captures the camera.
- [`cloudflared`][tunnel] — the public tunnel (not needed with `--lan-only`).
- A [Rust toolchain](https://rustup.rs) to build from source (or grab a release
  binary).

The program checks for both and prints the exact install command for your OS if
one is missing.

## Install

```sh
git clone https://github.com/digenaldo/my-webcam-spy
cd my-webcam-spy
cargo build --release
# binary at target/release/my-webcam-spy
```

Using an AI coding assistant? Point it at [`AGENTS.md`](AGENTS.md) and ask it to
install and start the stream.

## Usage

```sh
my-webcam-spy                 # stream + public URL + QR code
my-webcam-spy --lan-only      # home network only, no tunnel
my-webcam-spy --size 640x480 --fps 10   # lighter on CPU / data
my-webcam-spy --no-audio      # video only
my-webcam-spy --help          # all options
```

Stop with `Ctrl-C`; the camera is released and the tunnel closed on exit.

## How it works

```
webcam ──▶ ffmpeg (H.264/AAC → HLS) ──▶ HTTP server ──▶ cloudflared tunnel ──▶ phone
                                         └ key check, routing, playlist
```

The code follows a clean-architecture split:

- `src/domain/` — pure logic (auth, routing, playlist rewriting, ffmpeg argument
  building, config). No I/O, fully unit-tested.
- `src/infra/` — the adapters that run `ffmpeg`/`cloudflared`, bind the socket
  and read the filesystem.

## Security notes

- Anyone with the full link (key included) can watch — treat it like a password.
- With a tunnel, traffic is encrypted in transit but passes through Cloudflare's
  edge. Use `--lan-only` to keep everything on your network.
- A quick-tunnel URL changes every run; the key is regenerated each start.

> Intended for watching **your own** cameras (home, pet, workshop). Don't use it
> to record or monitor people without their knowledge and consent.

## Development

Tests are mandatory and the project is built test-first — see
[`AGENTS.md`](AGENTS.md).

```sh
cargo test                       # unit tests (no hardware needed)
cargo fmt --check                # formatting
cargo clippy --all-targets -- -D warnings
```

## License

MIT — see [`LICENSE`](LICENSE). Bundles [hls.js][hlsjs] (MIT).

[tunnel]: https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/
[hlsjs]: https://github.com/video-dev/hls.js
