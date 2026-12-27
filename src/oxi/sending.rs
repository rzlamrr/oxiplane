//! How messages go out: without sound, and a few seconds late in ghost
//! mode so that sending doesn't show the account online. Also whether ghost
//! mode is suggested before a story opens.
//!
//! Saved in `oxi_sending.json` with a process-wide copy, as [`super::prefs`]
//! does. The driver applies both to every outgoing message
//! (`ConnectDriver::as_chosen`).
#![deny(clippy::indexing_slicing)]

use crate::composer::ComposerScheduling;
use crate::ids::AccountKey;
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::Cell;
use std::sync::RwLock;

const FILE: &str = "oxi_sending.json";

/// How far ahead a delayed message is scheduled. Telegram sends anything
/// closer than ten seconds at once, which shows the account online.
const DELAY_SECS: i64 = 12;
/// What an upload is expected to reach at least, in bytes a second: a file
/// that isn't there by its time goes out as soon as it is.
const UPLOAD_RATE: u64 = 512 * 1024;
/// No file waits longer than this.
const UPLOAD_SECS_MAX: u64 = 3600;

/// When messages go out without sound, unless the chat says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WithoutSound {
    #[default]
    Never,
    GhostMode,
    Always,
}

impl WithoutSound {
    pub const ALL: [Self; 3] = [Self::Never, Self::GhostMode, Self::Always];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SendingPrefs {
    pub without_sound: WithoutSound,
    /// In ghost mode, let Telegram send each message a little later.
    pub delay: bool,
    /// Offer to turn ghost mode on before a story opens.
    pub ask_before_story: bool,
}

impl SendingPrefs {
    /// Oxiplane without these options.
    pub const OFF: Self = Self {
        without_sound: WithoutSound::Never,
        delay: false,
        ask_before_story: false,
    };
}

impl Default for SendingPrefs {
    fn default() -> Self {
        Self {
            ask_before_story: true,
            ..Self::OFF
        }
    }
}

/// Off until the app installs the saved set (as [`super::prefs`]).
static CURRENT: RwLock<SendingPrefs> = RwLock::new(SendingPrefs::OFF);

thread_local! {
    /// This thread's own copy, once it is isolated.
    static LOCAL: Cell<Option<SendingPrefs>> = const { Cell::new(None) };
}

/// Keep the options for the calling thread alone from now on, all off.
#[doc(hidden)]
pub fn isolate_for_tests() {
    let _ = LOCAL.try_with(|local| local.set(Some(SendingPrefs::OFF)));
}

/// The options now.
pub fn current() -> SendingPrefs {
    let local = LOCAL.try_with(Cell::get).ok().flatten();
    local.unwrap_or_else(|| *crate::locks::read_or_recover(&CURRENT))
}

/// Replace the options for this process; [`save`] persists them.
pub fn set(prefs: SendingPrefs) {
    let isolated = LOCAL
        .try_with(|local| {
            let isolated = local.get().is_some();
            if isolated {
                local.set(Some(prefs));
            }
            isolated
        })
        .unwrap_or(false);
    if !isolated {
        *crate::locks::write_or_recover(&CURRENT) = prefs;
    }
}

/// The saved options; a missing or corrupt file reads as the defaults.
pub fn load(paths: &AccountPaths) -> SendingPrefs {
    load_json_prefs(paths, FILE)
}

pub fn save(paths: &AccountPaths, prefs: &SendingPrefs) {
    save_json_prefs(paths, FILE, prefs);
}

/// Whether a message of `account` goes without sound where the user chose
/// nothing for the chat.
pub fn sends_without_sound(account: &AccountKey) -> bool {
    match current().without_sound {
        WithoutSound::Never => false,
        WithoutSound::GhostMode => super::prefs(account).ghost,
        WithoutSound::Always => true,
    }
}

/// Whether `account`'s ghost mode sends messages later.
pub fn delays_sending(account: &AccountKey) -> bool {
    current().delay && super::prefs(account).ghost
}

/// Whether opening someone's story asks about ghost mode first: it is off,
/// and turning it on would hide the view.
pub fn asks_before_story(account: &AccountKey) -> bool {
    let prefs = super::prefs(account);
    current().ask_before_story && !prefs.ghost && prefs.hide_story_views
}

/// `json`, a request that sends messages, scheduled a few seconds after
/// `now` (the server's clock). Anything else comes back as it was: another
/// request, a message with a time of its own, or one that can't be
/// scheduled.
pub(crate) fn delayed(json: String, now: i64) -> String {
    let Ok(mut request) = serde_json::from_str::<Value>(&json) else {
        return json;
    };
    if !can_wait(&request) {
        return json;
    }
    let date = now + DELAY_SECS + upload_secs(&request);
    let state = crate::telegram::requests::message_scheduling_state(ComposerScheduling::at(date));
    match request.get_mut("options").and_then(Value::as_object_mut) {
        Some(options) => {
            options.insert("scheduling_state".into(), state);
        }
        None => {
            let options =
                crate::telegram::requests::message_send_options(&crate::composer::SendOptions {
                    scheduling: ComposerScheduling::at(date),
                    ..Default::default()
                });
            crate::json_access::set(&mut request, "options", options);
        }
    }
    request.to_string()
}

/// A send without a time yet, whose content Telegram schedules: not a live
/// location, a self-destructing message or a stake.
fn can_wait(request: &Value) -> bool {
    let kind = request.get("@type").and_then(Value::as_str);
    if !matches!(
        kind,
        Some(
            "sendMessage" | "sendMessageAlbum" | "forwardMessages" | "sendInlineQueryResultMessage"
        )
    ) {
        return false;
    }
    let options = request.get("options");
    let has_time = options
        .and_then(|options| options.get("scheduling_state"))
        .is_some_and(|state| !state.is_null());
    let preview = options
        .and_then(|options| options.get("only_preview"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let album = request
        .get("input_message_contents")
        .and_then(Value::as_array);
    let schedulable = |content: &Value| {
        let live = content.get("live_period").and_then(Value::as_i64);
        let timer = content.get("self_destruct_type");
        content.get("@type").and_then(Value::as_str) != Some("inputMessageStakeDice")
            && live.unwrap_or(0) == 0
            && timer.is_none_or(Value::is_null)
    };
    !has_time
        && !preview
        && request
            .get("input_message_content")
            .into_iter()
            .chain(album.into_iter().flatten())
            .all(schedulable)
}

/// How long the request's own files may take to upload.
fn upload_secs(request: &Value) -> i64 {
    let secs = (local_bytes(request) / UPLOAD_RATE).min(UPLOAD_SECS_MAX);
    i64::try_from(secs).unwrap_or(0)
}

fn local_bytes(value: &Value) -> u64 {
    match value {
        Value::Object(map) => {
            if map.get("@type").and_then(Value::as_str) == Some("inputFileLocal") {
                return map
                    .get("path")
                    .and_then(Value::as_str)
                    .and_then(|path| std::fs::metadata(path).ok())
                    .map_or(0, |file| file.len());
            }
            map.values().map(local_bytes).fold(0, u64::saturating_add)
        }
        Value::Array(items) => items.iter().map(local_bytes).fold(0, u64::saturating_add),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn send_date(json: Value) -> Option<i64> {
        let sent: Value = serde_json::from_str(&delayed(json.to_string(), 1_000)).unwrap();
        sent["options"]["scheduling_state"]["send_date"].as_i64()
    }

    #[test]
    fn every_kind_of_send_waits() {
        for kind in ["sendMessage", "sendMessageAlbum", "forwardMessages"] {
            let bare = json!({"@type": kind, "chat_id": 7, "options": null});
            assert_eq!(send_date(bare), Some(1_012), "{kind}");
        }
        let silent = json!({"@type": "sendMessage", "options": {"disable_notification": true}});
        let sent: Value = serde_json::from_str(&delayed(silent.to_string(), 0)).unwrap();
        assert_eq!(sent["options"]["disable_notification"], true, "kept");
        assert_eq!(sent["options"]["scheduling_state"]["send_date"], 12);
    }

    #[test]
    fn what_cannot_wait_goes_as_it_is() {
        for request in [
            json!({"@type": "viewMessages", "chat_id": 7}),
            json!({"@type": "sendMessage", "options":
                {"scheduling_state": {"@type": "messageSchedulingStateSendWhenOnline"}}}),
            json!({"@type": "sendMessage", "input_message_content":
                {"@type": "inputMessageLocation", "live_period": 900}}),
            json!({"@type": "sendMessage", "input_message_content":
                {"@type": "inputMessagePhoto",
                 "self_destruct_type": {"@type": "messageSelfDestructTypeImmediately"}}}),
        ] {
            assert_eq!(delayed(request.to_string(), 1_000), request.to_string());
        }
    }

    #[test]
    fn a_file_waits_for_its_upload() {
        let dir = crate::scratch::unique_dir("oxi-sending-upload");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("file.bin");
        std::fs::write(&path, vec![0; 2 * UPLOAD_RATE as usize]).unwrap();
        let request = json!({"@type": "sendMessageAlbum", "input_message_contents": [
            {"document": {"@type": "inputFileLocal", "path": path}},
            {"document": {"@type": "inputFileLocal", "path": "gone"}},
        ]});
        assert_eq!(send_date(request), Some(1_014));
    }

    #[test]
    fn ghost_mode_is_what_delays_and_silences() {
        crate::oxi::prefs::isolate_for_tests();
        isolate_for_tests();
        set(SendingPrefs {
            without_sound: WithoutSound::GhostMode,
            delay: true,
            ask_before_story: true,
        });
        let me = &AccountKey::primary();
        let on = crate::oxi::OxiPrefs::default();
        crate::oxi::set_shared_prefs(on);
        assert!(!sends_without_sound(me) && !delays_sending(me));
        assert!(asks_before_story(me));
        crate::oxi::set_shared_prefs(crate::oxi::OxiPrefs { ghost: true, ..on });
        assert!(sends_without_sound(me) && delays_sending(me));
        assert!(!asks_before_story(me), "nothing to suggest");
    }

    #[test]
    fn the_options_survive_their_file() {
        let dir = crate::scratch::unique_dir("oxi-sending");
        let paths = AccountPaths::for_root(&dir, &crate::ids::AccountKey::primary());
        assert_eq!(load(&paths), SendingPrefs::default());
        let odd = SendingPrefs {
            without_sound: WithoutSound::Always,
            delay: true,
            ask_before_story: false,
        };
        save(&paths, &odd);
        assert_eq!(load(&paths), odd);
    }
}
