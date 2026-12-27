//! The messages on screen, judged at every redraw, while others scroll by.

use crate::heap::measure;
use oxi::oxi::filters::{Engine, RegexFilter, Rules};
use serde_json::{Value, json};
use std::time::Instant;

const CHAT: i64 = 900;
const TEXT_CHARS: usize = 400;
/// Messages passing by in all, and in one redraw.
const PASSING: usize = 60_000;
const PER_TURN: usize = 100;

fn message(number: usize) -> String {
    let end = if number.is_multiple_of(50) {
        "casino"
    } else {
        "coffee"
    };
    let mut text = format!("message {number} ");
    while text.len() < TEXT_CHARS {
        text.push_str("some words ");
    }
    text + end
}

fn engine() -> Engine {
    let patterns = [
        "casino",
        "lottery|jackpot",
        r"(?<!no )bonus \d+",
        "t\\.me/\\w+",
    ];
    Engine::new(Rules {
        enabled: true,
        enabled_in_chats: true,
        filters: patterns
            .into_iter()
            .map(|pattern| RegexFilter::new(pattern, None))
            .collect(),
        ..Rules::default()
    })
}

/// `kept` messages are asked about in every turn of 100 new ones.
fn turns(kept: usize) -> Value {
    let engine = engine();
    let stay: Vec<String> = (0..kept).map(message).collect();
    let pass: Vec<String> = (kept..kept + PASSING).map(message).collect();
    let mut times = Vec::with_capacity(PASSING / PER_TURN);
    let (mut again, mut hidden) = (0, 0);
    let cost = measure(|| {
        for passing in pass.chunks(PER_TURN) {
            let started = Instant::now();
            let before = engine.matched();
            hidden += stay
                .iter()
                .filter(|text| engine.hides_text(CHAT, text))
                .count();
            again += engine.matched() - before;
            hidden += passing
                .iter()
                .filter(|text| engine.hides_text(CHAT, text))
                .count();
            times.push(started.elapsed().as_secs_f64() * 1000.);
        }
    });
    let asked = times.len() * (kept + PER_TURN);
    // The first turn has to match every message.
    times.remove(0);
    times.sort_by(f64::total_cmp);
    json!({
        "cost": cost,
        "turn": {"median_ms": times.get(times.len() / 2),
            "p99_ms": times.get(times.len() * 99 / 100), "longest_ms": times.last()},
        "kept_matched_again": again - kept,
        "hidden": hidden,
        "asked": asked,
    })
}

pub fn run() -> Value {
    let sizes = [40, 400, 4_000, 15_000]
        .map(|kept| (kept.to_string(), turns(kept)))
        .into_iter()
        .collect::<serde_json::Map<_, _>>();
    json!({ "kept": sizes })
}
