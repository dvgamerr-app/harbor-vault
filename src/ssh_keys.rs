//! SSH private key parsing, import and signing for the key types Bitwarden accepts:
//! Ed25519, RSA and ECDSA P-256/P-384/P-521.

use crate::agent::put_string;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use pkcs8::{DecodePrivateKey, ObjectIdentifier, PrivateKeyInfo, SecretDocument};
use rsa::{
    BigUint,
    signature::{RandomizedSigner, SignatureEncoding, Signer},
    traits::PublicKeyParts,
};
use sha2::{Sha256, Sha512};
use ssh_key::{
    LineEnding, PrivateKey,
    private::{EcdsaKeypair, Ed25519Keypair, KeypairData, RsaKeypair},
};
use zeroize::Zeroizing;

/// SSH agent sign flags selecting the SHA-2 hash of an RSA signature.
pub const RSA_SHA2_256: u32 = 2;
pub const RSA_SHA2_512: u32 = 4;

const ED25519: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.112");
const RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
const EC: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
const UNSUPPORTED: &str = "Use an Ed25519, RSA or ECDSA (P-256, P-384, P-521) private key";

/// Errors a caller can answer by prompting for a passphrase; find them with `downcast_ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassphraseError {
    Required,
    Wrong,
}

impl std::fmt::Display for PassphraseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Required => "This SSH key needs its passphrase; import it to unlock it",
            Self::Wrong => "Wrong SSH key passphrase",
        })
    }
}

impl std::error::Error for PassphraseError {}

/// Converts an OpenSSH or PKCS#8 PEM private key, encrypted or not, to the unencrypted OpenSSH
/// form stored in the vault.
///
/// # Errors
/// Returns [`PassphraseError`] when a passphrase is missing or wrong, and an error for malformed
/// input and unsupported key types or formats.
pub fn import(text: &str, passphrase: Option<&str>) -> Result<Zeroizing<String>> {
    let text = text.trim();
    let passphrase = passphrase.filter(|value| !value.is_empty());
    let key = if text.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----") {
        let key = PrivateKey::from_openssh(text).context("Invalid OpenSSH private key")?;
        if key.is_encrypted() {
            match key.decrypt(passphrase.ok_or(PassphraseError::Required)?) {
                Ok(key) => key,
                Err(ssh_key::Error::Crypto) => return Err(PassphraseError::Wrong.into()),
                Err(error) => return Err(error).context("Cannot decrypt SSH key"),
            }
        } else {
            key
        }
    } else {
        from_pkcs8(text, passphrase)?
    };
    check(&key)?;
    Ok(key.to_openssh(LineEnding::LF)?)
}

fn from_pkcs8(text: &str, passphrase: Option<&str>) -> Result<PrivateKey> {
    let (label, mut document) = SecretDocument::from_pem(text)
        .map_err(|_| anyhow::anyhow!("Invalid private key PEM. {UNSUPPORTED}"))?;
    match label {
        "PRIVATE KEY" => {}
        "ENCRYPTED PRIVATE KEY" => {
            let passphrase = passphrase.ok_or(PassphraseError::Required)?;
            let encrypted = pkcs8::EncryptedPrivateKeyInfo::try_from(document.as_bytes())
                .context("Invalid encrypted PKCS#8 key")?;
            document = match encrypted.decrypt(passphrase) {
                Ok(document) => document,
                // A wrong passphrase can also survive unpadding and leave invalid DER.
                Err(
                    pkcs8::Error::EncryptedPrivateKey(
                        pkcs8::pkcs5::Error::DecryptFailed | pkcs8::pkcs5::Error::EncryptFailed,
                    )
                    | pkcs8::Error::Asn1(_),
                ) => return Err(PassphraseError::Wrong.into()),
                Err(error) => return Err(error).context("Unsupported PKCS#8 encryption"),
            };
        }
        _ => bail!("Unsupported private key format. {UNSUPPORTED}"),
    }
    let der = document.as_bytes();
    let info = PrivateKeyInfo::try_from(der).context("Invalid PKCS#8 key")?;
    let data = if info.algorithm.oid == ED25519 {
        let seed: &[u8; 32] = info
            .private_key
            .strip_prefix(&[4, 32])
            .and_then(|seed| seed.try_into().ok())
            .context("Invalid Ed25519 key")?;
        KeypairData::from(Ed25519Keypair::from_seed(seed))
    } else if info.algorithm.oid == RSA {
        let key = rsa::RsaPrivateKey::from_pkcs8_der(der).context("Invalid RSA key")?;
        KeypairData::from(RsaKeypair::try_from(key)?)
    } else if info.algorithm.oid == EC {
        KeypairData::from(if let Ok(key) = p256::SecretKey::from_pkcs8_der(der) {
            EcdsaKeypair::NistP256 {
                public: key.public_key().to_encoded_point(false),
                private: key.into(),
            }
        } else if let Ok(key) = p384::SecretKey::from_pkcs8_der(der) {
            EcdsaKeypair::NistP384 {
                public: key.public_key().to_encoded_point(false),
                private: key.into(),
            }
        } else {
            let key = p521::SecretKey::from_pkcs8_der(der).context(UNSUPPORTED)?;
            EcdsaKeypair::NistP521 {
                public: key.public_key().to_encoded_point(false),
                private: key.into(),
            }
        })
    } else {
        bail!(UNSUPPORTED)
    };
    Ok(PrivateKey::new(data, "")?)
}

/// Parses a stored secret: an unencrypted OpenSSH key, or `ed25519:` and a base64 seed.
///
/// # Errors
/// Returns an error for malformed, encrypted, inconsistent or unsupported keys.
pub fn parse(secret: &str) -> Result<PrivateKey> {
    if let Some(seed) = secret.strip_prefix("ed25519:") {
        let bytes = Zeroizing::new(STANDARD.decode(seed.trim())?);
        let seed: &[u8; 32] = bytes
            .as_slice()
            .try_into()
            .context("Invalid Ed25519 seed")?;
        return Ok(PrivateKey::new(Ed25519Keypair::from_seed(seed).into(), "")?);
    }
    ensure!(
        secret.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"),
        "Use an OpenSSH private key, or generate a key here"
    );
    let key = PrivateKey::from_openssh(secret).context("Invalid OpenSSH private key")?;
    if key.is_encrypted() {
        return Err(PassphraseError::Required.into());
    }
    check(&key)?;
    Ok(key)
}

/// Rejects unsupported types and private halves that do not match the public key.
fn check(key: &PrivateKey) -> Result<()> {
    let consistent = match key.key_data() {
        KeypairData::Ed25519(pair) => {
            Ed25519Keypair::from_seed(&pair.private.to_bytes()).public == pair.public
        }
        KeypairData::Rsa(pair) => {
            rsa_private(pair)?;
            true
        }
        KeypairData::Ecdsa(EcdsaKeypair::NistP256 { public, private }) => {
            p256::SecretKey::from_slice(private.as_slice())?
                .public_key()
                .to_encoded_point(false)
                == *public
        }
        KeypairData::Ecdsa(EcdsaKeypair::NistP384 { public, private }) => {
            p384::SecretKey::from_slice(private.as_slice())?
                .public_key()
                .to_encoded_point(false)
                == *public
        }
        KeypairData::Ecdsa(EcdsaKeypair::NistP521 { public, private }) => {
            p521::SecretKey::from_slice(private.as_slice())?
                .public_key()
                .to_encoded_point(false)
                == *public
        }
        _ => bail!(UNSUPPORTED),
    };
    ensure!(consistent, "Public key does not match private key");
    Ok(())
}

/// ssh-key 0.6.7 passes `p` twice when converting RSA keys, so build the key here.
fn rsa_private(pair: &RsaKeypair) -> Result<rsa::RsaPrivateKey> {
    let key = rsa::RsaPrivateKey::from_components(
        BigUint::try_from(&pair.public.n)?,
        BigUint::try_from(&pair.public.e)?,
        BigUint::try_from(&pair.private.d)?,
        vec![
            BigUint::try_from(&pair.private.p)?,
            BigUint::try_from(&pair.private.q)?,
        ],
    )
    .context("Invalid RSA key")?;
    ensure!(key.size() >= 256, "RSA keys need 2048 bits or more");
    Ok(key)
}

/// Signs `message` and returns the SSH wire signature. RSA needs one of the SHA-2 flags; SHA-1
/// `ssh-rsa` signatures are never produced.
///
/// # Errors
/// Returns an error for flags that do not fit the key type, or when signing fails.
pub fn sign(key: &PrivateKey, message: &[u8], flags: u32) -> Result<Vec<u8>> {
    let mut wire = vec![];
    if let KeypairData::Rsa(pair) = key.key_data() {
        let private = rsa_private(pair)?;
        // The randomized signer blinds the private key operation.
        let mut rng = rand::rngs::OsRng;
        let (algorithm, signature) = match flags {
            RSA_SHA2_256 => (
                "rsa-sha2-256",
                rsa::pkcs1v15::SigningKey::<Sha256>::new(private)
                    .try_sign_with_rng(&mut rng, message)?
                    .to_bytes(),
            ),
            RSA_SHA2_512 => (
                "rsa-sha2-512",
                rsa::pkcs1v15::SigningKey::<Sha512>::new(private)
                    .try_sign_with_rng(&mut rng, message)?
                    .to_bytes(),
            ),
            _ => bail!("SHA-1 RSA signatures are not allowed"),
        };
        put_string(&mut wire, algorithm.as_bytes());
        put_string(&mut wire, &signature);
    } else {
        ensure!(flags == 0, "Unsupported signing flags");
        let signature: ssh_key::Signature = Signer::try_sign(key, message)?;
        put_string(&mut wire, signature.algorithm().as_str().as_bytes());
        put_string(&mut wire, signature.as_bytes());
    }
    Ok(wire)
}
