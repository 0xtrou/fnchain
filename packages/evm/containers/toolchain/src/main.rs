//! `snapfzz-evm-toolchain serve | health | install <dir> | verify <dir>`.

use snapfzz_evm_toolchain::{install, server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

/// The Docker healthcheck: `GET /health` on the local port, 200 or failure.
fn health() -> Result<(), String> {
    let addr = std::env::var("LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let port = addr.rsplit(':').next().unwrap_or("8080");
    let mut s = TcpStream::connect(format!("127.0.0.1:{port}")).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|e| e.to_string())?;
    s.write_all(b"GET /health HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    s.read_to_string(&mut out).map_err(|e| e.to_string())?;
    if out.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err(format!("unhealthy: {}", out.lines().next().unwrap_or("")))
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None | Some("serve") => {
            let addr = std::env::var("LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into());
            server::serve(&addr, server::Config::from_env())
        }
        Some("health") => health(),
        Some("install") => match args.get(1) {
            Some(dir) => {
                install::install(Path::new(dir)).map(|n| println!("installed {n} compilers"))
            }
            None => Err("usage: install <dir>".into()),
        },
        Some("verify") => match args.get(1) {
            Some(dir) => {
                install::verify(Path::new(dir)).map(|n| println!("verified {n} compilers"))
            }
            None => Err("usage: verify <dir>".into()),
        },
        Some(other) => Err(format!(
            "unknown command {other}; use serve, health, install or verify"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
