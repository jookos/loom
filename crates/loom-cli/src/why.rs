use anyhow::{Context, Result};
use loom_core::{
    JsonStore,
    record::{Confidence, Record, RecordKind},
    repo,
};
use std::env;
use std::path::Path;

pub fn run(target: &str) -> Result<()> {
    let (file, line) = parse_target(target)?;
    let cwd = env::current_dir()?;
    let r = repo::discover_repo(&cwd)?;
    let workdir = repo::repo_root(&r)?.to_path_buf();

    let abs = cwd
        .join(file)
        .canonicalize()
        .with_context(|| format!("file not found: {file}"))?;
    let workdir_canon = workdir.canonicalize().unwrap_or(workdir.clone());
    let rel = abs
        .strip_prefix(&workdir_canon)
        .with_context(|| format!("{file} is outside the repository"))?
        .to_path_buf();

    let store = JsonStore::new(repo::records_dir(&r)?);
    let matches = store.query(&rel, line)?;

    if matches.is_empty() {
        println!("No reasoning recorded for {}:{line}", rel.display());
        return Ok(());
    }

    let current_sha = current_blob_sha(&abs);

    for record in matches {
        print_record(&record, current_sha.as_deref());
    }

    Ok(())
}

fn parse_target(target: &str) -> Result<(&str, u32)> {
    let (file, line_str) = target
        .rsplit_once(':')
        .with_context(|| format!("target must be FILE:LINE, got '{target}'"))?;
    let line: u32 = line_str
        .parse()
        .with_context(|| format!("invalid line number '{line_str}'"))?;
    Ok((file, line))
}

fn current_blob_sha(abs_path: &Path) -> Option<String> {
    let content = std::fs::read(abs_path).ok()?;
    git2::Oid::hash_object(git2::ObjectType::Blob, &content)
        .ok()
        .map(|o| o.to_string())
}

fn print_record(record: &Record, current_sha: Option<&str>) {
    let stale = current_sha != Some(record.blob_sha.as_str());
    let stale_tag = if stale { " [stale]" } else { "" };

    println!();
    println!(
        "{} · {} confidence · {} · {}{}",
        kind_label(&record.kind),
        confidence_label(&record.confidence),
        record.author,
        record.created_at.format("%Y-%m-%d"),
        stale_tag,
    );
    println!("  {}:{}-{}", record.path.display(), record.line_start, record.line_end);
    println!();
    println!("  {}", record.text);
    if let Some(a) = &record.assumption {
        println!();
        println!("  assumption: {a}");
    }
}

fn kind_label(k: &RecordKind) -> &'static str {
    match k {
        RecordKind::Decision => "Decision",
        RecordKind::Assumption => "Assumption",
        RecordKind::AlternativeRejected => "Rejected alternative",
    }
}

fn confidence_label(c: &Confidence) -> &'static str {
    match c {
        Confidence::High => "high",
        Confidence::Medium => "medium",
        Confidence::Low => "low",
        Confidence::Guessing => "guessing",
    }
}
