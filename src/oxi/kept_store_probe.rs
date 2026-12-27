//! The steps of saving and reading kept messages, one at a time, for
//! `examples/perf_core` (docs/performance.md). Not in the app: only targets
//! built with `test-support` have it. It holds no clock; the caller measures.
use super::*;
use crate::state::Session;

/// The size of what one round trip saved and brought back.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RoundTrip {
    pub line_bytes: usize,
    pub file_bytes: u64,
    pub restored_messages: usize,
    pub restored_edits: usize,
}

/// Saves what `from` keeps below `folder` and reads it into `into`. Every
/// step runs inside `step`, under its name. `None`: a step failed.
pub fn round_trip(
    from: &Session,
    into: &mut Session,
    folder: &Path,
    key: &DatabaseKey,
    mut step: impl FnMut(&'static str, &mut dyn FnMut()),
) -> Option<RoundTrip> {
    let file = KeptFile {
        path: folder.join(FILE),
        sealer: Sealer::new(key, MAGIC, CONTEXT),
    };
    // The part the main thread does; the writer thread does the next three.
    let mut kept = Snapshot::default();
    step("rows", &mut || {
        kept = from.oxi.snapshot();
    });
    let mut text = Vec::new();
    step("lines", &mut || text = lines(&kept));
    let line_bytes = text.len();
    let mut sealed = None;
    step("seal", &mut || {
        sealed = file.sealer.seal(std::mem::take(&mut text));
    });
    let mut sealed = sealed?;
    step("write", &mut || {
        let sealed = std::mem::take(&mut sealed);
        crate::settings::write_made_deferred(&file.path, move || Ok(sealed));
        crate::settings::flush_deferred_writes();
    });
    let file_bytes = std::fs::metadata(&file.path).ok()?.len();
    let mut bytes = Vec::new();
    step("read", &mut || {
        bytes = std::fs::read(&file.path).unwrap_or_default();
    });
    let mut plain = None;
    step("open", &mut || {
        plain = file.sealer.open(std::mem::take(&mut bytes));
    });
    let plain = plain?;
    let mut saved = Saved::default();
    step("parse", &mut || saved = parse(&plain));
    let (restored_messages, restored_edits) = (saved.kept.len(), saved.edits.len());
    step("restore", &mut || {
        into.restore_saved(std::mem::take(&mut saved))
    });
    Some(RoundTrip {
        line_bytes,
        file_bytes,
        restored_messages,
        restored_edits,
    })
}
