//! Update checks of the Beta and Canary channels. Stable asks for GitHub's
//! latest release instead (`check_latest_release`).
//!
//! The releases list is mostly Canaries, one for every push, so a Beta may not
//! be on the pages worth asking for. The tags name every version with its
//! channel, and `release.yml` deletes old Canaries, which keeps them few.
#![deny(clippy::indexing_slicing)]
use super::{Fetch, MAX_RESPONSE_BYTES, RELEASES_API_URL, UpdateState, interpret_for};
use crate::version::Channel;
use semver::Version;
use serde::Deserialize;

/// Every `v*` tag: the releases of all channels.
const VERSION_TAGS_API_URL: &str =
    "https://api.github.com/repos/rzlamrr/oxiplane/git/matching-refs/tags/v";
/// Newer tags looked up for a release, at most (a deleted release can leave
/// its tag): GitHub allows 60 requests an hour without an account.
const LOOKUPS: usize = 5;

const UNREADABLE: NotFound = NotFound::Failed("Invalid release information. Retry the check.");

/// Why a check ends without a release to offer.
enum NotFound {
    UpToDate,
    NoRelease,
    Failed(&'static str),
}

impl From<NotFound> for UpdateState {
    fn from(why: NotFound) -> Self {
        match why {
            NotFound::UpToDate => Self::UpToDate,
            NotFound::NoRelease => Self::NoRelease,
            NotFound::Failed(message) => Self::Failed(message),
        }
    }
}

#[derive(Deserialize)]
struct TagRef {
    #[serde(rename = "ref")]
    name: String,
}

type Answer = Result<(u16, Vec<u8>), Fetch>;

/// The newest release `channel` offers, asking GitHub through `get`.
pub(super) fn check(
    channel: Channel,
    current: &str,
    mut get: impl FnMut(&str) -> Answer,
) -> UpdateState {
    match newest(channel, current, &mut get) {
        Ok(body) => interpret_for(channel, 200, &body, current),
        Err(why) => why.into(),
    }
}

fn newest(
    channel: Channel,
    current: &str,
    get: &mut impl FnMut(&str) -> Answer,
) -> Result<Vec<u8>, NotFound> {
    let current =
        Version::parse(current).map_err(|_| NotFound::Failed("Unrecognized installed version."))?;
    let body = body_of(get(VERSION_TAGS_API_URL))?;
    let tags: Vec<TagRef> = serde_json::from_slice(&body).map_err(|_| UNREADABLE)?;
    let mut offered: Vec<(Version, String)> = tags
        .into_iter()
        .filter_map(|tag| {
            let tag = tag.name.strip_prefix("refs/tags/")?.to_string();
            Some((channel.offers(&tag)?, tag))
        })
        .collect();
    if offered.is_empty() {
        return Err(NotFound::NoRelease);
    }
    offered.retain(|(version, _)| version.cmp_precedence(&current).is_gt());
    offered.sort_by(|(a, _), (b, _)| b.cmp_precedence(a));
    for (_, tag) in offered.into_iter().take(LOOKUPS) {
        match get(&format!("{RELEASES_API_URL}/tags/{tag}")) {
            // A tag without a published release.
            Ok((404, _)) => {}
            answer => return body_of(answer),
        }
    }
    Err(NotFound::UpToDate)
}

fn body_of(answer: Answer) -> Result<Vec<u8>, NotFound> {
    match answer {
        Ok((200, body)) if body.len() as u64 <= MAX_RESPONSE_BYTES => Ok(body),
        Ok((200, _)) => Err(UNREADABLE),
        Ok(_) => Err(NotFound::Failed(
            "Release server unavailable. Retry the check.",
        )),
        Err(fetch) => Err(NotFound::Failed(fetch.message())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater::RELEASES_URL;
    use serde_json::{Value, json};

    /// GitHub with these tags, each a published release except `gone`.
    fn github(tags: Vec<String>, gone: &'static str) -> impl FnMut(&str) -> Answer {
        move |url| {
            let answer = if url == VERSION_TAGS_API_URL {
                let refs = tags
                    .iter()
                    .map(|tag| json!({"ref": format!("refs/tags/{tag}")}));
                Value::Array(refs.collect())
            } else {
                let tag = url
                    .strip_prefix(&format!("{RELEASES_API_URL}/tags/"))
                    .unwrap();
                if tag == gone {
                    return Ok((404, Vec::new()));
                }
                json!({"tag_name": tag, "html_url": format!("{RELEASES_URL}/tag/{tag}"),
                    "body": "Changes", "draft": false, "prerelease": tag.contains('-')})
            };
            Ok((200, answer.to_string().into_bytes()))
        }
    }

    /// What `channel` running `current` is offered.
    fn offered(channel: Channel, current: &str, tags: &[&str]) -> Result<String, Box<UpdateState>> {
        let tags = tags.iter().map(|tag| tag.to_string()).collect();
        match check(channel, current, github(tags, "v0.3.0-beta.9")) {
            UpdateState::Available(release) => Ok(release.version),
            other => Err(Box::new(other)),
        }
    }

    #[test]
    fn each_channel_is_offered_its_own_newest_release() {
        let tags = [
            "v0.1.0-beta.9",
            "v0.1.0-beta.10",
            "v0.1.0-canary.7600",
            "v0.1.0-canary.7601",
        ];
        let offer = |channel, current| offered(channel, current, &tags);
        assert_eq!(
            offer(Channel::Beta, "0.1.0-beta.1"),
            Ok("0.1.0-beta.10".into())
        );
        assert_eq!(
            offer(Channel::Canary, "0.1.0-canary.7000"),
            Ok("0.1.0-canary.7601".into())
        );
        for (channel, newest) in [
            (Channel::Beta, "0.1.0-beta.10"),
            (Channel::Canary, "0.1.0-canary.7601"),
        ] {
            assert_eq!(offer(channel, newest), Err(Box::new(UpdateState::UpToDate)));
        }
    }

    #[test]
    fn a_beta_moves_on_to_stable_and_then_to_the_next_beta() {
        let beta = |tags: &[&str]| offered(Channel::Beta, "0.1.0-beta.3", tags);
        assert_eq!(beta(&["v0.1.0-beta.3", "v0.1.0"]), Ok("0.1.0".into()));
        assert_eq!(
            beta(&["v0.1.0", "v0.2.0-beta.1"]),
            Ok("0.2.0-beta.1".into())
        );
        assert_eq!(
            offered(Channel::Canary, "0.1.0-canary.7600", &["v0.1.0"]),
            Err(Box::new(UpdateState::NoRelease))
        );
    }

    #[test]
    fn a_tag_whose_release_is_gone_is_passed_over() {
        assert_eq!(
            offered(
                Channel::Beta,
                "0.1.0-beta.1",
                &["v0.3.0-beta.8", "v0.3.0-beta.9"]
            ),
            Ok("0.3.0-beta.8".into())
        );
    }

    #[test]
    fn a_failed_request_is_a_failed_check() {
        for channel in [Channel::Beta, Channel::Canary] {
            for answer in [
                Ok((403, Vec::new())),
                Ok((200, b"not json".to_vec())),
                Err(Fetch::Unreachable),
            ] {
                assert!(matches!(
                    check(channel, "0.1.0", |_| answer.clone()),
                    UpdateState::Failed(_)
                ));
            }
        }
    }
}
