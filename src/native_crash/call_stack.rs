//! This thread's call stack as module and offset (`oxi+0x1a2b3c`), for the
//! panic report. A Stable build ships without its function names, so the
//! names in the standard backtrace are missing there; these offsets become
//! names again with that release's symbols (`scripts/symbolicate-crash.py`).

#[cfg(any(
    target_os = "macos",
    all(target_os = "linux", target_env = "gnu"),
    all(windows, target_arch = "x86_64")
))]
const MAX_FRAMES: usize = 64;

/// One line per frame, innermost first; empty where the system has no way
/// to walk the stack.
#[cfg(any(target_os = "macos", all(target_os = "linux", target_env = "gnu")))]
pub fn module_offsets() -> String {
    let mut frames = [std::ptr::null_mut(); MAX_FRAMES];
    // SAFETY: `frames` holds MAX_FRAMES pointers and that is the size passed.
    let count = unsafe { libc::backtrace(frames.as_mut_ptr(), MAX_FRAMES as libc::c_int) };
    let count = usize::try_from(count).unwrap_or(0);
    numbered(
        frames
            .iter()
            .take(count)
            .map(|frame| describe(*frame as usize)),
    )
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn module_offsets() -> String {
    use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
    let mut frames = [std::ptr::null_mut(); MAX_FRAMES];
    // SAFETY: `frames` holds MAX_FRAMES pointers and that is the size
    // passed; the hash is optional.
    let count = unsafe {
        RtlCaptureStackBackTrace(
            0,
            MAX_FRAMES as u32,
            frames.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    numbered(
        frames
            .iter()
            .take(usize::from(count))
            .map(|frame| super::windows_stack::describe(*frame as usize as u64)),
    )
}

#[cfg(not(any(
    target_os = "macos",
    all(target_os = "linux", target_env = "gnu"),
    all(windows, target_arch = "x86_64")
)))]
pub fn module_offsets() -> String {
    String::new()
}

#[cfg(any(
    target_os = "macos",
    all(target_os = "linux", target_env = "gnu"),
    all(windows, target_arch = "x86_64")
))]
fn numbered(frames: impl Iterator<Item = String>) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for (index, frame) in frames.enumerate() {
        let _ = writeln!(text, "{index:<3} {frame}");
    }
    text
}

/// `module+0xoffset`, or the bare address outside any module.
#[cfg(any(target_os = "macos", all(target_os = "linux", target_env = "gnu")))]
fn describe(address: usize) -> String {
    // SAFETY: `Dl_info` is plain data; all-zero is a valid value.
    let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
    // SAFETY: `dladdr` accepts any address and `info` is writable.
    let found = unsafe { libc::dladdr(address as *const libc::c_void, &mut info) } != 0;
    if !found || info.dli_fname.is_null() {
        return format!("{address:#x}");
    }
    // SAFETY: a found module's name is a C string the loader keeps while the
    // module is loaded, and this stack is running in it.
    let path = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) }.to_string_lossy();
    // Only the file name: the folder can hold the user's name.
    let file = path.rsplit('/').next().unwrap_or(&path);
    format!(
        "{file}+{offset:#x}",
        offset = address.wrapping_sub(info.dli_fbase as usize)
    )
}

#[cfg(all(
    test,
    any(
        target_os = "macos",
        all(target_os = "linux", target_env = "gnu"),
        all(windows, target_arch = "x86_64")
    )
))]
mod tests {
    #[test]
    fn frames_name_this_program_and_no_folder() {
        let text = super::module_offsets();
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy().into_owned();
        assert!(text.contains(&format!("{name}+0x")), "{text}");
        assert!(!text.contains(['/', '\\']), "{text}");
    }
}
