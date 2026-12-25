//! The datacenter in a TDLib remote file id (`remoteFile.id`).
//!
//! The id is base64url over a zero-run-length encoding of the file's binary
//! location, which starts with two little-endian `int32`: the file type (with
//! two flag bits on top) and the datacenter. TDLib offers no field for the
//! datacenter, so the message details read it from here. Anything that does
//! not look like that answers `None`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// Set on the type when the file is a web page's, which has no datacenter
/// (TDLib `WEB_LOCATION_FLAG`).
const WEB_LOCATION: i32 = 1 << 24;

/// Telegram's datacenters (production numbers).
const DATACENTERS: std::ops::RangeInclusive<i32> = 1..=5;

/// How much of the id to read: eight bytes of location, at most doubled by
/// the zero encoding, in whole base64 groups.
const HEAD_CHARS: usize = 24;

/// The datacenter `remote_id` names.
pub fn datacenter(remote_id: &str) -> Option<i32> {
    let chars = remote_id.trim_end_matches('=').as_bytes();
    let head = chars.get(..HEAD_CHARS.min(chars.len()))?;
    let packed = URL_SAFE_NO_PAD.decode(head).ok()?;
    let location = unpack_zeros(&packed);
    let kind = int32_at(&location, 0)?;
    let datacenter = int32_at(&location, 4)?;
    (kind & WEB_LOCATION == 0 && DATACENTERS.contains(&datacenter)).then_some(datacenter)
}

/// Undo TDLib `zero_encode`: a zero byte is followed by how many zeros it
/// stands for.
fn unpack_zeros(packed: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut bytes = packed.iter();
    while let Some(&byte) = bytes.next() {
        if byte == 0 {
            let count = bytes.next().copied().unwrap_or(1);
            out.extend(std::iter::repeat_n(0, usize::from(count)));
        } else {
            out.push(byte);
        }
    }
    out
}

fn int32_at(bytes: &[u8], at: usize) -> Option<i32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(i32::from_le_bytes(four.try_into().ok()?))
}

/// The datacenter as AyuGram names it: "DC2, Amsterdam, NL".
pub fn datacenter_label(datacenter: i32) -> String {
    let city = match datacenter {
        1 | 3 => "Miami FL, USA",
        2 | 4 => "Amsterdam, NL",
        5 => "Singapore, SG",
        _ => return format!("DC{datacenter}"),
    };
    format!("DC{datacenter}, {city}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(bytes: &[u8]) -> String {
        let mut out = Vec::new();
        let mut zeros = 0u8;
        for &byte in bytes {
            if byte == 0 {
                zeros += 1;
                continue;
            }
            if zeros > 0 {
                out.extend([0, zeros]);
                zeros = 0;
            }
            out.push(byte);
        }
        if zeros > 0 {
            out.extend([0, zeros]);
        }
        URL_SAFE_NO_PAD.encode(out)
    }

    fn remote(kind: i32, datacenter: i32) -> String {
        let mut bytes = kind.to_le_bytes().to_vec();
        bytes.extend(datacenter.to_le_bytes());
        bytes.extend([9; 40]);
        pack(&bytes)
    }

    #[test]
    fn a_real_id_names_its_datacenter() {
        // The shape every bot API file id starts with: a sticker (type 8)
        // with a file reference, on DC 2.
        assert_eq!(datacenter(&remote(8 | (1 << 25), 2)), Some(2));
        assert_eq!(datacenter(&remote(2, 5)), Some(5));
        // "CAACAgIAAxkBAAE…": the public example prefix of a sticker's id.
        assert_eq!(datacenter("CAACAgIAAxkBAAEJxxxxxxxxxxxxxxxx"), Some(2));
    }

    #[test]
    fn anything_else_names_none() {
        for id in ["", "AA", "https://example.com/a.png", "!!!!", "not an id"] {
            assert_eq!(datacenter(id), None, "{id}");
        }
        assert_eq!(datacenter(&remote(2 | WEB_LOCATION, 2)), None);
        assert_eq!(datacenter(&remote(2, 0)), None);
        assert_eq!(datacenter(&remote(2, 77)), None);
    }
}
