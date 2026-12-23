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

fn edits(source: &str) -> Option<Vec<Edit>> {
    let root = markdown::to_mdast(source, &ParseOptions::gfm()).ok()?;
    let mut edits = Vec::new();
    collect(&root, source, &mut edits);
    Some(edits)
}

/// Larger notes are shown as plain text; parsing them would stall the window.
const MAX_BYTES: usize = 32 * 1024;

/// Markdown to display for a note: no remote images, raw HTML, or links outside web and mail.
/// `None` means the note should be shown as plain text.
pub fn display(source: &str) -> Option<String> {
    if source.len() > MAX_BYTES {
        return None;
    }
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
