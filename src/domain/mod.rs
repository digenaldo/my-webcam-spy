//! Domain layer: pure business logic with no I/O, fully unit-tested.
//!
//! Nothing here opens a socket, spawns a process or touches the filesystem;
//! the infrastructure layer (`crate::infra`) wires these functions to the
//! outside world. That boundary is what keeps the test suite fast and total.

pub mod auth;
pub mod config;
pub mod media_args;
pub mod playlist;
pub mod router;
pub mod token;
pub mod tunnel;
pub mod url;
