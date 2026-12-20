//! my-webcam-spy — stream your own webcam to your phone with one command.
//!
//! The crate is split into two layers following clean architecture:
//!
//! * [`domain`] — pure logic (auth, routing, playlist rewriting, ffmpeg
//!   argument building, config parsing). No I/O, exhaustively unit-tested.
//! * [`infra`] — adapters that run ffmpeg and cloudflared, bind sockets and
//!   read the filesystem, driving the domain functions.
//!
//! `main.rs` only wires the two together.

pub mod domain;
pub mod infra;
