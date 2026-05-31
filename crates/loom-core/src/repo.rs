use git2::Repository;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("not inside a git repository (searched from {0})")]
    NotInRepo(PathBuf),
    #[error("git error: {0}")]
    Git(#[from] git2::Error),
    #[error("repository has no working directory (bare repos unsupported in v0.0.1)")]
    Bare,
}

pub fn discover_repo(start: &Path) -> Result<Repository, RepoError> {
    Repository::discover(start).map_err(|e| {
        if e.code() == git2::ErrorCode::NotFound {
            RepoError::NotInRepo(start.to_path_buf())
        } else {
            RepoError::Git(e)
        }
    })
}

pub fn repo_root(repo: &Repository) -> Result<&Path, RepoError> {
    repo.workdir().ok_or(RepoError::Bare)
}

pub fn loom_dir(repo: &Repository) -> Result<PathBuf, RepoError> {
    Ok(repo_root(repo)?.join(".loom"))
}

pub fn records_dir(repo: &Repository) -> Result<PathBuf, RepoError> {
    Ok(loom_dir(repo)?.join("records"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn init_repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        Repository::init(dir.path()).unwrap();
        dir
    }

    fn canon(p: &Path) -> PathBuf {
        p.canonicalize().unwrap()
    }

    #[test]
    fn discovers_repo_from_root() {
        let dir = init_repo();
        let repo = discover_repo(dir.path()).unwrap();
        assert_eq!(canon(repo.workdir().unwrap()), canon(dir.path()));
    }

    #[test]
    fn discovers_repo_from_nested_subdir() {
        let dir = init_repo();
        let nested = dir.path().join("a/b/c");
        std::fs::create_dir_all(&nested).unwrap();
        let repo = discover_repo(&nested).unwrap();
        assert_eq!(canon(repo.workdir().unwrap()), canon(dir.path()));
    }

    #[test]
    fn errors_outside_repo() {
        let dir = TempDir::new().unwrap();
        let result = discover_repo(dir.path());
        assert!(matches!(result, Err(RepoError::NotInRepo(_))));
    }

    #[test]
    fn loom_dir_resolves_under_workdir() {
        let dir = init_repo();
        let repo = discover_repo(dir.path()).unwrap();
        let workdir = repo.workdir().unwrap().to_path_buf();
        assert_eq!(loom_dir(&repo).unwrap(), workdir.join(".loom"));
        assert_eq!(records_dir(&repo).unwrap(), workdir.join(".loom").join("records"));
    }
}
