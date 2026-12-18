//! Tag catalog persisted as `tags.json`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::paths::{app_data_dir, tags_path};

pub const MAX_TAG_NAME_LENGTH: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagRecord {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Error)]
pub enum TagError {
    #[error("I/O error for `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON in `{path}`: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{0}")]
    Message(String),
}

pub fn read_tags_at(path: &Path) -> Result<Vec<TagRecord>, TagError> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|source| TagError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let tags: Vec<TagRecord> =
        serde_json::from_str(&raw).map_err(|source| TagError::Json {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(tags)
}

pub fn write_tags_at(path: &Path, tags: &[TagRecord]) -> Result<(), TagError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| TagError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let body = serde_json::to_string_pretty(tags).map_err(|source| TagError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    fs::write(path, body).map_err(|source| TagError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

pub fn list_tags() -> Result<Vec<TagRecord>, TagError> {
    let mut tags = read_tags_at(&tags_path())?;
    tags.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(tags)
}

pub fn normalize_tag_name(name: &str) -> String {
    name.trim().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn validate_name(name: &str) -> Result<String, TagError> {
    let normalized = normalize_tag_name(name);
    if normalized.is_empty() {
        return Err(TagError::Message(
            "Bitte einen Tag-Namen eingeben.".into(),
        ));
    }
    if normalized.chars().count() > MAX_TAG_NAME_LENGTH {
        return Err(TagError::Message(format!(
            "Der Name darf höchstens {MAX_TAG_NAME_LENGTH} Zeichen lang sein."
        )));
    }
    Ok(normalized)
}

pub fn create_tag(name: &str) -> Result<TagRecord, TagError> {
    let name = validate_name(name)?;
    let path = tags_path();
    let mut tags = read_tags_at(&path)?;
    if tags
        .iter()
        .any(|t| t.name.eq_ignore_ascii_case(&name))
    {
        return Err(TagError::Message(
            "Ein Tag mit diesem Namen existiert bereits.".into(),
        ));
    }
    let tag = TagRecord {
        id: Uuid::new_v4().to_string(),
        name,
        created_at: chrono_now_iso(),
    };
    tags.push(tag.clone());
    write_tags_at(&path, &tags)?;
    let _ = fs::create_dir_all(app_data_dir());
    Ok(tag)
}

pub fn rename_tag(id: &str, name: &str) -> Result<TagRecord, TagError> {
    let name = validate_name(name)?;
    let path = tags_path();
    let mut tags = read_tags_at(&path)?;
    let index = tags
        .iter()
        .position(|t| t.id == id)
        .ok_or_else(|| TagError::Message("Tag nicht gefunden.".into()))?;
    if tags
        .iter()
        .any(|t| t.id != id && t.name.eq_ignore_ascii_case(&name))
    {
        return Err(TagError::Message(
            "Ein Tag mit diesem Namen existiert bereits.".into(),
        ));
    }
    tags[index].name = name;
    let updated = tags[index].clone();
    write_tags_at(&path, &tags)?;
    Ok(updated)
}

pub fn delete_tag(id: &str) -> Result<(), TagError> {
    let path = tags_path();
    let mut tags = read_tags_at(&path)?;
    let before = tags.len();
    tags.retain(|t| t.id != id);
    if tags.len() == before {
        return Err(TagError::Message("Tag nicht gefunden.".into()));
    }
    write_tags_at(&path, &tags)?;
    Ok(())
}

pub fn known_tag_ids() -> Result<std::collections::HashSet<String>, TagError> {
    Ok(read_tags_at(&tags_path())?
        .into_iter()
        .map(|t| t.id)
        .collect())
}

pub fn sanitize_tag_ids(ids: &[String]) -> Vec<String> {
    let known = known_tag_ids().unwrap_or_default();
    let mut out = Vec::new();
    for id in ids {
        if known.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

fn chrono_now_iso() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Compact UTC ISO without chrono crate: YYYY-MM-DDTHH:MM:SSZ (good enough for store).
    let days = secs / 86_400;
    let tod = secs % 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    let ss = tod % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    // Howard Hinnant civil_from_days (days since 1970-01-01).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn create_and_list_tags() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("tags.json");
        let tag = TagRecord {
            id: "1".into(),
            name: "Highlight".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
        };
        write_tags_at(&path, &[tag.clone()]).unwrap();
        let loaded = read_tags_at(&path).unwrap();
        assert_eq!(loaded, vec![tag]);
    }
}
