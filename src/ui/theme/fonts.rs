use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::path::Path;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
use windows as platform;
#[cfg(target_os = "linux")]
use linux as platform;

mod native;

/// Latin and symbol fonts bundled with egui, appended after the platform chain.
const BUILTIN_FALLBACKS: [&str; 3] = ["Ubuntu-Light", "NotoEmoji-Regular", "emoji-icon-font"];

pub fn install(ctx: &Context) -> Result<(), String> {
    let mut fonts = FontDefinitions::default();
    let result = load(&mut fonts);

    let proportional = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .insert(FontFamily::Name("Settings".into()), proportional);

    let mut heading = fonts.families[&FontFamily::Proportional].clone();
    if fonts.font_data.contains_key("PrimaryBold") {
        heading.insert(0, "PrimaryBold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("Transport".into()), heading.clone());
    fonts
        .families
        .insert(FontFamily::Name("SectionTitle".into()), heading);
    ctx.set_fonts(fonts);
    result
}

fn load(fonts: &mut FontDefinitions) -> Result<(), String> {
    let language = crate::i18n::language().key();
    let mut chain = platform::load(fonts, language)?;
    chain.extend(native::load(fonts));

    let mut proportional = chain.clone();
    proportional.extend(BUILTIN_FALLBACKS.map(str::to_owned));
    let mut monospace = vec!["Hack".to_owned()];
    monospace.extend(chain);
    monospace.extend(BUILTIN_FALLBACKS.map(str::to_owned));

    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Monospace, monospace);
    Ok(())
}

pub(super) fn read_font(path: &Path, index: u32) -> Result<FontData, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Cannot load UI font {}: {error}", path.display()))?;
    Ok(FontData {
        index,
        ..FontData::from_owned(bytes)
    })
}
