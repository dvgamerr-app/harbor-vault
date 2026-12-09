//! Personal folder identities, nesting names and table filtering.
use crate::vault::Item;
use anyhow::{Result, ensure};
use std::collections::{HashMap, HashSet};

/// Source card tracks fit 240px plus 12px gaps, capped at three columns.
pub fn card_columns(width: f32) -> usize {
    if width == 0.0 {
        3
    } else {
        (((width + 12.0) / 252.0).floor() as usize).clamp(1, 3)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderChoice {
    Keep,
    Unfiled,
    Existing(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderOption {
    /// None is the unfiled option, distinct from every server ID or local name.
    pub id: Option<String>,
    pub name: String,
}

#[derive(Clone, Default)]
pub struct FolderScope {
    pub options: Vec<FolderOption>,
    membership: HashMap<String, Option<String>>,
    tree: FolderTree,
}

#[derive(Clone, Default)]
struct FolderTree {
    nodes: Vec<FolderNode>,
    roots: Vec<usize>,
    ids: HashMap<String, usize>,
}
#[derive(Clone)]
struct FolderNode {
    id: String,
    name: String,
    parent: Option<usize>,
    children: Vec<usize>,
}
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub item_count: usize,
    pub nested_folders: usize,
}
pub struct FolderCrumb {
    pub id: String,
    pub name: String,
}
pub struct FolderTrail {
    pub ancestors: Vec<FolderCrumb>,
    pub current: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderSelection {
    Off,
    On,
    Mixed,
}
pub struct FolderFilterRow {
    pub id: Option<String>,
    pub label: String,
    pub depth: usize,
    pub expandable: bool,
    pub expanded: bool,
    pub selection: FolderSelection,
    pub item_count: usize,
}

impl FolderTree {
    fn new(options: &[FolderOption]) -> Self {
        let mut tree = Self::default();
        for option in options
            .iter()
            .filter(|o| o.id.as_ref().is_some_and(|id| !id.is_empty()) && !o.name.is_empty())
        {
            let parts: Vec<_> = option.name.trim_matches('/').split('/').collect();
            let mut parent: Option<usize> = None;
            let mut part = 0;
            let mut name = parts[0].to_owned();
            loop {
                if part == parts.len() - 1 {
                    let index = tree.nodes.len();
                    tree.nodes.push(FolderNode {
                        id: option.id.clone().expect("real folders have IDs"),
                        name: if name.is_empty() {
                            option.name.clone()
                        } else {
                            name
                        },
                        parent,
                        children: Vec::new(),
                    });
                    match parent {
                        Some(parent) => tree.nodes[parent].children.push(index),
                        None => tree.roots.push(index),
                    }
                    break;
                }
                let siblings = parent
                    .map(|p| tree.nodes[p].children.as_slice())
                    .unwrap_or(&tree.roots);
                if let Some(index) = siblings
                    .iter()
                    .copied()
                    .find(|&i| tree.nodes[i].name == name)
                {
                    parent = Some(index);
                    part += 1;
                    name = parts[part].to_owned();
                } else {
                    part += 1;
                    name.push('/');
                    name.push_str(parts[part]);
                }
            }
        }
        for option in options
            .iter()
            .filter(|o| o.id.as_ref().is_some_and(|id| !id.is_empty()) && o.name.is_empty())
        {
            tree.roots.push(tree.nodes.len());
            tree.nodes.push(FolderNode {
                id: option.id.clone().expect("real folders have IDs"),
                name: String::new(),
                parent: None,
                children: Vec::new(),
            });
        }
        tree.ids = tree
            .nodes
            .iter()
            .enumerate()
            .map(|(index, n)| (n.id.clone(), index))
            .collect();
        tree
    }
}

fn own_name(name: &str) -> &str {
    name.trim_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
}

impl FolderScope {
    /// None means unknown membership; Some(None) means explicitly unfiled.
    pub fn folder_id(&self, item_id: &str) -> Option<Option<&str>> {
        self.membership.get(item_id).map(|id| id.as_deref())
    }

    pub(crate) fn new(
        folders: impl IntoIterator<Item = (String, String)>,
        membership: impl IntoIterator<Item = (String, Option<String>)>,
    ) -> Self {
        let mut options: Vec<_> = folders
            .into_iter()
            .map(|(id, name)| FolderOption { id: Some(id), name })
            .collect();
        options.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        options.insert(
            0,
            FolderOption {
                id: None,
                name: "No folder".into(),
            },
        );
        let tree = FolderTree::new(&options);
        Self {
            options,
            membership: membership.into_iter().collect(),
            tree,
        }
    }

    /// Selected folders are ORed, then intersected with the table's other filters.
    pub fn matches(&self, item_id: &str, selected: &[Option<String>]) -> bool {
        selected.is_empty()
            || self
                .membership
                .get(item_id)
                .is_some_and(|id| selected.contains(id))
    }

    pub fn in_folder(&self, item_id: &str, folder_id: &str) -> bool {
        self.tree.ids.contains_key(folder_id)
            && self.membership.get(item_id).and_then(Option::as_deref) == Some(folder_id)
    }

    /// Roots or immediate child cards, with active counts rolled up through their subtrees.
    pub fn rows(&self, parent: Option<&str>, items: &[Item]) -> Option<Vec<FolderRow>> {
        let indices = match parent {
            Some(id) => &self.tree.nodes[*self.tree.ids.get(id)?].children,
            None => &self.tree.roots,
        };
        let counts = self.counts(items.iter().filter(|item| !item.trash && !item.archived));
        Some(
            indices
                .iter()
                .map(|&index| {
                    let node = &self.tree.nodes[index];
                    let name = if parent.is_some() {
                        own_name(&node.name)
                    } else {
                        &node.name
                    };
                    FolderRow {
                        id: node.id.clone(),
                        name: name.to_owned(),
                        display_name: if name.trim().is_empty() {
                            "—".into()
                        } else {
                            name.to_owned()
                        },
                        item_count: counts[index],
                        nested_folders: node.children.len(),
                    }
                })
                .collect(),
        )
    }

    fn counts<'a>(&self, items: impl Iterator<Item = &'a Item>) -> Vec<usize> {
        let mut counts = vec![0; self.tree.nodes.len()];
        for item in items {
            if let Some(index) = self
                .membership
                .get(&item.id)
                .and_then(Option::as_ref)
                .and_then(|id| self.tree.ids.get(id))
            {
                counts[*index] += 1;
            }
        }
        for index in (0..self.tree.nodes.len()).rev() {
            if let Some(parent) = self.tree.nodes[index].parent {
                counts[parent] += counts[index];
            }
        }
        counts
    }

    /// Callers pass items matching every other filter, with this chip cleared.
    pub fn filter_rows(
        &self,
        expanded: &HashSet<String>,
        selected: &[Option<String>],
        items: &[&Item],
        query: &str,
    ) -> Vec<FolderFilterRow> {
        let counts = self.counts(items.iter().copied());
        let chosen: HashSet<_> = selected.iter().filter_map(Option::as_deref).collect();
        let term = query.trim().to_lowercase();
        let searching = !term.is_empty();
        let mut visible: Vec<_> = self
            .tree
            .nodes
            .iter()
            .map(|n| n.name.to_lowercase().contains(&term))
            .collect();
        let mut sizes = vec![1; self.tree.nodes.len()];
        let mut checked: Vec<usize> = self
            .tree
            .nodes
            .iter()
            .map(|n| usize::from(chosen.contains(n.id.as_str())))
            .collect();
        for index in (0..self.tree.nodes.len()).rev() {
            if let Some(parent) = self.tree.nodes[index].parent {
                sizes[parent] += sizes[index];
                checked[parent] += checked[index];
                visible[parent] |= visible[index];
            }
        }
        let mut rows = Vec::new();
        if "no folder".contains(&term) {
            rows.push(FolderFilterRow {
                id: None,
                label: "No folder".into(),
                depth: 0,
                expandable: false,
                expanded: searching,
                selection: if selected.contains(&None) {
                    FolderSelection::On
                } else {
                    FolderSelection::Off
                },
                item_count: items
                    .iter()
                    .filter(|item| self.membership.get(&item.id).is_some_and(Option::is_none))
                    .count(),
            });
        }
        let mut stack: Vec<_> = self
            .tree
            .roots
            .iter()
            .rev()
            .copied()
            .map(|i| (i, 0))
            .collect();
        while let Some((index, depth)) = stack.pop() {
            let node = &self.tree.nodes[index];
            // The source chip's path tree excludes unnamed folders, unlike management rows.
            if node.name.is_empty() || !visible[index] {
                continue;
            }
            let open = searching || expanded.contains(&node.id);
            rows.push(FolderFilterRow {
                id: Some(node.id.clone()),
                label: node.name.clone(),
                depth,
                expandable: !node.children.is_empty(),
                expanded: open,
                selection: if checked[index] == 0 {
                    FolderSelection::Off
                } else if checked[index] == sizes[index] {
                    FolderSelection::On
                } else {
                    FolderSelection::Mixed
                },
                item_count: counts[index],
            });
            if open {
                stack.extend(node.children.iter().rev().copied().map(|i| (i, depth + 1)));
            }
        }
        rows
    }

    pub fn toggle_filter(&self, id: Option<&str>, selected: &mut Vec<Option<String>>) {
        let values = match id {
            None => vec![None],
            Some(id) => {
                let Some(&index) = self
                    .tree
                    .ids
                    .get(id)
                    .filter(|&&i| !self.tree.nodes[i].name.is_empty())
                else {
                    selected.retain(|v| v.as_deref() != Some(id));
                    return;
                };
                let mut values = Vec::new();
                let mut stack = vec![index];
                while let Some(index) = stack.pop() {
                    let node = &self.tree.nodes[index];
                    values.push(Some(node.id.clone()));
                    stack.extend(node.children.iter().rev().copied());
                }
                values
            }
        };
        let all_selected = values.iter().all(|id| selected.contains(id));
        if all_selected {
            selected.retain(|id| !values.contains(id));
        } else {
            for id in values {
                if !selected.contains(&id) {
                    selected.push(id);
                }
            }
        }
    }

    pub fn trail(&self, id: &str) -> Option<FolderTrail> {
        let node = &self.tree.nodes[*self.tree.ids.get(id)?];
        let current = if node.name.is_empty() {
            "—"
        } else {
            own_name(&node.name)
        }
        .to_owned();
        let mut parent = node.parent;
        let mut ancestors = Vec::new();
        while let Some(index) = parent {
            let node = &self.tree.nodes[index];
            ancestors.push(FolderCrumb {
                id: node.id.clone(),
                name: own_name(&node.name).to_owned(),
            });
            parent = node.parent;
        }
        ancestors.reverse();
        Some(FolderTrail { ancestors, current })
    }

    /// The source excludes the edited path and descendants from possible parents.
    pub fn parent_paths(&self, edited: Option<&str>) -> Vec<String> {
        let path = self
            .options
            .iter()
            .find(|o| o.id.as_deref() == edited && edited.is_some())
            .map(|o| o.name.trim_matches('/'));
        self.options
            .iter()
            .filter(|o| o.id.is_some() && o.id.as_deref() != edited)
            .map(|o| o.name.trim_matches('/'))
            .filter(|name| {
                !name.is_empty()
                    && path
                        .is_none_or(|path| *name != path && !name.starts_with(&format!("{path}/")))
            })
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

pub fn split_name(full: &str) -> (&str, Option<&str>) {
    let full = full.trim_matches('/');
    match full.rsplit_once('/') {
        Some((parent, name)) => (name, Some(parent)),
        None => (full, None),
    }
}

pub fn compose_name(name: &str, parent: &str) -> Result<String> {
    let name = name.trim();
    ensure!(!name.is_empty(), "Enter a folder name");
    ensure!(
        !name.contains('/'),
        "Use Nest folder under instead of a slash in the name"
    );
    let full = if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    };
    validate_path(&full)?;
    Ok(full)
}

pub(crate) fn validate_path(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty() && !name.chars().any(char::is_control),
        "Enter a folder name without control characters"
    );
    Ok(())
}
