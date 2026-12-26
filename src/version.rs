//! The app's version, and the release channel it names: `0.1.0-canary.7600`,
//! `0.1.0-beta.1` or `0.1.0` (docs/decisions/versioning.md). Release builds
//! are stamped by `.github/workflows/release.yml` (`OXI_RELEASE_VERSION`,
//! checked by build.rs); local and CI builds use `Cargo.toml`'s.
#![deny(clippy::indexing_slicing)]
use semver::Version;

/// The version this binary reports, compares updates against and shows.
pub const APP: &str = match option_env!("OXI_RELEASE_VERSION") {
    Some(version) if !version.is_empty() => version,
    _ => env!("CARGO_PKG_VERSION"),
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
    Canary,
}

/// This build's channel: what it is offered as an update.
pub const CHANNEL: Channel = match Channel::of(APP) {
    Some(channel) => channel,
    // build.rs refuses to stamp such a version.
    None => Channel::Stable,
};

impl Channel {
    /// The channel `version` names; `None` for a suffix no channel uses.
    pub const fn of(version: &str) -> Option<Self> {
        let mut rest = version.as_bytes();
        while let [first, tail @ ..] = rest {
            if *first == b'-' {
                return match tail {
                    [b'b', b'e', b't', b'a', b'.', ..] => Some(Self::Beta),
                    [b'c', b'a', b'n', b'a', b'r', b'y', b'.', ..] => Some(Self::Canary),
                    _ => None,
                };
            }
            rest = tail;
        }
        Some(Self::Stable)
    }

    /// The version a release tag names, when a build of this channel updates
    /// to it. A Beta also takes Stable releases, so it is never left behind
    /// once its version is out.
    pub fn offers(self, tag: &str) -> Option<Version> {
        let (version, channel) = release_of(tag)?;
        let takes = channel == self || (self == Self::Beta && channel == Self::Stable);
        takes.then_some(version)
    }

    /// The version a release tag names, when What's New lists it here: only
    /// Canary builds list Canaries.
    pub fn lists(self, tag: &str) -> Option<Version> {
        let (version, channel) = release_of(tag)?;
        (channel != Self::Canary || self == Self::Canary).then_some(version)
    }
}

/// The version and channel of a release tag (`v<version>`).
pub(crate) fn release_of(tag: &str) -> Option<(Version, Channel)> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    Some((Version::parse(version).ok()?, Channel::of(version)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_names_its_channel() {
        assert_eq!(Channel::of("0.1.0"), Some(Channel::Stable));
        assert_eq!(Channel::of("0.1.0-beta.1"), Some(Channel::Beta));
        assert_eq!(Channel::of("0.1.0-canary.7600"), Some(Channel::Canary));
        for unknown in ["0.1.0-rc.1", "0.1.0-beta", "0.1.0-", "0.1.0-betamax.1"] {
            assert_eq!(Channel::of(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn a_channel_takes_its_own_releases_and_beta_takes_stable_too() {
        let takes = |channel: Channel| {
            [
                "v0.1.0",
                "v0.1.0-beta.1",
                "v0.1.0-canary.7600",
                "emoji-sets-v1",
            ]
            .map(|tag| channel.offers(tag).is_some())
        };
        assert_eq!(takes(Channel::Stable), [true, false, false, false]);
        assert_eq!(takes(Channel::Beta), [true, true, false, false]);
        assert_eq!(takes(Channel::Canary), [false, false, true, false]);
        assert!(Channel::Stable.lists("v0.1.0-beta.1").is_some());
        assert!(Channel::Stable.lists("v0.1.0-canary.1").is_none());
        assert!(Channel::Canary.lists("v0.1.0-canary.1").is_some());
    }

    #[test]
    fn versions_order_from_beta_to_stable_to_the_next_beta() {
        let order = [
            "0.1.0-beta.2",
            "0.1.0-beta.10",
            "0.1.0",
            "0.1.1",
            "0.2.0-beta.1",
        ];
        let parsed = order.map(|v| Version::parse(v).unwrap());
        assert!(parsed.is_sorted());
    }

    #[test]
    fn app_version_is_semver() {
        assert!(Version::parse(APP).is_ok());
    }
}
