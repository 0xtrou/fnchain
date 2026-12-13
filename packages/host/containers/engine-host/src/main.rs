//! `fnchain-engine-host serve | health | bench [runs] | cases`.

use fnchain_engine_host::{Config, bench, server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::time::Duration;

/// The Docker healthcheck: `GET /health` on the local port, 200 or failure.
fn health() -> Result<(), String> {
    let listen = Config::from_env().listen;
    let port = listen.rsplit(':').next().unwrap_or("8080");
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
        None | Some("serve") => server::serve(Config::from_env()),
        Some("health") => health(),
        Some("bench") => {
            let runs = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(20);
            print!("{}", bench::run(runs));
            Ok(())
        }
        Some("cases") => {
            print!("{}", bench::dump());
            Ok(())
        }
        Some(other) => Err(format!(
            "unknown command {other}; use serve, health, bench or cases"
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
