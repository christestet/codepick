use std::path::PathBuf;
use std::sync::Arc;

use codepick_core::{Project, Section};

use crate::store::ProjectStore;

/// A line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Section(Section),
    /// The heading above the hits of a search.
    Matches,
    /// Position in the hits.
    Hit(usize),
}

/// What a query found and which hit is selected. Knows nothing about windows.
#[derive(Default)]
pub struct Results {
    /// Indices into the store.
    hits: Vec<usize>,
    /// For each hit, so that the selection survives a new order.
    projects: Vec<Arc<Project>>,
    entries: Vec<Entry>,
    selected: usize,
}

impl Results {
    /// `keep` is selected again if it is still there, otherwise the first hit.
    pub fn find(store: &ProjectStore, query: &str, keep: Option<PathBuf>) -> Self {
        let hits = store.search(query);
        let projects: Vec<_> = hits
            .iter()
            .map(|&index| store.items()[index].project.clone())
            .collect();
        let selected = keep
            .and_then(|path| projects.iter().position(|project| project.path == path))
            .unwrap_or(0);
        let entries = entries(&projects, !query.trim().is_empty());
        Self {
            hits,
            projects,
            entries,
            selected,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.hits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }

    /// Index into the store.
    pub fn item(&self, hit: usize) -> Option<usize> {
        self.hits.get(hit).copied()
    }

    pub fn project(&self, hit: usize) -> Option<&Arc<Project>> {
        self.projects.get(hit)
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_project(&self) -> Option<&Arc<Project>> {
        self.project(self.selected)
    }

    pub fn select(&mut self, hit: usize) {
        if hit < self.len() {
            self.selected = hit;
        }
    }

    /// Goes on at the other end.
    pub fn move_by(&mut self, step: isize) {
        if !self.is_empty() {
            self.selected =
                (self.selected as isize + step).rem_euclid(self.len() as isize) as usize;
        }
    }

    /// Where the selection is in [`Self::entries`]. The first hit counts with its heading,
    /// so that scrolling up shows it again.
    pub fn selected_entry(&self) -> usize {
        if self.selected == 0 {
            return 0;
        }
        self.entries
            .iter()
            .position(|entry| *entry == Entry::Hit(self.selected))
            .unwrap_or(0)
    }
}

fn entries(projects: &[Arc<Project>], searching: bool) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(projects.len() + 2);
    let mut heading = None;
    for (hit, project) in projects.iter().enumerate() {
        let wanted = if searching {
            Entry::Matches
        } else {
            Entry::Section(project.section)
        };
        if heading != Some(wanted) {
            entries.push(wanted);
            heading = Some(wanted);
        }
        entries.push(Entry::Hit(hit));
    }
    entries
}
