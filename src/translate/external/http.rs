//! The one HTTP call a translation makes, behind a trait so tests answer it
//! from recorded responses.

use super::ExternalError;

/// A `POST` with a text body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpPost {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
}

/// Sends one request and reads its body; an error status is
/// [`ExternalError::Refused`]. Blocks: only the queue's workers call it.
pub trait Http: Send + Sync {
    fn post(&self, request: &HttpPost) -> Result<Vec<u8>, ExternalError>;
}

/// The network. Without one (the core build, the web demo) every request
/// fails.
pub(crate) fn network() -> std::sync::Arc<dyn Http> {
    #[cfg(all(feature = "ui", not(target_arch = "wasm32")))]
    return std::sync::Arc::new(net::Net::new());
    #[cfg(not(all(feature = "ui", not(target_arch = "wasm32"))))]
    return std::sync::Arc::new(NoNetwork);
}

#[cfg(not(all(feature = "ui", not(target_arch = "wasm32"))))]
struct NoNetwork;

#[cfg(not(all(feature = "ui", not(target_arch = "wasm32"))))]
impl Http for NoNetwork {
    fn post(&self, _request: &HttpPost) -> Result<Vec<u8>, ExternalError> {
        Err(ExternalError::Unreachable)
    }
}

#[cfg(all(feature = "ui", not(target_arch = "wasm32")))]
mod net {
    use super::{ExternalError, Http, HttpPost};
    use std::time::Duration;

    const TIMEOUT: Duration = Duration::from_secs(15);
    const MAX_ANSWER_BYTES: u64 = 2 * 1024 * 1024;

    pub(super) struct Net {
        agent: ureq::Agent,
    }

    impl Net {
        pub(super) fn new() -> Self {
            let agent = crate::https::agent_config()
                .https_only(true)
                .max_redirects(0)
                .timeout_global(Some(TIMEOUT))
                .build()
                .new_agent();
            Self { agent }
        }
    }

    fn error(error: &ureq::Error) -> ExternalError {
        match error {
            ureq::Error::StatusCode(status) => ExternalError::Refused(*status),
            _ => ExternalError::Unreachable,
        }
    }

    impl Http for Net {
        fn post(&self, request: &HttpPost) -> Result<Vec<u8>, ExternalError> {
            let mut builder = self.agent.post(&request.url);
            for (name, value) in &request.headers {
                builder = builder.header(*name, value);
            }
            builder
                .send(request.body.as_bytes())
                .map_err(|err| error(&err))?
                .body_mut()
                .with_config()
                .limit(MAX_ANSWER_BYTES)
                .read_to_vec()
                .map_err(|err| error(&err))
        }
    }
}
