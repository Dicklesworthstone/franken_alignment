//! Read-only local observatory for an independently configured publication history.
#![forbid(unsafe_code)]

#[cfg(unix)]
#[allow(dead_code)] // Reuse the original complete config parser; never launch programs.
#[path = "supervise_publication/config.rs"]
mod config;
#[cfg(unix)]
#[path = "alignment_observatory/model.rs"]
mod model;

#[cfg(unix)]
const USAGE: &str = "usage: alignment_observatory --snapshot CONFIG.json [--topology TOPOLOGY.json --inventory INVENTORY.json]";

#[cfg(unix)]
fn snapshot(args: &[String], out: &mut impl std::io::Write) -> Result<bool, String> {
    use std::path::{Path, PathBuf};
    let [mode, config_path, options @ ..] = args else {
        return Err(USAGE.into());
    };
    let valid_path = |s: &str| !s.is_empty() && !s.starts_with("--");
    if mode != "--snapshot" || !valid_path(config_path) {
        return Err(USAGE.into());
    }
    let graph = match options {
        [] => None,
        [a, x, b, y] if valid_path(x) && valid_path(y) => match (a.as_str(), b.as_str()) {
            ("--topology", "--inventory") => Some((PathBuf::from(x), PathBuf::from(y))),
            ("--inventory", "--topology") => Some((PathBuf::from(y), PathBuf::from(x))),
            _ => return Err(USAGE.into()),
        },
        _ => return Err(USAGE.into()),
    };
    let source = model::Source::read_config(Path::new(config_path), graph)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(config::debug)?
        .as_millis();
    let value = source.sample();
    if let Err(error) = &value {
        eprintln!("alignment_observatory: {error}");
    }
    let failed = match &value {
        Err(_) => true,
        Ok(state) => {
            state
                .get("topology")
                .and_then(|graph| graph.get("kind"))
                .and_then(fa_reference::strict_json::Json::as_str)
                == Some("unknown")
        }
    };
    let document = model::envelope("live", 1, u64::try_from(now).map_err(config::debug)?, value);
    writeln!(out, "{}", model::encode(&document)).map_err(config::debug)?;
    out.flush().map_err(config::debug)?;
    Ok(failed)
}

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match snapshot(&args, &mut std::io::stdout().lock()) {
        Ok(false) => std::process::ExitCode::SUCCESS,
        Ok(true) => std::process::ExitCode::FAILURE,
        Err(error) => {
            eprintln!("alignment_observatory: {error}");
            std::process::ExitCode::from(2)
        }
    }
}
#[cfg(not(unix))]
fn main() {
    eprintln!("alignment_observatory requires the Unix publication profile");
    std::process::exit(2);
}
