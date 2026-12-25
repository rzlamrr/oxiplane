use super::http::{Http, HttpPost};
use super::queue::{Job, JobText, TranslateQueue};
use super::*;
use crate::ids::RequestId;
use crate::state::Translation;
use crate::translate::{LANGUAGES, TranslatePrefs};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

fn texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// Answers in order, and keeps what was asked.
struct Recorded {
    answers: Mutex<VecDeque<Result<&'static str, ExternalError>>>,
    asked: Mutex<Vec<HttpPost>>,
}

impl Recorded {
    fn new(answers: &[Result<&'static str, ExternalError>]) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers.iter().copied().collect()),
            asked: Mutex::default(),
        })
    }

    fn asked(&self) -> usize {
        self.asked.lock().unwrap().len()
    }
}

impl Http for Recorded {
    fn post(&self, request: &HttpPost) -> Result<Vec<u8>, ExternalError> {
        self.asked.lock().unwrap().push(request.clone());
        let next = self.answers.lock().unwrap().pop_front();
        next.unwrap_or(Err(ExternalError::Unreachable))
            .map(|body| body.as_bytes().to_vec())
    }
}

fn job(provider: TranslateProvider, to: &str) -> Job {
    Job {
        request: RequestId(9),
        provider,
        to: to.into(),
        text: JobText::Plain("Hello".into()),
    }
}

fn run(http: &Arc<Recorded>, job: Job) -> Translation {
    let mut queue = TranslateQueue::manual(http.clone());
    queue.push(job);
    queue.work_off();
    let mut answers = queue.take_answers();
    assert_eq!(answers.len(), 1);
    let (request, translation) = answers.remove(0);
    assert_eq!(request, RequestId(9));
    translation
}

#[test]
fn google_sends_html_and_reads_it_back() {
    let post = request(
        TranslateProvider::Google,
        &texts(&["a <b> & \"c\"\nd"]),
        "id",
    )
    .unwrap();
    let body: serde_json::Value = serde_json::from_str(&post.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!([
            [["a &lt;b&gt; &amp; &quot;c&quot;<br>d"], "auto", "id"],
            "wt_lib"
        ])
    );
    // Recorded from the live endpoint.
    let answer = r#"[["Selamat pagi","Unang linya\u003cbr\u003e\u003cbr\u003e - pangalawang &quot;linya&quot; https://example.com/a?b=1&amp;c=2"],["en","en"]]"#;
    assert_eq!(
        parse(TranslateProvider::Google, answer.as_bytes(), 2).unwrap(),
        [
            "Selamat pagi",
            "Unang linya\n\n- pangalawang \"linya\" https://example.com/a?b=1&c=2"
        ]
    );
    let odd = r#"[["it&#39;s &#x41; & b &bogus; <i>c</i> 1 < 2"]]"#;
    assert_eq!(
        parse(TranslateProvider::Google, odd.as_bytes(), 1).unwrap(),
        ["it's A & b &bogus; c 1 < 2"]
    );
}

#[test]
fn yandex_form_request_and_answer() {
    let post = request(TranslateProvider::Yandex, &texts(&["a b&c", "é"]), "zh-CN").unwrap();
    assert_eq!(post.body, "lang=zh&text=a%20b%26c&text=%C3%A9");
    let id = post
        .url
        .strip_prefix("https://translate.yandex.net/api/v1/tr.json/translate?srv=android&id=")
        .and_then(|rest| rest.strip_suffix("-0-0"))
        .unwrap();
    assert_eq!(id.len(), 32);
    let answer = r#"{"code":200,"lang":"en-zh","text":["甲","乙"]}"#;
    assert_eq!(
        parse(TranslateProvider::Yandex, answer.as_bytes(), 2).unwrap(),
        ["甲", "乙"]
    );
    assert_eq!(
        request(TranslateProvider::Yandex, &texts(&["a"]), "zu"),
        Err(ExternalError::UnsupportedLanguage)
    );
}

#[test]
fn microsoft_signs_the_address_it_asks() {
    let post = microsoft::request(&texts(&["a", "b"]), "zh-TW", 1_798_180_838, "00ff").unwrap();
    assert_eq!(
        post.url,
        "https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&from=&to=zh-Hant&textType=plain"
    );
    assert_eq!(post.body, r#"[{"Text":"a"},{"Text":"b"}]"#);
    let signature = &post
        .headers
        .iter()
        .find(|(name, _)| *name == "X-Mt-Signature")
        .unwrap()
        .1;
    let parts: Vec<&str> = signature.split("::").collect();
    // The hash was computed apart, with Python's hmac.
    assert_eq!(
        parts,
        [
            "MSTranslatorAndroidApp",
            "38d3xHvbf39dgfYlRdtDMS/uez/MdjfnfRGG3UT6iTQ=",
            "fri, 25 dec 2026 06:40:38GMT",
            "00ff"
        ]
    );
    let answer = r#"[{"detectedLanguage":{"language":"en","score":1.0},"translations":[{"text":"甲","to":"zh-Hant"}]},{"translations":[{"text":"乙","to":"zh-Hant"}]}]"#;
    assert_eq!(
        parse(TranslateProvider::Microsoft, answer.as_bytes(), 2).unwrap(),
        ["甲", "乙"]
    );
    assert_eq!(
        request(TranslateProvider::Microsoft, &texts(&["a"]), "jv"),
        Err(ExternalError::UnsupportedLanguage)
    );
}

#[test]
fn an_answer_that_misses_a_text_is_refused() {
    for body in [
        "not json",
        "{}",
        r#"[["one"]]"#,
        r#"[["one"," "]]"#,
        r#"[["one",2]]"#,
    ] {
        assert_eq!(
            parse(TranslateProvider::Google, body.as_bytes(), 2),
            Err(ExternalError::BadAnswer),
            "{body}"
        );
    }
}

#[test]
fn google_is_asked_for_every_language_of_the_table() {
    for (code, _, _) in LANGUAGES {
        assert!(request(TranslateProvider::Google, &texts(&["a"]), code).is_ok());
    }
}

#[test]
fn a_passing_failure_is_tried_again_and_a_refusal_is_not() {
    let http = Recorded::new(&[
        Err(ExternalError::Refused(429)),
        Err(ExternalError::Unreachable),
        Ok(r#"[["Halo"],["en"]]"#),
    ]);
    assert!(matches!(
        run(&http, job(TranslateProvider::Google, "id")),
        Translation::Done { text, .. } if text == "Halo"
    ));
    assert_eq!(http.asked(), 3);

    let http = Recorded::new(&[]);
    assert!(matches!(
        run(&http, job(TranslateProvider::Google, "id")),
        Translation::Failed { .. }
    ));
    assert_eq!(http.asked(), 3);

    let http = Recorded::new(&[Err(ExternalError::Refused(403))]);
    assert!(matches!(
        run(&http, job(TranslateProvider::Google, "id")),
        Translation::Failed { .. }
    ));
    assert_eq!(http.asked(), 1);

    let http = Recorded::new(&[]);
    assert!(matches!(
        run(&http, job(TranslateProvider::Yandex, "zu")),
        Translation::Failed { .. }
    ));
    assert_eq!(http.asked(), 0);
}

#[test]
fn a_worker_thread_answers_and_ends_with_the_queue() {
    /// Reports each request, and its own end.
    struct Reports(std::sync::mpsc::Sender<()>);
    impl Http for Reports {
        fn post(&self, _: &HttpPost) -> Result<Vec<u8>, ExternalError> {
            let _ = self.0.send(());
            Ok(br#"[["Halo"],["en"]]"#.to_vec())
        }
    }
    let (sender, reports) = std::sync::mpsc::channel();
    let mut queue = TranslateQueue::threaded(Arc::new(Reports(sender)));
    for request in [1, 2] {
        queue.push(Job {
            request: RequestId(request),
            ..job(TranslateProvider::Google, "id")
        });
    }
    let mut answers = queue.wait_for_answers(2);
    answers.sort_by_key(|(request, _)| request.0);
    assert!(matches!(
        answers.as_slice(),
        [
            (RequestId(1), Translation::Done { text: one, .. }),
            (RequestId(2), Translation::Done { text: two, .. }),
        ] if one == "Halo" && two == "Halo"
    ));
    assert_eq!(reports.try_iter().count(), 2);
    drop(queue);
    // The workers held the last senders.
    assert!(reports.recv().is_err());
}

/// The job stops being wanted while its first request is out.
#[test]
fn a_job_dropped_during_a_request_sends_nothing_more() {
    use std::sync::{OnceLock, Weak};
    #[derive(Default)]
    struct Drops {
        queue: OnceLock<Weak<TranslateQueue>>,
        asked: Mutex<usize>,
    }
    impl Http for Drops {
        fn post(&self, _: &HttpPost) -> Result<Vec<u8>, ExternalError> {
            *self.asked.lock().unwrap() += 1;
            let queue = self.queue.get().and_then(Weak::upgrade).unwrap();
            queue.keep_only(|_| false);
            Err(ExternalError::Unreachable)
        }
    }
    let http = Arc::new(Drops::default());
    let mut queue = TranslateQueue::manual(http.clone());
    queue.push(job(TranslateProvider::Google, "id"));
    let queue = Arc::new(queue);
    assert!(http.queue.set(Arc::downgrade(&queue)).is_ok());
    queue.work_off();
    assert_eq!(*http.asked.lock().unwrap(), 1);
    assert!(queue.take_answers().is_empty());
}

#[test]
fn the_provider_pref_survives_unknown_values() {
    let prefs: TranslatePrefs =
        serde_json::from_str(r#"{"translate_to":"id","provider":"yandex"}"#).unwrap();
    assert_eq!(prefs.provider, TranslateProvider::Yandex);
    for raw in [
        r#"{"translate_to":"id"}"#,
        r#"{"translate_to":"id","provider":"native"}"#,
        r#"{"translate_to":"id","provider":3}"#,
    ] {
        let prefs: TranslatePrefs = serde_json::from_str(raw).unwrap();
        assert_eq!(prefs.provider, TranslateProvider::Telegram, "{raw}");
        assert_eq!(prefs.translate_to, "id");
    }
    let saved = serde_json::to_value(TranslateProvider::Microsoft).unwrap();
    assert_eq!(saved, "microsoft");
}

/// The real endpoint, by hand: `QUILL_LIVE_TRANSLATE=google cargo test
/// --features ui --lib live_provider -- --ignored --nocapture`.
#[cfg(feature = "ui")]
#[test]
#[ignore = "asks the provider over the network"]
fn live_provider_translates() {
    let name = std::env::var("QUILL_LIVE_TRANSLATE").unwrap_or_default();
    let provider = TranslateProvider::parse(&name);
    let texts = texts(&["Good morning", "First line\n\nit's <b>5</b> & \"six\""]);
    for to in ["id", "zh-CN", "ru"] {
        let post = request(provider, &texts, to).unwrap();
        let body = http::network().post(&post).unwrap();
        println!("{to}: {:?}", parse(provider, &body, texts.len()).unwrap());
    }
}
