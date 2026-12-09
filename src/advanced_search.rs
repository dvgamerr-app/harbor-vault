//! Lunr 2.3.9 query parsing for Bitwarden's fields; see licenses/lunr.txt.
use std::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

mod index;
pub use index::{Document, Index, Match, SearchError, Value};
mod projection;
pub(crate) use projection::Metadata;
mod cache;
pub use cache::Cache;

fn service_query(input: &str) -> anyhow::Result<Option<(Zeroizing<String>, Query)>> {
    let normalized = Zeroizing::new(crate::search::normalize(
        input.trim_matches(crate::search::whitespace),
    ));
    let Some(expression) = normalized
        .strip_prefix('>')
        .filter(|_| normalized.encode_utf16().count() > 1)
    else {
        return Ok(None);
    };
    let query = parse(expression.trim_matches(crate::search::whitespace))?;
    Ok(Some((normalized, query)))
}

/// Returns ranked input positions for a service-level `>` query, or None for basic search.
/// Each operation drops its permitted projection and index before returning.
pub fn ranked(
    input: &str,
    items: &[&crate::vault::Item],
    mut project: impl FnMut(&crate::vault::Item) -> anyhow::Result<Document>,
) -> anyhow::Result<Option<Vec<usize>>> {
    let Some((_, query)) = service_query(input)? else {
        return Ok(None);
    };
    let documents = items
        .iter()
        .map(|item| project(item))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let matches = Index::build(&documents).search(&query)?;
    Ok(Some(
        matches
            .into_iter()
            .map(|matched| matched.document)
            .collect(),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    ShortId,
    Name,
    Subtitle,
    Notes,
    LoginUsername,
    LoginUris,
    Fields,
    FieldsJoined,
    Attachments,
    AttachmentsJoined,
    OrganizationId,
}
impl Field {
    pub const ALL: [Self; 11] = [
        Self::ShortId,
        Self::Name,
        Self::Subtitle,
        Self::Notes,
        Self::LoginUsername,
        Self::LoginUris,
        Self::Fields,
        Self::FieldsJoined,
        Self::Attachments,
        Self::AttachmentsJoined,
        Self::OrganizationId,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShortId => "shortid",
            Self::Name => "name",
            Self::Subtitle => "subtitle",
            Self::Notes => "notes",
            Self::LoginUsername => "login.username",
            Self::LoginUris => "login.uris",
            Self::Fields => "fields",
            Self::FieldsJoined => "fields_joined",
            Self::Attachments => "attachments",
            Self::AttachmentsJoined => "attachments_joined",
            Self::OrganizationId => "organizationid",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presence {
    #[default]
    Optional,
    Required,
    Prohibited,
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Clause {
    pub term: String,
    #[zeroize(skip)]
    pub fields: Vec<Field>,
    pub boost: f64,
    pub use_pipeline: bool,
    pub edit_distance: Option<f64>,
    #[zeroize(skip)]
    pub presence: Presence,
}
impl Default for Clause {
    fn default() -> Self {
        Self {
            term: String::new(),
            fields: Field::ALL.to_vec(),
            boost: 1.,
            use_pipeline: true,
            edit_distance: None,
            presence: Presence::Optional,
        }
    }
}
#[derive(Default, Zeroize, ZeroizeOnDrop)]
pub struct Query {
    pub clauses: Vec<Clause>,
}
impl Query {
    pub fn is_negated(&self) -> bool {
        self.clauses
            .iter()
            .all(|clause| clause.presence == Presence::Prohibited)
    }
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ParseError {
    pub message: String,
    pub start: usize,
    pub end: usize,
}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl fmt::Debug for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParseError")
            .field("start", &self.start)
            .field("end", &self.end)
            .finish_non_exhaustive()
    }
}
impl std::error::Error for ParseError {}
impl ParseError {
    fn new(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            start: span.start,
            end: span.end,
        }
    }
}
#[derive(Clone, Copy, Zeroize)]
struct Span {
    start: usize,
    end: usize,
}
#[derive(Clone, Copy)]
enum Kind {
    Field,
    Term,
    Distance,
    Boost,
    Presence(Presence),
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Field => "FIELD",
            Self::Term => "TERM",
            Self::Distance => "EDIT_DISTANCE",
            Self::Boost => "BOOST",
            Self::Presence(_) => "PRESENCE",
        }
    }
}
#[derive(Zeroize, ZeroizeOnDrop)]
struct Lexeme {
    #[zeroize(skip)]
    kind: Kind,
    text: String,
    span: Span,
}
struct Lexer {
    input: Zeroizing<Vec<u16>>,
    position: usize,
    start: usize,
    escapes: Vec<usize>,
    tokens: Vec<Lexeme>,
}
impl Lexer {
    fn new(input: &str) -> Self {
        Self {
            input: Zeroizing::new(input.encode_utf16().collect()),
            position: 0,
            start: 0,
            escapes: Vec::new(),
            tokens: Vec::new(),
        }
    }
    fn next(&mut self) -> Option<u16> {
        let ch = *self.input.get(self.position)?;
        self.position += 1;
        Some(ch)
    }
    fn ignore(&mut self) {
        if self.start == self.position {
            self.position += 1;
        }
        self.start = self.position;
    }
    fn emit(&mut self, kind: Kind) {
        let mut units = Zeroizing::new(Vec::new());
        let mut start = self.start;
        for escaped in self.escapes.drain(..) {
            units.extend_from_slice(&self.input[start..escaped]);
            start = escaped + 1;
        }
        units.extend_from_slice(&self.input[start..self.position.min(self.input.len())]);
        let text =
            String::from_utf16(&units).expect("Removing ASCII escapes preserves valid UTF-16");
        self.tokens.push(Lexeme {
            kind,
            text,
            span: Span {
                start: self.start,
                end: self.position,
            },
        });
        self.start = self.position;
    }
    fn number(&mut self, kind: Kind) {
        self.ignore();
        while let Some(ch) = self.next() {
            if !char::from_u32(u32::from(ch)).is_some_and(|ch| ch.is_ascii_digit()) {
                self.position -= 1;
                break;
            }
        }
        self.emit(kind);
    }
    fn run(mut self) -> Vec<Lexeme> {
        loop {
            let Some(ch) = self.next() else {
                if self.position > self.start {
                    self.emit(Kind::Term);
                }
                break;
            };
            match char::from_u32(u32::from(ch)) {
                Some('\\') => {
                    self.escapes.push(self.position - 1);
                    self.position += 1;
                }
                Some(':') => {
                    self.position -= 1;
                    self.emit(Kind::Field);
                    self.ignore();
                }
                Some(ch @ ('~' | '^')) => {
                    self.position -= 1;
                    if self.position > self.start {
                        self.emit(Kind::Term);
                    }
                    self.number(if ch == '~' {
                        Kind::Distance
                    } else {
                        Kind::Boost
                    });
                }
                Some(ch @ ('+' | '-')) if self.position - self.start == 1 => {
                    self.emit(Kind::Presence(if ch == '+' {
                        Presence::Required
                    } else {
                        Presence::Prohibited
                    }));
                }
                Some(ch) if ch == '-' || crate::search::whitespace(ch) => {
                    if self.position - self.start > 1 {
                        self.position -= 1;
                        self.emit(Kind::Term);
                    }
                    self.ignore();
                    if self.position >= self.input.len() {
                        break;
                    }
                }
                _ => {}
            }
        }
        std::mem::take(&mut self.tokens)
    }
}
#[derive(Clone, Copy)]
enum State {
    Clause,
    FieldOrTerm(Span),
    Term(Span),
    Modifiers,
}

/// Parses the expression inside `>`; service-level normalization is separate.
pub fn parse(input: &str) -> Result<Query, ParseError> {
    let tokens = Lexer::new(input).run();
    let mut query = Query::default();
    let mut clause = Clause::default();
    let mut state = State::Clause;
    let mut position = 0;
    loop {
        let Some(token) = tokens.get(position) else {
            match state {
                State::Clause => {}
                State::Modifiers => query.clauses.push(clause),
                State::FieldOrTerm(span) => {
                    return Err(ParseError::new(
                        "expecting term or field, found nothing",
                        span,
                    ));
                }
                State::Term(span) => {
                    return Err(ParseError::new("expecting term, found nothing", span));
                }
            }
            break;
        };
        if matches!(state, State::Modifiers)
            && matches!(token.kind, Kind::Field | Kind::Term | Kind::Presence(_))
        {
            query.clauses.push(std::mem::take(&mut clause));
            state = State::Clause;
            continue;
        }
        let allowed = match state {
            State::Clause => matches!(token.kind, Kind::Field | Kind::Term | Kind::Presence(_)),
            State::FieldOrTerm(_) => matches!(token.kind, Kind::Field | Kind::Term),
            State::Term(_) => matches!(token.kind, Kind::Term),
            State::Modifiers => matches!(token.kind, Kind::Distance | Kind::Boost),
        };
        if !allowed {
            let message = match state {
                State::Clause => format!(
                    "expected either a field or a term, found {}{}",
                    token.kind.name(),
                    if token.text.is_empty() {
                        String::new()
                    } else {
                        format!(" with value '{}'", token.text)
                    }
                ),
                State::FieldOrTerm(_) => {
                    format!("expecting term or field, found '{}'", token.kind.name())
                }
                State::Term(_) => format!("expecting term, found '{}'", token.kind.name()),
                State::Modifiers => format!("Unexpected lexeme type '{}'", token.kind.name()),
            };
            return Err(ParseError::new(message, token.span));
        }
        match token.kind {
            Kind::Presence(presence) => {
                clause.presence = presence;
                state = State::FieldOrTerm(token.span);
            }
            Kind::Field => {
                let field = Field::ALL
                    .into_iter()
                    .find(|field| field.as_str() == token.text);
                let Some(field) = field else {
                    let possible = Field::ALL
                        .into_iter()
                        .map(|f| format!("'{}'", f.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(ParseError::new(
                        format!(
                            "unrecognised field '{}', possible fields: {possible}",
                            token.text
                        ),
                        token.span,
                    ));
                };
                clause.fields = vec![field];
                state = State::Term(token.span);
            }
            Kind::Term => {
                clause.term = token.text.to_lowercase();
                clause.use_pipeline = !token.text.contains('*');
                state = State::Modifiers;
            }
            Kind::Distance | Kind::Boost => {
                let message = if matches!(token.kind, Kind::Distance) {
                    "edit distance must be numeric"
                } else {
                    "boost must be numeric"
                };
                let number = token
                    .text
                    .parse::<f64>()
                    .map_err(|_| ParseError::new(message, token.span))?;
                if matches!(token.kind, Kind::Distance) {
                    clause.edit_distance = Some(number);
                } else {
                    clause.boost = number;
                }
                state = State::Modifiers;
            }
        }
        position += 1;
    }
    Ok(query)
}
