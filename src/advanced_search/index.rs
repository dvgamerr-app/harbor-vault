//! In-memory Lunr 2.3.9 vectors and token sets; see licenses/lunr.txt.
use super::{Field, Presence, Query};
use std::{borrow::Borrow, collections::HashMap, fmt};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const FIELD_COUNT: usize = Field::ALL.len();
const MAX_TOKEN_SET_WORK: usize = 1_000_000;

/// Extracted source fields. Arrays deliberately keep each entry as a single token.
#[derive(Zeroize, ZeroizeOnDrop)]
pub enum Value {
    Text(String),
    Array(Vec<String>),
}

/// Field projection in `Field::ALL` order, owned only for the lifetime of indexing.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Document {
    pub fields: [Value; FIELD_COUNT],
}

#[derive(Default, Zeroize, ZeroizeOnDrop)]
struct Term {
    text: String,
    postings: [Vec<usize>; FIELD_COUNT],
}

#[derive(PartialEq, Eq, Hash, Zeroize, ZeroizeOnDrop)]
struct Token(String);
impl Borrow<str> for Token {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// No vault text is serialized; dropping or explicitly zeroizing wipes the index.
#[derive(Default, Zeroize, ZeroizeOnDrop)]
pub struct Index {
    terms: Vec<Term>,
    vectors: Vec<[Vec<(usize, f64)>; FIELD_COUNT]>,
    vocabulary: Graph,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    /// Position in the document slice supplied to `Index::build`.
    pub document: usize,
    pub score: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchError;
impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Advanced search exceeds the token-set work limit")
    }
}
impl std::error::Error for SearchError {}

impl Field {
    fn ordinal(self) -> usize {
        self as usize
    }

    fn boost(self) -> f64 {
        match self {
            Self::ShortId => 100.,
            Self::Name => 10.,
            Self::Subtitle => 5.,
            Self::LoginUris => 2.,
            _ => 1.,
        }
    }
}

fn tokenize(value: &Value, field: Field) -> Zeroizing<Vec<String>> {
    let lower = |text: &str| {
        if matches!(
            field,
            Field::Name | Field::Subtitle | Field::Notes | Field::LoginUsername
        ) {
            crate::search::normalize(text)
        } else {
            text.to_lowercase()
        }
    };
    let mut tokens: Vec<String> = match value {
        Value::Text(text) => text
            .split(|ch| ch == '-' || crate::search::whitespace(ch))
            .filter(|part| !part.is_empty())
            .map(lower)
            .collect(),
        Value::Array(values) => values.iter().map(|text| lower(text)).collect(),
    };
    if matches!(
        field,
        Field::Name | Field::Subtitle | Field::Notes | Field::LoginUsername
    ) {
        tokens.retain(|token| !token.is_empty());
    }
    Zeroizing::new(tokens)
}

impl Index {
    /// The caller supplies only currently permitted metadata and owns invalidation.
    pub fn build(documents: &[Document]) -> Self {
        let mut index = Self::default();
        let mut lookup = HashMap::<Token, usize>::new();
        let mut lengths = Zeroizing::new(Vec::<[usize; FIELD_COUNT]>::new());
        let mut totals = [0usize; FIELD_COUNT];
        for (doc_id, document) in documents.iter().enumerate() {
            let mut vectors = std::array::from_fn(|_| Vec::<(usize, f64)>::new());
            let mut doc_lengths = [0usize; FIELD_COUNT];
            for field in Field::ALL {
                let f = field.ordinal();
                let tokens = tokenize(&document.fields[f], field);
                doc_lengths[f] = tokens.len();
                totals[f] += tokens.len();
                for token in tokens.iter() {
                    let next = index.terms.len();
                    let term_id = *lookup.entry(Token(token.clone())).or_insert_with(|| {
                        index.terms.push(Term::default());
                        next
                    });
                    if let Some((_, frequency)) =
                        vectors[f].iter_mut().find(|(id, _)| *id == term_id)
                    {
                        *frequency += 1.;
                    } else {
                        vectors[f].push((term_id, 1.));
                        index.terms[term_id].postings[f].push(doc_id);
                    }
                }
                vectors[f].sort_by_key(|(id, _)| *id);
            }
            index.vectors.push(vectors);
            lengths.push(doc_lengths);
        }
        for (mut text, id) in lookup {
            index.terms[id].text = std::mem::take(&mut text.0);
        }
        let count = documents.len() as f64;
        let idfs = Zeroizing::new(
            index
                .terms
                .iter()
                .map(|term| {
                    let occurrences = term.postings.iter().map(Vec::len).sum::<usize>() as f64;
                    (1. + ((count - occurrences + 0.5) / (occurrences + 0.5)).abs()).ln()
                })
                .collect::<Vec<_>>(),
        );
        for (doc_id, vectors) in index.vectors.iter_mut().enumerate() {
            for field in Field::ALL {
                let f = field.ordinal();
                let average = totals[f] as f64 / count;
                for (term, frequency) in &mut vectors[f] {
                    let score = idfs[*term] * (2.2 * *frequency)
                        / (1.2 * (0.25 + 0.75 * (lengths[doc_id][f] as f64 / average))
                            + *frequency)
                        * field.boost();
                    *frequency = (score * 1000. + 0.5).floor() / 1000.;
                }
            }
        }
        let mut ordered = Zeroizing::new(
            index
                .terms
                .iter()
                .enumerate()
                .map(|(id, term)| (term.text.encode_utf16().collect::<Vec<_>>(), id))
                .collect::<Vec<_>>(),
        );
        ordered.sort_by(|a, b| a.0.cmp(&b.0));
        index.vocabulary = Graph::default();
        index.vocabulary.nodes.push(Node::default());
        for (text, term) in ordered.iter() {
            let mut node = 0;
            for ch in text {
                node = index.vocabulary.edge(node, *ch);
            }
            index.vocabulary.nodes[node].term = Some(*term);
        }
        index
    }

    pub fn search(&self, query: &Query) -> Result<Vec<Match>, SearchError> {
        let count = self.vectors.len();
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut required = Zeroizing::new(vec![true; count]);
        let mut prohibited = Zeroizing::new(vec![false; count]);
        let mut query_vectors: [Vec<(usize, f64)>; FIELD_COUNT] =
            std::array::from_fn(|_| Vec::new());
        let mut matching_fields = Zeroizing::new(Vec::<(usize, usize)>::new());
        let mut seen_fields = Zeroizing::new(vec![[false; FIELD_COUNT]; count]);
        for clause in &query.clauses {
            let token_set = Graph::query(&clause.term, clause.edit_distance)?;
            let expanded = self.vocabulary.expand(&token_set)?;
            let mut clause_matches = Zeroizing::new(vec![false; count]);
            for term in expanded.iter() {
                for field in &clause.fields {
                    let f = field.ordinal();
                    let documents = &self.terms[*term].postings[f];
                    for doc in documents {
                        clause_matches[*doc] = true;
                    }
                    if clause.presence == Presence::Prohibited {
                        for doc in documents {
                            prohibited[*doc] = true;
                        }
                        continue;
                    }
                    match query_vectors[f].binary_search_by_key(term, |(id, _)| *id) {
                        Ok(position) => query_vectors[f][position].1 += clause.boost,
                        Err(position) => query_vectors[f].insert(position, (*term, clause.boost)),
                    }
                    for doc in documents {
                        if !seen_fields[*doc][f] {
                            matching_fields.push((*doc, f));
                            seen_fields[*doc][f] = true;
                        }
                    }
                }
            }
            if clause.presence == Presence::Required {
                for (required, matched) in required.iter_mut().zip(clause_matches.iter()) {
                    *required &= matched;
                }
            }
        }
        if query.is_negated() {
            matching_fields.clear();
            for doc in 0..count {
                for field in 0..FIELD_COUNT {
                    matching_fields.push((doc, field));
                }
            }
        }
        let query_vectors = Zeroizing::new(query_vectors);
        let magnitudes: [f64; FIELD_COUNT] = std::array::from_fn(|f| {
            query_vectors[f]
                .iter()
                .map(|(_, weight)| weight * weight)
                .sum::<f64>()
                .sqrt()
        });
        let mut results = Vec::<Match>::new();
        let mut positions = Zeroizing::new(vec![None::<usize>; count]);
        for (doc, field) in matching_fields.iter().copied() {
            if !required[doc] || prohibited[doc] {
                continue;
            }
            let mut dot = 0.;
            for (term, weight) in &query_vectors[field] {
                if let Ok(position) =
                    self.vectors[doc][field].binary_search_by_key(term, |(id, _)| *id)
                {
                    dot += weight * self.vectors[doc][field][position].1;
                }
            }
            let similarity = dot / magnitudes[field];
            let score = if similarity.is_nan() { 0. } else { similarity };
            if let Some(position) = positions[doc] {
                results[position].score += score;
            } else {
                positions[doc] = Some(results.len());
                results.push(Match {
                    document: doc,
                    score,
                });
            }
        }
        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(results)
    }
}

#[derive(Default, Zeroize, ZeroizeOnDrop)]
struct Node {
    edges: Vec<(u16, usize)>,
    term: Option<usize>,
}

#[derive(Default, Zeroize, ZeroizeOnDrop)]
struct Graph {
    nodes: Vec<Node>,
}

impl Graph {
    fn edge(&mut self, node: usize, ch: u16) -> usize {
        if let Some((_, next)) = self.nodes[node].edges.iter().find(|(edge, _)| *edge == ch) {
            return *next;
        }
        let next = self.nodes.len();
        self.nodes.push(Node::default());
        self.nodes[node].edges.push((ch, next));
        // JavaScript Object.keys enumerates single ASCII digit keys first.
        self.nodes[node].edges.sort_by_key(|(ch, _)| {
            if (u16::from(b'0')..=u16::from(b'9')).contains(ch) {
                *ch
            } else {
                u16::MAX
            }
        });
        next
    }

    fn query(term: &str, distance: Option<f64>) -> Result<Self, SearchError> {
        let text = Zeroizing::new(term.encode_utf16().collect::<Vec<_>>());
        let mut graph = Self {
            nodes: vec![Node::default()],
        };
        let wildcard = u16::from(b'*');
        let Some(distance) = distance else {
            let mut node = 0;
            for (i, ch) in text.iter().copied().enumerate() {
                if ch == wildcard {
                    if !graph.nodes[node].edges.iter().any(|(edge, _)| *edge == ch) {
                        graph.nodes[node].edges.push((ch, node));
                    }
                } else {
                    node = graph.edge(node, ch);
                }
                graph.nodes[node].term = (i + 1 == text.len()).then_some(0);
            }
            return Ok(graph);
        };
        // Do not let source's unbounded fuzzy construction exhaust the UI process.
        if !distance.is_finite() || distance > MAX_TOKEN_SET_WORK as f64 {
            return Err(SearchError);
        }
        let mut stack = Zeroizing::new(vec![(0usize, distance, text.to_vec())]);
        let mut work = 0;
        while let Some((node, remaining, tail)) = stack.pop() {
            let tail = Zeroizing::new(tail);
            work += 1;
            if work > MAX_TOKEN_SET_WORK {
                return Err(SearchError);
            }
            if let Some(ch) = tail.first() {
                let next = graph.edge(node, *ch);
                if tail.len() == 1 {
                    graph.nodes[next].term = Some(0);
                }
                stack.push((next, remaining, tail[1..].to_vec()));
            }
            if remaining == 0. {
                continue;
            }
            let next = graph.edge(node, wildcard);
            if tail.is_empty() {
                graph.nodes[next].term = Some(0);
            }
            stack.push((next, remaining - 1., tail.to_vec()));
            if tail.len() > 1 {
                stack.push((node, remaining - 1., tail[1..].to_vec()));
            }
            if tail.len() == 1 {
                graph.nodes[node].term = Some(0);
            }
            if !tail.is_empty() {
                if tail.len() == 1 {
                    graph.nodes[next].term = Some(0);
                }
                stack.push((next, remaining - 1., tail[1..].to_vec()));
            }
            if tail.len() > 1 {
                let next = graph.edge(node, tail[1]);
                let mut swapped = vec![tail[0]];
                swapped.extend_from_slice(&tail[2..]);
                stack.push((next, remaining - 1., swapped));
            }
        }
        Ok(graph)
    }

    fn expand(&self, query: &Self) -> Result<Zeroizing<Vec<usize>>, SearchError> {
        let mut output = Self {
            nodes: vec![Node::default()],
        };
        let mut stack = Zeroizing::new(vec![(0usize, 0usize, 0usize)]);
        let mut work = 0;
        while let Some((node, q_node, out)) = stack.pop() {
            for (q_edge, q_next) in &query.nodes[q_node].edges {
                for (edge, next) in &self.nodes[node].edges {
                    if edge != q_edge && *q_edge != u16::from(b'*') {
                        continue;
                    }
                    work += 1;
                    if work > MAX_TOKEN_SET_WORK {
                        return Err(SearchError);
                    }
                    let out_next = output.edge(out, *edge);
                    if query.nodes[*q_next].term.is_some() && self.nodes[*next].term.is_some() {
                        output.nodes[out_next].term = self.nodes[*next].term;
                    }
                    stack.push((*next, *q_next, out_next));
                }
            }
        }
        let mut terms = Zeroizing::new(Vec::new());
        let mut stack = Zeroizing::new(vec![0usize]);
        while let Some(node) = stack.pop() {
            if let Some(term) = output.nodes[node].term {
                terms.push(term);
            }
            for (_, next) in &output.nodes[node].edges {
                stack.push(*next);
            }
        }
        Ok(terms)
    }
}
