//! The trace file of a performance scenario.
#![deny(clippy::indexing_slicing)]

use gpui_kit::profiler::{
    FrameEvent, FrameTiming, FrameTimingCollector, live_textures, set_trace_enabled,
    uploaded_texture_bytes,
};
use oxi::clock::{Instant, SystemTime, UNIX_EPOCH};
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;

pub(super) struct Trace {
    file: std::io::BufWriter<std::fs::File>,
    start: Instant,
    frames: FrameTimingCollector,
    /// The frame drawn last, until its present comes.
    drawn: Option<FrameTiming>,
    frame_count: u64,
    /// The first write that failed; the trace then never gets its end line.
    broken: Option<std::io::Error>,
}

impl Trace {
    pub(super) fn create(path: &Path) -> Option<Self> {
        let file = std::fs::File::create_new(path).ok()?;
        set_trace_enabled(true);
        let start = Instant::now();
        let unix_us = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_micros());
        let mut trace = Self {
            file: std::io::BufWriter::new(file),
            start,
            frames: FrameTimingCollector::new(),
            drawn: None,
            frame_count: 0,
            broken: None,
        };
        trace.line(json!({"kind": "clock", "unix_us": unix_us as u64, "version": 1}));
        Some(trace)
    }

    pub(super) fn micros(&self, at: Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(self.start).as_micros()).unwrap_or(u64::MAX)
    }

    pub(super) fn line(&mut self, line: Value) {
        if let Err(error) = writeln!(self.file, "{line}") {
            self.broken.get_or_insert(error);
        }
    }

    /// A line the harness waits for: written through at once.
    pub(super) fn mark(&mut self, name: &str) {
        self.drain();
        let at = self.micros(Instant::now());
        let bytes = uploaded_texture_bytes();
        self.line(json!({
            "kind": "mark", "name": name, "at": at,
            "frames": self.frame_count, "upload_bytes": bytes,
        }));
        if let Err(error) = self.file.flush() {
            self.broken.get_or_insert(error);
        }
    }

    /// Writes the frames presented since the last call; the time the first
    /// of them was handed to the platform.
    pub(super) fn drain(&mut self) -> Option<u64> {
        let mut first = None;
        for event in self.frames.collect_unseen() {
            match event {
                FrameEvent::Draw(timing) => self.drawn = Some(timing),
                FrameEvent::Present(present) => {
                    // A present without a draw only moves a GPU animation on.
                    let Some(draw) = self
                        .drawn
                        .take_if(|draw| draw.window_id == present.window_id)
                    else {
                        continue;
                    };
                    let presented = self.micros(present.present_end);
                    first.get_or_insert(presented);
                    self.frame_count += 1;
                    let line = json!({
                        "kind": "frame",
                        "dirty": draw.dirty_at.map(|at| self.micros(at)),
                        "draw_start": self.micros(draw.draw_start),
                        "draw_end": self.micros(draw.draw_end),
                        "presented": presented,
                        "invalidations": draw.invalidations,
                        "refresh_us": draw.refresh_interval.map(|every| every.as_micros() as u64),
                        "missed": draw.missed_refreshes(present.present_start),
                    });
                    self.line(line);
                }
            }
        }
        first
    }

    /// The end of a soak cycle, with what is still held.
    pub(super) fn cycle(&mut self, number: u64, foreground_tasks: usize) {
        self.line(json!({
            "kind": "cycle", "number": number, "textures": live_textures(),
            "foreground_tasks": foreground_tasks,
        }));
        self.mark("cycle");
    }

    pub(super) fn end(mut self) {
        self.mark("end");
        if let Some(error) = self.broken {
            eprintln!("oxi perf: the trace is incomplete: {error}");
            return;
        }
        self.line(json!({"kind": "end", "frames": self.frame_count}));
        let _ = self.file.flush();
    }
}
