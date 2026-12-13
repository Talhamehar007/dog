use ignore::WalkBuilder;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_QUICK_OPEN_FILES: usize = 8000;

#[derive(Debug, Clone)]
pub struct TreeEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
}

#[derive(Debug, Clone)]
pub struct QuickFile {
    pub rel_display: String,
    pub lower: String,
    pub path: PathBuf,
}

pub struct WorkspaceSidebar {
    pub root: Option<PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub entries: Vec<TreeEntry>,
    pub quick_files: Vec<QuickFile>,
    pub filter: String,
    pub show_hidden: bool,
}

impl WorkspaceSidebar {
    pub fn new(show_hidden: bool) -> Self {
        Self {
            root: None,
            expanded: HashSet::new(),
            entries: Vec::new(),
            quick_files: Vec::new(),
            filter: String::new(),
            show_hidden,
        }
    }

    pub fn set_root(&mut self, root: PathBuf) {
        let canonical = fs::canonicalize(&root).unwrap_or(root);
        self.expanded.clear();
        self.expanded.insert(canonical.clone());
        self.root = Some(canonical);
        self.refresh();
    }

    pub fn set_show_hidden(&mut self, show_hidden: bool) {
        if self.show_hidden != show_hidden {
            self.show_hidden = show_hidden;
            self.refresh();
        }
    }

    pub fn toggle_dir(&mut self, dir: &Path) {
        if self.expanded.contains(dir) {
            self.expanded.remove(dir);
        } else {
            self.expanded.insert(dir.to_path_buf());
        }
        self.rebuild_tree();
    }

    pub fn refresh(&mut self) {
        self.rebuild_tree();
        self.rebuild_quick_index();
    }

    fn rebuild_tree(&mut self) {
        self.entries.clear();
        let Some(root) = self.root.clone() else {
            return;
        };
        self.collect_dir(&root, 0);
    }

    fn collect_dir(&mut self, dir: &Path, depth: usize) {
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };

        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for entry in read_dir.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            if !self.show_hidden && name.starts_with('.') {
                continue;
            }
            if is_noisy_dir(&name) && !self.show_hidden {
                continue;
            }

            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                dirs.push((name, path));
            } else {
                files.push((name, path));
            }
        }

        dirs.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
        files.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));

        for (name, path) in dirs {
            let is_expanded = self.expanded.contains(&path);
            self.entries.push(TreeEntry {
                name,
                path: path.clone(),
                is_dir: true,
                depth,
            });
            if is_expanded && depth < 12 {
                self.collect_dir(&path, depth + 1);
            }
        }

        for (name, path) in files {
            self.entries.push(TreeEntry {
                name,
                path,
                is_dir: false,
                depth,
            });
        }
    }

    fn rebuild_quick_index(&mut self) {
        self.quick_files.clear();
        let Some(root) = self.root.clone() else {
            return;
        };

        let walker = WalkBuilder::new(&root)
            .hidden(!self.show_hidden)
            .git_ignore(true)
            .git_global(true)
            .git_exclude(true)
            .max_depth(Some(12))
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                name != ".git"
            })
            .build();

        for entry in walker.flatten() {
            if self.quick_files.len() >= MAX_QUICK_OPEN_FILES {
                break;
            }
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                let path = entry.into_path();
                let rel = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .to_string();
                let lower = rel.to_ascii_lowercase();
                self.quick_files.push(QuickFile {
                    rel_display: rel,
                    lower,
                    path,
                });
            }
        }

        self.quick_files.sort_by(|a, b| a.lower.cmp(&b.lower));
    }

    pub fn filtered_quick_files(&self, query: &str, limit: usize) -> Vec<&QuickFile> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.quick_files.iter().take(limit).collect();
        }

        let mut scored: Vec<(i32, &QuickFile)> = self
            .quick_files
            .iter()
            .filter_map(|f| fuzzy_score(&q, &f.lower).map(|score| (score, f)))
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.lower.cmp(&b.1.lower)));
        scored.into_iter().take(limit).map(|(_, f)| f).collect()
    }
}

fn is_noisy_dir(name: &str) -> bool {
    matches!(
        name,
        "node_modules" | "target" | ".git" | "__pycache__" | ".venv" | "venv" | "dist" | ".next"
    )
}

pub fn fuzzy_score(needle: &str, haystack: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }

    let mut score = 0i32;
    let mut h_idx = 0usize;
    let h_bytes = haystack.as_bytes();
    let mut consecutive = 0i32;

    let file_start = haystack.rfind('/').map(|i| i + 1).unwrap_or(0);

    for nb in needle.bytes() {
        let mut found = None;
        for (offset, &hb) in h_bytes[h_idx..].iter().enumerate() {
            if hb == nb {
                found = Some(h_idx + offset);
                break;
            }
        }
        let pos = found?;
        if pos == h_idx {
            consecutive += 1;
            score += 8 + consecutive * 4;
        } else {
            consecutive = 0;
            score += 2;
        }
        if pos == file_start || (pos > 0 && matches!(h_bytes[pos - 1], b'/' | b'_' | b'-' | b'.'))
        {
            score += 12;
        }
        if pos >= file_start {
            score += 6;
        }
        h_idx = pos + 1;
    }

    if haystack[file_start..].starts_with(needle) {
        score += 40;
    } else if haystack.contains(needle) {
        score += 15;
    }

    score -= (haystack.len() as i32) / 6;
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_score_ranks_filename_prefix_higher() {
        let exact = fuzzy_score("main", "src/main.rs").unwrap();
        let scattered = fuzzy_score("main", "src/m_a_i_n_helper/other.rs").unwrap();
        assert!(exact > scattered);
        assert!(fuzzy_score("zzz", "src/main.rs").is_none());
    }
}
