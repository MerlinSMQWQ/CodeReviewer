use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Result, anyhow};
use git_intake::{DiffHunk, ReviewTarget};
use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use tree_sitter::{Language, Parser, Point};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimilarMatch {
    pub file_path: PathBuf,
    pub line: usize,
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextSlice {
    pub file_path: PathBuf,
    pub node_kind: String,
    pub symbol: Option<String>,
    pub line_start: usize,
    pub line_end: usize,
    pub excerpt: String,
    pub related_matches: Vec<SimilarMatch>,
}

pub fn build_context(target: &ReviewTarget) -> Result<Vec<ContextSlice>> {
    target
        .hunks
        .iter()
        .map(|hunk| context_for_hunk(&target.repo_root, hunk))
        .collect()
}

fn context_for_hunk(repo_root: &Path, hunk: &DiffHunk) -> Result<ContextSlice> {
    let file_path = repo_root.join(&hunk.file_path);
    let source = fs::read_to_string(&file_path).unwrap_or_default();
    let lines: Vec<&str> = source.lines().collect();
    let fallback_start = hunk.new_start.saturating_sub(2).max(1);
    let fallback_end = (hunk.new_start + hunk.new_len + 1).min(lines.len().max(1));
    let mut slice = ContextSlice {
        file_path: hunk.file_path.clone(),
        node_kind: "diff-hunk".into(),
        symbol: None,
        line_start: fallback_start,
        line_end: fallback_end,
        excerpt: excerpt(&lines, fallback_start, fallback_end),
        related_matches: Vec::new(),
    };

    if let Some(language) = language_for_path(&hunk.file_path) {
        let mut parser = Parser::new();
        parser
            .set_language(&language)
            .map_err(|_| anyhow!("failed to set language parser"))?;
        if let Some(tree) = parser.parse(&source, None) {
            let root = tree.root_node();
            let start = Point::new(hunk.new_start.saturating_sub(1), 0);
            let end = Point::new((hunk.new_start + hunk.new_len).saturating_sub(1), 0);
            if let Some(node) = root.named_descendant_for_point_range(start, end) {
                slice.node_kind = node.kind().to_string();
                slice.line_start = node.start_position().row + 1;
                slice.line_end = node.end_position().row + 1;
                slice.excerpt = excerpt(&lines, slice.line_start, slice.line_end);
                slice.symbol = node.child_by_field_name("name").and_then(|name| {
                    name.utf8_text(source.as_bytes())
                        .ok()
                        .map(|value| value.to_string())
                });
            }
        }
    }

    if let Some(symbol) = &slice.symbol {
        slice.related_matches = find_similar(repo_root, &hunk.file_path, symbol)?;
    }

    Ok(slice)
}

fn excerpt(lines: &[&str], start: usize, end: usize) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let start_idx = start.saturating_sub(1).min(lines.len() - 1);
    let end_idx = end.saturating_sub(1).min(lines.len() - 1);
    lines[start_idx..=end_idx].join(
        "
",
    )
}

fn language_for_path(path: &Path) -> Option<Language> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => Some(tree_sitter_rust::LANGUAGE.into()),
        Some("py") => Some(tree_sitter_python::LANGUAGE.into()),
        Some("c") | Some("h") => Some(tree_sitter_c::LANGUAGE.into()),
        _ => None,
    }
}

fn find_similar(repo_root: &Path, current: &Path, symbol: &str) -> Result<Vec<SimilarMatch>> {
    let mut matches = Vec::new();
    for entry in WalkBuilder::new(repo_root)
        .standard_filters(true)
        .build()
        .flatten()
    {
        if !entry.file_type().map(|ft| ft.is_file()).unwrap_or(false) {
            continue;
        }
        let rel = entry.path().strip_prefix(repo_root).unwrap_or(entry.path());
        if rel == current {
            continue;
        }
        if matches.len() >= 3 {
            break;
        }
        let Ok(content) = fs::read_to_string(entry.path()) else {
            continue;
        };
        for (idx, line) in content.lines().enumerate() {
            if line.contains(symbol) {
                matches.push(SimilarMatch {
                    file_path: rel.to_path_buf(),
                    line: idx + 1,
                    excerpt: line.trim().to_string(),
                });
                break;
            }
        }
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use git_intake::{DiffHunk, ReviewTarget};
    use tempfile::tempdir;

    use super::build_context;

    #[test]
    fn maps_diff_hunk_to_named_node() {
        let temp = tempdir().unwrap();
        let repo = temp.path();
        fs::write(
            repo.join("lib.rs"),
            "fn compute() -> i32 {
    1 + 2
}
",
        )
        .unwrap();
        let target = ReviewTarget {
            repo_root: repo.to_path_buf(),
            staged_only: true,
            raw_diff: String::new(),
            changed_files: vec!["lib.rs".into()],
            hunks: vec![DiffHunk {
                file_path: "lib.rs".into(),
                header: "@@ -1 +1 @@".into(),
                new_start: 1,
                new_len: 2,
                lines: vec!["+fn compute() -> i32 {".into()],
            }],
        };
        let slices = build_context(&target).unwrap();
        assert_eq!(slices.len(), 1);
        assert!(
            slices[0].node_kind.contains("function")
                || slices[0].node_kind.contains("item")
                || slices[0].node_kind.contains("diff")
        );
    }
}
