//! Forwarding what Telegram does not forward: messages of a chat that
//! restricts it, and messages kept after their deletion. They are sent
//! again as new messages of the user's own: text as it is, media downloaded
//! and uploaded under a new file.
//!
//! A forward becomes a [`Job`]: its messages in order, those Telegram can
//! forward itself in between the copies. The job waits for its files, then
//! for their upload copies (made off the UI thread), and then goes out whole
//! (`connect/messages/resend.rs`). Secret chats and media with a
//! self-destruct timer take no part.

mod content;

pub use content::{Source, Style, Uploads, copyable, input_content, source};

use crate::composer::SendOptions;
use crate::connect::SendPlace;
use crate::ids::{ChatId, FileId, MessageId, TopicId};
use crate::state::{HistoryMessage, Session};
use crate::telegram::requests::SendReply;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

/// The work folder of the upload copies (`crate::scratch`).
pub const WORK_NAME: &str = "quill-resend";

/// `sendMessageAlbum` takes at most this many.
const ALBUM_MAX: usize = 10;

/// One stretch of a job, sent in order.
#[derive(Debug, Clone)]
pub enum Part {
    /// Telegram forwards these itself.
    Forward(Vec<MessageId>),
    /// One message, or one album, sent again.
    Copy(Vec<HistoryMessage>),
}

/// Whether the job's end is shown as a forward's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Announce {
    Forward,
    /// Repeat Message: the copy itself shows it; only a failure is said.
    FailureOnly,
}

/// Where a job sends, fixed when the user asked.
#[derive(Debug, Clone)]
pub struct Target {
    pub chat: ChatId,
    pub place: SendPlace,
    /// The first message answers this one.
    pub reply: Option<SendReply>,
    pub options: SendOptions,
    pub announce: Announce,
}

/// What the job waits for.
#[derive(Debug)]
pub enum Stage {
    /// The files' downloads.
    Downloads,
    /// The upload copies, from the thread that makes them.
    Copies(Receiver<Uploads>),
}

#[derive(Debug)]
pub struct Job {
    pub id: u64,
    pub from_chat: ChatId,
    pub from_topic: TopicId,
    pub target: Target,
    pub style: Style,
    pub parts: Vec<Part>,
    pub files: Vec<Source>,
    /// How many messages the user asked for, copyable or not.
    pub requested: usize,
    pub stage: Stage,
}

/// How far a job's files are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub ready: usize,
    pub total: usize,
}

/// The account's jobs, oldest first.
#[derive(Debug, Default)]
pub struct Resends {
    jobs: Vec<Job>,
    last_id: u64,
}

impl Resends {
    pub fn push(&mut self, make: impl FnOnce(u64) -> Job) -> u64 {
        self.last_id = self.last_id.wrapping_add(1);
        self.jobs.push(make(self.last_id));
        self.last_id
    }

    pub fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    pub(crate) fn job_mut(&mut self, id: u64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }

    pub fn take(&mut self, id: u64) -> Option<Job> {
        let at = self.jobs.iter().position(|job| job.id == id)?;
        Some(self.jobs.remove(at))
    }

    /// Whether a job still needs `file`.
    pub fn needs(&self, file: FileId) -> bool {
        self.jobs
            .iter()
            .any(|job| job.files.iter().any(|source| source.file == file))
    }

    pub fn clear(&mut self) {
        self.jobs.clear();
    }

    /// The oldest job into or out of `chat`, for the bar over its composer.
    pub fn shown_in(&self, chat: ChatId) -> Option<&Job> {
        self.jobs
            .iter()
            .find(|job| job.target.chat == chat || job.from_chat == chat)
    }
}

impl Job {
    pub fn progress(&self, session: &Session) -> Progress {
        let ready = self
            .files
            .iter()
            .filter(|source| on_disk(session, source.file).is_some())
            .count();
        Progress {
            ready,
            total: self.files.len(),
        }
    }
}

/// The downloaded copy of `file`.
pub fn on_disk(session: &Session, file: FileId) -> Option<PathBuf> {
    Some(PathBuf::from(session.file(file)?.usable_path()?))
}

/// Whether Telegram would not forward `message`, so that forwarding it means
/// sending it again.
pub fn needs_copy(session: &Session, message: &HistoryMessage) -> bool {
    message.is_deleted()
        || session.chat_has_protected_content(message.chat_id)
        || session
            .messages
            .menu_actions
            .get(message.chat_id, message.id)
            .is_some_and(|actions| !actions.can_be_forwarded)
}

/// Whether `message` may leave its chat as a copy.
pub fn can_copy(session: &Session, message: &HistoryMessage) -> bool {
    super::tools::prefs().copy_protected
        && !session.is_secret_chat(message.chat_id)
        && copyable(message)
}

/// `messages` cut into stretches. What cannot go either way is left out.
pub fn parts(session: &Session, messages: &[HistoryMessage]) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for message in messages {
        if !needs_copy(session, message) {
            match parts.last_mut() {
                Some(Part::Forward(ids)) => ids.push(message.id),
                _ => parts.push(Part::Forward(vec![message.id])),
            }
            continue;
        }
        if !can_copy(session, message) {
            continue;
        }
        match parts.last_mut() {
            Some(Part::Copy(album)) if joins(album, message) => album.push(message.clone()),
            _ => parts.push(Part::Copy(vec![message.clone()])),
        }
    }
    parts
}

/// `message` belongs to the album collected so far.
fn joins(album: &[HistoryMessage], message: &HistoryMessage) -> bool {
    message.media_album_id != 0
        && album.len() < ALBUM_MAX
        && album
            .last()
            .is_some_and(|last| last.media_album_id == message.media_album_id)
        && source(message).is_some()
}

/// The files `parts` upload, each once.
pub fn files(parts: &[Part]) -> Vec<Source> {
    let mut files: Vec<Source> = Vec::new();
    for part in parts {
        let Part::Copy(messages) = part else {
            continue;
        };
        for found in messages.iter().filter_map(source) {
            if !files.iter().any(|known| known.file == found.file) {
                files.push(found);
            }
        }
    }
    files
}

/// Put each file where TDLib has not seen it, under its own name: TDLib
/// takes a path it knows for the file it downloaded, and would send that
/// one's reference, which a protected chat's server refuses. A hard link
/// where the disk allows it, else a copy. Runs off the UI thread.
pub fn make_uploads(files: Vec<(Source, PathBuf)>) -> Uploads {
    let mut uploads = Uploads::new();
    for (source, from) in files {
        if let Some(to) = make_upload(&source.name, &from) {
            uploads.insert(source.file, to);
        }
    }
    uploads
}

fn make_upload(name: &str, from: &Path) -> Option<PathBuf> {
    let own = from.file_name().and_then(|name| name.to_str())?;
    let name = crate::export::names::safe_file_name(if name.is_empty() { own } else { name });
    let dir = crate::scratch::temp_work_dir(WORK_NAME).join(crate::scratch::unique_stamp());
    std::fs::create_dir_all(&dir).ok()?;
    let to = dir.join(name);
    if std::fs::hard_link(from, &to).is_err() {
        std::fs::copy(from, &to).ok()?;
    }
    Some(to)
}

/// Whether "Repeat Message" is offered: any sent message with content of
/// its own (no service lines), in a chat between people.
pub fn repeatable(session: &Session, message: &HistoryMessage) -> bool {
    use crate::telegram::envelope::ChatKind;
    let place = session.chats.get(&message.chat_id.0).map(|chat| &chat.kind);
    let among_people = matches!(
        place,
        Some(
            ChatKind::Private { .. }
                | ChatKind::BasicGroup { .. }
                | ChatKind::Supergroup {
                    is_channel: false,
                    ..
                }
        )
    );
    super::tools::prefs().repeat
        && among_people
        && message.id.0 > 0
        && copyable(message)
        && (!needs_copy(session, message) || can_copy(session, message))
}
