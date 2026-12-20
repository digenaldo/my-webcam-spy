//! Infrastructure layer: the adapters that connect the pure [`crate::domain`]
//! to the real world — processes (ffmpeg, cloudflared), sockets and the clock.

pub mod child;
pub mod deps;
pub mod http;
pub mod media;
pub mod net;
pub mod qr;
pub mod tunnel;
