//! Authenticator keys read from a picture of a QR code, without network access.
use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Read, path::Path};
use zeroize::Zeroizing;

const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;

/// Reads the authenticator key from a picture file.
///
/// # Errors
/// Reports unreadable or oversized files and everything [`authenticator_key`] rejects.
pub fn authenticator_key_from_file(path: &Path) -> Result<Zeroizing<String>> {
    let mut bytes = Zeroizing::new(Vec::new());
    File::open(path)
        .context("Cannot open the picture")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read the picture")?;
    authenticator_key(&bytes)
}

/// Finds the first QR code in a PNG or JPEG picture that sets up verification codes.
///
/// # Errors
/// Rejects pictures that cannot be decoded, have no readable QR code or hold something else.
pub fn authenticator_key(bytes: &[u8]) -> Result<Zeroizing<String>> {
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "The picture is larger than 20 MB"
    );
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let picture = reader
        .decode()
        .context("Only PNG and JPEG pictures can be read")?;
    // A transparent background counts as white, as pages show it.
    let picture = picture.to_luma_alpha8();
    let (width, height) = picture.dimensions();
    // Why the first code that cannot be used was refused; another one may still do.
    let mut refused = None;
    // Dark themes draw light codes on a dark background.
    for inverted in [false, true] {
        let mut prepared =
            rqrr::PreparedImage::prepare_from_greyscale(width as usize, height as usize, |x, y| {
                let [luma, alpha] = picture.get_pixel(x as u32, y as u32).0;
                let (luma, alpha) = (u32::from(luma), u32::from(alpha));
                let shade = ((luma * alpha + 255 * (255 - alpha)) / 255) as u8;
                if inverted { 255 - shade } else { shade }
            });
        for grid in prepared.detect_grids() {
            let Ok((_, text)) = grid.decode() else {
                continue;
            };
            let text = Zeroizing::new(text);
            match check(&text) {
                Ok(()) => return Ok(text),
                Err(error) => {
                    refused.get_or_insert(error);
                }
            }
        }
    }
    Err(refused.unwrap_or_else(|| anyhow::anyhow!("No QR code was found in the picture")))
}

fn check(text: &str) -> Result<()> {
    let lower = Zeroizing::new(text.to_lowercase());
    ensure!(
        !lower.starts_with("otpauth-migration:"),
        "This QR code exports several accounts at once. Use the code that the website shows."
    );
    ensure!(
        !lower.starts_with("otpauth://hotp"),
        "Counter-based codes are not supported"
    );
    ensure!(
        lower.starts_with("otpauth://") || lower.starts_with("steam://"),
        "This QR code is not for verification codes"
    );
    crate::totp::generate(text, 0)?;
    Ok(())
}
