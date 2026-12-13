//! `fnchain-docs`: writes every reference document from code (ADR-020).
//!
//! - `build` regenerates `packages/docs/generated/`.
//! - `check` regenerates in memory and fails if any file differs, so a
//!   document can never fall behind the code. The release gate runs it.
//!
//! Sources:
//! - error registries (`errors!` in each crate) → error knowledge base;
//! - API engines (ADR-027) + catalog → per-version API pages, OpenAPI,
//!   `llms.txt`, MCP data and `versions.lock.json` (ADR-025);
//! - pricing config → pricing tables.

mod apis;
mod compat;
mod live;
mod llms;
mod local;
mod registry;
mod render;
mod search;
mod versions;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../generated")
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "build".into());
    let lock_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(versions::LOCK_PATH);
    let old_lock: serde_json::Value = std::fs::read_to_string(&lock_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let (files, lock) = match render::all(&old_lock) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("fnchain-docs: {e}");
            std::process::exit(1);
        }
    };
    let dir = out_dir();
    match mode.as_str() {
        "build" => {
            if dir.exists() {
                let _ = std::fs::remove_dir_all(&dir);
            }
            for (rel, body) in &files {
                let p = dir.join(rel);
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent).expect("create dir");
                }
                std::fs::write(&p, body).expect("write file");
            }
            std::fs::write(&lock_path, lock_text(&lock)).expect("write lock");
            println!(
                "fnchain-docs {}: wrote {} files to packages/docs/generated",
                fnchain_shared_core::VERSION,
                files.len()
            );
        }
        "check" => {
            let mut stale = diff(&dir, &files);
            if std::fs::read_to_string(&lock_path).ok().as_deref()
                != Some(lock_text(&lock).as_str())
            {
                stale.push(format!("changed: ../{}", versions::LOCK_PATH));
            }
            if stale.is_empty() {
                println!(
                    "fnchain-docs {}: {} generated files match the code",
                    fnchain_shared_core::VERSION,
                    files.len()
                );
            } else {
                eprintln!(
                    "fnchain-docs: generated docs are out of date. Run `bun run docs:build` and commit:"
                );
                for s in stale {
                    eprintln!("  {s}");
                }
                std::process::exit(1);
            }
        }
        other => {
            eprintln!("usage: fnchain-docs build|check (got {other})");
            std::process::exit(2);
        }
    }
}

fn lock_text(lock: &serde_json::Value) -> String {
    let mut s = serde_json::to_string_pretty(lock).unwrap_or_default();
    s.push('\n');
    s
}

fn diff(dir: &Path, files: &BTreeMap<String, String>) -> Vec<String> {
    let mut stale = Vec::new();
    for (rel, body) in files {
        match std::fs::read_to_string(dir.join(rel)) {
            Ok(disk) if &disk == body => {}
            Ok(_) => stale.push(format!("changed: {rel}")),
            Err(_) => stale.push(format!("missing: {rel}")),
        }
    }
    let mut on_disk = Vec::new();
    walk(dir, dir, &mut on_disk);
    for rel in on_disk {
        if !files.contains_key(&rel) {
            stale.push(format!("extra: {rel}"));
        }
    }
    stale
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}
