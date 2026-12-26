//! Wire commands, responses and state events for the power-monitor IoT device,
//! carried inside [`pv_iot_protocol::command`] envelopes.
//!
//! `v1` is a **draft** until a device ships with it. Once shipped, a version
//! module is frozen: further changes add a new module and a converter from the
//! previous version rather than editing in place.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod v1;

use alloc::string::String;
/// The base protocol, whole: a firmware depends on this crate alone.
pub use pv_iot_protocol;
pub use pv_iot_protocol::command::{DecodeError, EncodeError, Validate};

/// Device kind identifier announced in [`pv_iot_protocol::command::Versions::kind`].
pub const KIND: &str = "power-monitor";

/// Current device-specific wire API version.
pub const VERSION: u16 = 1;

/// Builds the [`pv_iot_protocol::command::Versions`] announcement for a power monitor.
pub fn versions(base: u16) -> pv_iot_protocol::command::Versions {
    pv_iot_protocol::command::Versions {
        base,
        kind: String::from(KIND),
        device: VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_helper_matches_kind_and_version() {
        let v = versions(1);
        assert_eq!(v.base, 1);
        assert_eq!(v.kind, KIND);
        assert_eq!(v.device, VERSION);
        assert_eq!(v.validate(), Ok(()));
    }
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
