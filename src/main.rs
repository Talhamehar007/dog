mod app;
mod config;
mod document;
mod fonts;
mod sidebar;
mod syntax;
mod theme;

use crate::app::{DogApp, LaunchOptions};
use crate::config::ThemeId;
use crate::document::parse_path_with_line;
use clap::Parser;
use std::io::{self, IsTerminal, Read};
use std::path::PathBuf;

/// Dog — a lightweight native GUI source code viewer & editor (GUI counterpart to cat).
#[derive(Parser, Debug)]
#[command(name = "dog", version, about)]
struct Cli {
    /// Files or folders to open (supports file:line syntax, e.g. src/main.rs:42)
    #[arg(value_name = "PATH")]
    paths: Vec<String>,

    /// Override syntax highlighting language (e.g. rust, json, diff, py, tsx)
    #[arg(short = 'l', long = "lang", value_name = "LANG")]
    lang: Option<String>,

    /// Open files in read-only view mode
    #[arg(short = 'r', long = "readonly")]
    readonly: bool,

    /// Theme: dark (obsidian), light (paper), nord, gruvbox
    #[arg(short = 't', long = "theme", value_name = "THEME")]
    theme: Option<String>,
}

fn main() -> eframe::Result<()> {
    let cli = Cli::parse();

    let mut files: Vec<(PathBuf, Option<usize>)> = Vec::new();
    let mut folder: Option<PathBuf> = None;

    for raw in &cli.paths {
        if raw == "-" {
            continue;
        }
        let (path, line) = parse_path_with_line(raw);
        if path.is_dir() {
            folder = Some(path);
        } else {
            files.push((path, line));
        }
    }

    // Read piped stdin just like `cat` when stdin is not a TTY
    let wants_stdin = cli.paths.iter().any(|p| p == "-") || !io::stdin().is_terminal();
    let stdin_content = if wants_stdin && !io::stdin().is_terminal() {
        let mut buf = String::new();
        match io::stdin().read_to_string(&mut buf) {
            Ok(n) if n > 0 => Some(buf),
            _ => None,
        }
    } else {
        None
    };

    let theme_override = cli.theme.as_deref().and_then(ThemeId::from_cli);

    let opts = LaunchOptions {
        files,
        folder,
        stdin_content,
        lang_override: cli.lang,
        read_only: cli.readonly,
        theme_override,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Dog")
        .with_inner_size([1120.0, 760.0])
        .with_min_inner_size([560.0, 380.0])
        .with_drag_and_drop(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Dog",
        native_options,
        Box::new(move |cc| Ok(Box::new(DogApp::new(cc, opts)))),
    )
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon-128.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}
