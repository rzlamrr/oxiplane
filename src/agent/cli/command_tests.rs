use super::{CommandState, Found, Plan, is_oxi_target, judge, manual_line, path_has};
use std::path::{Path, PathBuf};

const APP: &str = "/Applications/Oxiplane.app/Contents/MacOS/oxi";
const LINK: &str = "/usr/local/bin/oxi";

fn plan(admin: bool) -> Plan {
    Plan::Link {
        link: LINK.into(),
        target: APP.into(),
        admin,
        folder_on_path: true,
    }
}

fn state(existing: &[(&str, &str)], found: Found) -> CommandState {
    let existing: Vec<(PathBuf, PathBuf)> = existing
        .iter()
        .map(|(at, runs)| (PathBuf::from(at), PathBuf::from(runs)))
        .collect();
    judge(
        Path::new(APP),
        &existing,
        Path::new(LINK),
        &found,
        true,
        true,
    )
}

#[test]
fn a_oxi_that_runs_this_app_is_installed_wherever_it_is() {
    assert_eq!(
        state(&[(LINK, APP)], Found::Link { to: APP.into() }),
        CommandState::Installed { at: LINK.into() }
    );
    // The Homebrew cask's link counts, and nothing is added beside it.
    assert_eq!(
        state(&[("/opt/homebrew/bin/oxi", APP)], Found::Nothing),
        CommandState::Installed {
            at: "/opt/homebrew/bin/oxi".into()
        }
    );
}

#[test]
fn nothing_there_installs_a_link_that_asks_for_the_password() {
    assert_eq!(
        state(&[], Found::Nothing),
        CommandState::Missing(plan(true))
    );
}

#[test]
fn a_link_to_another_oxi_is_updated_and_anything_else_is_left_alone() {
    let old = "/Users/ann/Downloads/Oxiplane.app/Contents/MacOS/oxi";
    assert_eq!(
        state(&[], Found::Link { to: old.into() }),
        CommandState::Stale {
            plan: plan(true),
            runs: old.into()
        }
    );
    for found in [
        Found::Other,
        Found::Link {
            to: "/opt/anchore/bin/oxi".into(),
        },
    ] {
        assert_eq!(state(&[], found), CommandState::Taken { at: LINK.into() });
    }
}

#[test]
fn oxi_targets_are_oxi_installs_only() {
    for path in [
        APP,
        "/Users/ann/Applications/Oxiplane.app/Contents/MacOS/oxi",
        "/home/ann/.local/opt/oxi/oxi",
        "/usr/lib/oxi/oxi",
        "/home/ann/Apps/Oxiplane-x86_64.AppImage",
    ] {
        assert!(is_oxi_target(Path::new(path)), "{path}");
    }
    for path in [
        "/usr/local/Cellar/oxi/0.4/bin/oxi-sign",
        "/opt/tools/bin/oxi",
    ] {
        assert!(!is_oxi_target(Path::new(path)), "{path}");
    }
}

#[test]
fn the_manual_line_does_what_the_install_does() {
    assert_eq!(
        manual_line(&plan(true)),
        "sudo mkdir -p /usr/local/bin && sudo ln -sfn /Applications/Oxiplane.app/Contents/MacOS/oxi /usr/local/bin/oxi"
    );
    let spaced = Plan::Link {
        link: "/home/ann/.local/bin/oxi".into(),
        target: "/home/ann/My Apps/oxi/oxi".into(),
        admin: false,
        folder_on_path: false,
    };
    assert_eq!(
        manual_line(&spaced),
        "mkdir -p /home/ann/.local/bin && ln -sfn '/home/ann/My Apps/oxi/oxi' /home/ann/.local/bin/oxi"
    );
}

#[test]
fn path_lists_match_folders_with_or_without_a_trailing_slash() {
    let dir = Path::new("/home/ann/.local/bin");
    assert!(path_has("/usr/bin:/home/ann/.local/bin/", dir, false));
    assert!(!path_has("/usr/bin:/home/ann/.local/bin2", dir, false));
    let win = Path::new(r"C:\Users\Ann\AppData\Local\Programs\Oxiplane");
    assert!(path_has(
        r"%USERPROFILE%\bin;c:\users\ann\appdata\local\programs\oxiplane\",
        win,
        true
    ));
    assert!(!path_has("", win, true));
}

#[test]
fn install_command_is_a_command_with_help() {
    let help = super::super::flags::builtin_help("install-command");
    assert!(help.is_some_and(|text| text.contains("/usr/local/bin/oxi")));
    assert!(super::super::flags::main_help().contains("install-command"));
}

#[cfg(unix)]
#[test]
fn installing_as_the_user_replaces_an_old_link_but_never_a_file() {
    let dir = crate::scratch::process_dir("oxi-install-command");
    let _ = std::fs::remove_dir_all(&dir);
    let link = dir.join("bin/oxi");
    let first = dir.join("old/oxi");
    let target = dir.join("new/oxi");
    super::link_as_user(&link, &first).expect("first link");
    super::link_as_user(&link, &target).expect("replaced");
    assert_eq!(std::fs::read_link(&link).ok(), Some(target.clone()));
    std::fs::remove_file(&link).expect("remove");
    std::fs::write(&link, "another program").expect("file");
    assert!(super::link_as_user(&link, &target).is_err());
    assert_eq!(
        std::fs::read_to_string(&link).ok().as_deref(),
        Some("another program")
    );
}

/// The administrator path's shell line survives AppleScript quoting: run
/// without the password on a scratch folder whose name has a space, a
/// quote and a double quote.
#[cfg(target_os = "macos")]
#[test]
fn the_password_dialog_script_links_odd_paths_and_spares_files() {
    let dir = crate::scratch::process_dir("oxi-command-osascript");
    let _ = std::fs::remove_dir_all(&dir);
    let odd = dir.join("it's a \"bin\"");
    let link = odd.join("oxi");
    let target = dir.join("My Apps/Oxiplane.app/Contents/MacOS/oxi");
    assert_eq!(
        super::platform::run_script(&link, &target, false),
        Ok(super::Installed::Done)
    );
    assert_eq!(std::fs::read_link(&link).ok(), Some(target.clone()));
    std::fs::remove_file(&link).expect("remove");
    std::fs::write(&link, "another program").expect("file");
    assert!(super::platform::run_script(&link, &target, false).is_err());
    assert_eq!(
        std::fs::read_to_string(&link).ok().as_deref(),
        Some("another program")
    );
}
