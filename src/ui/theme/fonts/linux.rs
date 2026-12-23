use eframe::egui::{FontData, FontDefinitions};
use std::{path::Path, process::Command};

const INSTALL_HINT: &str = "Install fontconfig and a sans-serif font (for example fonts-noto-cjk), then restart RynthVX.";

pub(super) fn load(fonts: &mut FontDefinitions, language: &str) -> Result<Vec<String>, String> {
    let regular = query(language, false)?;
    fonts.font_data.insert("Primary".into(), regular.into());
    if let Ok(bold) = query(language, true) {
        fonts.font_data.insert("PrimaryBold".into(), bold.into());
    }
    Ok(vec!["Primary".to_owned()])
}

fn query(language: &str, bold: bool) -> Result<FontData, String> {
    let lang = fontconfig_language(language);
    let weight = if bold { "bold" } else { "regular" };
    let output = Command::new("fc-match")
        .args([
            "--format",
            "%{file}\n%{index}\n%{lang}\n",
            &format!("sans-serif:lang={lang}:weight={weight}"),
        ])
        .output()
        .map_err(|error| format!("Cannot run fc-match: {error}. {INSTALL_HINT}"))?;
    if !output.status.success() {
        return Err(format!(
            "Fontconfig could not find a UI font: {}. {INSTALL_HINT}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let output = String::from_utf8(output.stdout)
        .map_err(|error| format!("Invalid fontconfig result: {error}"))?;
    let mut fields = output.lines();
    let path = fields.next().filter(|path| !path.is_empty());
    let index = fields.next().and_then(|index| index.parse::<u32>().ok());
    let languages = fields.next().unwrap_or_default();
    let (Some(path), Some(index)) = (path, index) else {
        return Err(format!("Fontconfig returned no UI font. {INSTALL_HINT}"));
    };
    let base = lang.split('-').next().unwrap_or(lang);
    if !languages
        .split('|')
        .any(|value| value == lang || value.split('-').next() == Some(base))
    {
        return Err(format!(
            "No UI font for {language} is installed. {INSTALL_HINT}"
        ));
    }
    super::read_font(Path::new(path), index & 0xffff)
}

fn fontconfig_language(language: &str) -> &str {
    match language {
        "en-us" => "en",
        "es-la" => "es",
        "ja-jp" => "ja",
        "ko-kr" => "ko",
        "de-de" => "de",
        "fr-fr" => "fr",
        "pt-br" => "pt",
        "ru-ru" => "ru",
        "vi-vn" => "vi",
        other => other,
    }
}
