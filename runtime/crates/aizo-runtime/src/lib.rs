//! AiZO Runtime: configuration, host capability detection and VM lifecycle (QEMU backend).
pub mod config;
pub mod host;
pub mod hvf;
pub mod qemu;
pub mod vm;

pub use config::{Accel, ConfigError, DisplayBackend, InitKind, RuntimeConfig};
