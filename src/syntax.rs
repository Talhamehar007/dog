use crate::config::ThemeId;
use crate::document::SearchMatch;
use crate::theme::Palette;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Galley};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use syntect::highlighting::{FontStyle, HighlightIterator, HighlightState, Highlighter, Style};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;
use two_face::theme::EmbeddedLazyThemeSet;

const MAX_HIGHLIGHT_BYTES: usize = 2 * 1024 * 1024;
const MAX_HIGHLIGHT_LINES: usize = 25_000;

#[derive(Clone)]
struct CachedSpan {
    len: usize,
    color: Color32,
    italics: bool,
}

#[derive(Clone)]
struct CachedLine {
    raw: String,
    spans: Vec<CachedSpan>,
    end_parse: ParseState,
    end_highlight: HighlightState,
}

struct DocSyntaxCache {
    syntax_name: String,
    theme_id: ThemeId,
    lines: Vec<CachedLine>,
}

#[derive(Clone, PartialEq)]
struct GalleyKey {
    doc_id: u64,
    revision: u64,
    syntax_name: String,
    theme_id: ThemeId,
    font_size_bits: u32,
    wrap_width_bits: u32,
    search_hash: u64,
}

pub struct SyntaxEngine {
    syntax_set: SyntaxSet,
    theme_set: EmbeddedLazyThemeSet,
    all_language_names: Vec<String>,
    line_caches: HashMap<u64, DocSyntaxCache>,
    galley_cache: HashMap<u64, (GalleyKey, Arc<Galley>)>,
}

impl SyntaxEngine {
    pub fn new() -> Self {
        let syntax_set = two_face::syntax::extra_newlines();
        let theme_set = two_face::theme::extra();

        let mut names: Vec<String> = syntax_set
            .syntaxes()
            .iter()
            .filter(|s| !s.hidden)
            .map(|s| s.name.clone())
            .collect();
        names.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
        names.dedup();

        Self {
            syntax_set,
            theme_set,
            all_language_names: names,
            line_caches: HashMap::new(),
            galley_cache: HashMap::new(),
        }
    }

    pub fn language_names(&self) -> &[String] {
        &self.all_language_names
    }

    pub fn evict_doc(&mut self, doc_id: u64) {
        self.line_caches.remove(&doc_id);
        self.galley_cache.remove(&doc_id);
    }

    pub fn detect_for_path_and_text(&self, path: Option<&Path>, text: &str) -> String {
        if let Some(p) = path {
            if let Some(name) = self.find_syntax_for_path(p) {
                return name;
            }
        }
        if let Some(first_line) = text.lines().next() {
            if let Some(syn) = self.syntax_set.find_syntax_by_first_line(first_line) {
                return syn.name.clone();
            }
            let trimmed = first_line.trim_start();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                if let Some(syn) = self.syntax_set.find_syntax_by_extension("json") {
                    return syn.name.clone();
                }
            } else if trimmed.starts_with("diff --git") || trimmed.starts_with("--- ") {
                if let Some(syn) = self.syntax_set.find_syntax_by_extension("diff") {
                    return syn.name.clone();
                }
            } else if trimmed.starts_with("<?xml") || trimmed.starts_with("<!DOCTYPE html") {
                if let Some(syn) = self.syntax_set.find_syntax_by_extension("html") {
                    return syn.name.clone();
                }
            }
        }
        self.syntax_set.find_syntax_plain_text().name.clone()
    }

    pub fn resolve_lang_flag(&self, token: &str) -> Option<String> {
        if let Some(s) = self.syntax_set.find_syntax_by_token(token) {
            return Some(s.name.clone());
        }
        let lower = token.to_ascii_lowercase();
        self.syntax_set
            .syntaxes()
            .iter()
            .find(|s| s.name.to_ascii_lowercase() == lower)
            .map(|s| s.name.clone())
    }

    fn find_syntax_for_path(&self, path: &Path) -> Option<String> {
        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let lower_name = file_name.to_ascii_lowercase();

        let alias_token = match lower_name.as_str() {
            "dockerfile" | "containerfile" => Some("Dockerfile"),
            "makefile" | "gnumakefile" => Some("Makefile"),
            "cmakelists.txt" => Some("CMake"),
            "cargo.lock" | "pyproject.toml" => Some("toml"),
            ".zshrc" | ".bashrc" | ".bash_profile" | ".zprofile" | ".env" | ".env.local"
            | ".env.example" => Some("sh"),
            ".gitignore" | ".dockerignore" => Some("gitignore"),
            "justfile" => Some("Makefile"),
            "podfile" | "gemfile" | "rakefile" | "vagrantfile" => Some("rb"),
            _ => None,
        };
        if let Some(tok) = alias_token {
            if let Some(s) = self.syntax_set.find_syntax_by_token(tok) {
                return Some(s.name.clone());
            }
        }

        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if let Some(s) = self.syntax_set.find_syntax_by_extension(ext) {
                return Some(s.name.clone());
            }
            let mapped = match ext.to_ascii_lowercase().as_str() {
                "mjs" | "cjs" => Some("js"),
                "mts" | "cts" => Some("ts"),
                "mdx" => Some("md"),
                "metal" | "wgsl" | "glsl" | "frag" | "vert" => Some("c++"),
                "jsonl" | "ndjson" | "jsonc" => Some("json"),
                "plist" | "xcconfig" => Some("xml"),
                "lock" => Some("toml"),
                "zsh" => Some("sh"),
                _ => None,
            };
            if let Some(m) = mapped {
                if let Some(s) = self.syntax_set.find_syntax_by_extension(m) {
                    return Some(s.name.clone());
                }
            }
        }

        self.syntax_set
            .find_syntax_by_extension(file_name)
            .map(|s| s.name.clone())
    }

    fn syntax_ref(&self, name: &str) -> &SyntaxReference {
        self.syntax_set
            .find_syntax_by_name(name)
            .or_else(|| self.syntax_set.find_syntax_by_token(name))
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout_document(
        &mut self,
        ui: &egui::Ui,
        doc_id: u64,
        revision: u64,
        text: &str,
        syntax_name: &str,
        theme_id: ThemeId,
        palette: &Palette,
        font_size: f32,
        wrap_width: f32,
        matches: &[SearchMatch],
        active_match: Option<usize>,
    ) -> Arc<Galley> {
        let search_hash = hash_search_overlay(matches, active_match);
        let key = GalleyKey {
            doc_id,
            revision,
            syntax_name: syntax_name.to_string(),
            theme_id,
            font_size_bits: font_size.to_bits(),
            wrap_width_bits: wrap_width.to_bits(),
            search_hash,
        };

        if let Some((cached_key, galley)) = self.galley_cache.get(&doc_id) {
            if cached_key == &key {
                return Arc::clone(galley);
            }
        }

        let job = self.build_layout_job(
            doc_id,
            text,
            syntax_name,
            theme_id,
            palette,
            font_size,
            wrap_width,
            matches,
            active_match,
        );

        let galley = ui.fonts(|f| f.layout_job(job));
        self.galley_cache.insert(doc_id, (key, Arc::clone(&galley)));
        galley
    }

    #[allow(clippy::too_many_arguments)]
    fn build_layout_job(
        &mut self,
        doc_id: u64,
        text: &str,
        syntax_name: &str,
        theme_id: ThemeId,
        palette: &Palette,
        font_size: f32,
        wrap_width: f32,
        matches: &[SearchMatch],
        active_match: Option<usize>,
    ) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap_width;
        let font_id = FontId::new(font_size, FontFamily::Monospace);

        if text.is_empty() {
            return job;
        }

        // Fast path for huge files or Hex/Plain Text
        let too_large = text.len() > MAX_HIGHLIGHT_BYTES
            || text.bytes().filter(|&b| b == b'\n').count() > MAX_HIGHLIGHT_LINES;
        if too_large || syntax_name == "Plain Text" || syntax_name == "Hex" {
            let fg = if syntax_name == "Hex" {
                palette.fg_primary
            } else {
                palette.fg_primary
            };
            append_with_search_highlights(
                &mut job,
                text,
                0,
                fg,
                false,
                &font_id,
                palette,
                matches,
                active_match,
            );
            return job;
        }

        // Incremental reuse of cached lines when doc/syntax/theme match
        let existing = self.line_caches.remove(&doc_id);
        let reusable = existing.filter(|c| c.syntax_name == syntax_name && c.theme_id == theme_id);

        let syntax = self.syntax_ref(syntax_name);
        let theme = self.theme_set.get(palette.syntect_theme);
        let highlighter = Highlighter::new(theme);

        let new_lines: Vec<&str> = LinesWithEndings::from(text).collect();

        let mut updated_lines: Vec<CachedLine> = Vec::with_capacity(new_lines.len());

        let mut prefix_len = 0usize;
        if let Some(ref prev) = reusable {
            while prefix_len < new_lines.len()
                && prefix_len < prev.lines.len()
                && prev.lines[prefix_len].raw == new_lines[prefix_len]
            {
                updated_lines.push(prev.lines[prefix_len].clone());
                prefix_len += 1;
            }
        }

        let (mut parse_state, mut highlight_state) = if prefix_len > 0 {
            let last = &updated_lines[prefix_len - 1];
            (last.end_parse.clone(), last.end_highlight.clone())
        } else {
            (
                ParseState::new(syntax),
                HighlightState::new(&highlighter, ScopeStack::new()),
            )
        };

        let old_lines = reusable.map(|r| r.lines).unwrap_or_default();
        let line_delta = new_lines.len() as isize - old_lines.len() as isize;

        let mut idx = prefix_len;
        while idx < new_lines.len() {
            let line = new_lines[idx];
            let ops = parse_state
                .parse_line(line, &self.syntax_set)
                .unwrap_or_default();
            let spans: Vec<CachedSpan> =
                HighlightIterator::new(&mut highlight_state, &ops, line, &highlighter)
                    .map(|(style, part)| CachedSpan {
                        len: part.len(),
                        color: syntect_color(style, palette),
                        italics: style.font_style.contains(FontStyle::ITALIC),
                    })
                    .collect();

            updated_lines.push(CachedLine {
                raw: line.to_string(),
                spans,
                end_parse: parse_state.clone(),
                end_highlight: highlight_state.clone(),
            });

            // Check if state converged with the corresponding old suffix line
            let old_idx_signed = idx as isize - line_delta;
            if old_idx_signed >= 0 {
                let old_idx = old_idx_signed as usize;
                if old_idx < old_lines.len()
                    && old_lines[old_idx].raw == line
                    && old_lines[old_idx].end_parse == parse_state
                    && old_lines[old_idx].end_highlight == highlight_state
                {
                    let remaining_new = new_lines.len() - (idx + 1);
                    let remaining_old = old_lines.len() - (old_idx + 1);
                    if remaining_new == remaining_old {
                        let suffix_matches = (0..remaining_new)
                            .all(|k| old_lines[old_idx + 1 + k].raw == new_lines[idx + 1 + k]);
                        if suffix_matches {
                            updated_lines.extend_from_slice(&old_lines[old_idx + 1..]);
                            break;
                        }
                    }
                }
            }

            idx += 1;
        }

        // Emit LayoutJob from updated_lines
        let mut byte_cursor = 0usize;
        for line in &updated_lines {
            let mut line_offset = 0usize;
            for span in &line.spans {
                let end = (line_offset + span.len).min(line.raw.len());
                if end > line_offset {
                    let slice = &line.raw[line_offset..end];
                    append_with_search_highlights(
                        &mut job,
                        slice,
                        byte_cursor + line_offset,
                        span.color,
                        span.italics,
                        &font_id,
                        palette,
                        matches,
                        active_match,
                    );
                }
                line_offset = end;
            }
            byte_cursor += line.raw.len();
        }

        self.line_caches.insert(
            doc_id,
            DocSyntaxCache {
                syntax_name: syntax_name.to_string(),
                theme_id,
                lines: updated_lines,
            },
        );

        job
    }
}

#[allow(clippy::too_many_arguments)]
fn append_with_search_highlights(
    job: &mut LayoutJob,
    slice: &str,
    slice_byte_start: usize,
    fg: Color32,
    italics: bool,
    font_id: &FontId,
    palette: &Palette,
    matches: &[SearchMatch],
    active_match: Option<usize>,
) {
    if matches.is_empty() {
        job.append(
            slice,
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: fg,
                italics,
                ..Default::default()
            },
        );
        return;
    }

    let slice_byte_end = slice_byte_start + slice.len();
    let first_idx = matches.partition_point(|m| m.byte_end <= slice_byte_start);

    let mut pos = slice_byte_start;
    for (idx, m) in matches.iter().enumerate().skip(first_idx) {
        if m.byte_start >= slice_byte_end {
            break;
        }
        let hl_start = m.byte_start.max(pos);
        let hl_end = m.byte_end.min(slice_byte_end);

        if hl_start > pos {
            let part = &slice[(pos - slice_byte_start)..(hl_start - slice_byte_start)];
            job.append(
                part,
                0.0,
                TextFormat {
                    font_id: font_id.clone(),
                    color: fg,
                    italics,
                    ..Default::default()
                },
            );
        }

        if hl_end > hl_start {
            let part = &slice[(hl_start - slice_byte_start)..(hl_end - slice_byte_start)];
            let bg = if active_match == Some(idx) {
                palette.bg_match_active
            } else {
                palette.bg_match
            };
            job.append(
                part,
                0.0,
                TextFormat {
                    font_id: font_id.clone(),
                    color: fg,
                    background: bg,
                    italics,
                    ..Default::default()
                },
            );
        }

        pos = hl_end;
    }

    if pos < slice_byte_end {
        let part = &slice[(pos - slice_byte_start)..];
        job.append(
            part,
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: fg,
                italics,
                ..Default::default()
            },
        );
    }
}

fn syntect_color(style: Style, palette: &Palette) -> Color32 {
    let c = style.foreground;
    if c.a == 0 {
        palette.fg_primary
    } else {
        Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
    }
}

fn hash_search_overlay(matches: &[SearchMatch], active: Option<usize>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(&mut h, matches.len() as u64);
    mix(&mut h, active.map(|a| a as u64 + 1).unwrap_or(0));
    for m in matches.iter().take(64) {
        mix(&mut h, m.byte_start as u64);
        mix(&mut h, m.byte_end as u64);
    }
    h
}

pub fn comment_prefix_for_syntax(syntax_name: &str) -> &'static str {
    let lower = syntax_name.to_ascii_lowercase();
    if lower.contains("python")
        || lower.contains("ruby")
        || lower.contains("shell")
        || lower.contains("bash")
        || lower.contains("zsh")
        || lower.contains("yaml")
        || lower.contains("toml")
        || lower.contains("docker")
        || lower.contains("make")
        || lower.contains("cmake")
        || lower.contains("perl")
        || lower.contains("elixir")
        || lower.contains("nix")
        || lower.contains("r ")
        || lower == "r"
        || lower.contains("powershell")
    {
        "#"
    } else if lower.contains("sql")
        || lower.contains("lua")
        || lower.contains("haskell")
        || lower.contains("elm")
    {
        "--"
    } else if lower.contains("lisp")
        || lower.contains("clojure")
        || lower.contains("scheme")
        || lower.contains("ini")
        || lower.contains("assembly")
    {
        ";"
    } else if lower.contains("latex") || lower.contains("tex") || lower.contains("erlang") {
        "%"
    } else {
        "//"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_popular_languages() {
        let engine = SyntaxEngine::new();
        assert!(engine.language_names().len() > 100);
        assert!(engine
            .detect_for_path_and_text(Some(Path::new("main.rs")), "")
            .contains("Rust"));
        assert!(engine
            .detect_for_path_and_text(Some(Path::new("app.tsx")), "")
            .contains("TypeScript"));
        assert!(engine
            .detect_for_path_and_text(Some(Path::new("script.py")), "")
            .contains("Python"));
        assert!(engine
            .detect_for_path_and_text(Some(Path::new("Dockerfile")), "")
            .contains("Dockerfile"));
        assert!(engine
            .detect_for_path_and_text(None, "#!/usr/bin/env python3\nprint(1)\n")
            .contains("Python"));
    }
}
