//! Streaming multi-algorithm cryptographic checksum verification (SHA-1, SHA-256, SHA-512).

use std::io::{self, Read};
use std::path::Path;

use ore_domain::{Checksum, HashAlgorithm, OreError, OreResult, StorageError};
use sha1::{Digest as _, Sha1};
use sha2::{Sha256, Sha512};

/// Incremental streaming hasher that computes only the digest algorithms required
/// by a [`Checksum`] list, avoiding extra CPU passes and avoiding re-reading files from disk.
#[derive(Default)]
pub struct StreamingHasher {
    sha1: Option<Sha1>,
    sha256: Option<Sha256>,
    sha512: Option<Sha512>,
    bytes_hashed: u64,
}

impl StreamingHasher {
    /// Creates a new [`StreamingHasher`] initialized for every algorithm present in `expected`.
    pub fn for_checksums(expected: &[Checksum]) -> Self {
        let mut hasher = Self::default();
        for sum in expected {
            match sum.algorithm {
                HashAlgorithm::Sha1 => {
                    if hasher.sha1.is_none() {
                        hasher.sha1 = Some(Sha1::new());
                    }
                }
                HashAlgorithm::Sha256 => {
                    if hasher.sha256.is_none() {
                        hasher.sha256 = Some(Sha256::new());
                    }
                }
                HashAlgorithm::Sha512 => {
                    if hasher.sha512.is_none() {
                        hasher.sha512 = Some(Sha512::new());
                    }
                }
            }
        }
        hasher
    }

    /// Feeds a byte slice into every active digest state.
    pub fn update(&mut self, chunk: &[u8]) {
        self.bytes_hashed = self.bytes_hashed.saturating_add(chunk.len() as u64);
        if let Some(h) = self.sha1.as_mut() {
            h.update(chunk);
        }
        if let Some(h) = self.sha256.as_mut() {
            h.update(chunk);
        }
        if let Some(h) = self.sha512.as_mut() {
            h.update(chunk);
        }
    }

    /// Feeds an existing file on disk into this hasher (used for Range resume prefix hashing).
    pub fn update_from_file(&mut self, path: &Path) -> io::Result<u64> {
        let mut file = std::fs::File::open(path)?;
        let mut buf = [0_u8; 64 * 1024];
        let mut total = 0_u64;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            self.update(&buf[..n]);
            total = total.saturating_add(n as u64);
        }
        Ok(total)
    }

    /// Returns total bytes fed into this hasher so far.
    pub const fn bytes_hashed(&self) -> u64 {
        self.bytes_hashed
    }

    /// Finalizes all active digests and checks every [`Checksum`] in `expected`.
    pub fn verify(self, path: &Path, expected: &[Checksum]) -> OreResult<()> {
        let sha1_hex = self.sha1.map(|h| hex::encode(h.finalize()));
        let sha256_hex = self.sha256.map(|h| hex::encode(h.finalize()));
        let sha512_hex = self.sha512.map(|h| hex::encode(h.finalize()));

        for sum in expected {
            let actual = match sum.algorithm {
                HashAlgorithm::Sha1 => sha1_hex.as_deref(),
                HashAlgorithm::Sha256 => sha256_hex.as_deref(),
                HashAlgorithm::Sha512 => sha512_hex.as_deref(),
            }
            .unwrap_or_default();

            if !sum.matches_hex(actual) {
                return Err(OreError::Integrity {
                    path: path.to_path_buf(),
                    algorithm: sum.algorithm,
                    expected: sum.hex.clone(),
                    actual: actual.to_owned(),
                });
            }
        }
        Ok(())
    }
}

/// Synchronously checks whether an existing file on disk matches `expected_size` and all `checksums`.
///
/// Intended to run inside `tokio::task::spawn_blocking` under the `io_semaphore`.
pub fn verify_existing_file_blocking(
    path: &Path,
    expected_size: Option<u64>,
    checksums: &[Checksum],
) -> OreResult<bool> {
    let meta = match std::fs::metadata(path) {
        Ok(m) if m.is_file() => m,
        Ok(_) | Err(_) => return Ok(false),
    };

    if let Some(size) = expected_size
        && meta.len() != size
    {
        return Ok(false);
    }

    if checksums.is_empty() {
        // Without checksums, trust an existing non-empty file whose expected_size matches (if set).
        return Ok(meta.len() > 0 || expected_size == Some(0));
    }

    let mut hasher = StreamingHasher::for_checksums(checksums);
    if hasher.update_from_file(path).is_err() {
        return Ok(false);
    }

    Ok(hasher.verify(path, checksums).is_ok())
}

/// Maps a local IO error into [`OreError::Storage`].
pub fn io_storage_err(path: &Path, err: io::Error) -> OreError {
    OreError::Storage(StorageError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_hasher_verifies_sha1_sha256_sha512_simultaneously()
    -> Result<(), Box<dyn std::error::Error>> {
        let data = b"orelauncher-universal-download-backend";
        let expected = vec![
            Checksum::sha1(hex::encode(Sha1::digest(data))),
            Checksum::sha256(hex::encode(Sha256::digest(data))),
            Checksum::sha512(hex::encode(Sha512::digest(data))),
        ];

        let mut hasher = StreamingHasher::for_checksums(&expected);
        hasher.update(&data[..10]);
        hasher.update(&data[10..]);
        assert_eq!(hasher.bytes_hashed(), data.len() as u64);
        hasher.verify(Path::new("test.jar"), &expected)?;

        let wrong = vec![Checksum::sha256("000000")];
        let mut bad = StreamingHasher::for_checksums(&wrong);
        bad.update(data);
        let err = bad.verify(Path::new("test.jar"), &wrong);
        assert!(matches!(
            err,
            Err(OreError::Integrity {
                algorithm: HashAlgorithm::Sha256,
                ..
            })
        ));
        Ok(())
    }
}
