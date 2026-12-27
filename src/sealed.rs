//! Files in an account's folder that hold text from its chats, encrypted
//! with a key derived from the account's database key.
//!
//! TDLib keeps that text in a database encrypted with the account's key.
//! What Oxiplane keeps beside it gets a key of its own from the same secret
//! (HKDF-SHA-256, then XChaCha20-Poly1305), so with a local passcode it is
//! as locked as the database is.
#![deny(clippy::indexing_slicing)]

use crate::platform::DatabaseKey;
use chacha20poly1305::aead::{AeadInOut, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rand::Rng;
use sha2::Sha256;
use zeroize::Zeroizing;

const NONCE_LEN: usize = 24;
const MAGIC_LEN: usize = 4;

/// Seals and opens one kind of file for one account.
#[derive(Clone)]
pub(crate) struct Sealer {
    key: Zeroizing<[u8; 32]>,
    magic: &'static [u8; MAGIC_LEN],
    /// What the key is for: another kind of file has another key.
    context: &'static [u8],
}

impl Sealer {
    pub(crate) fn new(
        database_key: &DatabaseKey,
        magic: &'static [u8; MAGIC_LEN],
        context: &'static [u8],
    ) -> Self {
        let mut key = Zeroizing::new([0u8; 32]);
        // 32 bytes is always a valid HKDF-SHA-256 output length.
        let _ =
            Hkdf::<Sha256>::new(None, database_key.as_bytes()).expand(context, key.as_mut_slice());
        Self {
            key,
            magic,
            context,
        }
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(<&Key>::from(&*self.key))
    }

    /// Encrypts `text` where it is, so a large one is not held twice.
    pub(crate) fn seal(&self, mut text: Vec<u8>) -> Option<Vec<u8>> {
        let mut nonce = [0u8; NONCE_LEN];
        rand::rng().fill_bytes(&mut nonce);
        self.cipher()
            .encrypt_in_place(<&XNonce>::from(&nonce), self.context, &mut text)
            .ok()?;
        text.splice(0..0, self.magic.iter().copied().chain(nonce));
        Some(text)
    }

    /// `None`: damaged, cut short, another kind of file or another key.
    pub(crate) fn open(&self, mut sealed: Vec<u8>) -> Option<Vec<u8>> {
        let rest = sealed.strip_prefix(self.magic)?;
        let nonce = XNonce::try_from(rest.get(..NONCE_LEN)?).ok()?;
        sealed.drain(..MAGIC_LEN + NONCE_LEN);
        self.cipher()
            .decrypt_in_place(&nonce, self.context, &mut sealed)
            .ok()?;
        Some(sealed)
    }
}
