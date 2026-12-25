//! Offline verification codes; the caller supplies time and authorization.
use anyhow::{Context, Result, ensure};
use ring::hmac;
use zeroize::Zeroizing;

pub struct Code {
    pub value: Zeroizing<String>,
    pub period: u32,
    pub remaining: u32,
}
impl Code {
    pub fn formatted(&self) -> String {
        if self.value.len() > 4 {
            let half = self.value.len() / 2;
            format!("{} {}", &self.value[..half], &self.value[half..])
        } else {
            self.value.to_string()
        }
    }
}

/// Accepts the source's Base32, otpauth and Steam forms without network access.
pub fn generate(seed: &str, unix_seconds: u64) -> Result<Code> {
    ensure!(seed.len() <= 16_384, "Authenticator key is too large");
    let lower = Zeroizing::new(seed.to_lowercase());
    let mut algorithm = hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY;
    let mut digits = 6;
    let mut period = 30u32;
    let steam = lower.starts_with("steam://");
    let secret = if lower.starts_with("otpauth://") {
        let url = reqwest::Url::parse(&lower)
            .map_err(|_| anyhow::anyhow!("Invalid authenticator URI"))?;
        let mut secret = None;
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "secret" => secret = Some(Zeroizing::new(value.into_owned())),
                "algorithm" => {
                    algorithm = match value.as_ref() {
                        "sha256" => hmac::HMAC_SHA256,
                        "sha512" => hmac::HMAC_SHA512,
                        _ => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
                    };
                }
                "digits" => {
                    digits = match value.parse::<u32>() {
                        Ok(0) | Err(_) => 6,
                        Ok(count) => count.min(10),
                    }
                }
                "period" => period = value.parse::<u32>().unwrap_or(30).max(1),
                _ => {}
            }
        }
        secret.context("Authenticator URI has no secret")?
    } else if steam {
        digits = 5;
        Zeroizing::new(lower[8..].to_string())
    } else {
        lower
    };
    // Match the source's filtering and discard incomplete Base32 bytes.
    let mut key = Zeroizing::new(Vec::new());
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in secret.bytes() {
        let value = match byte.to_ascii_uppercase() {
            b'A'..=b'Z' => byte.to_ascii_uppercase() - b'A',
            b'2'..=b'7' => byte - b'2' + 26,
            _ => continue,
        };
        buffer = (buffer << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            key.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    ensure!(
        !key.is_empty(),
        "Authenticator key has no complete Base32 bytes"
    );
    let signature = hmac::sign(
        &hmac::Key::new(algorithm, &key),
        &(unix_seconds / u64::from(period)).to_be_bytes(),
    );
    let hash = signature.as_ref();
    let offset = usize::from(hash[hash.len() - 1] & 15);
    let mut binary = u32::from_be_bytes(hash[offset..offset + 4].try_into()?) & 0x7fff_ffff;
    let value = if steam {
        const ALPHABET: &[u8] = b"23456789BCDFGHJKMNPQRTVWXY";
        (0..5)
            .map(|_| {
                let character = ALPHABET[binary as usize % ALPHABET.len()] as char;
                binary /= ALPHABET.len() as u32;
                character
            })
            .collect()
    } else {
        format!(
            "{:0width$}",
            u64::from(binary) % 10u64.pow(digits),
            width = digits as usize
        )
    };
    Ok(Code {
        value: Zeroizing::new(value),
        period,
        remaining: period - (unix_seconds % u64::from(period)) as u32,
    })
}
