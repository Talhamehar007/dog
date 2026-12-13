<p align="center">
  <img src="assets/logo.png" width="128" height="128" alt="Dog app logo" />
</p>

<h1 align="center">Dog</h1>

<p align="center">
  <strong><code>cat</code> is for CLI. <code>dog</code> is for GUI.</strong><br/>
  A fast, ultra-lightweight, native Rust GUI source code viewer and editor — built for instantly inspecting and editing any source file without Electron or VS Code overhead.
</p>

<p align="center">
  <a href="https://github.com/Talhamehar007/dog/releases"><img src="https://img.shields.io/github/v/release/Talhamehar007/dog?style=flat-square&color=dca25c" alt="Latest Release" /></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-2021-orange.svg?style=flat-square" alt="Rust" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square" alt="License: MIT" /></a>
  <a href="#supported-languages"><img src="https://img.shields.io/badge/Syntax-150%2B%20Languages-brightgreen.svg?style=flat-square" alt="150+ Languages" /></a>
</p>

---

## Why Dog?

Sometimes you don't want an IDE. You don't want language servers indexing your drive, extension hosts booting up, or 1.5 GB of RAM eaten just to read a config file, inspect a diff, or tweak ten lines of code.

You want `cat` — in a crisp, native window where you can scroll, search, copy, and edit effortlessly.

| | `cat` / `bat` | **Dog** | VS Code |
|---|---|---|---|
| **Interface** | Terminal only | Native GPU GUI | Electron / Chromium |
| **Edit in place** | No | **Yes** (or lock to Read-Only View) | Yes |
| **Binary size** | ~5 MB | **~7.8 MB** (single binary, 150+ syntaxes embedded) | ~400+ MB |
| **Idle CPU** | 0% | **~0%** (reactive repaint) | Background processes |
| **Launch workflow** | `cat file.rs` | **`dog file.rs`** / **`git diff \| dog`** | Heavy workspace boot |

---

## Features

- **150+ Languages Out of the Box:** Powered by [`syntect`](https://github.com/trishume/syntect) + [`two-face`](https://github.com/CosmicHorrorDev/two-face) (the same syntax corpus behind `bat`), covering Rust, TypeScript/TSX, JavaScript/JSX, Python, Go, C/C++/Objective-C/Metal, Swift, Kotlin, Java, C#, Ruby, PHP, Zig, Nix, Lua, SQL, GraphQL, HTML/CSS/SCSS, JSON, YAML, TOML, Markdown, Bash/Zsh, Dockerfile, Makefile, Diff, and more — plus shebang detection and a searchable language picker.
- **Fast Incremental Highlighting:** Two-tier caching (full `Galley` memoization + per-line `ParseState`/`HighlightState` caching) re-lexes only edited lines and keeps idle CPU near zero. Large files (>2 MB / >25k lines) gracefully fall back to fast plain rendering so the UI never freezes.
- **CLI-First Ergonomics Like `cat`:**
  - Open single or multiple files directly in tabs
  - Jump directly to any line with `file:line` syntax
  - Pipe arbitrary command output straight from `stdin`
  - Open directories with a collapsible `.gitignore`-aware file tree (stays hidden on single-file opens for distraction-free viewing)
- **Focused, Practical Editing:**
  - Multi-tab bar with language accent dots, dirty indicators, and unsaved-change protection
  - Selectable/copyable **View (Read-Only)** toggle so you can browse safely without accidental edits
  - Pixel-aligned line-number gutter (stays aligned even with soft wrap enabled) + active-line accent
  - Smart `Tab`/`⇧Tab` indentation, Enter auto-indent, `⌘/` language-aware comment toggle, `⌘D` line duplication, `LF`/`CRLF` preservation, and external disk-change reload
  - Floating **Find & Replace** (`⌘F` / `⌘H`) with case-sensitive, regex, and whole-word toggles plus in-canvas match highlighting
  - Floating **Go to Line** (`⌘G`) and `.gitignore`-aware fuzzy **Quick Open** (`⌘P`)
  - Drag-and-drop files or folders directly onto the window
- **Built-in Binary Hex Viewer:** Opening a binary file automatically renders a clean `xxd`-style hex + ASCII table instead of garbled text, with a one-click **Open as Text** escape hatch.
- **4 Curated Themes:** `Obsidian Ink` (default dark), `Warm Paper` (light), `Nordic Slate`, and `Gruvbox Warm`, paired with native system monospace fonts (`JetBrains Mono`, `Fira Code`, `SF Mono`, `Menlo`, or `DejaVu Sans Mono`).

---

## CLI Usage

```bash
# View or edit a single file (distraction-free, sidebar hidden)
dog src/main.rs

# Jump straight to line 42
dog src/main.rs:42

# Open multiple files in tabs
dog Cargo.toml src/main.rs src/app.rs

# Open a project folder with the .gitignore-aware file tree
dog .

# Pipe stdout directly into Dog (just like cat)
git diff | dog --lang diff
curl -s https://api.github.com/zen | dog

# Open in safe read-only view mode (still selectable and copyable)
dog --readonly /etc/hosts

# Choose a theme at launch: dark | light | nord | gruvbox
dog --theme light README.md
```

---

## Keyboard Shortcuts

*(On Linux/Windows, substitute `Ctrl` for `⌘` and `Alt` for `⌥`.)*

| Shortcut | Action |
|---|---|
| `⌘O` / `⌘⇧O` | Open file / Open folder |
| `⌘N` or `⌘T` / `⌘W` | New buffer / Close tab |
| `⌘S` / `⌘⇧S` | Save / Save As |
| `⌘1` – `⌘9` | Switch tab |
| `⌘B` | Toggle file tree sidebar |
| `⌘P` | Fuzzy quick-open |
| `⌘F` / `⌘H` | Find / Find & Replace |
| `⌘G` | Go to line |
| `⌘/` | Toggle line comment (language-aware) |
| `⌘D` | Duplicate line(s) |
| `Tab` / `⇧Tab` | Indent / Unindent line or selection |
| `⌥Z` | Toggle soft word wrap |
| `⌘+` / `⌘-` / `⌘0` | Zoom font size in / out / reset |
| `⌘R` | Reload current file from disk |
| `Esc` | Dismiss active overlay |

---

## Download & Installation

### Prebuilt Releases (macOS Apple Silicon)

Download the latest release from [**GitHub Releases**](https://github.com/Talhamehar007/dog/releases/latest):

- **macOS Installer (`.dmg`)** — Drag `Dog.app` into `/Applications`.
- **macOS App Archive (`.app.zip`)** — Unzip and launch `Dog.app`.
- **Standalone CLI Binary (`.tar.gz`)** — Extract `dog` into your `$PATH` (e.g. `~/.local/bin/dog`).
- **`SHA256SUMS.txt`** — Verify integrity with `shasum -a 256 -c SHA256SUMS.txt`.

> **Note (macOS Gatekeeper):** Releases are currently ad-hoc signed. On first launch, right-click `Dog.app` → **Open**, or run `xattr -dr com.apple.quarantine /Applications/Dog.app`.

### Building from Source

#### Prerequisites
- [Rust toolchain](https://rustup.rs/) (`rustc` + `cargo`, edition 2021)

#### Run or Install via Cargo

```bash
git clone https://github.com/Talhamehar007/dog.git
cd dog

# Build and run directly
cargo run --release -- src/main.rs

# Or install `dog` into ~/.cargo/bin
cargo install --path .
```

### macOS App Bundle (`Dog.app`) + CLI Symlink

The included script compiles an optimized stripped release binary, generates a multi-resolution `Dog.icns` app icon, packages `dist/Dog.app` (with `Info.plist` UTIs for Finder *Open With → Dog*), and symlinks `~/.local/bin/dog`:

```bash
./scripts/bundle_macos.sh

# Launch the app bundle
open dist/Dog.app
```

You can optionally copy `dist/Dog.app` into `/Applications` to launch Dog from Spotlight or set it as a Finder file handler.

---

## Supported Languages

Dog embeds the full `two-face` extended Sublime syntax set (**150+ languages**), including:

- **Systems & Native:** Rust, C, C++, Objective-C, Swift, Zig, Assembly, Metal/GLSL/WGSL, CMake, Makefile
- **Web & Scripting:** TypeScript, TSX, JavaScript, JSX, Python, Ruby, PHP, Lua, Perl, HTML, CSS, SCSS, Vue, Svelte
- **JVM / Enterprise / Functional:** Go, Java, Kotlin, C#, Scala, Dart, Elixir, Erlang, Haskell, Clojure, Lisp, OCaml
- **Data, Config & DevOps:** JSON, JSONL, YAML, TOML, XML, INI, SQL, GraphQL, Protobuf, Dockerfile, Bash, Zsh, Fish, PowerShell, Nix, Terraform/HCL, Markdown, LaTeX, Diff/Patch
- **Fallback:** Automatic shebang/content heuristics, searchable in-app syntax switcher, and automatic **Hex + ASCII** mode for binary files.

---

## Architecture

```text
src/
├── main.rs      # CLI flags (clap), file:line parser, stdin pipe reader, viewport launch
├── app.rs       # eframe/egui app: tabs, gutter, overlays, shortcuts, drag-and-drop
├── syntax.rs    # two-face/syntect 150+ language engine + Galley & per-line ParseState cache
├── document.rs  # Document buffer, LF/CRLF & indent detection, binary hex view, search/replace, edit transforms
├── sidebar.rs   # Collapsible file tree + .gitignore-aware walk (ignore crate) + fuzzy scorer
├── theme.rs     # 4 curated UI/syntax palettes + language indicator colors
├── fonts.rs     # Runtime native system monospace/UI font loader
└── config.rs    # Persistent JSON preferences & recent files
```

---

## License

MIT — see [LICENSE](LICENSE).
