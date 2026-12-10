//! Bundle integrity manifest (`Contents/Resources/manifest.json`), produced at assembly time by
//! `packaging/macos/make_manifest.py` and verified here on every launch.
use crate::sha256::file_sha256;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Directories (relative to `Contents/`) in which every regular file must be listed in the manifest.
pub const SEALED_DIRS: &[&str] = &["Resources/guest", "Resources/qemu", "Frameworks", "Helpers"];

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub app_version: String,
    pub qemu_version: String,
    pub kernel_version: String,
    pub files: BTreeMap<String, Entry>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Missing(String),
    SizeMismatch(String),
    HashMismatch(String),
    Unlisted(String),
    BadPath(String),
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(p) => write!(f, "missing: {p}"),
            Self::SizeMismatch(p) => write!(f, "size differs from manifest: {p}"),
            Self::HashMismatch(p) => write!(f, "sha256 differs from manifest: {p}"),
            Self::Unlisted(p) => write!(f, "file not in manifest: {p}"),
            Self::BadPath(p) => write!(f, "manifest path escapes bundle: {p}"),
        }
    }
}

impl Manifest {
    pub fn parse(s: &str) -> Result<Self, String> {
        let m: Self = serde_json::from_str(s).map_err(|e| format!("manifest.json: {e}"))?;
        if m.schema != 1 {
            return Err(format!("unsupported manifest schema {}", m.schema));
        }
        Ok(m)
    }

    pub fn load(contents: &Path) -> Result<Self, String> {
        let p = contents.join("Resources/manifest.json");
        let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        Self::parse(&s)
    }

    /// Check every listed file (size + SHA-256) and that sealed directories contain nothing extra.
    pub fn verify(&self, contents: &Path) -> Vec<Problem> {
        let mut out = Vec::new();
        for (rel, e) in &self.files {
            if rel.starts_with('/') || rel.split('/').any(|c| c == "..") {
                out.push(Problem::BadPath(rel.clone()));
                continue;
            }
            let p = contents.join(rel);
            match file_sha256(&p) {
                Err(_) => out.push(Problem::Missing(rel.clone())),
                Ok((_, size)) if size != e.size => out.push(Problem::SizeMismatch(rel.clone())),
                Ok((h, _)) if !h.eq_ignore_ascii_case(&e.sha256) => {
                    out.push(Problem::HashMismatch(rel.clone()))
                }
                Ok(_) => {}
            }
        }
        for d in SEALED_DIRS {
            let mut found = Vec::new();
            walk(&contents.join(d), &mut found);
            for f in found {
                let rel = f
                    .strip_prefix(contents)
                    .unwrap_or(&f)
                    .to_string_lossy()
                    .into_owned();
                if !self.files.contains_key(&rel) {
                    out.push(Problem::Unlisted(rel));
                }
            }
        }
        out
    }
}

/// Regular files only (symlinks are not followed or listed; they cannot change the content hashed).
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            walk(&e.path(), out);
        } else if t.is_file() {
            out.push(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256::sha256_hex;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aizo-mf-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Resources/guest")).unwrap();
        d
    }
    fn manifest(files: &[(&str, &[u8])]) -> Manifest {
        let mut m = BTreeMap::new();
        for (p, c) in files {
            m.insert(
                p.to_string(),
                Entry {
                    sha256: sha256_hex(c),
                    size: c.len() as u64,
                },
            );
        }
        Manifest {
            schema: 1,
            app_version: "t".into(),
            qemu_version: "t".into(),
            kernel_version: "t".into(),
            files: m,
        }
    }

    #[test]
    fn detects_tamper_missing_and_extra() {
        let d = tmp("v");
        std::fs::write(d.join("Resources/guest/k"), b"kernel").unwrap();
        let m = manifest(&[("Resources/guest/k", b"kernel")]);
        assert!(m.verify(&d).is_empty());
        std::fs::write(d.join("Resources/guest/k"), b"kernal").unwrap();
        assert_eq!(
            m.verify(&d),
            [Problem::HashMismatch("Resources/guest/k".into())]
        );
        std::fs::write(d.join("Resources/guest/k"), b"kern").unwrap();
        assert_eq!(
            m.verify(&d),
            [Problem::SizeMismatch("Resources/guest/k".into())]
        );
        std::fs::remove_file(d.join("Resources/guest/k")).unwrap();
        assert_eq!(m.verify(&d), [Problem::Missing("Resources/guest/k".into())]);
        std::fs::write(d.join("Resources/guest/evil"), b"x").unwrap();
        assert!(
            m.verify(&d)
                .contains(&Problem::Unlisted("Resources/guest/evil".into()))
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_escaping_paths_and_bad_schema() {
        let d = tmp("p");
        let m = manifest(&[("../outside", b"x")]);
        assert_eq!(m.verify(&d), [Problem::BadPath("../outside".into())]);
        assert!(
            Manifest::parse(
                r#"{"schema":2,"app_version":"","qemu_version":"","kernel_version":"","files":{}}"#
            )
            .is_err()
        );
        assert!(Manifest::parse("{").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
