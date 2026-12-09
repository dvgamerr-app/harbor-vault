use crate::vault::{Item, Kind};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ciborium::value::Value;
use p256::ecdsa::{
    Signature, SigningKey,
    signature::{Signer, Verifier},
};
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};

pub fn create(
    rp: &str,
    user: &str,
    excluded: &[Vec<u8>],
    existing: &[Item],
) -> Result<(Item, Vec<u8>)> {
    ensure!(
        !rp.is_empty() && rp.len() <= 253 && !rp.contains(['/', ':', ' ', '\\']) && rp.is_ascii(),
        "A relying party must be a domain name"
    );
    ensure!(
        !user.is_empty() && user.len() <= 64,
        "User handle must contain 1 to 64 bytes"
    );
    for i in existing
        .iter()
        .filter(|i| i.kind == Kind::Passkey && i.uri == rp)
    {
        ensure!(
            !excluded.contains(&STANDARD.decode(&i.credential_id)?),
            "An excluded credential already exists"
        );
    }
    let key = SigningKey::random(&mut OsRng);
    let point = key.verifying_key().to_encoded_point(false);
    let mut id = [0; 32];
    OsRng.fill_bytes(&mut id);
    let cose = Value::Map(vec![
        (Value::Integer(1.into()), Value::Integer(2.into())),
        (Value::Integer(3.into()), Value::Integer((-7).into())),
        (Value::Integer((-1).into()), Value::Integer(1.into())),
        (
            Value::Integer((-2).into()),
            Value::Bytes(point.x().context("Missing P-256 x coordinate")?.to_vec()),
        ),
        (
            Value::Integer((-3).into()),
            Value::Bytes(point.y().context("Missing P-256 y coordinate")?.to_vec()),
        ),
    ]);
    let mut auth = Sha256::digest(rp.as_bytes()).to_vec();
    // Local developer registration asserts presence only; OS user verification is not implemented.
    auth.push(0x41);
    auth.extend_from_slice(&0u32.to_be_bytes());
    auth.extend_from_slice(&[0; 16]);
    auth.extend_from_slice(&(id.len() as u16).to_be_bytes());
    auth.extend_from_slice(&id);
    ciborium::into_writer(&cose, &mut auth)?;
    let attestation = Value::Map(vec![
        (Value::Text("fmt".into()), Value::Text("none".into())),
        (Value::Text("authData".into()), Value::Bytes(auth)),
        (Value::Text("attStmt".into()), Value::Map(vec![])),
    ]);
    let mut bytes = vec![];
    ciborium::into_writer(&attestation, &mut bytes)?;
    let mut item = Item::new(Kind::Passkey);
    item.name = format!("{rp} · {user}");
    item.uri = rp.into();
    item.username = user.into();
    item.user_handle = STANDARD.encode(user);
    item.credential_id = STANDARD.encode(id);
    item.secret = STANDARD.encode(key.to_bytes());
    Ok((item, bytes))
}
pub fn assertion(item: &mut Item, rp: &str, client_hash: &[u8; 32]) -> Result<(Vec<u8>, Vec<u8>)> {
    ensure!(
        item.kind == Kind::Passkey && item.uri == rp && !item.trash && !item.archived,
        "Credential is not available for this relying party"
    );
    let secret = zeroize::Zeroizing::new(STANDARD.decode(&item.secret)?);
    let key = SigningKey::from_slice(&secret)?;
    let counter = if item.counter == 0 {
        0
    } else {
        item.counter
            .checked_add(1)
            .context("Credential counter exhausted")?
    };
    let mut auth = Sha256::digest(rp.as_bytes()).to_vec();
    auth.push(0x01);
    auth.extend_from_slice(&counter.to_be_bytes());
    let mut message = auth.clone();
    message.extend_from_slice(client_hash);
    let sig: Signature = key.sign(&message);
    key.verifying_key().verify(&message, &sig)?;
    item.counter = counter;
    Ok((auth, sig.to_der().as_bytes().to_vec()))
}
