use crate::record::Record;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json in {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("json: {0}")]
    JsonOther(#[from] serde_json::Error),
}

pub struct JsonStore {
    records_dir: PathBuf,
}

impl JsonStore {
    pub fn new(records_dir: impl Into<PathBuf>) -> Self {
        Self { records_dir: records_dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.records_dir
    }

    pub fn ensure_dir(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.records_dir)?;
        Ok(())
    }

    pub fn write(&self, record: &Record) -> Result<PathBuf, StoreError> {
        self.ensure_dir()?;
        let path = self.records_dir.join(format!("{}.json", record.id));
        let json = serde_json::to_string_pretty(record)?;
        fs::write(&path, json)?;
        Ok(path)
    }

    pub fn list(&self) -> Result<Vec<Record>, StoreError> {
        if !self.records_dir.exists() {
            return Ok(Vec::new());
        }
        let mut records = Vec::new();
        for entry in fs::read_dir(&self.records_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let content = fs::read_to_string(&path)?;
            let record: Record = serde_json::from_str(&content).map_err(|e| StoreError::Json {
                path: path.clone(),
                source: e,
            })?;
            records.push(record);
        }
        records.sort_by_key(|r| r.id);
        Ok(records)
    }

    pub fn query<P: AsRef<Path>>(&self, path: P, line: u32) -> Result<Vec<Record>, StoreError> {
        let path = path.as_ref();
        Ok(self
            .list()?
            .into_iter()
            .filter(|r| r.path == path && r.line_start <= line && line <= r.line_end)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Confidence, Record, RecordKind};
    use chrono::Utc;
    use tempfile::TempDir;
    use ulid::Ulid;

    fn make_record(path: &str, lines: (u32, u32)) -> Record {
        Record {
            id: Ulid::new(),
            path: PathBuf::from(path),
            line_start: lines.0,
            line_end: lines.1,
            blob_sha: "deadbeef".into(),
            kind: RecordKind::Decision,
            text: "why".into(),
            assumption: None,
            confidence: Confidence::High,
            author: "tester".into(),
            created_at: Utc::now(),
        }
    }

    #[test]
    fn write_then_list_round_trips() {
        let dir = TempDir::new().unwrap();
        let store = JsonStore::new(dir.path());
        store.write(&make_record("a.rs", (1, 5))).unwrap();
        store.write(&make_record("b.rs", (10, 20))).unwrap();

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().any(|r| r.path == PathBuf::from("a.rs")));
        assert!(listed.iter().any(|r| r.path == PathBuf::from("b.rs")));
    }

    #[test]
    fn list_on_missing_dir_returns_empty() {
        let dir = TempDir::new().unwrap();
        let store = JsonStore::new(dir.path().join("does-not-exist"));
        assert_eq!(store.list().unwrap(), Vec::<Record>::new());
    }

    #[test]
    fn query_filters_by_path_and_line() {
        let dir = TempDir::new().unwrap();
        let store = JsonStore::new(dir.path());
        store.write(&make_record("a.rs", (1, 5))).unwrap();
        store.write(&make_record("a.rs", (10, 20))).unwrap();
        store.write(&make_record("b.rs", (1, 100))).unwrap();

        assert_eq!(store.query("a.rs", 3).unwrap().len(), 1);
        assert_eq!(store.query("a.rs", 15).unwrap().len(), 1);
        assert_eq!(store.query("a.rs", 7).unwrap().len(), 0);
        assert_eq!(store.query("b.rs", 50).unwrap().len(), 1);
        assert_eq!(store.query("missing.rs", 1).unwrap().len(), 0);
    }

    #[test]
    fn ignores_non_json_files() {
        let dir = TempDir::new().unwrap();
        let store = JsonStore::new(dir.path());
        store.ensure_dir().unwrap();
        fs::write(dir.path().join("readme.md"), "ignore me").unwrap();
        store.write(&make_record("x.rs", (1, 1))).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
    }

    #[test]
    fn list_is_sorted_by_ulid() {
        let dir = TempDir::new().unwrap();
        let store = JsonStore::new(dir.path());
        let mut written: Vec<_> = (0..5).map(|_| {
            let r = make_record("x.rs", (1, 1));
            store.write(&r).unwrap();
            r.id
        }).collect();
        written.sort();
        let listed_ids: Vec<_> = store.list().unwrap().into_iter().map(|r| r.id).collect();
        assert_eq!(listed_ids, written);
    }
}
