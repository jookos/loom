use anyhow::{Context, Result};
use loom_core::repo;
use std::env;
use std::fs;

pub fn run() -> Result<()> {
    let cwd = env::current_dir()?;
    let r = repo::discover_repo(&cwd)
        .with_context(|| "couldn't find a git repository (run `git init` first?)")?;

    let loom_dir = repo::loom_dir(&r)?;
    let records_dir = repo::records_dir(&r)?;

    fs::create_dir_all(&records_dir)?;

    let config_path = loom_dir.join("config.toml");
    if !config_path.exists() {
        fs::write(
            &config_path,
            format!(
                "# loom config — created by `loom init`\nversion = \"{}\"\n",
                env!("CARGO_PKG_VERSION")
            ),
        )?;
    }

    println!("Initialized loom at {}", loom_dir.display());
    println!("Tip: commit .loom/ to share reasoning with collaborators.");
    Ok(())
}
