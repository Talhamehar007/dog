use crate::config::{AppConfig, ThemeId};
use crate::document::{
    duplicate_lines, find_matches, format_bytes, indent_lines, insert_auto_indented_newline,
    line_to_char_offset, replace_all_matches, toggle_line_comment, Document, IndentStyle,
    LineEnding, SearchMatch, SearchQuery,
};
use crate::fonts::configure_fonts;
use crate::sidebar::WorkspaceSidebar;
use crate::syntax::{comment_prefix_for_syntax, SyntaxEngine};
use crate::theme::{language_dot_color, Palette};
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{
    Align, Align2, Area, Color32, Context, CornerRadius, FontFamily, FontId, Frame, Id, Key,
    Layout, Margin, Modifiers, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit,
    Ui, Vec2,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const EXTERNAL_CHECK_INTERVAL: Duration = Duration::from_secs(2);
const TOAST_DURATION: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub files: Vec<(PathBuf, Option<usize>)>,
    pub folder: Option<PathBuf>,
    pub stdin_content: Option<String>,
    pub lang_override: Option<String>,
    pub read_only: bool,
    pub theme_override: Option<ThemeId>,
}

struct Toast {
    message: String,
    is_error: bool,
    expires_at: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfirmAction {
    CloseTab(usize),
    QuitApp,
}

pub struct DogApp {
    config: AppConfig,
    palette: Palette,
    syntax: SyntaxEngine,
    docs: Vec<Document>,
    active_tab: usize,
    next_doc_id: u64,
    untitled_counter: usize,

    sidebar: WorkspaceSidebar,
    sidebar_open: bool,

    // Search & Replace overlay
    find_open: bool,
    replace_open: bool,
    focus_find_input: bool,
    search: SearchQuery,
    search_matches: Vec<SearchMatch>,
    search_error: Option<String>,
    active_match_idx: Option<usize>,
    last_search_sig: (u64, u64, String, bool, bool, bool),

    // Go to line overlay
    goto_open: bool,
    goto_input: String,
    focus_goto_input: bool,

    // Quick Open overlay (Cmd+P)
    quick_open: bool,
    quick_query: String,
    quick_selected: usize,
    focus_quick_input: bool,

    // Language Picker overlay
    lang_picker_open: bool,
    lang_picker_query: String,
    focus_lang_input: bool,

    // Pending editor cursor / scroll
    pending_cursor_select: Option<(u64, usize, usize, bool /* scroll */)>,

    // Unsaved-changes confirmation modal
    confirm_modal: Option<ConfirmAction>,
    force_quit: bool,

    // Periodic external change check & toast
    last_mtime_check: Instant,
    toast: Option<Toast>,
    logo_tex: Option<egui::TextureHandle>,
}

impl DogApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: LaunchOptions) -> Self {
        configure_fonts(&cc.egui_ctx);

        let mut config = AppConfig::load();
        if let Some(theme) = opts.theme_override {
            config.theme = theme;
        }
        let palette = Palette::for_theme(config.theme);
        palette.apply_to_egui(&cc.egui_ctx);

        let logo_tex = load_logo_texture(&cc.egui_ctx);

        let syntax = SyntaxEngine::new();
        let mut sidebar = WorkspaceSidebar::new(config.show_hidden_files);
        let mut sidebar_open = false;

        if let Some(folder) = opts.folder {
            sidebar.set_root(folder);
            sidebar_open = true;
        }

        let mut app = Self {
            config,
            palette,
            syntax,
            docs: Vec::new(),
            active_tab: 0,
            next_doc_id: 1,
            untitled_counter: 0,
            sidebar,
            sidebar_open,
            find_open: false,
            replace_open: false,
            focus_find_input: false,
            search: SearchQuery::default(),
            search_matches: Vec::new(),
            search_error: None,
            active_match_idx: None,
            last_search_sig: (0, 0, String::new(), false, false, false),
            goto_open: false,
            goto_input: String::new(),
            focus_goto_input: false,
            quick_open: false,
            quick_query: String::new(),
            quick_selected: 0,
            focus_quick_input: false,
            lang_picker_open: false,
            lang_picker_query: String::new(),
            focus_lang_input: false,
            pending_cursor_select: None,
            confirm_modal: None,
            force_quit: false,
            last_mtime_check: Instant::now(),
            toast: None,
            logo_tex,
        };

        let resolved_lang = opts
            .lang_override
            .as_deref()
            .and_then(|l| app.syntax.resolve_lang_flag(l))
            .or(opts.lang_override);

        if let Some(stdin_text) = opts.stdin_content {
            let id = app.alloc_id();
            let mut doc = Document::from_stdin(id, stdin_text, resolved_lang.clone(), opts.read_only);
            doc.detected_syntax = app.syntax.detect_for_path_and_text(None, &doc.text);
            app.docs.push(doc);
            app.active_tab = 0;
        }

        for (path, goto_line) in opts.files {
            if path.is_dir() {
                app.sidebar.set_root(path);
                app.sidebar_open = true;
            } else {
                app.open_file_path(&path, opts.read_only, goto_line, resolved_lang.clone());
            }
        }

        // If a single file was opened with no explicit folder, set its parent quietly for Cmd+P
        // without forcing the sidebar open (keeps pure GUI `cat` minimalism).
        if app.sidebar.root.is_none() {
            if let Some(parent) = app
                .docs
                .first()
                .and_then(|d| d.path.as_deref())
                .and_then(|p| p.parent())
            {
                app.sidebar.set_root(parent.to_path_buf());
            }
        }

        app
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_doc_id;
        self.next_doc_id += 1;
        id
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            expires_at: Instant::now() + TOAST_DURATION,
        });
    }

    fn set_theme(&mut self, ctx: &Context, theme: ThemeId) {
        self.config.theme = theme;
        self.palette = Palette::for_theme(theme);
        self.palette.apply_to_egui(ctx);
        self.config.save();
    }

    fn new_untitled_tab(&mut self) {
        let id = self.alloc_id();
        let doc = Document::new_empty(id, self.untitled_counter);
        self.untitled_counter += 1;
        self.docs.push(doc);
        self.active_tab = self.docs.len() - 1;
    }

    fn open_file_path(
        &mut self,
        path: &Path,
        read_only: bool,
        goto_line: Option<usize>,
        lang_override: Option<String>,
    ) {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

        // Focus existing tab if already open
        if let Some(existing_idx) = self
            .docs
            .iter()
            .position(|d| d.path.as_ref() == Some(&canonical))
        {
            self.active_tab = existing_idx;
            if let Some(line) = goto_line {
                let doc_id = self.docs[existing_idx].id;
                let char_pos = line_to_char_offset(&self.docs[existing_idx].text, line);
                self.pending_cursor_select = Some((doc_id, char_pos, char_pos, true));
            }
            return;
        }

        let id = self.alloc_id();
        match Document::open_file(id, &canonical, read_only, false) {
            Ok(mut doc) => {
                if !doc.is_binary {
                    doc.detected_syntax = self
                        .syntax
                        .detect_for_path_and_text(doc.path.as_deref(), &doc.text);
                    if let Some(lang) = lang_override {
                        doc.syntax_override = Some(lang);
                    }
                }
                if let Some(line) = goto_line {
                    let char_pos = line_to_char_offset(&doc.text, line);
                    self.pending_cursor_select = Some((doc.id, char_pos, char_pos, true));
                }
                self.config.record_recent(&canonical);
                self.docs.push(doc);
                self.active_tab = self.docs.len() - 1;
            }
            Err(err) => {
                // If file doesn't exist yet and user passed a path via CLI, create a new buffer bound to it
                if !canonical.exists() {
                    let mut doc = Document::new_empty(id, self.untitled_counter);
                    doc.path = Some(path.to_path_buf());
                    doc.title = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string());
                    doc.detected_syntax = self
                        .syntax
                        .detect_for_path_and_text(doc.path.as_deref(), "");
                    doc.read_only = read_only;
                    self.docs.push(doc);
                    self.active_tab = self.docs.len() - 1;
                    self.show_toast(format!("New file: {}", path.display()), false);
                } else {
                    self.show_toast(err, true);
                }
            }
        }
    }

    fn open_file_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if let Some(root) = &self.sidebar.root {
            dialog = dialog.set_directory(root);
        }
        if let Some(paths) = dialog.pick_files() {
            for p in paths {
                self.open_file_path(&p, false, None, None);
            }
        }
    }

    fn open_folder_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if let Some(root) = &self.sidebar.root {
            dialog = dialog.set_directory(root);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.sidebar.set_root(folder);
            self.sidebar_open = true;
        }
    }

    fn save_active_doc(&mut self, save_as: bool) -> bool {
        let Some(doc) = self.docs.get_mut(self.active_tab) else {
            return false;
        };
        if doc.is_binary {
            self.show_toast("Binary hex preview cannot be saved as text", true);
            return false;
        }
        if !save_as && doc.path.is_some() {
            match doc.save() {
                Ok(()) => {
                    let title = doc.title.clone();
                    let saved_path = doc.path.clone();
                    if let Some(p) = saved_path {
                        self.config.record_recent(&p);
                    }
                    self.show_toast(format!("Saved {title}"), false);
                    return true;
                }
                Err(e) => {
                    self.show_toast(e, true);
                    return false;
                }
            }
        }

        let mut dialog = rfd::FileDialog::new().set_file_name(&doc.title);
        if let Some(dir) = doc
            .path
            .as_deref()
            .and_then(|p| p.parent())
            .or(self.sidebar.root.as_deref())
        {
            dialog = dialog.set_directory(dir);
        }

        if let Some(target) = dialog.save_file() {
            let res = doc.save_to(&target);
            match res {
                Ok(()) => {
                    let detected = self
                        .syntax
                        .detect_for_path_and_text(doc.path.as_deref(), &doc.text);
                    doc.detected_syntax = detected;
                    let title = doc.title.clone();
                    let saved_path = doc.path.clone();
                    if let Some(p) = saved_path {
                        self.config.record_recent(&p);
                    }
                    self.sidebar.refresh();
                    self.show_toast(format!("Saved {title}"), false);
                    return true;
                }
                Err(e) => {
                    self.show_toast(e, true);
                    return false;
                }
            }
        }
        false
    }

    fn request_close_tab(&mut self, idx: usize) {
        if let Some(doc) = self.docs.get(idx) {
            if doc.is_dirty() {
                self.confirm_modal = Some(ConfirmAction::CloseTab(idx));
            } else {
                self.force_close_tab(idx);
            }
        }
    }

    fn force_close_tab(&mut self, idx: usize) {
        if idx < self.docs.len() {
            let removed = self.docs.remove(idx);
            self.syntax.evict_doc(removed.id);
            if self.docs.is_empty() {
                self.active_tab = 0;
            } else if self.active_tab >= self.docs.len() {
                self.active_tab = self.docs.len() - 1;
            }
        }
    }

    fn reload_active_doc(&mut self, force_text: bool) {
        let Some(doc) = self.docs.get_mut(self.active_tab) else {
            return;
        };
        match doc.reload_from_disk(force_text) {
            Ok(()) => {
                if !doc.is_binary {
                    doc.detected_syntax = self
                        .syntax
                        .detect_for_path_and_text(doc.path.as_deref(), &doc.text);
                }
                let title = doc.title.clone();
                self.show_toast(format!("Reloaded {title}"), false);
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    fn editor_id_for(doc_id: u64) -> Id {
        Id::new(("dog_code_editor", doc_id))
    }

    fn update_search_matches(&mut self) {
        let Some(doc) = self.docs.get(self.active_tab) else {
            self.search_matches.clear();
            self.active_match_idx = None;
            self.search_error = None;
            return;
        };

        if !self.find_open || self.search.query.is_empty() {
            self.search_matches.clear();
            self.active_match_idx = None;
            self.search_error = None;
            self.last_search_sig = (doc.id, doc.revision, String::new(), false, false, false);
            return;
        }

        let sig = (
            doc.id,
            doc.revision,
            self.search.query.clone(),
            self.search.case_sensitive,
            self.search.use_regex,
            self.search.whole_word,
        );
        if sig == self.last_search_sig {
            return;
        }
        self.last_search_sig = sig;

        match find_matches(&doc.text, &self.search) {
            Ok(matches) => {
                self.search_error = None;
                self.search_matches = matches;
                if self.search_matches.is_empty() {
                    self.active_match_idx = None;
                } else {
                    let cur = doc.cursor_char;
                    let idx = self
                        .search_matches
                        .iter()
                        .position(|m| m.char_start >= cur)
                        .unwrap_or(0);
                    self.active_match_idx = Some(idx);
                }
            }
            Err(err) => {
                self.search_matches.clear();
                self.active_match_idx = None;
                self.search_error = Some(err);
            }
        }
    }

    fn jump_match(&mut self, forward: bool) {
        if self.search_matches.is_empty() {
            return;
        }
        let len = self.search_matches.len();
        let next = match self.active_match_idx {
            Some(i) => {
                if forward {
                    (i + 1) % len
                } else {
                    (i + len - 1) % len
                }
            }
            None => 0,
        };
        self.active_match_idx = Some(next);
        if let Some(doc) = self.docs.get(self.active_tab) {
            let m = self.search_matches[next];
            self.pending_cursor_select = Some((doc.id, m.char_start, m.char_end, true));
        }
    }

    fn replace_current_match(&mut self) {
        let Some(match_idx) = self.active_match_idx else {
            return;
        };
        let Some(&m) = self.search_matches.get(match_idx) else {
            return;
        };
        let Some(doc) = self.docs.get_mut(self.active_tab) else {
            return;
        };
        if doc.read_only || doc.is_binary {
            self.show_toast("Buffer is read-only", true);
            return;
        }
        if m.byte_end <= doc.text.len() {
            doc.text.replace_range(m.byte_start..m.byte_end, &self.search.replacement);
            doc.mark_edited();
            let new_end = m.char_start + self.search.replacement.chars().count();
            self.pending_cursor_select = Some((doc.id, new_end, new_end, true));
        }
        self.update_search_matches();
    }

    fn replace_all(&mut self) {
        let Some(doc) = self.docs.get_mut(self.active_tab) else {
            return;
        };
        if doc.read_only || doc.is_binary {
            self.show_toast("Buffer is read-only", true);
            return;
        }
        match replace_all_matches(&mut doc.text, &self.search) {
            Ok(0) => self.show_toast("No matches to replace", false),
            Ok(n) => {
                doc.mark_edited();
                self.show_toast(format!("Replaced {n} occurrence{}", if n == 1 { "" } else { "s" }), false);
                self.update_search_matches();
            }
            Err(e) => self.show_toast(e, true),
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &Context) {
        let cmd = Modifiers::COMMAND;
        let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;

        let mut open_file = false;
        let mut open_folder = false;
        let mut new_tab = false;
        let mut close_tab = false;
        let mut save = false;
        let mut save_as = false;
        let mut toggle_sidebar = false;
        let mut open_find = false;
        let mut open_replace = false;
        let mut open_goto = false;
        let mut open_quick = false;
        let mut toggle_wrap = false;
        let mut zoom_in = false;
        let mut zoom_out = false;
        let mut zoom_reset = false;
        let mut reload = false;
        let mut switch_tab: Option<usize> = None;
        let mut escape = false;

        ctx.input_mut(|i| {
            if i.consume_key(cmd_shift, Key::O) {
                open_folder = true;
            } else if i.consume_key(cmd, Key::O) {
                open_file = true;
            }
            if i.consume_key(cmd, Key::N) || i.consume_key(cmd, Key::T) {
                new_tab = true;
            }
            if i.consume_key(cmd, Key::W) {
                close_tab = true;
            }
            if i.consume_key(cmd_shift, Key::S) {
                save_as = true;
            } else if i.consume_key(cmd, Key::S) {
                save = true;
            }
            if i.consume_key(cmd, Key::B) {
                toggle_sidebar = true;
            }
            if i.consume_key(cmd, Key::F) {
                open_find = true;
            }
            if i.consume_key(cmd, Key::H) || i.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::F) {
                open_replace = true;
            }
            if i.consume_key(cmd, Key::G) || i.consume_key(Modifiers::CTRL, Key::G) {
                open_goto = true;
            }
            if i.consume_key(cmd, Key::P) {
                open_quick = true;
            }
            if i.consume_key(Modifiers::ALT, Key::Z) {
                toggle_wrap = true;
            }
            if i.consume_key(cmd, Key::Plus) || i.consume_key(cmd, Key::Equals) {
                zoom_in = true;
            }
            if i.consume_key(cmd, Key::Minus) {
                zoom_out = true;
            }
            if i.consume_key(cmd, Key::Num0) {
                zoom_reset = true;
            }
            if i.consume_key(cmd, Key::R) {
                reload = true;
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                escape = true;
            }

            let num_keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ];
            for (idx, key) in num_keys.into_iter().enumerate() {
                if i.consume_key(cmd, key) {
                    switch_tab = Some(idx);
                }
            }
        });

        if open_file {
            self.open_file_dialog();
        }
        if open_folder {
            self.open_folder_dialog();
        }
        if new_tab {
            self.new_untitled_tab();
        }
        if close_tab && !self.docs.is_empty() {
            self.request_close_tab(self.active_tab);
        }
        if save {
            self.save_active_doc(false);
        }
        if save_as {
            self.save_active_doc(true);
        }
        if toggle_sidebar {
            self.sidebar_open = !self.sidebar_open;
        }
        if open_find {
            self.find_open = true;
            self.focus_find_input = true;
        }
        if open_replace {
            self.find_open = true;
            self.replace_open = true;
            self.focus_find_input = true;
        }
        if open_goto && !self.docs.is_empty() {
            self.goto_open = true;
            self.goto_input.clear();
            self.focus_goto_input = true;
        }
        if open_quick {
            self.quick_open = true;
            self.quick_query.clear();
            self.quick_selected = 0;
            self.focus_quick_input = true;
        }
        if toggle_wrap {
            self.config.word_wrap = !self.config.word_wrap;
            self.config.save();
        }
        if zoom_in {
            self.config.font_size = (self.config.font_size + 1.0).min(32.0);
            self.config.save();
        }
        if zoom_out {
            self.config.font_size = (self.config.font_size - 1.0).max(9.0);
            self.config.save();
        }
        if zoom_reset {
            self.config.font_size = 13.5;
            self.config.save();
        }
        if reload && !self.docs.is_empty() {
            self.reload_active_doc(false);
        }
        if let Some(idx) = switch_tab {
            if idx < self.docs.len() {
                self.active_tab = idx;
            }
        }
        if escape {
            if self.confirm_modal.is_some() {
                self.confirm_modal = None;
            } else if self.quick_open {
                self.quick_open = false;
            } else if self.goto_open {
                self.goto_open = false;
            } else if self.lang_picker_open {
                self.lang_picker_open = false;
            } else if self.find_open {
                self.find_open = false;
                self.replace_open = false;
            }
        }
    }

    fn handle_editor_key_intercepts(&mut self, ctx: &Context) {
        let Some(doc) = self.docs.get_mut(self.active_tab) else {
            return;
        };
        if doc.read_only || doc.is_binary {
            return;
        }
        if self.quick_open || self.goto_open || self.lang_picker_open || self.confirm_modal.is_some() {
            return;
        }

        let editor_id = Self::editor_id_for(doc.id);
        if !ctx.memory(|m| m.has_focus(editor_id)) {
            return;
        }

        let Some(mut state) = TextEditState::load(ctx, editor_id) else {
            return;
        };
        let Some(range) = state.cursor.char_range() else {
            return;
        };

        let [min_c, max_c] = range.sorted();
        let start = min_c.index;
        let end = max_c.index;

        let mut tab = false;
        let mut shift_tab = false;
        let mut enter = false;
        let mut toggle_comment = false;
        let mut duplicate = false;

        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                shift_tab = true;
            } else if i.consume_key(Modifiers::NONE, Key::Tab) {
                tab = true;
            } else if i.consume_key(Modifiers::NONE, Key::Enter) {
                enter = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Slash) {
                toggle_comment = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::D) {
                duplicate = true;
            }
        });

        let mut new_range: Option<(usize, usize)> = None;

        if tab {
            new_range = Some(indent_lines(&mut doc.text, start, end, doc.indent, false));
        } else if shift_tab {
            new_range = Some(indent_lines(&mut doc.text, start, end, doc.indent, true));
        } else if enter {
            let next = insert_auto_indented_newline(&mut doc.text, start, end, doc.indent);
            new_range = Some((next, next));
        } else if toggle_comment {
            let prefix = comment_prefix_for_syntax(doc.active_syntax_name());
            new_range = Some(toggle_line_comment(&mut doc.text, start, end, prefix));
        } else if duplicate {
            new_range = Some(duplicate_lines(&mut doc.text, start, end));
        }

        if let Some((ns, ne)) = new_range {
            doc.mark_edited();
            doc.cursor_char = ne;
            doc.selection_chars = ne.saturating_sub(ns);
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(ns),
                CCursor::new(ne),
            )));
            state.store(ctx, editor_id);
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                if path.is_dir() {
                    self.sidebar.set_root(path);
                    self.sidebar_open = true;
                } else {
                    self.open_file_path(&path, false, None, None);
                }
            }
        }
    }

    fn update_window_title(&self, ctx: &Context) {
        let title = if let Some(doc) = self.docs.get(self.active_tab) {
            let dirty = if doc.is_dirty() { "● " } else { "" };
            let mode = if doc.is_binary {
                " [Hex]"
            } else if doc.read_only {
                " [View]"
            } else {
                ""
            };
            format!("{dirty}{}{} — Dog", doc.title, mode)
        } else {
            "Dog".to_string()
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    fn render_top_bar(&mut self, ctx: &Context) {
        let p = self.palette;
        egui::TopBottomPanel::top("dog_top_bar")
            .exact_height(36.0)
            .frame(
                Frame::new()
                    .fill(p.bg_chrome)
                    .inner_margin(Margin::symmetric(8, 4))
                    .stroke(Stroke::new(1.0_f32, p.border_subtle)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Sidebar toggle
                    let sb_btn = icon_pill_button(
                        ui,
                        "☰",
                        self.sidebar_open,
                        p,
                        "Toggle file tree (⌘B)",
                    );
                    if sb_btn.clicked() {
                        self.sidebar_open = !self.sidebar_open;
                    }

                    // Brand mark
                    if let Some(tex) = &self.logo_tex {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(Vec2::splat(20.0)),
                        );
                    }
                    ui.label(
                        RichText::new("DOG")
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .strong()
                            .color(p.accent),
                    );

                    ui.separator();

                    // Right-side compact controls reserved first via right-to-left or computed width
                    let controls_width = 270.0;
                    let tabs_width = (ui.available_width() - controls_width).max(120.0);

                    ui.allocate_ui_with_layout(
                        Vec2::new(tabs_width, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ScrollArea::horizontal()
                                .id_salt("dog_tab_scroll")
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let mut select_tab = None;
                                    let mut close_tab = None;

                                    for (idx, doc) in self.docs.iter().enumerate() {
                                        let is_active = idx == self.active_tab;
                                        let fill = if is_active {
                                            p.bg_tab_active
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let stroke = if is_active {
                                            Stroke::new(1.0_f32, p.border)
                                        } else {
                                            Stroke::NONE
                                        };

                                        let tab_frame = Frame::new()
                                            .fill(fill)
                                            .stroke(stroke)
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(8, 3));

                                        let resp = tab_frame
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    let dot_color = if doc.is_dirty() {
                                                        p.dirty_dot
                                                    } else {
                                                        language_dot_color(doc.active_syntax_name())
                                                    };
                                                    let (dot_rect, _) = ui.allocate_exact_size(
                                                        Vec2::splat(7.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().circle_filled(
                                                        dot_rect.center(),
                                                        3.2,
                                                        dot_color,
                                                    );

                                                    let label_color = if is_active {
                                                        p.fg_primary
                                                    } else {
                                                        p.fg_muted
                                                    };
                                                    let title_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&doc.title)
                                                                .size(12.5)
                                                                .color(label_color),
                                                        )
                                                        .sense(Sense::click()),
                                                    );
                                                    if title_resp.clicked() {
                                                        select_tab = Some(idx);
                                                    }
                                                    if title_resp.middle_clicked() {
                                                        close_tab = Some(idx);
                                                    }
                                                    if let Some(path) = &doc.path {
                                                        title_resp.on_hover_text(
                                                            path.display().to_string(),
                                                        );
                                                    }

                                                    let close_btn = ui.add(
                                                        egui::Button::new(
                                                            RichText::new("×")
                                                                .size(12.0)
                                                                .color(p.fg_muted),
                                                        )
                                                        .frame(false)
                                                        .min_size(Vec2::splat(15.0)),
                                                    );
                                                    if close_btn.clicked() {
                                                        close_tab = Some(idx);
                                                    }
                                                });
                                            })
                                            .response;

                                        if resp.clicked() {
                                            select_tab = Some(idx);
                                        }
                                    }

                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("+").size(14.0).color(p.fg_muted),
                                            )
                                            .frame(false)
                                            .min_size(Vec2::splat(22.0)),
                                        )
                                        .on_hover_text("New buffer (⌘N)")
                                        .clicked()
                                    {
                                        self.new_untitled_tab();
                                    }

                                    if let Some(idx) = select_tab {
                                        self.active_tab = idx;
                                    }
                                    if let Some(idx) = close_tab {
                                        self.request_close_tab(idx);
                                    }
                                });
                        },
                    );

                    // Right-aligned utility controls
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        if icon_pill_button(
                            ui,
                            if p.dark { "☀" } else { "☾" },
                            false,
                            p,
                            &format!("Theme: {} (click to cycle)", self.config.theme.label()),
                        )
                        .clicked()
                        {
                            let next = self.config.theme.next();
                            self.set_theme(ctx, next);
                            self.show_toast(format!("Theme: {}", next.label()), false);
                        }

                        if icon_pill_button(ui, "Open", false, p, "Open file (⌘O)").clicked() {
                            self.open_file_dialog();
                        }

                        if icon_pill_button(
                            ui,
                            "Find",
                            self.find_open,
                            p,
                            "Find & Replace (⌘F / ⌘H)",
                        )
                        .clicked()
                        {
                            self.find_open = !self.find_open;
                            if self.find_open {
                                self.focus_find_input = true;
                            }
                        }

                        if icon_pill_button(
                            ui,
                            "Wrap",
                            self.config.word_wrap,
                            p,
                            "Toggle soft wrap (⌥Z)",
                        )
                        .clicked()
                        {
                            self.config.word_wrap = !self.config.word_wrap;
                            self.config.save();
                        }

                        if let Some(doc) = self.docs.get_mut(self.active_tab) {
                            if !doc.is_binary {
                                let ro = doc.read_only;
                                if icon_pill_button(
                                    ui,
                                    if ro { "View" } else { "Edit" },
                                    ro,
                                    p,
                                    if ro {
                                        "Read-only view mode (click to unlock editing)"
                                    } else {
                                        "Editing enabled (click to lock read-only)"
                                    },
                                )
                                .clicked()
                                {
                                    doc.read_only = !doc.read_only;
                                }
                            }
                        }
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ctx: &Context) {
        if !self.sidebar_open {
            return;
        }
        let p = self.palette;

        let panel = egui::SidePanel::left("dog_sidebar")
            .resizable(true)
            .default_width(self.config.sidebar_width)
            .width_range(170.0..=480.0)
            .frame(
                Frame::new()
                    .fill(p.bg_sidebar)
                    .inner_margin(Margin::symmetric(8, 8))
                    .stroke(Stroke::new(1.0_f32, p.border_subtle)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let root_name = self
                        .sidebar
                        .root
                        .as_deref()
                        .and_then(|r| r.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "NO FOLDER".to_string());
                    ui.label(
                        RichText::new(root_name.to_uppercase())
                            .size(11.0)
                            .strong()
                            .color(p.fg_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("↻").size(12.0).color(p.fg_muted))
                                    .frame(false),
                            )
                            .on_hover_text("Refresh file tree")
                            .clicked()
                        {
                            self.sidebar.refresh();
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if self.sidebar.show_hidden { ".*" } else { "•" })
                                        .size(11.0)
                                        .color(if self.sidebar.show_hidden {
                                            p.accent
                                        } else {
                                            p.fg_muted
                                        }),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Toggle hidden files & build folders")
                            .clicked()
                        {
                            let next = !self.sidebar.show_hidden;
                            self.sidebar.set_show_hidden(next);
                            self.config.show_hidden_files = next;
                            self.config.save();
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Folder").size(11.0).color(p.fg_muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Open folder (⌘⇧O)")
                            .clicked()
                        {
                            self.open_folder_dialog();
                        }
                    });
                });

                ui.add_space(6.0);

                // Inline filter
                ui.add(
                    TextEdit::singleline(&mut self.sidebar.filter)
                        .hint_text("Filter files…")
                        .desired_width(f32::INFINITY)
                        .font(FontId::proportional(12.0)),
                );

                ui.add_space(6.0);

                if self.sidebar.root.is_none() {
                    ui.add_space(16.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No folder open").size(12.0).color(p.fg_muted));
                        ui.add_space(6.0);
                        if ui.button("Open Folder…").clicked() {
                            self.open_folder_dialog();
                        }
                    });
                    return;
                }

                let filter = self.sidebar.filter.trim().to_ascii_lowercase();
                let active_path = self
                    .docs
                    .get(self.active_tab)
                    .and_then(|d| d.path.clone());

                let mut clicked_dir: Option<PathBuf> = None;
                let mut clicked_file: Option<PathBuf> = None;

                ScrollArea::vertical()
                    .id_salt("dog_sidebar_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;

                        if filter.is_empty() {
                            for entry in &self.sidebar.entries {
                                let is_open_dir =
                                    entry.is_dir && self.sidebar.expanded.contains(&entry.path);
                                let is_selected = !entry.is_dir
                                    && active_path.as_ref() == Some(&entry.path);

                                let indent = (entry.depth as f32) * 14.0;
                                let row_h = 22.0;
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), row_h),
                                    Sense::click(),
                                );

                                if is_selected {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(4),
                                        p.accent_soft,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(4),
                                        p.bg_tab_hover,
                                    );
                                }

                                let prefix = if entry.is_dir {
                                    if is_open_dir {
                                        "▾ "
                                    } else {
                                        "▸ "
                                    }
                                } else {
                                    "  "
                                };
                                let color = if is_selected {
                                    p.fg_primary
                                } else if entry.is_dir {
                                    p.fg_primary
                                } else {
                                    p.fg_muted
                                };

                                ui.painter().text(
                                    Pos2::new(rect.left() + 6.0 + indent, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    format!("{prefix}{}", entry.name),
                                    FontId::proportional(12.5),
                                    color,
                                );

                                if resp.clicked() {
                                    if entry.is_dir {
                                        clicked_dir = Some(entry.path.clone());
                                    } else {
                                        clicked_file = Some(entry.path.clone());
                                    }
                                }
                            }
                        } else {
                            let matches = self.sidebar.filtered_quick_files(&filter, 120);
                            for item in matches {
                                let is_selected = active_path.as_ref() == Some(&item.path);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0),
                                    Sense::click(),
                                );
                                if is_selected {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(4),
                                        p.accent_soft,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(4),
                                        p.bg_tab_hover,
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(rect.left() + 6.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &item.rel_display,
                                    FontId::proportional(12.0),
                                    if is_selected { p.fg_primary } else { p.fg_muted },
                                );
                                if resp.clicked() {
                                    clicked_file = Some(item.path.clone());
                                }
                            }
                        }
                    });

                if let Some(dir) = clicked_dir {
                    self.sidebar.toggle_dir(&dir);
                }
                if let Some(file) = clicked_file {
                    self.open_file_path(&file, false, None, None);
                }
            });

        let w = panel.response.rect.width();
        if (w - self.config.sidebar_width).abs() > 2.0 {
            self.config.sidebar_width = w;
        }
    }

    fn render_status_bar(&mut self, ctx: &Context) {
        let p = self.palette;
        let mut copy_path: Option<String> = None;
        let mut reload_disk = false;
        let mut force_text_reload = false;
        let mut cycle_indent = false;
        let mut toggle_eol = false;
        let mut open_lang_picker = false;
        let mut open_goto = false;

        egui::TopBottomPanel::bottom("dog_status_bar")
            .exact_height(25.0)
            .frame(
                Frame::new()
                    .fill(p.bg_chrome)
                    .inner_margin(Margin::symmetric(10, 3))
                    .stroke(Stroke::new(1.0_f32, p.border_subtle)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    if let Some(doc) = self.docs.get(self.active_tab) {
                        // Mode badge
                        let (mode_label, mode_color) = if doc.is_binary {
                            ("HEX", Color32::from_rgb(0xc6, 0x78, 0xdd))
                        } else if doc.read_only {
                            ("VIEW", p.accent)
                        } else {
                            ("EDIT", Color32::from_rgb(0x7d, 0xc4, 0x84))
                        };

                        Frame::new()
                            .fill(mode_color.gamma_multiply(0.18))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::symmetric(5, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(mode_label)
                                        .font(FontId::new(10.0, FontFamily::Monospace))
                                        .strong()
                                        .color(mode_color),
                                );
                            });

                        // File path (click to copy)
                        let path_text = doc
                            .path
                            .as_ref()
                            .map(|path| {
                                if let Some(root) = &self.sidebar.root {
                                    if let Ok(rel) = path.strip_prefix(root) {
                                        return rel.display().to_string();
                                    }
                                }
                                path.display().to_string()
                            })
                            .unwrap_or_else(|| doc.title.clone());

                        let path_resp = ui.add(
                            egui::Label::new(
                                RichText::new(&path_text)
                                    .font(FontId::new(11.5, FontFamily::Monospace))
                                    .color(p.fg_muted),
                            )
                            .sense(Sense::click()),
                        );
                        if path_resp.clicked() {
                            if let Some(full) = &doc.path {
                                copy_path = Some(full.display().to_string());
                            }
                        }
                        path_resp.on_hover_text("Click to copy full path");

                        if doc.externally_modified {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("↻ Changed on disk · Reload")
                                            .size(11.0)
                                            .color(p.warn),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                reload_disk = true;
                            }
                        }

                        if doc.is_binary {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Open as Text")
                                            .size(11.0)
                                            .color(p.accent),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                force_text_reload = true;
                            }
                        }

                        // Right side metadata
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;

                            // Language selector button
                            let lang = doc.active_syntax_name();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(lang)
                                            .size(11.5)
                                            .color(p.fg_primary),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to change syntax highlighting")
                                .clicked()
                            {
                                open_lang_picker = true;
                            }

                            ui.label(
                                RichText::new(format_bytes(doc.raw_bytes_len))
                                    .size(11.0)
                                    .color(p.fg_muted),
                            );

                            if !doc.is_binary {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "UTF-8 · {}",
                                                doc.line_ending.label()
                                            ))
                                            .size(11.0)
                                            .color(p.fg_muted),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Click to toggle LF / CRLF")
                                    .clicked()
                                {
                                    toggle_eol = true;
                                }

                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(doc.indent.label())
                                                .size(11.0)
                                                .color(p.fg_muted),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Click to cycle indentation (2 sp / 4 sp / Tabs)")
                                    .clicked()
                                {
                                    cycle_indent = true;
                                }
                            }

                            let (ln, col) = doc.cursor_line_col();
                            let pos_str = if doc.selection_chars > 0 {
                                format!("Ln {ln}, Col {col} ({} sel)", doc.selection_chars)
                            } else {
                                format!("Ln {ln}, Col {col}  ·  {} lines", doc.line_count())
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(pos_str)
                                            .font(FontId::new(11.0, FontFamily::Monospace))
                                            .color(p.fg_muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Go to line (⌘G)")
                                .clicked()
                            {
                                open_goto = true;
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new("Dog — lightweight native source viewer & editor")
                                .size(11.5)
                                .color(p.fg_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} languages · {}",
                                    self.syntax.language_names().len(),
                                    self.config.theme.label()
                                ))
                                .size(11.0)
                                .color(p.fg_muted),
                            );
                        });
                    }
                });
            });

        if let Some(full) = copy_path {
            ctx.copy_text(full);
            self.show_toast("Copied file path", false);
        }
        if reload_disk {
            self.reload_active_doc(false);
        }
        if force_text_reload {
            self.reload_active_doc(true);
        }
        if cycle_indent {
            if let Some(doc) = self.docs.get_mut(self.active_tab) {
                doc.indent = match doc.indent {
                    IndentStyle::Spaces(2) => IndentStyle::Spaces(4),
                    IndentStyle::Spaces(_) => IndentStyle::Tabs,
                    IndentStyle::Tabs => IndentStyle::Spaces(2),
                };
            }
        }
        if toggle_eol {
            if let Some(doc) = self.docs.get_mut(self.active_tab) {
                doc.line_ending = match doc.line_ending {
                    LineEnding::Lf => LineEnding::CrLf,
                    LineEnding::CrLf => LineEnding::Lf,
                };
                doc.mark_edited();
            }
        }
        if open_lang_picker {
            self.lang_picker_open = true;
            self.lang_picker_query.clear();
            self.focus_lang_input = true;
        }
        if open_goto {
            self.goto_open = true;
            self.goto_input.clear();
            self.focus_goto_input = true;
        }
    }

    fn render_central_area(&mut self, ctx: &Context) {
        let p = self.palette;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg_canvas).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                if self.docs.is_empty() {
                    self.render_welcome_screen(ui);
                } else {
                    self.render_editor(ui);
                }
            });
    }

    fn render_welcome_screen(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let mut open_recent: Option<PathBuf> = None;

        ui.vertical_centered(|ui| {
            let top_pad = (ui.available_height() * 0.14).clamp(24.0, 120.0);
            ui.add_space(top_pad);

            // Minimalist geometric brand header
            if let Some(tex) = &self.logo_tex {
                ui.add(
                    egui::Image::new(tex)
                        .fit_to_exact_size(Vec2::splat(84.0)),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new("DOG")
                        .font(FontId::new(20.0, FontFamily::Monospace))
                        .strong()
                        .color(p.accent),
                );
            } else {
                Frame::new()
                    .fill(p.accent_soft)
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("DOG")
                                .font(FontId::new(22.0, FontFamily::Monospace))
                                .strong()
                                .color(p.accent),
                        );
                    });
            }

            ui.add_space(12.0);
            ui.label(
                RichText::new("Lightweight source code viewer & editor")
                    .size(16.0)
                    .color(p.fg_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("cat is for CLI · dog is for GUI  —  drop any file or folder here")
                    .size(12.5)
                    .color(p.fg_muted),
            );

            ui.add_space(22.0);

            ui.horizontal(|ui| {
                let row_w = 340.0;
                let pad = ((ui.available_width() - row_w) * 0.5).max(0.0);
                ui.add_space(pad);

                if primary_action_btn(ui, "Open File", "⌘O", p).clicked() {
                    self.open_file_dialog();
                }
                ui.add_space(8.0);
                if primary_action_btn(ui, "Open Folder", "⌘⇧O", p).clicked() {
                    self.open_folder_dialog();
                }
                ui.add_space(8.0);
                if primary_action_btn(ui, "New Buffer", "⌘N", p).clicked() {
                    self.new_untitled_tab();
                }
            });

            // Recent files card
            if !self.config.recent_files.is_empty() {
                ui.add_space(28.0);
                let card_w = 480.0_f32.min(ui.available_width() - 40.0);
                Frame::new()
                    .fill(p.bg_chrome)
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("RECENT FILES")
                                    .size(10.5)
                                    .strong()
                                    .color(p.fg_muted),
                            );
                        });
                        ui.add_space(6.0);

                        for path in self.config.recent_files.iter().take(8) {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| path.display().to_string());
                            let dir_str = path
                                .parent()
                                .map(|d| d.display().to_string())
                                .unwrap_or_default();

                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(card_w, 26.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(5),
                                    p.bg_tab_hover,
                                );
                            }
                            ui.painter().text(
                                Pos2::new(rect.left() + 8.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                &name,
                                FontId::proportional(12.5),
                                p.fg_primary,
                            );
                            ui.painter().text(
                                Pos2::new(rect.right() - 8.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                truncate_left(&dir_str, 40),
                                FontId::new(11.0, FontFamily::Monospace),
                                p.fg_muted,
                            );
                            if resp.clicked() {
                                open_recent = Some(path.clone());
                            }
                        }
                    });
            }

            ui.add_space(24.0);
            ui.label(
                RichText::new("CLI tip:  dog src/main.rs:42   ·   git diff | dog --lang diff")
                    .font(FontId::new(11.5, FontFamily::Monospace))
                    .color(p.fg_gutter),
            );
        });

        if let Some(path) = open_recent {
            self.open_file_path(&path, false, None, None);
        }
    }

    fn render_editor(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let word_wrap = self.config.word_wrap;
        let font_size = self.config.font_size;
        let show_gutter = self.config.show_line_numbers;
        let theme_id = self.config.theme;

        let doc = &mut self.docs[self.active_tab];
        let doc_id = doc.id;
        let doc_rev = doc.revision;
        let syntax_name = doc.active_syntax_name().to_string();
        let read_only = doc.read_only || doc.is_binary;
        let total_lines = doc.line_count();
        let (cursor_line, _) = doc.cursor_line_col();

        let digits = total_lines.max(10).to_string().len();
        let char_w = (font_size * 0.62).max(7.5);
        let gutter_width = if show_gutter {
            (digits as f32) * char_w + 26.0
        } else {
            10.0
        };

        let editor_id = Self::editor_id_for(doc_id);
        let matches_snapshot = &self.search_matches;
        let active_match = self.active_match_idx;
        let syntax_engine = &mut self.syntax;

        let scroll_area = if word_wrap {
            ScrollArea::vertical()
        } else {
            ScrollArea::both()
        };

        let avail_size = ui.available_size();
        let mut edited = false;

        scroll_area
            .id_salt(("dog_editor_scroll", doc_id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                let content_min_h = avail_size.y;
                let code_min_w = (avail_size.x - gutter_width - 12.0).max(200.0);

                ui.horizontal_top(|ui| {
                    // Reserve gutter column on the left
                    let gutter_start = ui.cursor().min;
                    let (_gutter_rect, _) = ui.allocate_exact_size(
                        Vec2::new(gutter_width, 1.0),
                        Sense::hover(),
                    );

                    // Editor area on the right of gutter
                    let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| {
                        let effective_wrap = if word_wrap {
                            wrap_width.max(120.0)
                        } else {
                            f32::INFINITY
                        };
                        syntax_engine.layout_document(
                            ui,
                            doc_id,
                            doc_rev,
                            text,
                            &syntax_name,
                            theme_id,
                            &p,
                            font_size,
                            effective_wrap,
                            matches_snapshot,
                            active_match,
                        )
                    };

                    let mut output = Frame::new()
                        .inner_margin(Margin {
                            left: 10,
                            right: 20,
                            top: 8,
                            bottom: 40,
                        })
                        .show(ui, |ui| {
                            if read_only {
                                let mut ro_slice: &str = &doc.text;
                                TextEdit::multiline(&mut ro_slice)
                                    .id(editor_id)
                                    .frame(false)
                                    .code_editor()
                                    .lock_focus(true)
                                    .desired_width(if word_wrap { code_min_w } else { f32::INFINITY })
                                    .min_size(Vec2::new(code_min_w, content_min_h))
                                    .layouter(&mut layouter)
                                    .show(ui)
                            } else {
                                TextEdit::multiline(&mut doc.text)
                                    .id(editor_id)
                                    .frame(false)
                                    .code_editor()
                                    .lock_focus(true)
                                    .desired_width(if word_wrap { code_min_w } else { f32::INFINITY })
                                    .min_size(Vec2::new(code_min_w, content_min_h))
                                    .layouter(&mut layouter)
                                    .show(ui)
                            }
                        })
                        .inner;

                    if output.response.changed() {
                        edited = true;
                    }

                    // Apply pending cursor / line jump
                    if let Some((target_id, c_start, c_end, should_scroll)) =
                        self.pending_cursor_select
                    {
                        if target_id == doc_id {
                            self.pending_cursor_select = None;
                            let range = CCursorRange::two(
                                CCursor::new(c_start),
                                CCursor::new(c_end),
                            );
                            output.state.cursor.set_char_range(Some(range));
                            output.state.store(ui.ctx(), editor_id);
                            doc.cursor_char = c_end;
                            doc.selection_chars = c_end.saturating_sub(c_start);

                            if should_scroll {
                                let cursor = output.galley.from_ccursor(CCursor::new(c_start));
                                let local_rect = output.galley.pos_from_cursor(&cursor);
                                let screen_rect = local_rect
                                    .translate(output.galley_pos.to_vec2())
                                    .expand2(Vec2::new(60.0, 120.0));
                                ui.scroll_to_rect(screen_rect, Some(Align::Center));
                            }
                        }
                    } else if let Some(cr) = output.cursor_range {
                        let [min_c, max_c] = cr.as_ccursor_range().sorted();
                        doc.cursor_char = cr.primary.ccursor.index;
                        doc.selection_chars = max_c.index.saturating_sub(min_c.index);
                    }

                    // Paint aligned gutter & active-line accent
                    if show_gutter {
                        let clip = ui.clip_rect();
                        let gutter_bottom = output.response.rect.bottom().max(gutter_start.y + content_min_h);
                        let gutter_full = Rect::from_min_max(
                            gutter_start,
                            Pos2::new(gutter_start.x + gutter_width, gutter_bottom),
                        );

                        let painter = ui.painter();
                        painter.rect_filled(gutter_full, CornerRadius::ZERO, p.bg_canvas);
                        painter.line_segment(
                            [
                                Pos2::new(gutter_full.right() - 1.0, gutter_full.top()),
                                Pos2::new(gutter_full.right() - 1.0, gutter_full.bottom()),
                            ],
                            Stroke::new(1.0_f32, p.border_subtle),
                        );

                        let num_font = FontId::new((font_size - 1.0).max(9.0), FontFamily::Monospace);
                        let mut logical_line = 1usize;
                        let mut is_first_row_of_line = true;

                        for row in &output.galley.rows {
                            let row_y_min = output.galley_pos.y + row.rect.min.y;
                            let row_y_max = output.galley_pos.y + row.rect.max.y;

                            if row_y_max >= clip.top() - 40.0 && row_y_min <= clip.bottom() + 40.0 {
                                let is_active_line = logical_line == cursor_line;
                                if is_active_line {
                                    let band = Rect::from_min_max(
                                        Pos2::new(gutter_full.left(), row_y_min),
                                        Pos2::new(
                                            output.response.rect.right().max(clip.right()),
                                            row_y_max,
                                        ),
                                    );
                                    painter.rect_filled(band, CornerRadius::ZERO, p.bg_active_line);
                                    let bar = Rect::from_min_max(
                                        Pos2::new(gutter_full.left(), row_y_min),
                                        Pos2::new(gutter_full.left() + 2.5, row_y_max),
                                    );
                                    painter.rect_filled(bar, CornerRadius::ZERO, p.accent);
                                }

                                if is_first_row_of_line {
                                    let color = if is_active_line {
                                        p.fg_gutter_active
                                    } else {
                                        p.fg_gutter
                                    };
                                    painter.text(
                                        Pos2::new(
                                            gutter_full.right() - 10.0,
                                            (row_y_min + row_y_max) * 0.5,
                                        ),
                                        Align2::RIGHT_CENTER,
                                        logical_line.to_string(),
                                        num_font.clone(),
                                        color,
                                    );
                                }
                            }

                            if row.ends_with_newline {
                                logical_line += 1;
                                is_first_row_of_line = true;
                            } else {
                                is_first_row_of_line = false;
                            }
                        }
                    }
                });
            });

        if edited {
            self.docs[self.active_tab].mark_edited();
        }
    }

    fn render_find_overlay(&mut self, ctx: &Context) {
        if !self.find_open {
            return;
        }
        let p = self.palette;
        let mut jump_next = false;
        let mut jump_prev = false;
        let mut do_replace = false;
        let mut do_replace_all = false;
        let mut close = false;

        Area::new(Id::new("dog_find_overlay"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-16.0, 44.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .shadow(egui::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    })
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(360.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(if self.replace_open { "▾" } else { "▸" })
                                            .size(12.0)
                                            .color(p.fg_muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Toggle replace (⌘H)")
                                .clicked()
                            {
                                self.replace_open = !self.replace_open;
                            }

                            let resp = ui.add(
                                TextEdit::singleline(&mut self.search.query)
                                    .hint_text("Find…")
                                    .desired_width(180.0)
                                    .font(FontId::new(12.5, FontFamily::Monospace)),
                            );
                            if self.focus_find_input {
                                resp.request_focus();
                                self.focus_find_input = false;
                            }
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                if ui.input(|i| i.modifiers.shift) {
                                    jump_prev = true;
                                } else {
                                    jump_next = true;
                                }
                                resp.request_focus();
                            }

                            if icon_pill_button(
                                ui,
                                "Aa",
                                self.search.case_sensitive,
                                p,
                                "Case sensitive",
                            )
                            .clicked()
                            {
                                self.search.case_sensitive = !self.search.case_sensitive;
                            }
                            if icon_pill_button(
                                ui,
                                ".*",
                                self.search.use_regex,
                                p,
                                "Regular expression",
                            )
                            .clicked()
                            {
                                self.search.use_regex = !self.search.use_regex;
                            }
                            if icon_pill_button(
                                ui,
                                "\\b",
                                self.search.whole_word,
                                p,
                                "Whole word",
                            )
                            .clicked()
                            {
                                self.search.whole_word = !self.search.whole_word;
                            }

                            let count_label = if self.search_error.is_some() {
                                RichText::new("err").size(11.0).color(p.error)
                            } else if self.search.query.is_empty() {
                                RichText::new("").size(11.0).color(p.fg_muted)
                            } else if self.search_matches.is_empty() {
                                RichText::new("0/0").size(11.0).color(p.warn)
                            } else {
                                let cur = self.active_match_idx.map(|i| i + 1).unwrap_or(1);
                                RichText::new(format!("{cur}/{}", self.search_matches.len()))
                                    .size(11.0)
                                    .color(p.fg_muted)
                            };
                            ui.label(count_label);

                            if ui.small_button("↑").on_hover_text("Previous").clicked() {
                                jump_prev = true;
                            }
                            if ui.small_button("↓").on_hover_text("Next").clicked() {
                                jump_next = true;
                            }
                            if ui.small_button("×").on_hover_text("Close (Esc)").clicked() {
                                close = true;
                            }
                        });

                        if self.replace_open {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(18.0);
                                ui.add(
                                    TextEdit::singleline(&mut self.search.replacement)
                                        .hint_text("Replace with…")
                                        .desired_width(180.0)
                                        .font(FontId::new(12.5, FontFamily::Monospace)),
                                );
                                if ui.small_button("Replace").clicked() {
                                    do_replace = true;
                                }
                                if ui.small_button("All").clicked() {
                                    do_replace_all = true;
                                }
                            });
                        }

                        if let Some(err) = &self.search_error {
                            ui.add_space(4.0);
                            ui.label(RichText::new(err).size(11.0).color(p.error));
                        }
                    });
            });

        if close {
            self.find_open = false;
            self.replace_open = false;
        }
        if jump_next {
            self.jump_match(true);
        }
        if jump_prev {
            self.jump_match(false);
        }
        if do_replace {
            self.replace_current_match();
        }
        if do_replace_all {
            self.replace_all();
        }
    }

    fn render_goto_overlay(&mut self, ctx: &Context) {
        if !self.goto_open {
            return;
        }
        let p = self.palette;
        let max_lines = self
            .docs
            .get(self.active_tab)
            .map(|d| d.line_count())
            .unwrap_or(1);

        let mut jump_to: Option<usize> = None;
        let mut close = false;

        Area::new(Id::new("dog_goto_overlay"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, p.accent))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Go to line:")
                                    .size(12.5)
                                    .color(p.fg_muted),
                            );
                            let resp = ui.add(
                                TextEdit::singleline(&mut self.goto_input)
                                    .hint_text(format!("1..{max_lines}"))
                                    .desired_width(120.0)
                                    .font(FontId::new(13.0, FontFamily::Monospace)),
                            );
                            if self.focus_goto_input {
                                resp.request_focus();
                                self.focus_goto_input = false;
                            }
                            if ui.input(|i| i.key_pressed(Key::Enter)) {
                                if let Ok(n) = self.goto_input.trim().parse::<usize>() {
                                    jump_to = Some(n.clamp(1, max_lines));
                                }
                                close = true;
                            }
                        });
                    });
            });

        if let Some(line) = jump_to {
            if let Some(doc) = self.docs.get(self.active_tab) {
                let char_pos = line_to_char_offset(&doc.text, line);
                self.pending_cursor_select = Some((doc.id, char_pos, char_pos, true));
            }
        }
        if close {
            self.goto_open = false;
        }
    }

    fn render_quick_open_overlay(&mut self, ctx: &Context) {
        if !self.quick_open {
            return;
        }
        let p = self.palette;

        let mut items: Vec<(String, PathBuf)> = self
            .sidebar
            .filtered_quick_files(&self.quick_query, 30)
            .into_iter()
            .map(|f| (f.rel_display.clone(), f.path.clone()))
            .collect();

        if items.is_empty() && self.sidebar.root.is_none() {
            let q = self.quick_query.trim().to_ascii_lowercase();
            for recent in &self.config.recent_files {
                let s = recent.display().to_string();
                if q.is_empty() || s.to_ascii_lowercase().contains(&q) {
                    items.push((s, recent.clone()));
                }
            }
        }

        if !items.is_empty() {
            self.quick_selected = self.quick_selected.min(items.len() - 1);
        } else {
            self.quick_selected = 0;
        }

        if ui_key_pressed(ctx, Key::ArrowDown) && !items.is_empty() {
            self.quick_selected = (self.quick_selected + 1) % items.len();
        }
        if ui_key_pressed(ctx, Key::ArrowUp) && !items.is_empty() {
            self.quick_selected = (self.quick_selected + items.len() - 1) % items.len();
        }

        let mut open_path: Option<PathBuf> = None;

        Area::new(Id::new("dog_quick_open"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, p.accent))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(480.0);
                        let resp = ui.add(
                            TextEdit::singleline(&mut self.quick_query)
                                .hint_text("Quick open file…")
                                .desired_width(f32::INFINITY)
                                .font(FontId::new(13.5, FontFamily::Monospace)),
                        );
                        if self.focus_quick_input {
                            resp.request_focus();
                            self.focus_quick_input = false;
                        }
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            if let Some((_, path)) = items.get(self.quick_selected) {
                                open_path = Some(path.clone());
                            }
                        }

                        ui.add_space(6.0);
                        ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            if items.is_empty() {
                                ui.label(
                                    RichText::new("No matching files")
                                        .size(12.0)
                                        .color(p.fg_muted),
                                );
                            }
                            for (idx, (display, path)) in items.iter().enumerate() {
                                let selected = idx == self.quick_selected;
                                let (rect, r) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 24.0),
                                    Sense::click(),
                                );
                                if selected {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(5),
                                        p.accent_soft,
                                    );
                                } else if r.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(5),
                                        p.bg_tab_hover,
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(rect.left() + 8.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    display,
                                    FontId::new(12.5, FontFamily::Monospace),
                                    if selected { p.fg_primary } else { p.fg_muted },
                                );
                                if r.clicked() {
                                    open_path = Some(path.clone());
                                }
                            }
                        });
                    });
            });

        if let Some(path) = open_path {
            self.quick_open = false;
            self.open_file_path(&path, false, None, None);
        }
    }

    fn render_lang_picker_overlay(&mut self, ctx: &Context) {
        if !self.lang_picker_open {
            return;
        }
        let p = self.palette;
        let q = self.lang_picker_query.trim().to_ascii_lowercase();
        let filtered: Vec<String> = self
            .syntax
            .language_names()
            .iter()
            .filter(|name| q.is_empty() || name.to_ascii_lowercase().contains(&q))
            .take(50)
            .cloned()
            .collect();

        let mut picked: Option<String> = None;

        Area::new(Id::new("dog_lang_picker"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-12.0, -32.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, p.accent))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(260.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Select Syntax")
                                    .size(11.5)
                                    .strong()
                                    .color(p.fg_muted),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
                                    self.lang_picker_open = false;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        let resp = ui.add(
                            TextEdit::singleline(&mut self.lang_picker_query)
                                .hint_text("Search 150+ languages…")
                                .desired_width(f32::INFINITY),
                        );
                        if self.focus_lang_input {
                            resp.request_focus();
                            self.focus_lang_input = false;
                        }
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            if let Some(first) = filtered.first() {
                                picked = Some(first.clone());
                            }
                        }
                        ui.add_space(6.0);
                        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for name in &filtered {
                                let (rect, r) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0),
                                    Sense::click(),
                                );
                                if r.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(4),
                                        p.accent_soft,
                                    );
                                }
                                ui.painter().circle_filled(
                                    Pos2::new(rect.left() + 8.0, rect.center().y),
                                    3.0,
                                    language_dot_color(name),
                                );
                                ui.painter().text(
                                    Pos2::new(rect.left() + 18.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(12.5),
                                    p.fg_primary,
                                );
                                if r.clicked() {
                                    picked = Some(name.clone());
                                }
                            }
                        });
                    });
            });

        if let Some(lang) = picked {
            if let Some(doc) = self.docs.get_mut(self.active_tab) {
                doc.syntax_override = Some(lang.clone());
                self.syntax.evict_doc(doc.id);
            }
            self.lang_picker_open = false;
            self.show_toast(format!("Syntax: {lang}"), false);
        }
    }

    fn render_confirm_modal(&mut self, ctx: &Context) {
        let Some(action) = self.confirm_modal else {
            return;
        };
        let p = self.palette;

        let msg = match action {
            ConfirmAction::CloseTab(idx) => {
                let title = self
                    .docs
                    .get(idx)
                    .map(|d| d.title.as_str())
                    .unwrap_or("buffer");
                format!("Save changes to \"{title}\" before closing?")
            }
            ConfirmAction::QuitApp => {
                let dirty_count = self.docs.iter().filter(|d| d.is_dirty()).count();
                format!(
                    "You have {dirty_count} unsaved buffer{}. Discard changes and quit?",
                    if dirty_count == 1 { "" } else { "s" }
                )
            }
        };

        egui::Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(13.0).color(p.fg_primary));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if let ConfirmAction::CloseTab(idx) = action {
                        if ui.button("Save & Close").clicked() {
                            self.active_tab = idx;
                            if self.save_active_doc(false) {
                                self.force_close_tab(idx);
                                self.confirm_modal = None;
                            }
                        }
                    }
                    if ui
                        .button(RichText::new("Discard").color(p.error))
                        .clicked()
                    {
                        self.confirm_modal = None;
                        match action {
                            ConfirmAction::CloseTab(idx) => self.force_close_tab(idx),
                            ConfirmAction::QuitApp => {
                                self.force_quit = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm_modal = None;
                    }
                });
            });
    }

    fn render_drop_overlay(&self, ctx: &Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let p = self.palette;
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::new("drop_mask")));
        painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(140));
        painter.rect_stroke(
            screen.shrink(18.0),
            CornerRadius::same(12),
            Stroke::new(2.0_f32, p.accent),
            egui::StrokeKind::Inside,
        );
        painter.text(
            screen.center(),
            Align2::CENTER_CENTER,
            "Drop files or folder to open in Dog",
            FontId::proportional(20.0),
            p.fg_primary,
        );
    }

    fn render_toast(&mut self, ctx: &Context) {
        let Some(toast) = &self.toast else {
            return;
        };
        let now = Instant::now();
        if now >= toast.expires_at {
            self.toast = None;
            return;
        }
        let p = self.palette;
        let accent = if toast.is_error { p.error } else { p.accent };

        Area::new(Id::new("dog_toast"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-14.0, -34.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, accent))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&toast.message).size(12.0).color(p.fg_primary));
                    });
            });

        ctx.request_repaint_after(toast.expires_at.saturating_duration_since(now));
    }
}

impl eframe::App for DogApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // Intercept window close if dirty tabs exist
        if ctx.input(|i| i.viewport().close_requested()) && !self.force_quit {
            if self.docs.iter().any(|d| d.is_dirty()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.confirm_modal = Some(ConfirmAction::QuitApp);
            }
        }

        // Periodic external file modification check (only every 2s)
        if self.last_mtime_check.elapsed() >= EXTERNAL_CHECK_INTERVAL {
            self.last_mtime_check = Instant::now();
            if let Some(doc) = self.docs.get_mut(self.active_tab) {
                doc.check_external_change();
            }
        }

        self.handle_dropped_files(ctx);
        self.handle_global_shortcuts(ctx);
        self.handle_editor_key_intercepts(ctx);
        self.update_search_matches();
        self.update_window_title(ctx);

        self.render_top_bar(ctx);
        self.render_status_bar(ctx);
        self.render_sidebar(ctx);
        self.render_central_area(ctx);

        self.render_find_overlay(ctx);
        self.render_goto_overlay(ctx);
        self.render_quick_open_overlay(ctx);
        self.render_lang_picker_overlay(ctx);
        self.render_confirm_modal(ctx);
        self.render_drop_overlay(ctx);
        self.render_toast(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.config.save();
    }
}

fn icon_pill_button(
    ui: &mut Ui,
    label: &str,
    active: bool,
    p: Palette,
    tooltip: &str,
) -> egui::Response {
    let fill = if active { p.accent_soft } else { Color32::TRANSPARENT };
    let stroke = if active {
        Stroke::new(1.0_f32, p.accent)
    } else {
        Stroke::new(1.0_f32, Color32::TRANSPARENT)
    };
    let text_color = if active { p.accent } else { p.fg_muted };

    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).color(text_color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(22.0, 22.0)),
    )
    .on_hover_text(tooltip)
}

fn primary_action_btn(ui: &mut Ui, title: &str, shortcut: &str, p: Palette) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(format!("{title}  {shortcut}"))
                .size(12.5)
                .color(p.fg_primary),
        )
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(104.0, 32.0)),
    )
}

fn ui_key_pressed(ctx: &Context, key: Key) -> bool {
    ctx.input(|i| i.key_pressed(key))
}

fn truncate_left(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let skip = count.saturating_sub(max_chars.saturating_sub(1));
        format!("…{}", s.chars().skip(skip).collect::<String>())
    }
}

fn load_logo_texture(ctx: &Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../assets/icon-128.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(
        "dog_app_logo",
        color_image,
        egui::TextureOptions::LINEAR,
    ))
}
