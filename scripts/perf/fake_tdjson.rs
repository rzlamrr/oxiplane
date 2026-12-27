//! A stand-in for libtdjson that answers from a script file, so a launch of
//! the real app can be timed offline, against the same synthetic account
//! every time. Built by scripts/perf/trace.py with plain rustc; never
//! shipped, never linked. `OXI_TDJSON_PATH` points the app at it.
//!
//! `OXI_FAKE_TD_SCRIPT` lines are `<when>\t<json>`:
//!
//! - `ready`: sent in order once the app has set TDLib's parameters
//! - `load`: sent in order at the first `loadChats`
//! - `later:<ms>`: sent that long after `ready`
//! - `answer:<request type>[:<chat or user id>]`: the answer to a request
//!
//! Any other `get...`, `search...` or `check...` request is answered 404,
//! everything else `ok`. `OXI_FAKE_TD_LOG` lists the request types received.

use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString, c_char, c_int};
use std::io::Write;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

type LogCallback = Option<unsafe extern "C" fn(c_int, *const c_char)>;

#[derive(Default)]
struct Script {
    ready: Vec<String>,
    load: Vec<String>,
    later: Vec<(Duration, String)>,
    answers: HashMap<String, String>,
}

/// Which chat pages a client has asked for.
#[derive(Clone, Copy, PartialEq)]
enum Chats {
    Unasked,
    Sent,
}

struct State {
    script: Script,
    clients: HashMap<c_int, Chats>,
    queue: VecDeque<String>,
    timed: Vec<(Instant, String)>,
    log: Option<std::fs::File>,
}

static STATE: OnceLock<(Mutex<State>, Condvar)> = OnceLock::new();

fn shared() -> &'static (Mutex<State>, Condvar) {
    STATE.get_or_init(|| {
        let text = std::env::var_os("OXI_FAKE_TD_SCRIPT")
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        let log = std::env::var_os("OXI_FAKE_TD_LOG").and_then(|path| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok()
        });
        let state = State {
            script: parse(&text),
            clients: HashMap::new(),
            queue: VecDeque::new(),
            timed: Vec::new(),
            log,
        };
        (Mutex::new(state), Condvar::new())
    })
}

fn lock() -> MutexGuard<'static, State> {
    shared()
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn parse(text: &str) -> Script {
    let mut script = Script::default();
    for line in text.lines() {
        let Some((when, json)) = line.split_once('\t') else {
            continue;
        };
        let json = json.to_string();
        if when == "ready" {
            script.ready.push(json);
        } else if when == "load" {
            script.load.push(json);
        } else if let Some(ms) = when.strip_prefix("later:").and_then(|ms| ms.parse().ok()) {
            script.later.push((Duration::from_millis(ms), json));
        } else if let Some(key) = when.strip_prefix("answer:") {
            script.answers.insert(key.to_string(), json);
        }
    }
    script
}

/// The raw text of a top-level field of a JSON object.
fn field<'a>(json: &'a str, name: &str) -> Option<&'a str> {
    let bytes = json.as_bytes();
    let (mut depth, mut at) = (0_i32, 0);
    let mut key: Option<&str> = None;
    let mut value_from = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'"' => {
                let from = at + 1;
                at = from;
                while at < bytes.len() && bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                if depth == 1 && key.is_none() {
                    key = json.get(from..at);
                }
            }
            b'{' | b'[' => depth += 1,
            b':' if depth == 1 => value_from = at + 1,
            end @ (b',' | b'}' | b']') => {
                if depth == 1 {
                    if key == Some(name) {
                        return json.get(value_from..at).map(str::trim);
                    }
                    key = None;
                }
                if end != b',' {
                    depth -= 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// `json` with the client and the request it answers put in.
fn addressed(json: &str, client: c_int, extra: Option<&str>) -> String {
    let body = json.trim().strip_prefix('{').unwrap_or("}");
    let extra = extra.map_or(String::new(), |extra| format!(r#""@extra":{extra},"#));
    format!(r#"{{"@client_id":{client},{extra}{body}"#)
}

fn auth(state: &str) -> String {
    format!(
        r#"{{"@type":"updateAuthorizationState","authorization_state":{{"@type":"authorizationState{state}"}}}}"#
    )
}

impl State {
    fn handle(&mut self, client: c_int, request: &str) {
        let kind = field(request, "@type").unwrap_or("").trim_matches('"');
        let extra = field(request, "@extra");
        if let Some(log) = self.log.as_mut() {
            let _ = writeln!(log, "{kind}");
        }
        if client <= 0 {
            // The app ends a blocked receive with a request to no client.
            self.queue.push_back(addressed(
                r#"{"@type":"error","code":400,"message":"Invalid TDLib instance specified"}"#,
                client,
                extra,
            ));
            return;
        }
        let mut updates = Vec::new();
        let chats = match self.clients.get(&client) {
            Some(chats) => *chats,
            None => {
                self.queue
                    .push_back(addressed(&auth("WaitTdlibParameters"), client, None));
                self.clients.insert(client, Chats::Unasked);
                Chats::Unasked
            }
        };
        const OK: &str = r#"{"@type":"ok"}"#;
        const NOT_FOUND: &str = r#"{"@type":"error","code":404,"message":"Not Found"}"#;
        const NO_MESSAGES: &str = r#"{"@type":"messages","total_count":0,"messages":[]}"#;
        let answer = match kind {
            "setTdlibParameters" => {
                updates.extend(self.script.ready.iter().cloned());
                let now = Instant::now();
                for (after, json) in &self.script.later {
                    self.timed
                        .push((now + *after, addressed(json, client, None)));
                }
                OK.to_string()
            }
            "loadChats" => {
                let main = request.contains("chatListMain");
                if main && chats == Chats::Unasked {
                    self.clients.insert(client, Chats::Sent);
                    // TDLib sends the chats before it answers.
                    for json in &self.script.load {
                        self.queue.push_back(addressed(json, client, None));
                    }
                    OK.to_string()
                } else {
                    NOT_FOUND.to_string()
                }
            }
            // 404 ends a list; `ok` would have the app ask for more forever.
            "loadActiveStories" => NOT_FOUND.to_string(),
            "close" => {
                updates.push(auth("Closed"));
                OK.to_string()
            }
            "getChatHistory" if field(request, "from_message_id").unwrap_or("0") != "0" => {
                NO_MESSAGES.to_string()
            }
            _ => {
                let id = field(request, "chat_id").or_else(|| field(request, "user_id"));
                id.and_then(|id| self.script.answers.get(&format!("{kind}:{id}")))
                    .or_else(|| self.script.answers.get(kind))
                    .cloned()
                    .unwrap_or_else(|| {
                        let asks = ["get", "search", "check"]
                            .iter()
                            .any(|verb| kind.starts_with(verb));
                        if asks { NOT_FOUND } else { OK }.to_string()
                    })
            }
        };
        self.queue.push_back(addressed(&answer, client, extra));
        for json in updates {
            self.queue.push_back(addressed(&json, client, None));
        }
    }

    /// The next thing to deliver, or how long until a timed one is due.
    fn next(&mut self, now: Instant) -> Result<String, Option<Duration>> {
        if let Some(json) = self.queue.pop_front() {
            return Ok(json);
        }
        let Some(first) = (0..self.timed.len()).min_by_key(|index| self.timed[*index].0) else {
            return Err(None);
        };
        match self.timed[first].0.checked_duration_since(now) {
            Some(wait) if !wait.is_zero() => Err(Some(wait)),
            _ => Ok(self.timed.swap_remove(first).1),
        }
    }
}

thread_local! {
    static RETURNED: std::cell::RefCell<CString> = std::cell::RefCell::new(CString::default());
}

/// Hands out `json`, valid until this thread's next call, as TDLib does.
fn hand_out(json: String) -> *const c_char {
    let json = CString::new(json).unwrap_or_default();
    RETURNED.with(|returned| {
        *returned.borrow_mut() = json;
        returned.borrow().as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn td_create_client_id() -> c_int {
    static NEXT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// # Safety
/// `request` is a NUL-terminated string, as td_json_client.h asks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn td_send(client: c_int, request: *const c_char) {
    // SAFETY: the caller's contract above.
    let request = unsafe { CStr::from_ptr(request) }.to_string_lossy();
    lock().handle(client, &request);
    shared().1.notify_all();
}

#[unsafe(no_mangle)]
pub extern "C" fn td_receive(timeout: f64) -> *const c_char {
    let deadline = Instant::now() + Duration::from_secs_f64(timeout.clamp(0.0, 3600.0));
    let mut state = lock();
    loop {
        let now = Instant::now();
        let due = match state.next(now) {
            Ok(json) => {
                drop(state);
                return hand_out(json);
            }
            Err(due) => due,
        };
        let Some(left) = deadline
            .checked_duration_since(now)
            .filter(|left| !left.is_zero())
        else {
            return std::ptr::null();
        };
        let wait = due.map_or(left, |due| due.min(left));
        state = match shared().1.wait_timeout(state, wait) {
            Ok((state, _)) => state,
            Err(poisoned) => poisoned.into_inner().0,
        };
    }
}

/// # Safety
/// `request` is a NUL-terminated string, as td_json_client.h asks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn td_execute(request: *const c_char) -> *const c_char {
    // SAFETY: the caller's contract above.
    let request = unsafe { CStr::from_ptr(request) }.to_string_lossy();
    let answer = match field(&request, "@type").unwrap_or("").trim_matches('"') {
        "setLogStream" | "setLogVerbosityLevel" => r#"{"@type":"ok"}"#.to_string(),
        "getOption" => format!(
            r#"{{"@type":"optionValueString","value":"{}"}}"#,
            std::env::var("OXI_FAKE_TD_VERSION").unwrap_or_default()
        ),
        _ => r#"{"@type":"error","code":404,"message":"Not Found"}"#.to_string(),
    };
    hand_out(answer)
}

#[unsafe(no_mangle)]
pub extern "C" fn td_set_log_message_callback(_verbosity: c_int, _callback: LogCallback) {}

#[cfg(test)]
mod tests {
    use super::{addressed, field, parse};

    #[test]
    fn fields_are_read_at_the_top_level_only() {
        let json =
            r#"{"a":{"@type":"inner","b":"x,}"},"@type":"getChat","chat_id":-5,"q":"\"b\":1"}"#;
        assert_eq!(field(json, "@type"), Some(r#""getChat""#));
        assert_eq!(field(json, "chat_id"), Some("-5"));
        assert_eq!(field(json, "b"), None);
        assert_eq!(field(json, "q"), Some(r#""\"b\":1""#));
    }

    #[test]
    fn answers_carry_the_request_and_the_client() {
        assert_eq!(
            addressed(r#"{"@type":"ok"}"#, 2, Some(r#""7""#)),
            r#"{"@client_id":2,"@extra":"7","@type":"ok"}"#
        );
    }

    #[test]
    fn a_script_sorts_its_lines() {
        let script = parse("ready\t{\"a\":1}\nlater:20\t{}\nanswer:getChat:4\t{\"b\":2}\njunk\n");
        assert_eq!(script.ready.len(), 1);
        assert_eq!(script.later.len(), 1);
        assert_eq!(
            script.answers.get("getChat:4").map(String::as_str),
            Some("{\"b\":2}")
        );
    }
}
