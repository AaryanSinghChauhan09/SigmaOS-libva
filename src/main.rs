#![forbid(unsafe_code)]
//! sigmaos-libva CLI — probe and inspect VA-API capabilities via vainfo.
//!
//! Commands:
//!   info [--device PATH]     run vainfo and print parsed driver/capability summary
//!   profiles [--device PATH] list unique supported profiles
//!   entrypoints [--device PATH] list unique supported entrypoints
//!   parse <file>             parse saved vainfo output instead of running it

use libva::parse_vainfo;
use std::collections::BTreeSet;
use std::process::ExitCode;

fn run_vainfo(device: Option<&str>) -> Result<String, String> {
    let mut cmd = std::process::Command::new("vainfo");
    if let Some(dev) = device {
        // vainfo only accepts --device together with --display drm.
        cmd.arg("--display").arg("drm").arg("--device").arg(dev);
    }
    let out = cmd.output().map_err(|e| format!("vainfo: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "vainfo exited {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn get_report(args: &[String]) -> Result<libva::VainfoReport, String> {
    if let Some(pos) = args.iter().position(|a| a == "parse") {
        let file = args.get(pos + 1).ok_or("usage: parse <file>")?;
        let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        return Ok(parse_vainfo(&text));
    }
    let device = args
        .iter()
        .position(|a| a == "--device")
        .and_then(|p| args.get(p + 1))
        .map(String::as_str);
    Ok(parse_vainfo(&run_vainfo(device)?))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("usage: sigmaos-libva <info|profiles|entrypoints|parse> [--device PATH|file]");
        return ExitCode::from(2);
    };
    if !matches!(cmd, "info" | "profiles" | "entrypoints" | "parse") {
        eprintln!("sigmaos-libva: unknown command: {cmd}");
        return ExitCode::from(2);
    }
    let report = match get_report(&args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("sigmaos-libva: {e}");
            return ExitCode::FAILURE;
        }
    };

    match cmd {
        "info" => {
            println!("VA-API version: {}", report.api_version);
            println!("driver: {}", report.driver_version);
            let mut profiles = BTreeSet::new();
            let mut eps = BTreeSet::new();
            for (p, e) in &report.capabilities {
                profiles.insert(p.vainfo_name());
                eps.insert(e.vainfo_name());
            }
            println!(
                "capabilities: {} pairs, {} profiles, {} entrypoints",
                report.capabilities.len(),
                profiles.len(),
                eps.len()
            );
            for (p, e) in &report.capabilities {
                println!("  {} : {}", p.vainfo_name(), e.vainfo_name());
            }
        }
        "profiles" => {
            let mut set = BTreeSet::new();
            for (p, _) in &report.capabilities {
                set.insert(p.vainfo_name());
            }
            for p in set {
                println!("{p}");
            }
        }
        "entrypoints" => {
            let mut set = BTreeSet::new();
            for (_, e) in &report.capabilities {
                set.insert(e.vainfo_name());
            }
            for e in set {
                println!("{e}");
            }
        }
        "parse" => {
            // report already built by get_report
            println!("{} capabilities", report.capabilities.len());
        }
        _ => unreachable!(),
    }
    ExitCode::SUCCESS
}
