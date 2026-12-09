use super::{Document, Index, service_query};
use anyhow::Result;
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Zeroize, ZeroizeOnDrop)]
struct Entry {
    ids: Vec<String>,
    index: Index,
    query: String,
    results: Vec<usize>,
}

/// Backend-owned indexes; the owner must clear before changing data or permissions.
#[derive(Default, Zeroize, ZeroizeOnDrop)]
pub struct Cache {
    entries: Vec<Entry>,
}
impl Cache {
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Positions refer to the ordered input IDs, including when only their order changes.
    pub fn search(
        &mut self,
        input: &str,
        ids: &[&str],
        mut project: impl FnMut(&str) -> Result<Document>,
    ) -> Result<Option<Vec<usize>>> {
        let Some((normalized, query)) = service_query(input)? else {
            return Ok(None);
        };
        if let Some(position) = self
            .entries
            .iter()
            .position(|entry| entry.ids.iter().map(String::as_str).eq(ids.iter().copied()))
        {
            let entry = &mut self.entries[position];
            if entry.query != *normalized {
                let matches = entry.index.search(&query)?;
                entry.query.zeroize();
                entry.query.clone_from(&normalized);
                entry.results = matches
                    .into_iter()
                    .map(|matched| matched.document)
                    .collect();
            }
            let entry = self.entries.remove(position);
            let results = entry.results.clone();
            self.entries.push(entry);
            return Ok(Some(results));
        }
        let documents = ids
            .iter()
            .map(|id| project(id))
            .collect::<Result<Vec<_>>>()?;
        let index = Index::build(&documents);
        let results = index
            .search(&query)?
            .into_iter()
            .map(|matched| matched.document)
            .collect::<Vec<_>>();
        // The table and folder counts have separate input scopes.
        if self.entries.len() == 2 {
            self.entries.remove(0);
        }
        self.entries.push(Entry {
            ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            index,
            query: normalized.to_string(),
            results: results.clone(),
        });
        Ok(Some(results))
    }
}
