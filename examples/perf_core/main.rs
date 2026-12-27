//! The performance scenarios that need no window (docs/performance.md):
//!
//!     perf_core filtering|turnover|burst|kept
//!
//! `scripts/perf/trace.py` runs it and keeps what it prints: one JSON object
//! of numbers. Everything is synthetic. An example, so no package holds it.
#![allow(
    clippy::unwrap_used,
    clippy::exit,
    clippy::panic,
    reason = "a measuring tool: a broken scenario must stop it"
)]

mod account;
mod burst;
mod filtering;
mod heap;
mod kept;
mod turnover;

fn main() {
    let scenario = std::env::args().nth(1).unwrap_or_default();
    let sample = match scenario.as_str() {
        "filtering" => filtering::run(),
        "turnover" => turnover::run(),
        "burst" => burst::run(),
        "kept" => kept::run(),
        _ => {
            eprintln!("usage: perf_core filtering|turnover|burst|kept");
            std::process::exit(2);
        }
    };
    println!("{sample}");
}
