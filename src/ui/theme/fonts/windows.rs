//! Windows UI font lookup.
//!
//! Each interface language prefers its own system sans-serif (Microsoft YaHei,
//! Meiryo or Malgun Gothic), and the remaining families are appended as
//! fallbacks.

use eframe::egui::{FontData, FontDefinitions};
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct Faces {
    regular: &'static str,
    bold: &'static str,
}

const CHINESE: Faces = Faces {
    regular: "msyh.ttc",
    bold: "msyhbd.ttc",
};
const JAPANESE: Faces = Faces {
    regular: "meiryo.ttc",
    bold: "meiryob.ttc",
};
const KOREAN: Faces = Faces {
    regular: "malgun.ttf",
    bold: "malgunbd.ttf",
};

pub(super) fn load(fonts: &mut FontDefinitions, language: &str) -> Result<Vec<String>, String> {
    let root = std::env::var_os("WINDIR").ok_or_else(|| {
        crate::i18n::t("WINDIR is missing; unable to load the Chinese font").to_owned()
    })?;
    let directory = PathBuf::from(root).join("Fonts");
    let primary = primary_faces(language);
    let regular = super::read_font(&directory.join(primary.regular), 0)?;
    fonts.font_data.insert("Primary".into(), regular.into());
    if let Ok(bold) = super::read_font(&directory.join(primary.bold), 0) {
        fonts.font_data.insert("PrimaryBold".into(), bold.into());
    }

    let mut chain = vec!["Primary".to_owned()];
    for (name, faces) in [
        ("JapaneseFallback", JAPANESE),
        ("KoreanFallback", KOREAN),
        ("ChineseFallback", CHINESE),
    ] {
        if faces.regular == primary.regular {
            continue;
        }
        let path = directory.join(faces.regular);
        if !path.is_file() {
            continue;
        }
        if let Ok(font) = super::read_font(&path, 0) {
            fonts.font_data.insert(name.into(), font.into());
            chain.push(name.to_owned());
        }
    }
    Ok(chain)
}

fn primary_faces(language: &str) -> Faces {
    if language.starts_with("ja") {
        JAPANESE
    } else if language.starts_with("ko") {
        KOREAN
    } else {
        CHINESE
    }
}
