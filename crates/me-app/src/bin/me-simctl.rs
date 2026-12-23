//! Developer harness for MAFIA EMPIRE. Not shipped in the installer.
//!
//! Phase 0 commands:
//!   me-simctl version
//!   me-simctl prove [--data-dir <dir>]

use std::path::PathBuf;
use std::process::ExitCode;

fn print_usage() {
    eprintln!("usage: me-simctl <version | prove [--data-dir <dir>]>");
}

fn print_version() -> ExitCode {
    let info = me_app::app_info();
    match serde_json::to_string_pretty(&info) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("cannot print version: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_proof(args: &mut impl Iterator<Item = String>) -> ExitCode {
    let mut data_dir: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => match args.next() {
                Some(value) => data_dir = Some(PathBuf::from(value)),
                None => {
                    eprintln!("--data-dir needs a path");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
    }

    let dir = data_dir.unwrap_or_else(|| std::env::temp_dir().join("mafia-empire-proof"));
    match me_app::prove_sqlite(&dir) {
        Ok(probe) => match serde_json::to_string_pretty(&probe) {
            Ok(text) => {
                println!("{text}");
                if probe.save_roundtrip_ok && probe.integrity_ok {
                    ExitCode::SUCCESS
                } else {
                    eprintln!("proof failed: roundtrip or integrity check returned false");
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("cannot print proof: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("proof failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("version") => print_version(),
        Some("prove") => run_proof(&mut args),
        Some("--help" | "-h" | "help") => {
            print_usage();
            ExitCode::SUCCESS
        }
        _ => {
            print_usage();
            ExitCode::from(2)
        }
    }
}
