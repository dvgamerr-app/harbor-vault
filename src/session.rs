use crate::agent::{fingerprint, read_string};
use anyhow::{Context, Result, bail, ensure};
use ring::signature;

/// A verified `session-bind@openssh.com` extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub session: Vec<u8>,
    /// Fingerprint of the server's host key.
    pub host: String,
    /// The agent was forwarded to this server, so later requests come from it.
    pub forwarded: bool,
}

pub fn verify(payload: &[u8]) -> Result<Binding> {
    let mut rest = payload;
    ensure!(
        read_string(&mut rest) == Some(b"session-bind@openssh.com".as_slice()),
        "Unsupported SSH extension"
    );
    let host = read_string(&mut rest).context("Missing binding host")?;
    let session = read_string(&mut rest).context("Missing binding session")?;
    ensure!(
        !session.is_empty() && session.len() <= 128,
        "Invalid session identifier"
    );
    let mut sig = read_string(&mut rest).context("Missing host signature")?;
    // RFC 4251: every nonzero boolean means true.
    let [forwarded] = *rest else {
        bail!("Invalid binding forwarding flag");
    };
    let algorithm = read_string(&mut sig).context("Missing signature algorithm")?;
    let raw = read_string(&mut sig).context("Missing signature")?;
    ensure!(sig.is_empty(), "Trailing signature data");
    let mut key = host;
    let typ = read_string(&mut key).context("Missing host algorithm")?;
    match typ {
        b"ssh-ed25519" => {
            ensure!(algorithm == typ, "Host algorithm mismatch");
            let public = read_string(&mut key).context("Missing Ed25519 public key")?;
            signature::UnparsedPublicKey::new(&signature::ED25519, public)
                .verify(session, raw)
                .map_err(|_| anyhow::anyhow!("Invalid host binding signature"))?;
        }
        b"ssh-rsa" => {
            let e = positive(read_string(&mut key).context("Missing RSA exponent")?)?;
            let n = positive(read_string(&mut key).context("Missing RSA modulus")?)?;
            let alg = match algorithm {
                b"rsa-sha2-256" => &signature::RSA_PKCS1_2048_8192_SHA256,
                b"rsa-sha2-512" => &signature::RSA_PKCS1_2048_8192_SHA512,
                _ => bail!("Unsupported RSA host signature"),
            };
            signature::RsaPublicKeyComponents { n, e }
                .verify(alg, session, raw)
                .map_err(|_| anyhow::anyhow!("Invalid RSA host binding signature"))?;
        }
        b"ecdsa-sha2-nistp256" | b"ecdsa-sha2-nistp384" => {
            ensure!(algorithm == typ, "Host algorithm mismatch");
            let curve = read_string(&mut key).context("Missing ECDSA curve")?;
            let point = read_string(&mut key).context("Missing ECDSA point")?;
            let (size, alg) = if typ == b"ecdsa-sha2-nistp256" {
                ensure!(curve == b"nistp256", "Curve mismatch");
                (32, &signature::ECDSA_P256_SHA256_FIXED)
            } else {
                ensure!(curve == b"nistp384", "Curve mismatch");
                (48, &signature::ECDSA_P384_SHA384_FIXED)
            };
            let mut pair = raw;
            let r = positive(read_string(&mut pair).context("Missing ECDSA r")?)?;
            let s = positive(read_string(&mut pair).context("Missing ECDSA s")?)?;
            ensure!(
                pair.is_empty() && r.len() <= size && s.len() <= size,
                "Invalid ECDSA signature"
            );
            let mut fixed = vec![0; size * 2];
            fixed[size - r.len()..size].copy_from_slice(r);
            fixed[2 * size - s.len()..].copy_from_slice(s);
            signature::UnparsedPublicKey::new(alg, point)
                .verify(session, &fixed)
                .map_err(|_| anyhow::anyhow!("Invalid ECDSA host binding signature"))?;
        }
        b"ecdsa-sha2-nistp521" => {
            // ring has no P-521, so ssh-key verifies this one.
            ensure!(algorithm == typ, "Host algorithm mismatch");
            let public = ssh_key::PublicKey::from_bytes(host).context("Invalid ECDSA host key")?;
            let signature = ssh_key::Signature::new(public.algorithm(), raw.to_vec())
                .context("Invalid ECDSA signature")?;
            rsa::signature::Verifier::verify(public.key_data(), session, &signature)
                .map_err(|_| anyhow::anyhow!("Invalid ECDSA host binding signature"))?;
            key = &[];
        }
        _ => bail!("Unsupported host key or host certificate"),
    }
    ensure!(key.is_empty(), "Trailing host key data");
    Ok(Binding {
        session: session.to_vec(),
        host: fingerprint(host),
        forwarded: forwarded != 0,
    })
}
fn positive(bytes: &[u8]) -> Result<&[u8]> {
    ensure!(
        !bytes.is_empty() && bytes[0] & 128 == 0,
        "Invalid positive SSH integer"
    );
    Ok(bytes.strip_prefix(&[0]).unwrap_or(bytes))
}
