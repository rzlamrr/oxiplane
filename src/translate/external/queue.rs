//! The queue the external providers are asked through.
//!
//! The driver hands in jobs and takes answers out on its poll; two worker
//! threads do the blocking requests in between and poke the poll loop when
//! one is done. A job is named by the `RequestId` of the pending
//! translation it serves, and is dropped once nobody waits for it, also
//! between the requests of one job. Dropping the queue (the account closed)
//! ends the workers after the request they are in.

use super::http::{Http, network};
use super::{ExternalError, TranslateProvider, parse, request, rich};
use crate::ids::RequestId;
use crate::locks::lock_or_recover;
use crate::state::Translation;
use crate::telegram::envelope::RichMessageContent;
use crate::thread_guard::{InflightSlot, run_guarded, spawn_guarded};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Requests out at once, for one account.
const WORKERS: usize = 2;
/// How often one request is tried, and the wait before the second try; it
/// doubles for each one after.
const TRIES: u32 = 3;
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// What one request carries at most: a long rich message goes in parts.
const MAX_TEXTS: usize = 50;
const MAX_CHARS: usize = 8000;

/// What is translated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobText {
    Plain(String),
    Rich(RichMessageContent),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub request: RequestId,
    pub provider: TranslateProvider,
    pub to: String,
    pub text: JobText,
}

#[derive(Default)]
struct Shelf {
    jobs: VecDeque<Job>,
    /// The jobs somebody waits for: queued, or with a worker.
    wanted: HashSet<RequestId>,
    answers: Vec<(RequestId, Translation)>,
    closed: bool,
}

impl Shelf {
    fn wants(&self, request: RequestId) -> bool {
        !self.closed && self.wanted.contains(&request)
    }
}

struct Shared {
    shelf: Mutex<Shelf>,
    changed: Condvar,
    http: Arc<dyn Http>,
    first_wait: Duration,
}

pub struct TranslateQueue {
    shared: Arc<Shared>,
    /// Worker threads alive: they start with the first jobs, up to `limit`,
    /// and one that is gone is replaced at the next job.
    workers: Arc<AtomicUsize>,
    limit: usize,
}

impl Default for TranslateQueue {
    fn default() -> Self {
        Self::with(network(), WORKERS, FIRST_WAIT)
    }
}

impl TranslateQueue {
    fn with(http: Arc<dyn Http>, limit: usize, first_wait: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                shelf: Mutex::default(),
                changed: Condvar::new(),
                http,
                first_wait,
            }),
            workers: Arc::default(),
            limit,
        }
    }

    /// A queue with no threads: a test runs its jobs with
    /// [`Self::work_off`].
    #[cfg(any(test, feature = "test-support"))]
    pub fn manual(http: Arc<dyn Http>) -> Self {
        Self::with(http, 0, Duration::ZERO)
    }

    #[cfg(test)]
    pub(super) fn threaded(http: Arc<dyn Http>) -> Self {
        Self::with(http, WORKERS, Duration::ZERO)
    }

    /// Run every waiting job on this thread.
    #[cfg(any(test, feature = "test-support"))]
    pub fn work_off(&self) {
        loop {
            let job = lock_or_recover(&self.shared.shelf).jobs.pop_front();
            let Some(job) = job else {
                return;
            };
            self.shared.answer(job);
        }
    }

    pub fn push(&mut self, job: Job) {
        let mut shelf = lock_or_recover(&self.shared.shelf);
        shelf.wanted.insert(job.request);
        shelf.jobs.push_back(job);
        drop(shelf);
        if let Some(slot) = InflightSlot::acquire(&self.workers, self.limit) {
            let shared = self.shared.clone();
            let spawned = spawn_guarded("quill-translate", move || {
                let _slot = slot;
                shared.work();
            });
            // No thread to be had: the waiting jobs fail, rather than wait
            // for good.
            if spawned.is_err() && self.workers.load(Ordering::SeqCst) == 0 {
                let mut shelf = lock_or_recover(&self.shared.shelf);
                while let Some(job) = shelf.jobs.pop_front() {
                    shelf.wanted.remove(&job.request);
                    shelf
                        .answers
                        .push((job.request, failed(ExternalError::Unreachable)));
                }
            }
        }
        self.shared.changed.notify_all();
    }

    /// Drop the jobs whose translation nobody waits for any more; one a
    /// worker has sends no further request. Returns them.
    pub fn keep_only(&self, wanted: impl Fn(RequestId) -> bool) -> Vec<RequestId> {
        let mut dropped = Vec::new();
        let mut shelf = lock_or_recover(&self.shared.shelf);
        shelf.wanted.retain(|request| {
            let keep = wanted(*request);
            if !keep {
                dropped.push(*request);
            }
            keep
        });
        shelf.jobs.retain(|job| !dropped.contains(&job.request));
        drop(shelf);
        if !dropped.is_empty() {
            // A worker may be waiting to try one of them again.
            self.shared.changed.notify_all();
        }
        dropped
    }

    /// Wait until `count` answers are there, and take them.
    #[cfg(test)]
    pub(super) fn wait_for_answers(&self, count: usize) -> Vec<(RequestId, Translation)> {
        let shelf = lock_or_recover(&self.shared.shelf);
        let mut shelf = self
            .shared
            .changed
            .wait_while(shelf, |shelf| shelf.answers.len() < count)
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut shelf.answers)
    }

    /// The answers since the last call.
    pub fn take_answers(&self) -> Vec<(RequestId, Translation)> {
        std::mem::take(&mut lock_or_recover(&self.shared.shelf).answers)
    }
}

impl Drop for TranslateQueue {
    fn drop(&mut self) {
        let mut shelf = lock_or_recover(&self.shared.shelf);
        shelf.closed = true;
        shelf.jobs.clear();
        drop(shelf);
        self.shared.changed.notify_all();
    }
}

fn failed(error: ExternalError) -> Translation {
    Translation::failed(error.to_string())
}

impl Shared {
    fn work(&self) {
        while let Some(job) = self.next_job() {
            self.answer(job);
        }
    }

    /// The next job, waiting for one; `None` once the queue is closed.
    fn next_job(&self) -> Option<Job> {
        let shelf = lock_or_recover(&self.shelf);
        let mut shelf = self
            .changed
            .wait_while(shelf, |shelf| !shelf.closed && shelf.jobs.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        if shelf.closed {
            return None;
        }
        shelf.jobs.pop_front()
    }

    fn answer(&self, job: Job) {
        let request = job.request;
        // A panic would end the worker with the job unanswered.
        let translation = run_guarded(|| self.translate(job))
            .unwrap_or(Err(ExternalError::BadAnswer))
            .unwrap_or_else(failed);
        let mut shelf = lock_or_recover(&self.shelf);
        if !shelf.wanted.remove(&request) {
            return;
        }
        shelf.answers.push((request, translation));
        drop(shelf);
        self.changed.notify_all();
        crate::wake::UPDATES.poke();
    }

    fn translate(&self, job: Job) -> Result<Translation, ExternalError> {
        match job.text {
            JobText::Plain(ref text) => {
                let translated = self.ask_all(&job, vec![text.clone()])?;
                let text = translated
                    .into_iter()
                    .next()
                    .ok_or(ExternalError::BadAnswer)?
                    .trim()
                    .to_string();
                let entities = crate::text::about::bot_description_entities(&text);
                Ok(Translation::Done { text, entities })
            }
            JobText::Rich(ref content) => {
                let mut content = content.clone();
                let translated = self.ask_all(&job, rich::texts(&content.blocks))?;
                rich::replace(
                    &mut content.blocks,
                    translated,
                    crate::text::about::bot_description_entities,
                );
                Ok(Translation::DoneRich(content))
            }
        }
    }

    /// The translations of `texts`, in as many requests as their size takes.
    fn ask_all(&self, job: &Job, texts: Vec<String>) -> Result<Vec<String>, ExternalError> {
        let split: Vec<Vec<Piece>> = texts.iter().map(|text| pieces(text)).collect();
        let flat = split.iter().flatten().map(|piece| piece.text.to_string());
        let mut translated = Vec::new();
        for part in parts(flat.collect()) {
            translated.extend(self.ask(job, &part)?);
        }
        let mut translated = translated.into_iter();
        split
            .iter()
            .map(|pieces| {
                let mut whole = String::new();
                for piece in pieces {
                    whole.push_str(&translated.next().ok_or(ExternalError::BadAnswer)?);
                    whole.push_str(piece.gap);
                }
                Ok(whole)
            })
            .collect()
    }

    /// Ask the provider, again after a failure that may pass.
    fn ask(&self, job: &Job, texts: &[String]) -> Result<Vec<String>, ExternalError> {
        let mut wait = self.first_wait;
        let mut tries = 1;
        loop {
            if !lock_or_recover(&self.shelf).wants(job.request) {
                // Nobody reads this answer; what matters is that the text
                // of an edited message, or one for the provider before, is
                // not sent.
                return Err(ExternalError::Unreachable);
            }
            // Built for each try: Microsoft's signature carries the time.
            let answer = request(job.provider, texts, &job.to)
                .and_then(|post| self.http.post(&post))
                .and_then(|body| parse(job.provider, &body, texts.len()));
            match answer {
                Err(error) if error.is_transient() && tries < TRIES => {
                    self.pause(job.request, wait);
                    tries += 1;
                    wait = wait.saturating_mul(2);
                }
                settled => return settled,
            }
        }
    }

    /// Wait `time` out, or until nobody wants `request` any more.
    fn pause(&self, request: RequestId, time: Duration) {
        let shelf = lock_or_recover(&self.shelf);
        drop(
            self.changed
                .wait_timeout_while(shelf, time, |shelf| shelf.wants(request))
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

/// A stretch of a text that fits one request, and the white space between
/// it and the next.
#[derive(Debug, PartialEq, Eq)]
struct Piece<'a> {
    text: &'a str,
    gap: &'a str,
}

/// `text` in pieces of at most `MAX_CHARS`, cut at a line's end, else
/// between words, else anywhere.
fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some((head, _)) = rest
        .char_indices()
        .nth(MAX_CHARS)
        .and_then(|(limit, _)| rest.split_at_checked(limit))
    {
        let text = head
            .rsplit_once('\n')
            .or_else(|| head.rsplit_once(char::is_whitespace))
            .map(|(before, _)| before.trim_end())
            .filter(|before| !before.trim().is_empty())
            .unwrap_or(head);
        let tail = rest.strip_prefix(text).unwrap_or_default();
        rest = tail.trim_start();
        let gap = tail.strip_suffix(rest).unwrap_or_default();
        pieces.push(Piece { text, gap });
    }
    if !rest.is_empty() || pieces.is_empty() {
        pieces.push(Piece {
            text: rest,
            gap: "",
        });
    }
    pieces
}

/// `texts` in the pieces one request each carries.
fn parts(texts: Vec<String>) -> Vec<Vec<String>> {
    let mut parts: Vec<Vec<String>> = Vec::new();
    let mut chars = 0;
    for text in texts {
        let len = text.chars().count();
        match parts.last_mut() {
            Some(part) if part.len() < MAX_TEXTS && chars + len <= MAX_CHARS => {
                chars += len;
                part.push(text);
            }
            _ => {
                chars = len;
                parts.push(vec![text]);
            }
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_rich_messages_go_in_parts() {
        assert!(parts(Vec::new()).is_empty());
        let many = vec!["a".to_string(); MAX_TEXTS + 1];
        let sizes: Vec<usize> = parts(many).iter().map(Vec::len).collect();
        assert_eq!(sizes, [MAX_TEXTS, 1]);
        let long = vec!["b".repeat(MAX_CHARS - 1), "cc".into(), "d".into()];
        let sizes: Vec<usize> = parts(long).iter().map(Vec::len).collect();
        assert_eq!(sizes, [1, 2]);
    }

    #[test]
    fn a_text_too_long_for_one_request_is_cut_between_words() {
        assert_eq!(
            pieces("a b"),
            [Piece {
                text: "a b",
                gap: ""
            }]
        );
        let line = "é".repeat(MAX_CHARS - 10);
        let words = format!("{line}\n\n{line} {line}");
        let cut = pieces(&words);
        let gaps: Vec<&str> = cut.iter().map(|piece| piece.gap).collect();
        assert_eq!(gaps, ["\n\n", " ", ""]);
        assert!(cut.iter().all(|piece| piece.text == line));
        // No white space to cut at.
        let solid = "x".repeat(MAX_CHARS * 2 + 1);
        let sizes: Vec<usize> = pieces(&solid).iter().map(|p| p.text.len()).collect();
        assert_eq!(sizes, [MAX_CHARS, MAX_CHARS, 1]);
    }
}
