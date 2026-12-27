//! Hidden developer command-line tools that talk to Telegram without the
//! UI: `--connect-smoke` and `--passkey-probe [login]`, plus `mcp`, the
//! agent bridge (`crate::agent::mcp`), and `agent`, the agent command line
//! (`crate::agent::cli`). `main` asks here
//! once, so a new tool does not need to touch `main.rs`.

/// The exit code of the developer tool `args` asks for, or `None` when
/// they ask for none.
#[must_use]
pub fn exit_code(args: &[String]) -> Option<i32> {
    let code = command_exit_code(args)?;
    // `--connect-smoke` may exit with a client open, past TDLib's teardown.
    crate::telegram::hub::set_exit_status(code);
    Some(code)
}

fn command_exit_code(args: &[String]) -> Option<i32> {
    if args.get(1).is_some_and(|a| a == "--passkey-probe") {
        return Some(crate::passkey_probe::cli_exit_code(
            args.get(2).is_some_and(|a| a == "login"),
        ));
    }
    if args.get(1).is_some_and(|a| a == "--embedded-credentials") {
        // Release pipeline check; prints only whether a pair is embedded.
        let embedded = crate::credentials::has_embedded();
        println!("{}", if embedded { "embedded" } else { "none" });
        return Some(0);
    }
    if args.get(1).is_some_and(|a| a == "--test-crash") {
        return Some(test_crash(args.get(2), args.get(3)));
    }
    if args.get(1).is_some_and(|a| a == "mcp") {
        return Some(crate::agent::mcp::run());
    }
    if args.get(1).is_some_and(|a| a == "agent") {
        return Some(crate::agent::cli::run(args.get(2..).unwrap_or_default()));
    }
    if args.iter().skip(1).any(|a| a == "--connect-smoke") {
        return Some(crate::connect_smoke::cli_exit_code());
    }
    None
}

/// `--test-crash panic|native <dir>`: crash on purpose and leave the report in
/// `<dir>`, so the release pipeline can check that a shipped build's report
/// gets its names back (`scripts/symbolicate-crash.py`). Returns only when it
/// was called wrong.
fn test_crash(kind: Option<&String>, dir: Option<&String>) -> i32 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::{
            SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
        };
        // No Windows error dialog, which would wait for a click.
        // SAFETY: process-wide error mode flags; no pointers.
        unsafe { SetErrorMode(SEM_NOGPFAULTERRORBOX | SEM_FAILCRITICALERRORS) };
    }
    match (kind.map(String::as_str), dir) {
        (Some("panic"), Some(dir)) => {
            let dir = std::path::PathBuf::from(dir);
            std::panic::set_hook(Box::new(move |info| {
                crate::crash_log::record_panic_in(&dir, info);
            }));
            test_crash_panics()
        }
        (Some("native"), Some(dir)) => {
            crate::native_crash::install(std::path::Path::new(dir));
            test_crash_faults()
        }
        _ => {
            eprintln!("Usage: oxi --test-crash panic|native <dir>");
            2
        }
    }
}

/// Named in the report the pipeline looks at.
#[inline(never)]
#[allow(clippy::panic, reason = "a crash is what this command is for")]
fn test_crash_panics() -> i32 {
    std::panic::panic_any("test crash")
}

/// Named in the report the pipeline looks at.
#[inline(never)]
fn test_crash_faults() -> i32 {
    // SAFETY: not sound on purpose. Address 16 is never mapped, so the read
    // faults, which is what this command is for.
    unsafe { std::ptr::read_volatile(std::ptr::without_provenance::<i32>(16)) }
}
