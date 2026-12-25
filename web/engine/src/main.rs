//! Puts the website's questions to the reference crate. It compiles the crate's own source files,
//! unchanged, reads one JSON request per line from the file it is given, and prints one JSON reply per
//! line.
//!
//! `fa-reference` as a whole is a Linux library (it names an unstable socket feature at its root), so
//! this takes the modules that need nothing but `std`. `reference` is a link to the crate's `src`.
//! What the crate says about them holds here too: they are bounded reference models. The vote
//! commitment is a 64-bit FNV-1a comparison value and is not cryptography.
#![forbid(unsafe_code)]
// The page asks about part of what these modules do.
#![allow(dead_code)]

include!("../reference/logical_core.rs");

#[path = "../reference"]
mod reference {
    // `product_frontier` looks for these beside itself, as they are in the crate.
    use super::{Error, Frontier};

    pub mod perimeter;
    pub mod product_frontier;
    pub mod reducer;
    pub mod round;
    pub mod strict_json;
    pub mod witness;
}
pub use reference::{perimeter, product_frontier, reducer, round, strict_json, witness};

mod api;

fn main() -> std::io::Result<()> {
    use std::io::Write;
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| std::io::Error::other("Name a file of requests, one on each line"))?;
    let requests = std::fs::read(path)?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for request in requests
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        writeln!(out, "{}", api::answer(request))?;
    }
    out.flush()
}
