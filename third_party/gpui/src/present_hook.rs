// Added by the Quill project (2026). See third_party/gpui/QUILL-CHANGES.md.
//! A process-wide hook that runs each time a window hands a frame to the
//! platform, for launch timing outside macOS (whose platform crate has its
//! own, at the display link).

use std::sync::OnceLock;

static HOOK: OnceLock<fn()> = OnceLock::new();

/// Run `hook` on the main thread after every window frame is handed to the
/// platform. Only the first call counts.
pub fn on_frame_presented(hook: fn()) {
    let _ = HOOK.set(hook);
}

pub(crate) fn frame_presented() {
    if let Some(hook) = HOOK.get() {
        hook();
    }
}
