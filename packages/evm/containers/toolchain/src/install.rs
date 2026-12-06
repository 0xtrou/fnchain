//! Image build steps: download every pinned compiler, check its SHA-256, and
//! later re-check the installed files.

use crate::{Compiler, compilers};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::Command;

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

fn fetch(c: &Compiler, dir: &Path) -> Result<(), String> {
    let target = dir.join(c.file_name());
    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--retry",
            "3",
            "--output",
        ])
        .arg(&target)
        .arg(&c.url)
        .status()
        .map_err(|e| format!("curl: {e}"))?;
    if !status.success() {
        return Err(format!("download of {} failed", c.url));
    }
    let got = sha256_file(&target)?;
    if got != c.sha256 {
        let _ = std::fs::remove_file(&target);
        return Err(format!(
            "{} {}: checksum {got} does not match the pinned {}",
            c.language, c.version, c.sha256
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("chmod: {e}"))?;
    }
    Ok(())
}

/// Download and check every compiler into `dir`.
pub fn install(dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let all = compilers()?;
    for c in &all {
        fetch(c, dir)?;
    }
    Ok(all.len())
}

/// Check that every pinned compiler is present and has its pinned checksum.
pub fn verify(dir: &Path) -> Result<usize, String> {
    let all = compilers()?;
    for c in &all {
        let got = sha256_file(&dir.join(c.file_name()))?;
        if got != c.sha256 {
            return Err(format!(
                "{} {}: checksum {got} is not the pinned one",
                c.language, c.version
            ));
        }
    }
    Ok(all.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_fails_on_a_missing_or_changed_binary() {
        let dir = std::env::temp_dir().join(format!("verify-compilers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(verify(&dir).is_err());
        let first = &compilers().unwrap()[0];
        std::fs::write(dir.join(first.file_name()), b"not a compiler").unwrap();
        let e = verify(&dir).unwrap_err();
        assert!(e.contains("is not the pinned one"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
