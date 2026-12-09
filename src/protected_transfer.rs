//! Bitwarden password-protected JSON envelopes, separate from the native vault format.
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::{RngCore, rngs::OsRng};
use ring::pbkdf2;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::num::NonZeroU32;
use zeroize::Zeroizing;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    encrypted: bool,
    password_protected: bool,
    salt: String,
    kdf_type: u32,
    kdf_iterations: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    kdf_memory: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kdf_parallelism: Option<u32>,
    #[serde(rename = "encKeyValidation_DO_NOT_EDIT")]
    validation: String,
    data: String,
}

fn key(envelope: &Envelope, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(
        !envelope.salt.is_empty() && envelope.salt.len() <= 1024,
        "Invalid export salt"
    );
    let mut material = Zeroizing::new([0; 32]);
    match envelope.kdf_type {
        0 => {
            ensure!(
                (5000..=2_000_000).contains(&envelope.kdf_iterations),
                "Unsupported export PBKDF2 settings"
            );
            pbkdf2::derive(
                pbkdf2::PBKDF2_HMAC_SHA256,
                NonZeroU32::new(envelope.kdf_iterations).expect("Validated iteration count"),
                envelope.salt.as_bytes(),
                password.as_bytes(),
                &mut *material,
            );
        }
        1 => {
            let memory = envelope
                .kdf_memory
                .ok_or_else(|| anyhow::anyhow!("Missing export Argon2 memory"))?;
            let parallelism = envelope
                .kdf_parallelism
                .ok_or_else(|| anyhow::anyhow!("Missing export Argon2 parallelism"))?;
            ensure!(
                (2..=10).contains(&envelope.kdf_iterations)
                    && (16..=1024).contains(&memory)
                    && (1..=16).contains(&parallelism),
                "Unsupported export Argon2 settings"
            );
            let params = argon2::Params::new(
                memory * 1024,
                envelope.kdf_iterations,
                parallelism,
                Some(32),
            )
            .map_err(|_| anyhow::anyhow!("Invalid export Argon2 settings"))?;
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
                .hash_password_into(
                    password.as_bytes(),
                    &Sha256::digest(envelope.salt.as_bytes()),
                    &mut *material,
                )
                .map_err(|_| anyhow::anyhow!("Export key derivation failed"))?;
        }
        _ => anyhow::bail!("Unsupported export KDF type"),
    }
    Ok(crate::server::stretch(&*material))
}

/// Encrypts caller-owned plaintext using the local vault's PBKDF2 export defaults.
pub fn protect(plain: &[u8], password: &str) -> Result<Zeroizing<Vec<u8>>> {
    protect_for_account(
        plain,
        password,
        &serde_json::json!({"kdf":0,"kdfIterations":600_000}),
    )
}

pub(crate) fn protect_for_account(
    plain: &[u8],
    password: &str,
    settings: &serde_json::Value,
) -> Result<Zeroizing<Vec<u8>>> {
    let integer = |name: &str| -> Result<u32> {
        settings[name]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| anyhow::anyhow!("Invalid account export KDF settings"))
    };
    let kdf = integer("kdf")?;
    ensure!(!password.is_empty(), "Enter a file password");
    ensure!(
        plain.len() <= crate::vault_transfer::MAX_BYTES,
        "Export exceeds the supported size"
    );
    let mut salt = [0; 16];
    OsRng.fill_bytes(&mut salt);
    let mut envelope = Envelope {
        encrypted: true,
        password_protected: true,
        salt: STANDARD.encode(salt),
        kdf_type: kdf,
        kdf_iterations: integer("kdfIterations")?,
        kdf_memory: if kdf == 1 {
            Some(integer("kdfMemory")?)
        } else {
            None
        },
        kdf_parallelism: if kdf == 1 {
            Some(integer("kdfParallelism")?)
        } else {
            None
        },
        validation: String::new(),
        data: String::new(),
    };
    let key = key(&envelope, password)?;
    let mut id = [0; 16];
    OsRng.fill_bytes(&mut id);
    id[6] = (id[6] & 0x0f) | 0x40;
    id[8] = (id[8] & 0x3f) | 0x80;
    let validation = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        id[0],
        id[1],
        id[2],
        id[3],
        id[4],
        id[5],
        id[6],
        id[7],
        id[8],
        id[9],
        id[10],
        id[11],
        id[12],
        id[13],
        id[14],
        id[15]
    );
    envelope.validation = crate::server::encrypt(validation.as_bytes(), &key)?;
    envelope.data = crate::server::encrypt(plain, &key)?;
    let bytes = Zeroizing::new(serde_json::to_vec_pretty(&envelope)?);
    ensure!(
        bytes.len() <= crate::vault_transfer::MAX_BYTES,
        "Protected export exceeds 32 MiB"
    );
    Ok(bytes)
}

/// Authenticates both validation and payload with bounded source KDF settings.
pub fn unprotect(bytes: &[u8], password: &str) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(
        bytes.len() <= crate::vault_transfer::MAX_BYTES,
        "Import exceeds the supported size"
    );
    let envelope: Envelope = serde_json::from_slice(bytes)
        .map_err(|_| anyhow::anyhow!("Invalid password-protected JSON envelope"))?;
    ensure!(
        envelope.encrypted
            && envelope.password_protected
            && !envelope.validation.is_empty()
            && !envelope.data.is_empty(),
        "Choose a password-protected Bitwarden JSON export"
    );
    ensure!(
        !password.trim_matches(crate::search::whitespace).is_empty(),
        "Enter a file password"
    );
    let key = key(&envelope, password)?;
    let invalid =
        || anyhow::anyhow!("Invalid file password or corrupted password-protected export");
    let validation = crate::server::decrypt(&envelope.validation, &key).map_err(|_| invalid())?;
    std::str::from_utf8(&validation).map_err(|_| invalid())?;
    let plain = crate::server::decrypt(&envelope.data, &key).map_err(|_| invalid())?;
    ensure!(
        plain.len() <= crate::vault_transfer::MAX_BYTES,
        "Decrypted import exceeds the supported size"
    );
    Ok(plain)
}
