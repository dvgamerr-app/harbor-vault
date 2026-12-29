//! Bounded CSV tokenization for personal imports; errors never include field contents.
use anyhow::{Result, ensure};
use zeroize::Zeroizing;

pub(crate) type Row = Vec<Zeroizing<String>>;
const MAX_COLUMNS: usize = 4096;
const MAX_ROWS: usize = 100_000;

fn normalized(input: &str) -> Zeroizing<String> {
    let mut result = Zeroizing::new(String::with_capacity(input.len()));
    let mut chars = input
        .trim_matches(crate::search::whitespace)
        .chars()
        .peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            result.push('\n');
        } else {
            result.push(ch);
        }
    }
    result
}

/// The source scores ten rows for consistency, then average field count, in this order.
fn delimiter(input: &str) -> u8 {
    let mut best: Option<(usize, f64, u8)> = None;
    for candidate in [b',', b'\t', b'|', b';', 0x1e, 0x1f] {
        let Ok(rows) = tokenize(input, candidate, None, 10) else {
            continue;
        };
        if rows.is_empty() {
            continue;
        }
        let mean = rows.iter().map(Vec::len).sum::<usize>() as f64 / rows.len() as f64;
        let delta = rows
            .windows(2)
            .map(|pair| pair[0].len().abs_diff(pair[1].len()))
            .sum();
        if mean > 1.99
            && best.is_none_or(|(previous, average, _)| {
                delta < previous || (delta == previous && mean > average)
            })
        {
            best = Some((delta, mean, candidate));
        }
    }
    best.map_or(b',', |(_, _, delimiter)| delimiter)
}

fn tokenize(input: &str, delimiter: u8, escape: Option<u8>, limit: usize) -> Result<Vec<Row>> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = input.as_bytes();
    let mut cursor = 0;
    let mut rows = Vec::new();
    let mut row = Vec::new();
    loop {
        ensure!(row.len() < MAX_COLUMNS, "CSV exceeds 4096 columns");
        let mut cell = Zeroizing::new(Vec::new());
        if bytes.get(cursor) == Some(&b'"') {
            cursor += 1;
            loop {
                let Some(&byte) = bytes.get(cursor) else {
                    anyhow::bail!("Unclosed quoted CSV field");
                };
                cursor += 1;
                if Some(byte) == escape && bytes.get(cursor) == Some(&b'"') {
                    cell.push(b'"');
                    cursor += 1;
                    continue;
                }
                if byte != b'"' {
                    cell.push(byte);
                    continue;
                }
                if bytes.get(cursor) == Some(&b'"') {
                    cell.push(b'"');
                    cursor += 1;
                    continue;
                }
                while let Some(&byte) = bytes.get(cursor) {
                    if byte == delimiter || byte == b'\n' {
                        break;
                    }
                    let ch = input[cursor..].chars().next().expect("A byte remains");
                    if !crate::search::whitespace(ch) {
                        break;
                    }
                    cursor += ch.len_utf8();
                }
                ensure!(
                    bytes
                        .get(cursor)
                        .is_none_or(|byte| *byte == delimiter || *byte == b'\n'),
                    "Invalid characters after quoted CSV field"
                );
                break;
            }
        } else {
            while let Some(&byte) = bytes.get(cursor) {
                if byte == delimiter || byte == b'\n' {
                    break;
                }
                cell.push(byte);
                cursor += 1;
            }
        }
        // ASCII separators cannot split UTF-8, which was validated at the file boundary.
        let text = String::from_utf8(std::mem::take(&mut *cell))
            .map_err(|_| anyhow::anyhow!("CSV field is not UTF-8"))?;
        row.push(Zeroizing::new(text));
        match bytes.get(cursor) {
            Some(byte) if *byte == delimiter => {
                cursor += 1;
            }
            Some(b'\n') => {
                rows.push(std::mem::take(&mut row));
                cursor += 1;
                if rows.len() == limit {
                    return Ok(rows);
                }
            }
            None => {
                rows.push(row);
                return Ok(rows);
            }
            _ => unreachable!("CSV scanner always stops at a separator"),
        }
    }
}

pub(crate) fn rows(bytes: &[u8]) -> Result<Vec<Row>> {
    rows_with(bytes, None, None)
}

/// Reads rows with a known separator or a character that also escapes quotes.
pub(crate) fn rows_with(
    bytes: &[u8],
    separator: Option<u8>,
    escape: Option<u8>,
) -> Result<Vec<Row>> {
    ensure!(
        bytes.len() <= crate::vault_transfer::MAX_BYTES,
        "Import exceeds the supported size"
    );
    let input = std::str::from_utf8(bytes).map_err(|_| anyhow::anyhow!("CSV file is not UTF-8"))?;
    let normalized = normalized(input);
    let separator = separator.unwrap_or_else(|| delimiter(&normalized));
    let rows = tokenize(&normalized, separator, escape, MAX_ROWS + 2)?;
    ensure!(rows.len() <= MAX_ROWS + 1, "CSV exceeds 100000 items");
    Ok(rows)
}

pub(crate) fn first_row(input: &str) -> Result<Row> {
    let normalized = normalized(input);
    Ok(tokenize(&normalized, delimiter(&normalized), None, 1)?
        .into_iter()
        .next()
        .unwrap_or_default())
}
