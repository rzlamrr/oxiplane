//! The queue the external providers are asked through.
//!
//! The driver hands in jobs and takes answers out on its poll; two worker
//! threads do the blocking requests in between and poke the poll loop when
//! one is done. A job is named by the `RequestId` of the pending
//! translation it serves. Dropping the queue (the account closed) ends the
//! workers after the request they are in.

use super::http::{Http, network};
use super::{ExternalError, TranslateProvider, parse, request, rich};
use crate::ids::RequestId;
use crate::locks::lock_or_recover;
use crate::state::Translation;
use crate::telegram::envelope::RichMessageContent;
use std::collections::VecDeque;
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
    answers: Vec<(RequestId, Translation)>,
    closed: bool,
}

struct Shared {
    shelf: Mutex<Shelf>,
    changed: Condvar,
    http: Arc<dyn Http>,
    first_wait: Duration,
}

pub struct TranslateQueue {
    shared: Arc<Shared>,
    /// Worker threads started so far (at the first jobs, up to `limit`).
    started: usize,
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
            started: 0,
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
        lock_or_recover(&self.shared.shelf).jobs.push_back(job);
        if self.started < self.limit {
            let shared = self.shared.clone();
            let spawned = std::thread::Builder::new()
                .name("quill-translate".into())
                .spawn(move || shared.work());
            match spawned {
                Ok(_) => self.started += 1,
                // No thread to be had: the waiting jobs fail, rather than
                // wait for good.
                Err(_) if self.started == 0 => {
                    let mut shelf = lock_or_recover(&self.shared.shelf);
                    while let Some(job) = shelf.jobs.pop_front() {
                        shelf
                            .answers
                            .push((job.request, failed(ExternalError::Unreachable)));
                    }
                }
                Err(_) => {}
            }
        }
        self.shared.changed.notify_all();
    }

    /// Drop the waiting jobs whose translation nobody waits for any more.
    /// Returns them.
    pub fn keep_only(&self, wanted: impl Fn(RequestId) -> bool) -> Vec<RequestId> {
        let mut dropped = Vec::new();
        lock_or_recover(&self.shared.shelf).jobs.retain(|job| {
            let keep = wanted(job.request);
            if !keep {
                dropped.push(job.request);
            }
            keep
        });
        dropped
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
        let translation =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.translate(job)))
                .unwrap_or(Err(ExternalError::BadAnswer))
                .unwrap_or_else(failed);
        lock_or_recover(&self.shelf)
            .answers
            .push((request, translation));
        crate::wake::UPDATES.poke();
    }

    fn translate(&self, job: Job) -> Result<Translation, ExternalError> {
        let (provider, to) = (job.provider, job.to.as_str());
        match job.text {
            JobText::Plain(text) => {
                let translated = self.ask(provider, &[text], to)?;
                let text = translated
                    .into_iter()
                    .next()
                    .ok_or(ExternalError::BadAnswer)?
                    .trim()
                    .to_string();
                let entities = crate::text::about::bot_description_entities(&text);
                Ok(Translation::Done { text, entities })
            }
            JobText::Rich(mut content) => {
                let mut translated = Vec::new();
                for part in parts(rich::texts(&content.blocks)) {
                    translated.extend(self.ask(provider, &part, to)?);
                }
                rich::replace(
                    &mut content.blocks,
                    translated,
                    crate::text::about::bot_description_entities,
                );
                Ok(Translation::DoneRich(content))
            }
        }
    }

    /// Ask the provider, again after a failure that may pass.
    fn ask(
        &self,
        provider: TranslateProvider,
        texts: &[String],
        to: &str,
    ) -> Result<Vec<String>, ExternalError> {
        let mut wait = self.first_wait;
        let mut tries = 1;
        loop {
            // Built for each try: Microsoft's signature carries the time.
            let answer = request(provider, texts, to)
                .and_then(|post| self.http.post(&post))
                .and_then(|body| parse(provider, &body, texts.len()));
            match answer {
                Err(error) if error.is_transient() && tries < TRIES && !self.pause(wait) => {
                    tries += 1;
                    wait = wait.saturating_mul(2);
                }
                settled => return settled,
            }
        }
    }

    /// Wait `time` out; `true` when the queue closed meanwhile.
    fn pause(&self, time: Duration) -> bool {
        let shelf = lock_or_recover(&self.shelf);
        let (shelf, _) = self
            .changed
            .wait_timeout_while(shelf, time, |shelf| !shelf.closed)
            .unwrap_or_else(PoisonError::into_inner);
        shelf.closed
    }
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
}
