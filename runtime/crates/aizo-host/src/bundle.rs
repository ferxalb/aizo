//! Locating the bundled payload (`AiZO.app/Contents`) and the writable state directories.
use std::path::{Path, PathBuf};

/// Paths inside `Contents/`. Everything here is read-only at run time (the bundle stays signed).
#[derive(Debug, Clone)]
pub struct Bundle {
    pub contents: PathBuf,
}

pub const QEMU_REL: &str = "Helpers/AiZO Display.app/Contents/MacOS/qemu-system-x86_64";

impl Bundle {
    /// `<...>/AiZO.app/Contents/MacOS/<exe>` -> `<...>/AiZO.app/Contents`.
    pub fn from_exe(exe: &Path) -> Option<Self> {
        let macos = exe.parent()?;
        let contents = macos.parent()?;
        (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents").then(|| Self {
            contents: contents.to_path_buf(),
        })
    }
    /// Development layout: an assembled `Contents` directory passed explicitly (`--contents`).
    pub fn at(contents: PathBuf) -> Self {
        Self { contents }
    }
    pub fn qemu(&self) -> PathBuf {
        self.contents.join(QEMU_REL)
    }
    pub fn firmware_dir(&self) -> PathBuf {
        self.contents.join("Resources/qemu/share/qemu")
    }
    pub fn kernel(&self) -> PathBuf {
        self.contents.join("Resources/guest/bzImage")
    }
    pub fn initrd(&self) -> PathBuf {
        self.contents.join("Resources/guest/initramfs.cpio.zst")
    }
}

/// Writable per-user locations, all outside the signed bundle.
#[derive(Debug, Clone)]
pub struct StateDirs {
    pub state: PathBuf,
    pub runs: PathBuf,
    pub logs: PathBuf,
}

impl StateDirs {
    /// macOS: `~/Library/Application Support/AiZO` and `~/Library/Logs/AiZO`.
    /// `AIZO_STATE_DIR` relocates both under one root (tests, non-macOS development).
    pub fn resolve(home: Option<&str>, override_root: Option<&str>) -> Result<Self, String> {
        let (state, logs) = if let Some(r) = override_root {
            (PathBuf::from(r), PathBuf::from(r).join("logs"))
        } else {
            let h = home
                .filter(|h| h.starts_with('/'))
                .ok_or("HOME is not set")?;
            if cfg!(target_os = "macos") {
                (
                    PathBuf::from(h).join("Library/Application Support/AiZO"),
                    PathBuf::from(h).join("Library/Logs/AiZO"),
                )
            } else {
                (
                    PathBuf::from(h).join(".local/share/aizo-app"),
                    PathBuf::from(h).join(".local/share/aizo-app/logs"),
                )
            }
        };
        Ok(Self {
            runs: state.join("runs"),
            state,
            logs,
        })
    }
    pub fn create(&self) -> std::io::Result<()> {
        use std::os::unix::fs::DirBuilderExt;
        for d in [&self.state, &self.runs, &self.logs] {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(d)?;
        }
        Ok(())
    }
    pub fn lock_file(&self) -> PathBuf {
        self.state.join("aizo.lock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exe_layout() {
        let b = Bundle::from_exe(Path::new("/Applications/AiZO.app/Contents/MacOS/AiZO")).unwrap();
        assert_eq!(b.contents, Path::new("/Applications/AiZO.app/Contents"));
        assert!(b.qemu().ends_with("MacOS/qemu-system-x86_64"));
        assert!(Bundle::from_exe(Path::new("/usr/local/bin/aizo-app")).is_none());
    }
    #[test]
    fn state_is_outside_bundle() {
        let s = StateDirs::resolve(Some("/Users/u"), None).unwrap();
        assert!(!s.state.starts_with("/Applications"));
        if cfg!(target_os = "macos") {
            assert_eq!(
                s.state,
                Path::new("/Users/u/Library/Application Support/AiZO")
            );
            assert_eq!(s.logs, Path::new("/Users/u/Library/Logs/AiZO"));
        }
        assert!(StateDirs::resolve(None, None).is_err());
        assert_eq!(
            StateDirs::resolve(None, Some("/t/x")).unwrap().runs,
            Path::new("/t/x/runs")
        );
    }
}
