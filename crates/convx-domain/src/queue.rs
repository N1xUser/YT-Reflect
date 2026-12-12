use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const CAPACITY: usize = 4096;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Queue {
    paths: Vec<PathBuf>,
    current: Option<usize>,
    pub repeat: Repeat,
}

impl Queue {
    pub fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Option<usize> {
        let before = self.paths.len();
        self.paths
            .extend(paths.into_iter().take(CAPACITY.saturating_sub(before)));
        (self.paths.len() > before).then_some(before)
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    pub fn index(&self) -> Option<usize> {
        self.current.filter(|&i| i < self.paths.len())
    }

    pub fn current(&self) -> Option<&Path> {
        self.index().map(|i| self.paths[i].as_path())
    }

    pub fn select(&mut self, index: usize) -> Option<&Path> {
        let path = self.paths.get(index)?;
        self.current = Some(index);
        Some(path)
    }

    pub fn next(&self, automatic: bool) -> Option<usize> {
        let i = self.index()?;
        if automatic && self.repeat == Repeat::One {
            return Some(i);
        }
        let next = i + 1;
        if next < self.paths.len() {
            Some(next)
        } else if self.repeat == Repeat::All {
            Some(0)
        } else {
            None
        }
    }

    pub fn previous(&self) -> Option<usize> {
        let i = self.index()?;
        i.checked_sub(1)
            .or_else(|| (self.repeat == Repeat::All).then(|| self.paths.len() - 1))
    }

    pub fn validate(&mut self) {
        self.paths.truncate(CAPACITY);
        self.current = self.index();
    }
}
