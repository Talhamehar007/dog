use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

pub fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    if let Some((name, bytes)) = load_first_available(&mono_font_candidates()) {
        fonts
            .font_data
            .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, name);
    }

    if let Some((name, bytes)) = load_first_available(&ui_font_candidates()) {
        fonts
            .font_data
            .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, name);
    }

    ctx.set_fonts(fonts);
}

fn load_first_available(candidates: &[(&str, PathBuf)]) -> Option<(String, Vec<u8>)> {
    for (name, path) in candidates {
        if let Ok(bytes) = fs::read(path) {
            if !bytes.is_empty() {
                return Some(((*name).to_string(), bytes));
            }
        }
    }
    None
}

fn mono_font_candidates() -> Vec<(&'static str, PathBuf)> {
    let mut list = Vec::new();
    if let Some(home) = dirs::home_dir() {
        let user_fonts = home.join("Library/Fonts");
        list.push((
            "jetbrains_mono_nerd",
            user_fonts.join("JetBrainsMonoNerdFontMono-Regular.ttf"),
        ));
        list.push((
            "jetbrains_mono",
            user_fonts.join("JetBrainsMono-Regular.ttf"),
        ));
        list.push(("fira_code", user_fonts.join("FiraCode-Regular.ttf")));
    }

    #[cfg(target_os = "macos")]
    {
        list.push(("sf_mono", PathBuf::from("/System/Library/Fonts/SFNSMono.ttf")));
        list.push(("menlo", PathBuf::from("/System/Library/Fonts/Menlo.ttc")));
    }

    #[cfg(target_os = "linux")]
    {
        list.push((
            "jetbrains_mono_linux",
            PathBuf::from("/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf"),
        ));
        list.push((
            "dejavu_mono",
            PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"),
        ));
    }

    list
}

fn ui_font_candidates() -> Vec<(&'static str, PathBuf)> {
    let mut list = Vec::new();
    #[cfg(target_os = "macos")]
    {
        list.push(("sf_pro", PathBuf::from("/System/Library/Fonts/SFNS.ttf")));
        list.push((
            "helvetica_neue",
            PathBuf::from("/System/Library/Fonts/HelveticaNeue.ttc"),
        ));
    }
    #[cfg(target_os = "linux")]
    {
        list.push((
            "inter",
            PathBuf::from("/usr/share/fonts/truetype/inter/Inter-Regular.ttf"),
        ));
        list.push((
            "dejavu_sans",
            PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ));
    }
    list
}
