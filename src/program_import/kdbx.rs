//! KeePass databases, format 3.1 and 4.
use super::*;
use aes::cipher::{BlockEncrypt, KeyInit, KeyIvInit, StreamCipher, block_padding::Pkcs7};
use base64::Engine;
use ring::{digest, hmac};
use std::{collections::HashMap, io::Read};

const LIMIT: u64 = 256 * 1024 * 1024;
const WRONG: &str = "The password or key file is not correct, or the file is damaged";

type Bytes = Zeroizing<Vec<u8>>;

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self
            .0
            .split_at_checked(length)
            .context("The KeePass database is damaged")?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("Taken length"))
    }

    fn length(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.array()?) as usize)
    }
}

fn sha256(parts: &[&[u8]]) -> Zeroizing<[u8; 32]> {
    let mut context = digest::Context::new(&digest::SHA256);
    parts.iter().for_each(|part| context.update(part));
    Zeroizing::new(context.finish().as_ref().try_into().expect("SHA-256 size"))
}

fn sha512(parts: &[&[u8]]) -> Zeroizing<[u8; 64]> {
    let mut context = digest::Context::new(&digest::SHA512);
    parts.iter().for_each(|part| context.update(part));
    Zeroizing::new(context.finish().as_ref().try_into().expect("SHA-512 size"))
}

fn number(value: &[u8]) -> Result<u64> {
    ensure!(value.len() <= 8, "The KeePass database is damaged");
    let mut bytes = [0; 8];
    bytes[..value.len()].copy_from_slice(value);
    Ok(u64::from_le_bytes(bytes))
}

pub(super) fn read(source: &Source) -> Result<Import> {
    let file = source.key_file.map(key_file).transpose()?;
    let password = sha256(&[source.password.as_bytes()]);
    let xml = match &file {
        None => decrypt(source, &sha256(&[&*password])),
        // Without a password the key file alone locks the database, or an empty password does too.
        Some(file) if source.password.is_empty() => match decrypt(source, &sha256(&[&**file])) {
            Err(error) if error.to_string() == WRONG => {
                decrypt(source, &sha256(&[&*password, &**file]))
            }
            result => result,
        },
        Some(file) => decrypt(source, &sha256(&[&*password, &**file])),
    }?;
    let text = std::str::from_utf8(&xml.text)
        .map_err(|_| anyhow::anyhow!("The KeePass database is damaged"))?;
    let document = xml::parse(text)?;
    let mut stream = xml.stream;
    // The stream runs through every protected value in the order of the file.
    let mut protected = HashMap::new();
    for node in document.descendants().filter(|node| {
        node.attribute("Protected")
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    }) {
        let mut value = Zeroizing::new(
            base64::engine::general_purpose::STANDARD
                .decode(node.text().unwrap_or("").trim())
                .context("The KeePass database is damaged")?,
        );
        stream.apply_keystream(&mut value);
        // Attached files can be protected too, but are not imported.
        if node.has_tag_name("Value") {
            let value = String::from_utf8(std::mem::take(&mut *value))
                .map_err(|_| anyhow::anyhow!("The KeePass database is damaged"))?;
            protected.insert(node.id(), Zeroizing::new(value));
        }
    }
    xml::keepass(&document, &protected)
}

struct Decrypted {
    text: Bytes,
    stream: Box<dyn StreamCipher>,
}

fn decrypt(source: &Source, composite: &[u8; 32]) -> Result<Decrypted> {
    let mut reader = Reader(source.bytes);
    ensure!(
        source
            .bytes
            .starts_with(&[0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5]),
        "This file is not a valid KeePass database (.kdbx)"
    );
    reader.take(8)?;
    let version = u32::from_le_bytes(reader.array()?) >> 16;
    ensure!(
        matches!(version, 3 | 4),
        "This version of the KeePass format is not supported"
    );
    let mut fields: HashMap<u8, &[u8]> = HashMap::new();
    loop {
        let [id] = reader.array()?;
        let length = if version == 4 {
            reader.length()?
        } else {
            u16::from_le_bytes(reader.array()?).into()
        };
        let value = reader.take(length)?;
        if id == 0 {
            break;
        }
        fields.insert(id, value);
    }
    let header = &source.bytes[..source.bytes.len() - reader.0.len()];
    let field = |id: u8| {
        fields
            .get(&id)
            .copied()
            .context("The KeePass database is damaged")
    };
    let transformed = if version == 4 {
        derive(composite, field(11)?)?
    } else {
        aes_kdf(composite, field(5)?, number(field(6)?)?)?
    };
    let seed = field(4)?;
    let key = sha256(&[seed, &*transformed]);
    let mut inner_stream = fields.get(&10).map_or(Ok(0), |id| number(id))?;
    let mut stream_key = Zeroizing::new(fields.get(&8).map_or(Vec::new(), |key| key.to_vec()));
    let body = if version == 4 {
        let base = sha512(&[seed, &*transformed, &[1]]);
        let check = |index: u64, parts: &[&[u8]], tag: &[u8]| {
            let key = sha512(&[&index.to_le_bytes(), &*base]);
            let key = hmac::Key::new(hmac::HMAC_SHA256, &*key);
            let message = Zeroizing::new(parts.concat());
            hmac::verify(&key, &message, tag).map_err(|_| anyhow::anyhow!(WRONG))
        };
        ensure!(
            reader.take(32)? == digest::digest(&digest::SHA256, header).as_ref(),
            "The KeePass database is damaged"
        );
        check(u64::MAX, &[header], reader.take(32)?)?;
        let mut body = Vec::new();
        for index in 0u64.. {
            let tag = reader.take(32)?;
            let size = reader.array::<4>()?;
            let block = reader.take(u32::from_le_bytes(size) as usize)?;
            check(index, &[&index.to_le_bytes(), &size, block], tag)?;
            if block.is_empty() {
                break;
            }
            body.extend_from_slice(block);
        }
        outer(&body, field(2)?, &key, field(7)?)?
    } else {
        let plain = outer(reader.0, field(2)?, &key, field(7)?)?;
        let mut blocks = Reader(&plain);
        ensure!(blocks.take(32).ok() == Some(field(9)?), WRONG);
        let mut body = Zeroizing::new(Vec::with_capacity(plain.len()));
        loop {
            blocks.take(4)?;
            let hash = blocks.take(32)?;
            let length = blocks.length()?;
            if length == 0 {
                break;
            }
            let block = blocks.take(length)?;
            ensure!(
                sha256(&[block])[..] == *hash,
                "The KeePass database is damaged"
            );
            body.extend_from_slice(block);
        }
        body
    };
    let body = if number(field(3)?)? == 1 {
        let mut plain = Zeroizing::new(Vec::new());
        flate2::read::GzDecoder::new(body.as_slice())
            .take(LIMIT + 1)
            .read_to_end(&mut plain)
            .context("The KeePass database is damaged")?;
        ensure!(
            plain.len() as u64 <= LIMIT,
            "This KeePass database is too large to import"
        );
        plain
    } else {
        body
    };
    let mut content = Reader(&body);
    if version == 4 {
        loop {
            let [id] = content.array()?;
            let length = content.length()?;
            let value = content.take(length)?;
            match id {
                0 => break,
                1 => inner_stream = number(value)?,
                2 => stream_key = Zeroizing::new(value.to_vec()),
                // Attached files are not imported, as in Bitwarden.
                _ => {}
            }
        }
    }
    let stream: Box<dyn StreamCipher> = match inner_stream {
        2 => Box::new(
            salsa20::Salsa20::new_from_slices(
                &*sha256(&[&stream_key]),
                &[0xe8, 0x30, 0x09, 0x4b, 0x97, 0x20, 0x5d, 0x2a],
            )
            .expect("Salsa20 key size"),
        ),
        3 => {
            let key = sha512(&[&stream_key]);
            Box::new(
                chacha20::ChaCha20::new_from_slices(&key[..32], &key[32..44])
                    .expect("ChaCha20 key size"),
            )
        }
        _ => anyhow::bail!("The encryption of this KeePass database is not supported"),
    };
    Ok(Decrypted {
        text: Zeroizing::new(content.0.to_vec()),
        stream,
    })
}

fn outer(body: &[u8], cipher: &[u8], key: &[u8; 32], iv: &[u8]) -> Result<Bytes> {
    use aes::cipher::BlockDecryptMut;
    const AES: [u8; 16] = [
        0x31, 0xc1, 0xf2, 0xe6, 0xbf, 0x71, 0x43, 0x50, 0xbe, 0x58, 0x05, 0x21, 0x6a, 0xfc, 0x5a,
        0xff,
    ];
    const CHACHA20: [u8; 16] = [
        0xd6, 0x03, 0x8a, 0x2b, 0x8b, 0x6f, 0x4c, 0xb5, 0xa5, 0x24, 0x33, 0x9a, 0x31, 0xdb, 0xb5,
        0x9a,
    ];
    const TWOFISH: [u8; 16] = [
        0xad, 0x68, 0xf2, 0x9f, 0x57, 0x6f, 0x4b, 0xb9, 0xa3, 0x6a, 0xd4, 0x7a, 0xf9, 0x65, 0x34,
        0x6c,
    ];
    if cipher == AES {
        let plain = cbc::Decryptor::<aes::Aes256>::new_from_slices(key, iv)
            .context("The KeePass database is damaged")?
            .decrypt_padded_vec_mut::<Pkcs7>(body)
            .map_err(|_| anyhow::anyhow!(WRONG))?;
        Ok(Zeroizing::new(plain))
    } else if cipher == TWOFISH {
        let plain = cbc::Decryptor::<twofish::Twofish>::new_from_slices(key, iv)
            .context("The KeePass database is damaged")?
            .decrypt_padded_vec_mut::<Pkcs7>(body)
            .map_err(|_| anyhow::anyhow!(WRONG))?;
        Ok(Zeroizing::new(plain))
    } else if cipher == CHACHA20 {
        let mut plain = Zeroizing::new(body.to_vec());
        chacha20::ChaCha20::new_from_slices(key, iv)
            .context("The KeePass database is damaged")?
            .apply_keystream(&mut plain);
        Ok(plain)
    } else {
        anyhow::bail!("The encryption of this KeePass database is not supported")
    }
}

fn key_file(bytes: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let hex = |text: &str| -> Option<Zeroizing<[u8; 32]>> {
        let digits: Zeroizing<String> =
            Zeroizing::new(text.chars().filter(|ch| !ch.is_whitespace()).collect());
        if digits.len() != 64 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let mut key = Zeroizing::new([0; 32]);
        for (index, byte) in key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&digits[index * 2..index * 2 + 2], 16).ok()?;
        }
        Some(key)
    };
    if let Ok(key) = bytes.try_into() {
        return Ok(Zeroizing::new(key));
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        if bytes.len() == 64
            && let Some(key) = hex(text)
        {
            return Ok(key);
        }
        if let Ok(document) = xml::parse(text.trim_start_matches('\u{feff}'))
            && document.root_element().has_tag_name("KeyFile")
        {
            let data = document
                .descendants()
                .find(|node| node.has_tag_name("Data"))
                .and_then(|node| node.text())
                .context("The key file is damaged")?;
            let version = document
                .descendants()
                .find(|node| node.has_tag_name("Version"))
                .and_then(|node| node.text())
                .unwrap_or("");
            if version.starts_with('2') {
                return hex(data).context("The key file is damaged");
            }
            let key = Zeroizing::new(
                base64::engine::general_purpose::STANDARD
                    .decode(data.trim())
                    .context("The key file is damaged")?,
            );
            return Ok(Zeroizing::new(
                key.as_slice()
                    .try_into()
                    .context("The key file is damaged")?,
            ));
        }
    }
    Ok(sha256(&[bytes]))
}

fn aes_kdf(key: &[u8; 32], seed: &[u8], rounds: u64) -> Result<Zeroizing<[u8; 32]>> {
    ensure!(
        rounds <= 1_000_000_000,
        "The key settings of this KeePass database are not supported"
    );
    let cipher = aes::Aes256::new_from_slice(seed).context("The KeePass database is damaged")?;
    let mut key = key.to_owned();
    let (left, right) = key.split_at_mut(16);
    let mut blocks = [
        *aes::Block::from_slice(left),
        *aes::Block::from_slice(right),
    ];
    for _ in 0..rounds {
        cipher.encrypt_blocks(&mut blocks);
    }
    let transformed = sha256(&[&blocks[0], &blocks[1]]);
    key.zeroize();
    blocks
        .iter_mut()
        .for_each(|block| block.as_mut_slice().zeroize());
    Ok(transformed)
}

/// Runs the key derivation that a variant dictionary describes.
fn derive(key: &[u8; 32], parameters: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let mut reader = Reader(parameters);
    reader.take(2)?;
    let mut values: HashMap<&[u8], &[u8]> = HashMap::new();
    loop {
        let [kind] = reader.array()?;
        if kind == 0 {
            break;
        }
        let length = reader.length()?;
        let name = reader.take(length)?;
        let length = reader.length()?;
        values.insert(name, reader.take(length)?);
    }
    let get = |name: &str| {
        values
            .get(name.as_bytes())
            .copied()
            .context("The KeePass database is damaged")
    };
    let algorithm = match get("$UUID")? {
        [0xc9, 0xd9, 0xf3, 0x9a, ..] | [0x7c, 0x02, 0xbb, 0x82, ..] => {
            return aes_kdf(key, get("S")?, number(get("R")?)?);
        }
        [0xef, 0x63, 0x6d, 0xdf, ..] => argon2::Algorithm::Argon2d,
        [0x9e, 0x29, 0x8b, 0x19, ..] => argon2::Algorithm::Argon2id,
        _ => anyhow::bail!("The key settings of this KeePass database are not supported"),
    };
    let (memory, passes, lanes) = (
        number(get("M")?)? / 1024,
        number(get("I")?)?,
        number(get("P")?)?,
    );
    // A crafted file must not exhaust the computer.
    ensure!(
        memory <= 2 * 1024 * 1024
            && passes <= 10_000
            && memory * passes <= 64 * 1024 * 1024
            && lanes <= 256
            && !values.contains_key(&b"K"[..])
            && !values.contains_key(&b"A"[..]),
        "The key settings of this KeePass database are not supported"
    );
    let version = match number(get("V")?)? {
        0x10 => argon2::Version::V0x10,
        0x13 => argon2::Version::V0x13,
        _ => anyhow::bail!("The key settings of this KeePass database are not supported"),
    };
    let settings = argon2::Params::new(memory as u32, passes as u32, lanes as u32, Some(32))
        .map_err(|_| anyhow::anyhow!("The key settings of this KeePass database are damaged"))?;
    let mut transformed = Zeroizing::new([0; 32]);
    argon2::Argon2::new(algorithm, version, settings)
        .hash_password_into(key, get("S")?, &mut *transformed)
        .map_err(|_| anyhow::anyhow!("Cannot derive the key of this KeePass database"))?;
    Ok(transformed)
}
