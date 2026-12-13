use regex::{Regex, RegexBuilder};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const BINARY_SAMPLE_LEN: usize = 8192;
const MAX_HEX_DUMP_BYTES: usize = 512 * 1024; // 512 KB preview cap for huge binaries

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            LineEnding::Lf => "LF",
            LineEnding::CrLf => "CRLF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentStyle {
    Spaces(usize),
    Tabs,
}

impl IndentStyle {
    pub fn label(self) -> String {
        match self {
            IndentStyle::Spaces(n) => format!("{n} sp"),
            IndentStyle::Tabs => "Tabs".to_string(),
        }
    }

    pub fn unit(self) -> String {
        match self {
            IndentStyle::Spaces(n) => " ".repeat(n),
            IndentStyle::Tabs => "\t".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub byte_start: usize,
    pub byte_end: usize,
    pub char_start: usize,
    pub char_end: usize,
}

#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    pub query: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub whole_word: bool,
}

pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub text: String,
    pub saved_text_revision: u64,
    pub revision: u64,
    pub syntax_override: Option<String>,
    pub detected_syntax: String,
    pub read_only: bool,
    pub is_binary: bool,
    pub raw_bytes_len: usize,
    pub line_ending: LineEnding,
    pub indent: IndentStyle,
    pub last_disk_mtime: Option<SystemTime>,
    pub externally_modified: bool,
    pub cursor_char: usize,
    pub selection_chars: usize,
}

impl Document {
    pub fn new_empty(id: u64, index: usize) -> Self {
        Self {
            id,
            path: None,
            title: if index == 0 {
                "untitled".to_string()
            } else {
                format!("untitled-{}", index + 1)
            },
            text: String::new(),
            saved_text_revision: 0,
            revision: 0,
            syntax_override: None,
            detected_syntax: "Plain Text".to_string(),
            read_only: false,
            is_binary: false,
            raw_bytes_len: 0,
            line_ending: LineEnding::Lf,
            indent: IndentStyle::Spaces(4),
            last_disk_mtime: None,
            externally_modified: false,
            cursor_char: 0,
            selection_chars: 0,
        }
    }

    pub fn from_stdin(id: u64, content: String, lang_override: Option<String>, read_only: bool) -> Self {
        let raw_bytes_len = content.len();
        let (normalized, eol) = normalize_line_endings(&content);
        let indent = detect_indent(&normalized);
        Self {
            id,
            path: None,
            title: "stdin".to_string(),
            text: normalized,
            saved_text_revision: 0,
            revision: 1,
            syntax_override: lang_override,
            detected_syntax: "Plain Text".to_string(),
            read_only,
            is_binary: false,
            raw_bytes_len,
            line_ending: eol,
            indent,
            last_disk_mtime: None,
            externally_modified: false,
            cursor_char: 0,
            selection_chars: 0,
        }
    }

    pub fn open_file(
        id: u64,
        path: &Path,
        read_only: bool,
        force_text: bool,
    ) -> Result<Self, String> {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let bytes = fs::read(&canonical)
            .map_err(|e| format!("Failed to read {}: {e}", canonical.display()))?;
        let mtime = fs::metadata(&canonical).ok().and_then(|m| m.modified().ok());
        let raw_bytes_len = bytes.len();

        let title = canonical
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| canonical.display().to_string());

        let binary = !force_text && looks_binary(&bytes);
        if binary {
            let dump = format_hex_dump(&bytes);
            return Ok(Self {
                id,
                path: Some(canonical),
                title,
                text: dump,
                saved_text_revision: 0,
                revision: 0,
                syntax_override: Some("Plain Text".to_string()),
                detected_syntax: "Hex".to_string(),
                read_only: true,
                is_binary: true,
                raw_bytes_len,
                line_ending: LineEnding::Lf,
                indent: IndentStyle::Spaces(4),
                last_disk_mtime: mtime,
                externally_modified: false,
                cursor_char: 0,
                selection_chars: 0,
            });
        }

        let raw_str = match std::str::from_utf8(&bytes) {
            Ok(s) => s.strip_prefix('\u{feff}').unwrap_or(s).to_string(),
            Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
        };

        let (normalized, eol) = normalize_line_endings(&raw_str);
        let indent = detect_indent(&normalized);

        Ok(Self {
            id,
            path: Some(canonical),
            title,
            text: normalized,
            saved_text_revision: 0,
            revision: 0,
            syntax_override: None,
            detected_syntax: "Plain Text".to_string(),
            read_only,
            is_binary: false,
            raw_bytes_len,
            line_ending: eol,
            indent,
            last_disk_mtime: mtime,
            externally_modified: false,
            cursor_char: 0,
            selection_chars: 0,
        })
    }

    pub fn is_dirty(&self) -> bool {
        !self.is_binary && self.revision != self.saved_text_revision
    }

    pub fn mark_edited(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.raw_bytes_len = self.text.len();
    }

    pub fn active_syntax_name(&self) -> &str {
        if self.is_binary {
            "Hex"
        } else {
            self.syntax_override
                .as_deref()
                .unwrap_or(&self.detected_syntax)
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("No file path set".to_string());
        };
        self.save_to(&path)
    }

    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        if self.is_binary {
            return Err("Cannot save binary hex preview as source text".to_string());
        }

        let payload = match self.line_ending {
            LineEnding::Lf => self.text.clone(),
            LineEnding::CrLf => self.text.replace('\n', "\r\n"),
        };

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create directory: {e}"))?;
            }
        }

        fs::write(path, payload.as_bytes())
            .map_err(|e| format!("Failed to save {}: {e}", path.display()))?;

        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.title = canonical
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| canonical.display().to_string());
        self.last_disk_mtime = fs::metadata(&canonical).ok().and_then(|m| m.modified().ok());
        self.path = Some(canonical);
        self.saved_text_revision = self.revision;
        self.raw_bytes_len = payload.len();
        self.externally_modified = false;
        Ok(())
    }

    pub fn reload_from_disk(&mut self, force_text: bool) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("Untitled buffer has no file on disk".to_string());
        };
        let fresh = Self::open_file(self.id, &path, self.read_only && !force_text, force_text)?;
        self.text = fresh.text;
        self.is_binary = fresh.is_binary;
        self.raw_bytes_len = fresh.raw_bytes_len;
        self.line_ending = fresh.line_ending;
        self.indent = fresh.indent;
        self.last_disk_mtime = fresh.last_disk_mtime;
        self.externally_modified = false;
        self.revision = self.revision.wrapping_add(1);
        self.saved_text_revision = self.revision;
        if force_text {
            self.syntax_override = None;
            self.read_only = false;
        }
        Ok(())
    }

    pub fn check_external_change(&mut self) {
        let Some(path) = &self.path else {
            return;
        };
        let current_mtime = fs::metadata(path).ok().and_then(|m| m.modified().ok());
        if current_mtime.is_some() && current_mtime != self.last_disk_mtime {
            self.externally_modified = true;
        }
    }

    pub fn line_count(&self) -> usize {
        self.text.bytes().filter(|&b| b == b'\n').count() + 1
    }

    pub fn cursor_line_col(&self) -> (usize, usize) {
        char_index_to_line_col(&self.text, self.cursor_char)
    }
}

pub fn normalize_line_endings(input: &str) -> (String, LineEnding) {
    if input.contains("\r\n") {
        (input.replace("\r\n", "\n"), LineEnding::CrLf)
    } else {
        (input.to_string(), LineEnding::Lf)
    }
}

pub fn detect_indent(text: &str) -> IndentStyle {
    let mut tab_lines = 0usize;
    let mut two_space = 0usize;
    let mut four_space = 0usize;

    for line in text.lines().take(250) {
        if line.starts_with('\t') {
            tab_lines += 1;
        } else if line.starts_with("    ") {
            four_space += 1;
        } else if line.starts_with("  ") && !line.starts_with("   ") {
            two_space += 1;
        }
    }

    if tab_lines > two_space && tab_lines > four_space && tab_lines >= 2 {
        IndentStyle::Tabs
    } else if two_space > four_space {
        IndentStyle::Spaces(2)
    } else {
        IndentStyle::Spaces(4)
    }
}

pub fn looks_binary(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let sample = &bytes[..bytes.len().min(BINARY_SAMPLE_LEN)];
    if sample.contains(&0) {
        return true;
    }
    if std::str::from_utf8(sample).is_ok() {
        return false;
    }
    let non_text = sample
        .iter()
        .filter(|&&b| b < 0x09 || (b > 0x0d && b < 0x20))
        .count();
    non_text * 10 > sample.len() * 3
}

pub fn format_hex_dump(bytes: &[u8]) -> String {
    let shown = bytes.len().min(MAX_HEX_DUMP_BYTES);
    let mut out = String::with_capacity(shown * 5 + 128);
    for (row_idx, chunk) in bytes[..shown].chunks(16).enumerate() {
        let offset = row_idx * 16;
        out.push_str(&format!("{offset:08x}  "));
        for i in 0..16 {
            if i == 8 {
                out.push(' ');
            }
            if let Some(&b) = chunk.get(i) {
                out.push_str(&format!("{b:02x} "));
            } else {
                out.push_str("   ");
            }
        }
        out.push_str(" |");
        for &b in chunk {
            if (0x20..=0x7e).contains(&b) {
                out.push(b as char);
            } else {
                out.push('.');
            }
        }
        out.push_str("|\n");
    }
    if bytes.len() > shown {
        out.push_str(&format!(
            "\n... truncated: showing first {} of {} ({} remaining) ...\n",
            format_bytes(shown),
            format_bytes(bytes.len()),
            format_bytes(bytes.len() - shown)
        ));
    }
    out
}

pub fn format_bytes(len: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if len < 1024 {
        format!("{len} B")
    } else if (len as f64) < MB {
        format!("{:.1} KB", len as f64 / KB)
    } else {
        format!("{:.2} MB", len as f64 / MB)
    }
}

pub fn char_index_to_line_col(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

pub fn line_to_char_offset(text: &str, target_line_1based: usize) -> usize {
    if target_line_1based <= 1 {
        return 0;
    }
    let mut current_line = 1usize;
    for (char_idx, ch) in text.chars().enumerate() {
        if ch == '\n' {
            current_line += 1;
            if current_line == target_line_1based {
                return char_idx + 1;
            }
        }
    }
    text.chars().count()
}

pub fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

pub fn build_search_regex(search: &SearchQuery) -> Result<Option<Regex>, String> {
    if search.query.is_empty() {
        return Ok(None);
    }
    let mut pattern = if search.use_regex {
        search.query.clone()
    } else {
        regex::escape(&search.query)
    };
    if search.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    RegexBuilder::new(&pattern)
        .case_insensitive(!search.case_sensitive)
        .multi_line(true)
        .build()
        .map(Some)
        .map_err(|e| e.to_string())
}

pub fn find_matches(text: &str, search: &SearchQuery) -> Result<Vec<SearchMatch>, String> {
    let Some(re) = build_search_regex(search)? else {
        return Ok(Vec::new());
    };

    let mut matches = Vec::new();
    let mut last_byte = 0usize;
    let mut last_char = 0usize;

    for m in re.find_iter(text) {
        if m.start() == m.end() {
            continue;
        }
        let delta_start = text[last_byte..m.start()].chars().count();
        let char_start = last_char + delta_start;
        let delta_len = text[m.start()..m.end()].chars().count();
        let char_end = char_start + delta_len;

        matches.push(SearchMatch {
            byte_start: m.start(),
            byte_end: m.end(),
            char_start,
            char_end,
        });

        last_byte = m.end();
        last_char = char_end;
    }

    Ok(matches)
}

pub fn replace_all_matches(text: &mut String, search: &SearchQuery) -> Result<usize, String> {
    let Some(re) = build_search_regex(search)? else {
        return Ok(0);
    };
    let count = re.find_iter(text).filter(|m| m.start() != m.end()).count();
    if count == 0 {
        return Ok(0);
    }
    let replaced = if search.use_regex {
        re.replace_all(text, search.replacement.as_str()).into_owned()
    } else {
        re.replace_all(text, regex::NoExpand(&search.replacement))
            .into_owned()
    };
    *text = replaced;
    Ok(count)
}

/// Indent or unindent lines covered by `[sel_start_char, sel_end_char)`.
/// Returns the new `(start_char, end_char)` selection.
pub fn indent_lines(
    text: &mut String,
    sel_start_char: usize,
    sel_end_char: usize,
    indent: IndentStyle,
    unindent: bool,
) -> (usize, usize) {
    let unit = indent.unit();
    let unit_chars = unit.chars().count();

    if !unindent && sel_start_char == sel_end_char {
        let byte_pos = char_to_byte_idx(text, sel_start_char);
        text.insert_str(byte_pos, &unit);
        let next = sel_start_char + unit_chars;
        return (next, next);
    }

    let start_byte = char_to_byte_idx(text, sel_start_char);
    let end_byte = char_to_byte_idx(text, sel_end_char);
    let block_start = text[..start_byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let block_end = if end_byte > start_byte && text[..end_byte].ends_with('\n') {
        end_byte - 1
    } else {
        text[end_byte..]
            .find('\n')
            .map(|i| end_byte + i)
            .unwrap_or(text.len())
    };

    let block = &text[block_start..block_end];
    let mut rebuilt = String::with_capacity(block.len() + 64);
    let mut first_delta: isize = 0;
    let mut total_delta: isize = 0;

    for (idx, line) in block.split('\n').enumerate() {
        if idx > 0 {
            rebuilt.push('\n');
        }
        if unindent {
            let removed = if let Some(rest) = line.strip_prefix('\t') {
                rebuilt.push_str(rest);
                1usize
            } else {
                let spaces = line.chars().take_while(|&c| c == ' ').count();
                let take = match indent {
                    IndentStyle::Spaces(n) => spaces.min(n),
                    IndentStyle::Tabs => spaces.min(4),
                };
                rebuilt.push_str(&line[take..]);
                take
            };
            if idx == 0 {
                first_delta = -(removed as isize);
            }
            total_delta -= removed as isize;
        } else {
            rebuilt.push_str(&unit);
            rebuilt.push_str(line);
            if idx == 0 {
                first_delta = unit_chars as isize;
            }
            total_delta += unit_chars as isize;
        }
    }

    text.replace_range(block_start..block_end, &rebuilt);
    let new_start = (sel_start_char as isize + first_delta).max(0) as usize;
    let new_end = (sel_end_char as isize + total_delta).max(new_start as isize) as usize;
    (new_start, new_end)
}

/// Insert a newline with smart auto-indentation at `[sel_start_char, sel_end_char)`.
/// Returns the new cursor char index.
pub fn insert_auto_indented_newline(
    text: &mut String,
    sel_start_char: usize,
    sel_end_char: usize,
    indent: IndentStyle,
) -> usize {
    let start_byte = char_to_byte_idx(text, sel_start_char);
    let end_byte = char_to_byte_idx(text, sel_end_char);
    let line_start = text[..start_byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let prefix_before_cursor = &text[line_start..start_byte];
    let leading_ws: String = prefix_before_cursor
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();

    let trimmed = prefix_before_cursor.trim_end();
    let extra = if trimmed.ends_with('{')
        || trimmed.ends_with(':')
        || trimmed.ends_with('(')
        || trimmed.ends_with('[')
    {
        indent.unit()
    } else {
        String::new()
    };

    let inserted = format!("\n{leading_ws}{extra}");
    let inserted_chars = inserted.chars().count();
    text.replace_range(start_byte..end_byte, &inserted);
    sel_start_char + inserted_chars
}

/// Toggle single-line comment prefix (e.g. `//`, `#`, `--`) on covered lines.
pub fn toggle_line_comment(
    text: &mut String,
    sel_start_char: usize,
    sel_end_char: usize,
    prefix: &str,
) -> (usize, usize) {
    let start_byte = char_to_byte_idx(text, sel_start_char);
    let end_byte = char_to_byte_idx(text, sel_end_char);
    let block_start = text[..start_byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let block_end = text[end_byte..]
        .find('\n')
        .map(|i| end_byte + i)
        .unwrap_or(text.len());

    let block = &text[block_start..block_end];
    let lines: Vec<&str> = block.split('\n').collect();
    let all_commented = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .all(|l| l.trim_start().starts_with(prefix));

    let prefix_space = format!("{prefix} ");
    let mut rebuilt = String::with_capacity(block.len() + lines.len() * (prefix.len() + 2));
    let mut first_delta: isize = 0;
    let mut total_delta: isize = 0;

    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            rebuilt.push('\n');
        }
        let ws_len = line.len() - line.trim_start().len();
        let ws = &line[..ws_len];
        let rest = &line[ws_len..];

        if rest.is_empty() {
            rebuilt.push_str(line);
            continue;
        }

        if all_commented {
            if let Some(stripped) = rest.strip_prefix(&prefix_space) {
                rebuilt.push_str(ws);
                rebuilt.push_str(stripped);
                let d = -(prefix_space.chars().count() as isize);
                if idx == 0 {
                    first_delta = d;
                }
                total_delta += d;
            } else if let Some(stripped) = rest.strip_prefix(prefix) {
                rebuilt.push_str(ws);
                rebuilt.push_str(stripped);
                let d = -(prefix.chars().count() as isize);
                if idx == 0 {
                    first_delta = d;
                }
                total_delta += d;
            } else {
                rebuilt.push_str(line);
            }
        } else {
            rebuilt.push_str(ws);
            rebuilt.push_str(&prefix_space);
            rebuilt.push_str(rest);
            let d = prefix_space.chars().count() as isize;
            if idx == 0 {
                first_delta = d;
            }
            total_delta += d;
        }
    }

    text.replace_range(block_start..block_end, &rebuilt);
    let new_start = (sel_start_char as isize + first_delta).max(0) as usize;
    let new_end = (sel_end_char as isize + total_delta).max(new_start as isize) as usize;
    (new_start, new_end)
}

/// Duplicate the current line (or line block). Returns new cursor position.
pub fn duplicate_lines(text: &mut String, sel_start_char: usize, sel_end_char: usize) -> (usize, usize) {
    let start_byte = char_to_byte_idx(text, sel_start_char);
    let end_byte = char_to_byte_idx(text, sel_end_char);
    let block_start = text[..start_byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let block_end = text[end_byte..]
        .find('\n')
        .map(|i| end_byte + i)
        .unwrap_or(text.len());

    let block = text[block_start..block_end].to_string();
    let inserted = format!("\n{block}");
    let shift_chars = inserted.chars().count();
    text.insert_str(block_end, &inserted);
    (sel_start_char + shift_chars, sel_end_char + shift_chars)
}

/// Parse `path:line` syntax (e.g. `src/main.rs:42`) only when the raw path doesn't exist.
pub fn parse_path_with_line(raw: &str) -> (PathBuf, Option<usize>) {
    let direct = PathBuf::from(raw);
    if direct.exists() {
        return (direct, None);
    }
    if let Some((path_part, line_part)) = raw.rsplit_once(':') {
        if let Ok(line_num) = line_part.parse::<usize>() {
            if !path_part.is_empty() && line_num > 0 {
                return (PathBuf::from(path_part), Some(line_num));
            }
        }
    }
    (direct, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indent_and_unindent_roundtrip() {
        let mut s = "fn main() {\n    hi();\n}".to_string();
        let len = s.len();
        let (a, b) = indent_lines(&mut s, 0, len, IndentStyle::Spaces(4), false);
        assert!(s.starts_with("    fn main()"));
        let (a2, b2) = indent_lines(&mut s, a, b, IndentStyle::Spaces(4), true);
        assert_eq!(s, "fn main() {\n    hi();\n}");
        assert_eq!((a2, b2), (0, s.len()));
    }

    #[test]
    fn toggle_comment_roundtrip() {
        let mut s = "    let x = 1;\n    let y = 2;".to_string();
        let len = s.len();
        let (a, b) = toggle_line_comment(&mut s, 0, len, "//");
        assert_eq!(s, "    // let x = 1;\n    // let y = 2;");
        toggle_line_comment(&mut s, a, b, "//");
        assert_eq!(s, "    let x = 1;\n    let y = 2;");
    }

    #[test]
    fn auto_indent_increases_after_brace() {
        let mut s = "    if ok {".to_string();
        let len = s.len();
        let next = insert_auto_indented_newline(&mut s, len, len, IndentStyle::Spaces(4));
        assert_eq!(s, "    if ok {\n        ");
        assert_eq!(next, s.len());
    }

    #[test]
    fn search_and_replace_works() {
        let mut s = "let foo = Foo + foo;".to_string();
        let q = SearchQuery {
            query: "foo".to_string(),
            replacement: "bar".to_string(),
            case_sensitive: false,
            use_regex: false,
            whole_word: true,
        };
        let matches = find_matches(&s, &q).unwrap();
        assert_eq!(matches.len(), 3);
        let count = replace_all_matches(&mut s, &q).unwrap();
        assert_eq!(count, 3);
        assert_eq!(s, "let bar = bar + bar;");
    }

    #[test]
    fn binary_detection_and_hex_dump() {
        assert!(looks_binary(&[0x7f, b'E', b'L', b'F', 0x00, 0x02]));
        assert!(!looks_binary(b"fn main() { println!(\"hello\"); }\n"));
        let dump = format_hex_dump(b"Hello, Dog!");
        assert!(dump.contains("48 65 6c 6c 6f"));
        assert!(dump.contains("|Hello, Dog!|"));
    }
}
