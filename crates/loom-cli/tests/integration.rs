use assert_cmd::Command;
use std::path::Path;
use std::process::Command as StdCommand;
use tempfile::TempDir;

fn init_git_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let status = StdCommand::new("git")
        .args(["init", "-q"])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(status.success(), "git init failed");
    configure_git_identity(dir.path());
    dir
}

fn configure_git_identity(path: &Path) {
    for (k, v) in [("user.email", "test@example.com"), ("user.name", "Tester")] {
        let s = StdCommand::new("git")
            .args(["config", k, v])
            .current_dir(path)
            .status()
            .unwrap();
        assert!(s.success());
    }
}

fn run_loom(dir: &Path, args: &[&str]) {
    Command::cargo_bin("loom")
        .unwrap()
        .args(args)
        .current_dir(dir)
        .assert()
        .success();
}

fn git(dir: &Path, args: &[&str]) {
    let s = StdCommand::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(s.success(), "git {args:?} failed");
}

fn list_records(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir.join(".loom/records"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect()
}

#[test]
fn init_creates_loom_directory_structure() {
    let dir = init_git_repo();
    Command::cargo_bin("loom")
        .unwrap()
        .arg("init")
        .current_dir(dir.path())
        .assert()
        .success();

    assert!(dir.path().join(".loom").is_dir());
    assert!(dir.path().join(".loom/records").is_dir());
    assert!(dir.path().join(".loom/config.toml").is_file());
}

#[test]
fn init_outside_repo_errors() {
    let dir = TempDir::new().unwrap();
    Command::cargo_bin("loom")
        .unwrap()
        .arg("init")
        .current_dir(dir.path())
        .assert()
        .failure();
}

#[test]
fn init_is_idempotent() {
    let dir = init_git_repo();
    let bin = || {
        let mut c = Command::cargo_bin("loom").unwrap();
        c.arg("init").current_dir(dir.path());
        c
    };
    bin().assert().success();
    bin().assert().success();
    assert!(dir.path().join(".loom/config.toml").is_file());
}

#[test]
fn commit_with_nothing_staged_succeeds_quietly() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);

    Command::cargo_bin("loom")
        .unwrap()
        .arg("commit")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicates::str::contains("Nothing staged"));
}

#[test]
fn commit_captures_and_stages_record_when_user_says_yes() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);

    std::fs::write(dir.path().join("lib.rs"), "fn main() {}\nfn other() {}\n").unwrap();
    git(dir.path(), &["add", "lib.rs"]);

    Command::cargo_bin("loom")
        .unwrap()
        .arg("commit")
        .current_dir(dir.path())
        .write_stdin("y\nbecause it's the entry point\n\nhigh\n")
        .assert()
        .success();

    let records = list_records(dir.path());
    assert_eq!(records.len(), 1, "expected exactly one record");

    let content = std::fs::read_to_string(&records[0]).unwrap();
    assert!(content.contains("entry point"));
    assert!(content.contains("\"high\""));
    assert!(content.contains("\"line_end\": 2"));

    let staged = StdCommand::new("git")
        .args(["diff", "--cached", "--name-only"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let staged_files = String::from_utf8(staged.stdout).unwrap();
    assert!(
        staged_files.contains(".loom/records/"),
        "record not staged: {staged_files}"
    );
}

#[test]
fn commit_with_skip_writes_no_records() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);

    std::fs::write(dir.path().join("x.rs"), "x\n").unwrap();
    git(dir.path(), &["add", "x.rs"]);

    Command::cargo_bin("loom")
        .unwrap()
        .arg("commit")
        .current_dir(dir.path())
        .write_stdin("n\n")
        .assert()
        .success();

    assert_eq!(list_records(dir.path()).len(), 0);
}

#[test]
fn why_returns_captured_reasoning() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);
    std::fs::write(dir.path().join("lib.rs"), "fn main() {}\n").unwrap();
    git(dir.path(), &["add", "lib.rs"]);

    Command::cargo_bin("loom")
        .unwrap()
        .arg("commit")
        .current_dir(dir.path())
        .write_stdin("y\nbecause it is the entry point\n\nhigh\n")
        .assert()
        .success();

    Command::cargo_bin("loom")
        .unwrap()
        .args(["why", "lib.rs:1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicates::str::contains("entry point"))
        .stdout(predicates::str::contains("Decision"));
}

#[test]
fn why_marks_record_stale_after_edit() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);
    std::fs::write(dir.path().join("lib.rs"), "fn main() {}\n").unwrap();
    git(dir.path(), &["add", "lib.rs"]);
    Command::cargo_bin("loom")
        .unwrap()
        .arg("commit")
        .current_dir(dir.path())
        .write_stdin("y\nbecause\n\nhigh\n")
        .assert()
        .success();

    std::fs::write(dir.path().join("lib.rs"), "fn main() { let x = 1; }\n").unwrap();

    Command::cargo_bin("loom")
        .unwrap()
        .args(["why", "lib.rs:1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicates::str::contains("[stale]"));
}

#[test]
fn why_with_no_match_says_so() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);
    std::fs::write(dir.path().join("lib.rs"), "x\n").unwrap();

    Command::cargo_bin("loom")
        .unwrap()
        .args(["why", "lib.rs:1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicates::str::contains("No reasoning"));
}

#[test]
fn why_rejects_malformed_target() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);

    Command::cargo_bin("loom")
        .unwrap()
        .args(["why", "no-colon"])
        .current_dir(dir.path())
        .assert()
        .failure();
}

#[test]
fn commit_prompts_per_hunk_and_captures_partial_line_range() {
    let dir = init_git_repo();
    run_loom(dir.path(), &["init"]);

    let initial: String = (1..=20).map(|i| format!("line {i}\n")).collect();
    std::fs::write(dir.path().join("big.txt"), &initial).unwrap();
    git(dir.path(), &["add", "big.txt", ".loom"]);
    git(dir.path(), &["commit", "-q", "-m", "initial"]);

    let modified = initial
        .replace("line 2\n", "line 2 EDITED\n")
        .replace("line 15\n", "line 15 EDITED\n");
    std::fs::write(dir.path().join("big.txt"), modified).unwrap();
    git(dir.path(), &["add", "big.txt"]);

    Command::cargo_bin("loom")
        .unwrap()
        .arg("commit")
        .current_dir(dir.path())
        .write_stdin("y\nfirst region\n\nhigh\nn\n")
        .assert()
        .success();

    let records = list_records(dir.path());
    assert_eq!(records.len(), 1, "expected one captured hunk");

    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&records[0]).unwrap()).unwrap();
    assert_eq!(v["text"], "first region");
    let line_end = v["line_end"].as_u64().unwrap();
    assert!(
        line_end < 20,
        "first hunk should not span the whole file; got line_end={line_end}"
    );
}
