//! Resource descriptions and their validation: VM sizing and AiZO Space limits.
use serde::{Deserialize, Serialize};

pub const MIN_GUEST_MIB: u32 = 64;
pub const MAX_GUEST_MIB: u32 = 65536;
pub const MAX_VCPUS: u32 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceError {
    Memory(u32),
    Vcpus(u32),
    Limit(&'static str),
}
impl std::fmt::Display for ResourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Memory(m) => write!(
                f,
                "guest memory {m} MiB outside {MIN_GUEST_MIB}..={MAX_GUEST_MIB}"
            ),
            Self::Vcpus(c) => write!(f, "vcpus {c} outside 1..={MAX_VCPUS}"),
            Self::Limit(w) => write!(f, "invalid space limit: {w}"),
        }
    }
}
impl std::error::Error for ResourceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmResources {
    pub memory_mib: u32,
    pub vcpus: u32,
}
impl VmResources {
    pub fn validate(&self) -> Result<(), ResourceError> {
        if !(MIN_GUEST_MIB..=MAX_GUEST_MIB).contains(&self.memory_mib) {
            return Err(ResourceError::Memory(self.memory_mib));
        }
        if !(1..=MAX_VCPUS).contains(&self.vcpus) {
            return Err(ResourceError::Vcpus(self.vcpus));
        }
        Ok(())
    }
}

/// Limits applied to one AiZO Space (cgroup v2 + bounded tmpfs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceLimits {
    pub memory_max_bytes: u64,
    pub pids_max: u32,
    pub tmpfs_bytes: u64,
    /// CPU quota in percent of one CPU (100 = one full CPU).
    pub cpu_percent: u32,
}

impl Default for SpaceLimits {
    fn default() -> Self {
        Self {
            memory_max_bytes: 32 << 20,
            pids_max: 32,
            tmpfs_bytes: 4 << 20,
            cpu_percent: 50,
        }
    }
}

impl SpaceLimits {
    pub fn validate(&self) -> Result<(), ResourceError> {
        if self.memory_max_bytes < (4 << 20) {
            return Err(ResourceError::Limit("memory_max below 4 MiB"));
        }
        if self.pids_max == 0 {
            return Err(ResourceError::Limit("pids_max is zero"));
        }
        if self.tmpfs_bytes == 0 || self.tmpfs_bytes > self.memory_max_bytes {
            // tmpfs pages are charged to the memory cgroup, so a larger tmpfs could never fill.
            return Err(ResourceError::Limit("tmpfs size must be in 1..=memory_max"));
        }
        if !(1..=10_000).contains(&self.cpu_percent) {
            return Err(ResourceError::Limit("cpu_percent outside 1..=10000"));
        }
        Ok(())
    }
    /// cgroup v2 `cpu.max` string: "<quota> <period>" with a 100 ms period.
    pub fn cpu_max(&self) -> String {
        format!("{} 100000", self.cpu_percent as u64 * 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vm_bounds() {
        assert!(
            VmResources {
                memory_mib: 128,
                vcpus: 1
            }
            .validate()
            .is_ok()
        );
        assert_eq!(
            VmResources {
                memory_mib: 8,
                vcpus: 1
            }
            .validate(),
            Err(ResourceError::Memory(8))
        );
        assert_eq!(
            VmResources {
                memory_mib: 128,
                vcpus: 0
            }
            .validate(),
            Err(ResourceError::Vcpus(0))
        );
    }
    #[test]
    fn space_bounds() {
        assert!(SpaceLimits::default().validate().is_ok());
        let bad = SpaceLimits {
            tmpfs_bytes: 64 << 20,
            ..Default::default()
        };
        assert!(bad.validate().is_err());
        assert_eq!(SpaceLimits::default().cpu_max(), "50000 100000");
    }
}
