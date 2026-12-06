//! Run one compiler on standard-JSON input, with a time limit, an output cap
//! and an empty working directory.

use crate::{Compiler, find};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Largest compiler output returned, in bytes.
pub const MAX_OUTPUT: usize = 16 * 1024 * 1024;
/// Largest request body accepted, in bytes.
pub const MAX_INPUT: usize = 4 * 1024 * 1024;

/// What happened to one compile.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The compiler answered with JSON. Source errors are inside it.
    Done {
        compiler: Compiler,
        output: Value,
    },
    UnknownCompiler,
    BadRequest(String),
    Timeout,
    TooLarge,
    Failed(String),
}

impl Outcome {
    /// The JSON the server sends: `status` tells the caller what happened.
    pub fn to_json(&self, limit: Duration) -> Value {
        match self {
            Outcome::Done { compiler, output } => json!({
                "status": "ok",
                "language": compiler.language,
                "version": compiler.version,
                "long_version": compiler.long_version,
                "output": output,
            }),
            Outcome::UnknownCompiler => json!({ "status": "unknown_compiler" }),
            Outcome::BadRequest(m) => json!({ "status": "bad_request", "message": m }),
            Outcome::Timeout => {
                json!({ "status": "timeout", "limit_ms": limit.as_millis() as u64 })
            }
            Outcome::TooLarge => json!({ "status": "too_large", "limit_bytes": MAX_OUTPUT }),
            Outcome::Failed(m) => json!({ "status": "compiler_failed", "message": m }),
        }
    }
}

/// Reject standard-JSON that would make the compiler read files: every source
/// must carry its `content`.
pub fn check_input(language: &str, standard_json: &Value) -> Result<(), String> {
    let want = match language {
        "solidity" => "Solidity",
        "vyper" => "Vyper",
        _ => return Err("language must be solidity or vyper".into()),
    };
    if standard_json.get("language").and_then(Value::as_str) != Some(want) {
        return Err(format!("standard_json.language must be {want}"));
    }
    let sources = standard_json
        .get("sources")
        .and_then(Value::as_object)
        .ok_or("standard_json.sources must be an object")?;
    if sources.is_empty() {
        return Err("standard_json.sources is empty".into());
    }
    for (name, s) in sources {
        if s.get("content").and_then(Value::as_str).is_none() || s.get("urls").is_some() {
            return Err(format!("source {name} must have `content` and no `urls`"));
        }
    }
    Ok(())
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn scratch_dir() -> std::io::Result<PathBuf> {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("compile-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Compile with the pinned binary in `dir`.
pub fn compile(
    dir: &Path,
    language: &str,
    version: &str,
    standard_json: &Value,
    limit: Duration,
) -> Outcome {
    let Some(compiler) = find(language, version) else {
        return Outcome::UnknownCompiler;
    };
    if let Err(m) = check_input(language, standard_json) {
        return Outcome::BadRequest(m);
    }
    let binary = dir.join(compiler.file_name());
    if !binary.is_file() {
        return Outcome::Failed(format!("{} is not installed", compiler.file_name()));
    }
    let input = standard_json.to_string();
    if input.len() > MAX_INPUT {
        return Outcome::BadRequest("input is too large".into());
    }
    let cwd = match scratch_dir() {
        Ok(d) => d,
        Err(e) => return Outcome::Failed(format!("scratch dir: {e}")),
    };
    let outcome = run(&binary, &cwd, &input, limit);
    let _ = std::fs::remove_dir_all(&cwd);
    match outcome {
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(output) => Outcome::Done { compiler, output },
            Err(_) => Outcome::Failed("compiler did not return JSON".into()),
        },
        Err(o) => o,
    }
}

// The error is the Outcome itself, built once per failed compile.
#[allow(clippy::result_large_err)]
fn run(binary: &Path, cwd: &Path, input: &str, limit: Duration) -> Result<Vec<u8>, Outcome> {
    let mut child = Command::new(binary)
        .arg("--standard-json")
        .current_dir(cwd)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Outcome::Failed(format!("start: {e}")))?;
    let mut stdin = child.stdin.take().ok_or(Outcome::Failed("stdin".into()))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or(Outcome::Failed("stdout".into()))?;
    let body = input.to_owned();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(body.as_bytes());
    });
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 65536];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if buf.len() > MAX_OUTPUT {
                        break;
                    }
                }
            }
        }
        buf
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = writer.join();
                let _ = reader.join();
                return Err(Outcome::Timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => return Err(Outcome::Failed(format!("wait: {e}"))),
        }
    }
    let _ = writer.join();
    let out = reader.join().unwrap_or_default();
    if out.len() > MAX_OUTPUT {
        return Err(Outcome::TooLarge);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(content: Value) -> Value {
        json!({ "language": "Solidity", "sources": { "A.sol": content } })
    }

    #[test]
    fn input_needs_content_and_no_urls() {
        assert!(check_input("solidity", &sources(json!({ "content": "x" }))).is_ok());
        assert!(check_input("solidity", &sources(json!({ "urls": ["/etc/passwd"] }))).is_err());
        assert!(
            check_input(
                "solidity",
                &sources(json!({ "content": "x", "urls": ["a"] }))
            )
            .is_err()
        );
        assert!(check_input("vyper", &sources(json!({ "content": "x" }))).is_err());
        assert!(
            check_input(
                "solidity",
                &json!({ "language": "Solidity", "sources": {} })
            )
            .is_err()
        );
    }

    #[test]
    fn unknown_version_is_refused_before_any_process_starts() {
        let o = compile(
            Path::new("/nonexistent"),
            "solidity",
            "0.1.0",
            &sources(json!({ "content": "x" })),
            Duration::from_secs(1),
        );
        assert_eq!(o, Outcome::UnknownCompiler);
    }

    #[cfg(unix)]
    #[test]
    fn slow_compiler_times_out_and_big_output_is_cut() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("fake-compilers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("solidity-0.8.28");
        let input = sources(json!({ "content": "x" }));
        std::fs::write(&fake, "#!/bin/sh\nsleep 5\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let o = compile(
            &dir,
            "solidity",
            "0.8.28",
            &input,
            Duration::from_millis(200),
        );
        assert_eq!(o, Outcome::Timeout);
        std::fs::write(&fake, "#!/bin/sh\nyes | head -c 20000000\n").unwrap();
        let o = compile(&dir, "solidity", "0.8.28", &input, Duration::from_secs(20));
        assert_eq!(o, Outcome::TooLarge);
        std::fs::write(&fake, "#!/bin/sh\ncat >/dev/null; echo '{\"ok\":true}'\n").unwrap();
        match compile(&dir, "solidity", "0.8.28", &input, Duration::from_secs(20)) {
            Outcome::Done { output, .. } => assert_eq!(output, json!({ "ok": true })),
            o => panic!("{o:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
