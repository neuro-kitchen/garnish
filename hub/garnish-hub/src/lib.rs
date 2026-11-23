//! garnish's published artifacts: a [`CATALOG`] of what can be downloaded, each with its SHA-256,
//! and [`fetch`], which downloads into the user cache and verifies it. The only network access of
//! the library (SECURITY.md): nothing else downloads.
//!
//! The download and cache code moves onto `kitchen-hub` (in kitchen, not yet on crates.io); the
//! catalog, which is
//! garnish's own, stays here.

use std::io::Read;
use std::path::PathBuf;

use sha2::{Digest, Sha256};
use thiserror::Error;

/// A published file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Artifact {
    /// Stable name, as `garnish hub fetch <id>` takes it.
    pub id: &'static str,
    pub url: &'static str,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: &'static str,
    /// SPDX licence of the artifact (weights carry their own).
    pub license: &'static str,
}

/// Everything garnish can download. Add an entry with the file's SHA-256 (`sha256sum`).
pub const CATALOG: &[Artifact] = &[];

#[derive(Debug, Error)]
pub enum HubError {
    #[error("no artifact '{0}' in the catalog")]
    Unknown(String),
    #[error("{id}: download failed: {message}")]
    Download { id: String, message: String },
    #[error("{id}: SHA-256 {got}, the catalog says {expected}: refused")]
    Checksum { id: String, expected: String, got: String },
    #[error("{0}")]
    Cache(String),
}

/// The artifact called `id`.
pub fn artifact(id: &str) -> Result<&'static Artifact, HubError> {
    CATALOG.iter().find(|a| a.id == id).ok_or_else(|| HubError::Unknown(id.to_string()))
}

/// Where artifacts are kept: the user cache directory, `garnish/hub`.
pub fn cache_dir() -> Result<PathBuf, HubError> {
    dirs::cache_dir()
        .map(|d| d.join("garnish").join("hub"))
        .ok_or_else(|| HubError::Cache("no user cache directory".into()))
}

/// The local path of `id`: downloaded and verified on first use, from the cache afterwards (and
/// verified again: a changed file is downloaded anew).
pub fn fetch(id: &str) -> Result<PathBuf, HubError> {
    let artifact = artifact(id)?;
    let dir = cache_dir()?;
    let path = dir.join(artifact.sha256);
    if path.exists() && sha256_of(&std::fs::read(&path).map_err(|e| HubError::Cache(e.to_string()))?) == artifact.sha256
    {
        return Ok(path);
    }
    let failed = |message: String| HubError::Download { id: id.to_string(), message };
    let mut bytes = Vec::new();
    ureq::get(artifact.url)
        .call()
        .map_err(|e| failed(e.to_string()))?
        .body_mut()
        .as_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| failed(e.to_string()))?;
    let got = sha256_of(&bytes);
    if got != artifact.sha256 {
        return Err(HubError::Checksum { id: id.to_string(), expected: artifact.sha256.to_string(), got });
    }
    std::fs::create_dir_all(&dir).map_err(|e| HubError::Cache(format!("{}: {e}", dir.display())))?;
    // Written whole, then renamed: a reader never sees half a file
    let partial = path.with_extension("partial");
    std::fs::write(&partial, &bytes).map_err(|e| HubError::Cache(format!("{}: {e}", partial.display())))?;
    std::fs::rename(&partial, &path).map_err(|e| HubError::Cache(format!("{}: {e}", path.display())))?;
    Ok(path)
}

fn sha256_of(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_entries_are_unique_and_well_formed() {
        for (i, a) in CATALOG.iter().enumerate() {
            assert!(CATALOG[..i].iter().all(|b| b.id != a.id), "{} twice", a.id);
            assert!(
                a.sha256.len() == 64 && a.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                "{}: sha256",
                a.id
            );
            assert!(a.url.starts_with("https://"), "{}: https only", a.id);
        }
        assert!(matches!(artifact("nope"), Err(HubError::Unknown(_))));
        assert_eq!(sha256_of(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
