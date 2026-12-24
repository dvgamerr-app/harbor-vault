//! Secure-note Markdown made safe for the renderer; the stored note is never changed.
use markdown::{ParseOptions, mdast::Node};

/// Opening a link hands it to the system, so only web and mail addresses stay clickable.
fn safe_url(url: &str) -> bool {
    let url = url.trim().to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

/// Backslash-escapes Markdown so the text is shown literally.
fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

struct Edit {
    range: std::ops::Range<usize>,
    text: String,
    unsafe_node: bool,
}

fn collect(node: &Node, source: &str, edits: &mut Vec<Edit>) {
    let Some(position) = node.position() else {
        return;
    };
    let range = position.start.offset..position.end.offset;
    let Some(raw) = source.get(range.clone()) else {
        return;
    };
    let (text, unsafe_node) = match node {
        // The renderer drops hard breaks but keeps plain newlines.
        Node::Break(_) => (if raw.contains('\n') { "\n" } else { "" }.into(), false),
        // Remote images would tell their host that the note was opened.
        Node::Image(image) => (literal(&image.alt), true),
        Node::ImageReference(image) => (literal(&image.alt), true),
        Node::Html(html) if !matches!(html.value.trim(), "<br>" | "<br/>" | "<br />") => {
            (literal(raw), true)
        }
        Node::Link(link) if !safe_url(&link.url) => (literal(raw), true),
        Node::Definition(link) if !safe_url(&link.url) => (literal(raw), true),
        _ => {
            for child in node.children().into_iter().flatten() {
                collect(child, source, edits);
            }
            return;
        }
    };
    edits.push(Edit {
        range,
        text,
        unsafe_node,
    });
}

/// Deeper notes are shown as plain text; the parser, this module and the renderer all recurse.
const MAX_DEPTH: usize = 32;

fn too_deep(root: &Node) -> bool {
    let mut level: Vec<&Node> = vec![root];
    for _ in 0..MAX_DEPTH {
        level = level
            .into_iter()
            .flat_map(|node| node.children().into_iter().flatten())
            .collect();
    }
    !level.is_empty()
}

/// Whether one line opens too many quotes and lists; parsing those takes seconds.
fn crowded(line: &str) -> bool {
    line.split_whitespace()
        .take_while(|word| {
            matches!(*word, "-" | "+" | "*")
                || word.starts_with('>')
                || word
                    .strip_suffix(['.', ')'])
                    .is_some_and(|number| number.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|word| word.bytes().take_while(|b| *b == b'>').count().max(1))
        .sum::<usize>()
        > MAX_DEPTH
}

fn edits(source: &str) -> Option<Vec<Edit>> {
    let root = markdown::to_mdast(source, &ParseOptions::gfm()).ok()?;
    if too_deep(&root) {
        return None;
    }
    let mut edits = Vec::new();
    collect(&root, source, &mut edits);
    Some(edits)
}

/// Larger notes are shown as plain text; parsing them would stall the window.
const MAX_BYTES: usize = 32 * 1024;
const PARSER_STACK: usize = 256 * 1024 * 1024;

/// Markdown to display for a note: no remote images, raw HTML, or links outside web and mail.
/// `None` means the note should be shown as plain text.
pub fn display(source: &str) -> Option<String> {
    if source.len() > MAX_BYTES || source.lines().any(crowded) {
        return None;
    }
    // A small note can nest thousands of levels, too many to parse on the window's own stack.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(PARSER_STACK)
            .spawn_scoped(scope, || safe_markdown(source))
            .ok()?
            .join()
            .ok()?
    })
}

fn safe_markdown(source: &str) -> Option<String> {
    let changes = edits(source)?;
    let mut out = String::with_capacity(source.len());
    let mut end = 0;
    for edit in changes {
        out.push_str(&source[end..edit.range.start]);
        out.push_str(&edit.text);
        end = edit.range.end;
    }
    out.push_str(&source[end..]);
    (!edits(&out)?.iter().any(|edit| edit.unsafe_node)).then_some(out)
}
