//! One way into a box: a password (or a printed code) seals a private key, and the
//! private key opens the box key. Rotating the box key only reseals it to the public
//! half of every slot, so the other passwords keep working.

use super::header::{validate_kdf, KdfHeader};
use crate::vault::codec;
use crate::vault::crypto::{self, KdfParams, Key};
use crate::vault::Failure;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

/// How many access slots a box can carry, printed recovery codes included.
pub const MAX_SLOTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Password,
    Recovery,
}

impl Kind {
    fn tag(self) -> &'static str {
        match self {
            Kind::Password => "password",
            Kind::Recovery => "recovery",
        }
    }
}

/// One access slot in the box header. Everything here is public except the two
/// sealed values: the private key under the password, and the box key under the
/// public key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub id: String,
    pub kind: Kind,
    pub kdf: KdfHeader,
    /// base64 X25519 public key
    pub public: String,
    /// base64 ephemeral public key that sealed the box key
    pub ephemeral: String,
    /// base64 nonce of the sealed box key
    pub key_nonce: String,
    /// base64 box key encrypted to `public`
    pub key: String,
    /// base64 nonce of the sealed private key
    pub secret_nonce: String,
    /// base64 private key encrypted under the password-derived key
    pub secret: String,
}

impl Access {
    pub fn is_password(&self) -> bool {
        self.kind == Kind::Password
    }

    pub fn is_recovery(&self) -> bool {
        self.kind == Kind::Recovery
    }

    fn fresh_kdf() -> KdfHeader {
        let params = KdfParams::default();
        KdfHeader {
            algorithm: "argon2id".to_owned(),
            m_cost: params.m_cost,
            t_cost: params.t_cost,
            p_cost: params.p_cost,
            salt: codec::encode(&crypto::random_bytes::<{ crypto::SALT_LEN }>()),
        }
    }

    fn new_id() -> String {
        crypto::digest(&crypto::random_bytes::<16>())
    }

    pub fn from_secret(
        kind: Kind,
        secret: &[u8],
        box_key: &Key,
        box_id: &str,
    ) -> Result<Self, String> {
        Self::from_secret_with_id(kind, Self::new_id(), secret, box_key, box_id)
    }

    pub(super) fn from_secret_with_id(
        kind: Kind,
        id: String,
        secret: &[u8],
        box_key: &Key,
        box_id: &str,
    ) -> Result<Self, String> {
        let kdf = Self::fresh_kdf();
        let salt = codec::decode(&kdf.salt)?;
        let params = KdfParams {
            m_cost: kdf.m_cost,
            t_cost: kdf.t_cost,
            p_cost: kdf.p_cost,
        };
        let kek = crypto::derive_key(secret, &salt, &params)?;
        Self::sealed_with_id(kind, id, kdf, &kek, box_key, box_id)
    }

    /// Seal a slot whose wrapping key is already derived: a legacy box becomes a v7
    /// slot under the key its old KDF produced.
    pub(super) fn from_kek(
        kind: Kind,
        kdf: KdfHeader,
        kek: &Key,
        box_key: &Key,
        box_id: &str,
    ) -> Result<Self, String> {
        Self::sealed_with_id(kind, Self::new_id(), kdf, kek, box_key, box_id)
    }

    fn sealed_with_id(
        kind: Kind,
        id: String,
        kdf: KdfHeader,
        kek: &Key,
        box_key: &Key,
        box_id: &str,
    ) -> Result<Self, String> {
        validate_kdf(&kdf)?;
        let seed = Zeroizing::new(crypto::random_bytes::<32>());
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(seed.as_slice());
        let private = StaticSecret::from(bytes);
        let public = PublicKey::from(&private).to_bytes();
        let public_text = codec::display(&public).to_string();
        let mut wrapped_private = Zeroizing::new(seed.to_vec());
        let nonce = crypto::encrypt_in_place(
            &mut wrapped_private,
            kek,
            &secret_aad(box_id, &id, kind, &public_text, &kdf.salt),
        )?;
        let mut slot = Self {
            id,
            kind,
            kdf,
            public: public_text,
            ephemeral: String::new(),
            key_nonce: String::new(),
            key: String::new(),
            secret_nonce: codec::display(&nonce).to_string(),
            secret: codec::display(wrapped_private.as_slice()).to_string(),
        };
        slot.seal_box(box_key, box_id, &public)?;
        Ok(slot)
    }

    fn seal_box(&mut self, box_key: &Key, box_id: &str, public: &[u8; 32]) -> Result<(), String> {
        let seed = Zeroizing::new(crypto::random_bytes::<32>());
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(seed.as_slice());
        let ephemeral = StaticSecret::from(bytes);
        let ephemeral_public = PublicKey::from(&ephemeral).to_bytes();
        let shared = ephemeral.diffie_hellman(&PublicKey::from(*public));
        let key = exchange(shared.as_bytes(), &ephemeral_public, public);
        let ephemeral_text = codec::display(&ephemeral_public).to_string();
        let mut wrapped = Zeroizing::new(box_key.to_vec());
        let nonce = crypto::encrypt_in_place(
            &mut wrapped,
            &key,
            &key_aad(box_id, &self.id, &ephemeral_text, &self.public),
        )?;
        self.ephemeral = ephemeral_text;
        self.key_nonce = codec::display(&nonce).to_string();
        self.key = codec::display(wrapped.as_slice()).to_string();
        Ok(())
    }

    /// Seal the same slot to a new box key: the password and its sealed private key
    /// stay exactly where they are.
    pub fn reseal(&mut self, box_key: &Key, box_id: &str) -> Result<(), String> {
        let public = decode_array(&self.public)?;
        self.seal_box(box_key, box_id, &public)
    }

    /// Derive the wrapping key from `secret`, open the private key and then the box key.
    pub fn open(&self, secret: &[u8], box_id: &str) -> Result<Key, String> {
        let salt = codec::decode(&self.kdf.salt)?;
        let params = KdfParams {
            m_cost: self.kdf.m_cost,
            t_cost: self.kdf.t_cost,
            p_cost: self.kdf.p_cost,
        };
        let kek = crypto::derive_key(secret, &salt, &params)?;
        let nonce = codec::decode(&self.secret_nonce)?;
        let wrapped = codec::decode(&self.secret)?;
        let private = Zeroizing::new(crypto::decrypt(
            &nonce,
            &wrapped,
            &kek,
            &secret_aad(box_id, &self.id, self.kind, &self.public, &self.kdf.salt),
        )?);
        let mut seed = [0u8; 32];
        seed.copy_from_slice(private.as_slice());
        let private = StaticSecret::from(seed);
        let public = decode_array(&self.public)?;
        if PublicKey::from(&private).to_bytes() != public {
            return Err(Failure::Wrong.to_string());
        }
        let ephemeral = decode_array(&self.ephemeral)?;
        let shared = private.diffie_hellman(&PublicKey::from(ephemeral));
        let key = exchange(shared.as_bytes(), &ephemeral, &public);
        let nonce = codec::decode(&self.key_nonce)?;
        let wrapped = codec::decode(&self.key)?;
        let plain = crypto::decrypt(
            &nonce,
            &wrapped,
            &key,
            &key_aad(box_id, &self.id, &self.ephemeral, &self.public),
        )?;
        let key: [u8; crypto::KEY_LEN] = plain
            .as_slice()
            .try_into()
            .map_err(|_| Failure::Wrong.to_string())?;
        Ok(Zeroizing::new(key))
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        validate_kdf(&self.kdf)?;
        let salt = codec::decode(&self.kdf.salt)?;
        if salt.len() != crypto::SALT_LEN {
            return Err("Corrupt box: access salt has the wrong length".to_owned());
        }
        for (name, text, len) in [
            ("public key", &self.public, 32),
            ("ephemeral key", &self.ephemeral, 32),
            ("key nonce", &self.key_nonce, crypto::NONCE_LEN),
            ("secret nonce", &self.secret_nonce, crypto::NONCE_LEN),
            ("sealed key", &self.key, crypto::KEY_LEN + 16),
            ("sealed secret", &self.secret, crypto::KEY_LEN + 16),
        ] {
            let bytes = codec::decode(text).map_err(|_| format!("Corrupt box: bad {name}"))?;
            if bytes.len() != len {
                return Err(format!("Corrupt box: {name} has the wrong length"));
            }
        }
        Ok(())
    }
}

fn decode_array(text: &str) -> Result<[u8; 32], String> {
    codec::decode(text)?
        .try_into()
        .map_err(|_| Failure::Wrong.to_string())
}

fn secret_aad(box_id: &str, id: &str, kind: Kind, public: &str, salt: &str) -> Vec<u8> {
    format!(
        "pandora7-secret|{box_id}|{id}|{}|{public}|{salt}",
        kind.tag()
    )
    .into_bytes()
}

fn key_aad(box_id: &str, id: &str, ephemeral: &str, public: &str) -> Vec<u8> {
    format!("pandora7-key|{box_id}|{id}|{ephemeral}|{public}").into_bytes()
}

fn exchange(shared: &[u8; 32], ephemeral: &[u8], recipient: &[u8]) -> Key {
    let mut hasher = Sha256::new();
    hasher.update(shared);
    hasher.update(ephemeral);
    hasher.update(recipient);
    hasher.update(b"pandora-access");
    Zeroizing::new(hasher.finalize().into())
}
