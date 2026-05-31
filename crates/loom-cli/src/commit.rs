use anyhow::{Context, Result};
use chrono::Utc;
use git2::{Delta, Patch};
use loom_core::{
    JsonStore,
    record::{Confidence, Record, RecordKind},
    repo,
};
use std::env;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use ulid::Ulid;

struct Hunk {
    path: PathBuf,
    new_start: u32,
    new_lines: u32,
    preview: String,
}

pub fn run() -> Result<()> {
    let cwd = env::current_dir()?;
    let r = repo::discover_repo(&cwd)?;
    let workdir = repo::repo_root(&r)?.to_path_buf();

    let hunks = collect_staged_hunks(&r)?;
    if hunks.is_empty() {
        println!("Nothing staged to capture reasoning for.");
        println!("Stage some changes with `git add` first.");
        return Ok(());
    }

    let store = JsonStore::new(repo::records_dir(&r)?);
    let author = git_author(&r);
    let stdin = io::stdin();
    let mut stdin = stdin.lock();

    let mut index = r.index()?;
    let mut record_paths: Vec<PathBuf> = Vec::new();

    for h in hunks {
        let line_end = h.new_start + h.new_lines.saturating_sub(1).max(0);
        println!();
        println!(
            "─── {} (lines {}-{}) ───",
            h.path.display(),
            h.new_start,
            line_end
        );
        print_preview(&h.preview, 12);

        if !ask_yes_no(&mut stdin, "capture reasoning?", false)? {
            continue;
        }

        let text = ask_required(&mut stdin, "why this shape?")?;
        let assumption_raw = ask_line(&mut stdin, "assumption (blank to skip)")?;
        let assumption = if assumption_raw.trim().is_empty() {
            None
        } else {
            Some(assumption_raw)
        };
        let confidence = ask_confidence(&mut stdin)?;

        let blob_sha = staged_blob_sha(&index, &h.path)?;
        let record = Record {
            id: Ulid::new(),
            path: h.path.clone(),
            line_start: h.new_start.max(1),
            line_end: line_end.max(h.new_start.max(1)),
            blob_sha,
            kind: RecordKind::Decision,
            text,
            assumption,
            confidence,
            author: author.clone(),
            created_at: Utc::now(),
        };

        record_paths.push(store.write(&record)?);
    }

    if record_paths.is_empty() {
        println!();
        println!("No reasoning captured.");
        return Ok(());
    }

    for p in &record_paths {
        let rel = p.strip_prefix(&workdir).unwrap_or(p);
        index.add_path(rel)?;
    }
    index.write()?;

    println!();
    println!(
        "Captured {} record(s) and staged them under .loom/records/.",
        record_paths.len()
    );
    println!("Now run: git commit");
    Ok(())
}

fn collect_staged_hunks(r: &git2::Repository) -> Result<Vec<Hunk>> {
    let index = r.index()?;
    let head_tree = r.head().ok().and_then(|h| h.peel_to_tree().ok());
    let diff = r.diff_tree_to_index(head_tree.as_ref(), Some(&index), None)?;

    let mut hunks: Vec<Hunk> = Vec::new();
    let num_deltas = diff.deltas().len();

    for idx in 0..num_deltas {
        let delta = match diff.get_delta(idx) {
            Some(d) => d,
            None => continue,
        };
        if !matches!(
            delta.status(),
            Delta::Added | Delta::Modified | Delta::Renamed
        ) {
            continue;
        }
        let path = match delta.new_file().path() {
            Some(p) => p.to_path_buf(),
            None => continue,
        };
        if path.starts_with(".loom") {
            continue;
        }

        let patch = match Patch::from_diff(&diff, idx)? {
            Some(p) => p,
            None => continue,
        };

        for hunk_idx in 0..patch.num_hunks() {
            let (hunk, num_lines) = patch.hunk(hunk_idx)?;
            if hunk.new_lines() == 0 {
                continue;
            }
            let mut preview = String::new();
            for line_idx in 0..num_lines {
                let line = patch.line_in_hunk(hunk_idx, line_idx)?;
                let origin = line.origin();
                if matches!(origin, '+' | '-' | ' ') {
                    preview.push(origin);
                    preview.push_str(std::str::from_utf8(line.content()).unwrap_or(""));
                }
            }
            hunks.push(Hunk {
                path: path.clone(),
                new_start: hunk.new_start(),
                new_lines: hunk.new_lines(),
                preview,
            });
        }
    }

    Ok(hunks)
}

fn print_preview(preview: &str, max_lines: usize) {
    let lines: Vec<&str> = preview.lines().collect();
    for line in lines.iter().take(max_lines) {
        println!("  {line}");
    }
    if lines.len() > max_lines {
        println!("  … ({} more lines)", lines.len() - max_lines);
    }
}

fn ask_line<R: BufRead>(stdin: &mut R, prompt: &str) -> Result<String> {
    print!("{prompt}: ");
    io::stdout().flush()?;
    let mut buf = String::new();
    stdin.read_line(&mut buf)?;
    Ok(buf.trim_end_matches('\n').trim_end_matches('\r').to_string())
}

fn ask_required<R: BufRead>(stdin: &mut R, prompt: &str) -> Result<String> {
    loop {
        let s = ask_line(stdin, prompt)?;
        if !s.trim().is_empty() {
            return Ok(s);
        }
        println!("  (required — please enter a value)");
    }
}

fn ask_yes_no<R: BufRead>(stdin: &mut R, prompt: &str, default: bool) -> Result<bool> {
    let hint = if default { "[Y/n]" } else { "[y/N]" };
    let line = ask_line(stdin, &format!("{prompt} {hint}"))?;
    match line.trim().to_lowercase().as_str() {
        "" => Ok(default),
        "y" | "yes" => Ok(true),
        "n" | "no" => Ok(false),
        _ => Ok(default),
    }
}

fn ask_confidence<R: BufRead>(stdin: &mut R) -> Result<Confidence> {
    loop {
        let line = ask_line(stdin, "confidence [high/medium/low/guessing, default medium]")?;
        match line.trim().to_lowercase().as_str() {
            "" | "m" | "medium" => return Ok(Confidence::Medium),
            "h" | "high" => return Ok(Confidence::High),
            "l" | "low" => return Ok(Confidence::Low),
            "g" | "guessing" => return Ok(Confidence::Guessing),
            other => println!("  (unknown level '{other}' — try high/medium/low/guessing)"),
        }
    }
}

fn git_author(r: &git2::Repository) -> String {
    r.config()
        .ok()
        .and_then(|c| c.get_string("user.name").ok())
        .unwrap_or_else(|| "unknown".to_string())
}

fn staged_blob_sha(index: &git2::Index, path: &Path) -> Result<String> {
    let entry = index
        .get_path(path, 0)
        .with_context(|| format!("no staged entry for {}", path.display()))?;
    Ok(entry.id.to_string())
}
