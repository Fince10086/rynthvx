//! Shared JSON clipboard format and its system-clipboard summary marker.
mod content;
mod transport;
#[cfg(windows)]
mod windows;
pub use content::Content;
use serde::{Deserialize, Serialize};
pub const PREFIX: &str = "SVR2CLIP\n";
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Summary {
    pub notes: usize,
    pub groups: usize,
    pub has_parameters: bool,
    pub pitch_controls: usize,
}

pub fn can_paste() -> bool {
    #[cfg(windows)]
    {
        windows::summary().is_some_and(|s| {
            s.notes > 0 || s.groups > 0 || s.has_parameters || s.pitch_controls > 0
        })
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn can_paste_notes() -> bool {
    #[cfg(windows)]
    {
        windows::summary().is_some_and(|s| s.notes > 0)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn can_paste_groups() -> bool {
    #[cfg(windows)]
    {
        windows::summary().is_some_and(|s| s.groups > 0)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn read(text: &str) -> Result<Content, String> {
    let header = text
        .strip_prefix(PREFIX)
        .or_else(|| text.strip_prefix("SVR2CLIP\r\n"))
        .ok_or("Invalid clipboard data.")?;
    let summary: Summary = serde_json::from_str(header).map_err(|_| "Invalid clipboard data.")?;
    select(transport::read_all(), &summary)
}

fn select(candidates: Vec<Result<Vec<u8>, String>>, summary: &Summary) -> Result<Content, String> {
    if candidates.is_empty() {
        return Err("Clipboard directory is unavailable.".into());
    }
    let mut error = "Clipboard data is unavailable.".to_string();
    for candidate in candidates {
        let content = match candidate.and_then(|bytes| Content::decode(&bytes)) {
            Ok(content) => content,
            Err(cause) => {
                error = cause;
                continue;
            }
        };
        if content.summary() == *summary {
            return Ok(content);
        }
        error = "Clipboard data has changed.".into();
    }
    Err(error)
}

pub fn write(content: &Content) -> Result<String, String> {
    content.validate()?;
    let bytes = serde_json::to_vec_pretty(content).map_err(|_| "Invalid clipboard data.")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Clipboard data is too large.".into());
    }
    transport::write(&bytes)?;
    Ok(format!(
        "{PREFIX}{}",
        serde_json::to_string(&content.summary()).map_err(|_| "Invalid clipboard data.")?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Note;

    fn encoded(note_count: i64) -> (Vec<u8>, Summary) {
        let notes = (0..note_count).map(|i| Note::new(i * 480, 480, 60)).collect();
        let content = Content { notes, ..Default::default() };
        content.validate().unwrap();
        let bytes = serde_json::to_vec_pretty(&content).unwrap();
        assert!(Content::decode(&bytes).is_ok());
        let summary = content.summary();
        (bytes, summary)
    }

    #[test]
    fn select_picks_candidate_matching_summary() {
        let (stale, _) = encoded(1);
        let (fresh, summary) = encoded(2);
        let selected = select(vec![Ok(stale), Ok(fresh)], &summary).unwrap();
        assert_eq!(selected.summary(), summary);
    }

    #[test]
    fn select_reports_changed_when_no_candidate_matches() {
        let (stale, _) = encoded(1);
        let (_, summary) = encoded(2);
        assert_eq!(
            select(vec![Ok(stale)], &summary).unwrap_err(),
            "Clipboard data has changed."
        );
    }

    #[test]
    fn select_skips_unavailable_candidates() {
        let (fresh, summary) = encoded(1);
        let selected = select(
            vec![Err("Clipboard data is unavailable.".into()), Ok(fresh)],
            &summary,
        )
        .unwrap();
        assert_eq!(selected.summary(), summary);
    }
}
