//! Read-only project directory scanning and `.jl` script file I/O.
//!
//! Opening a project never executes project code or mutates `Project.toml`/`Manifest.toml`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const MAX_SCAN_DEPTH: usize = 3;

/// Read-only snapshot of an opened project directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectView {
    /// Root directory of the opened project, if any.
    pub root: Option<PathBuf>,
    /// Whether `Project.toml` was detected at the project root.
    pub has_project_toml: bool,
    /// Whether `Manifest.toml` was detected at the project root.
    pub has_manifest_toml: bool,
    /// Relative paths to discovered `.jl` source files, sorted lexicographically.
    pub julia_files: Vec<PathBuf>,
}

impl ProjectView {
    /// Scan `dir` without executing any code or modifying project files.
    ///
    /// # Errors
    ///
    /// Returns [`io::Error`] if `dir` does not exist, is not a directory, or cannot be read.
    pub fn scan(dir: &Path) -> io::Result<Self> {
        if !dir.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("project directory not found: {}", dir.display()),
            ));
        }

        let has_project_toml = dir.join("Project.toml").is_file();
        let has_manifest_toml = dir.join("Manifest.toml").is_file();
        let mut julia_files = Vec::new();
        collect_julia_files(dir, dir, 0, &mut julia_files)?;
        julia_files.sort();

        Ok(Self {
            root: Some(dir.to_path_buf()),
            has_project_toml,
            has_manifest_toml,
            julia_files,
        })
    }

    /// Read a UTF-8 script located at `rel_path` inside the opened project root.
    ///
    /// # Errors
    ///
    /// Returns [`io::Error`] if no project is open or the file cannot be read.
    pub fn read_script(&self, rel_path: &Path) -> io::Result<String> {
        let full = self.resolve_path(rel_path)?;
        fs::read_to_string(full)
    }

    /// Save UTF-8 `content` to `rel_path` inside the opened project root.
    ///
    /// # Errors
    ///
    /// Returns [`io::Error`] if no project is open or the file cannot be written.
    pub fn save_script(&self, rel_path: &Path, content: &str) -> io::Result<()> {
        let full = self.resolve_path(rel_path)?;
        fs::write(full, content)
    }

    fn resolve_path(&self, rel_path: &Path) -> io::Result<PathBuf> {
        if rel_path.is_absolute() {
            return Ok(rel_path.to_path_buf());
        }
        let root = self.root.as_ref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "no project directory is open")
        })?;
        Ok(root.join(rel_path))
    }
}

fn collect_julia_files(
    root: &Path,
    current: &Path,
    depth: usize,
    out: &mut Vec<PathBuf>,
) -> io::Result<()> {
    if depth > MAX_SCAN_DEPTH {
        return Ok(());
    }
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            collect_julia_files(root, &path, depth + 1, out)?;
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jl"))
        {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push(rel);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scires_egui_project_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn scans_julia_files_and_roundtrips_save_without_mutating_project_files() {
        let dir = unique_temp_dir("scan");
        let src_dir = dir.join("src");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(dir.join("Project.toml"), "name = \"Demo\"\n").unwrap();
        fs::write(dir.join("main.jl"), "x = 1\n").unwrap();
        fs::write(src_dir.join("helper.jl"), "y = 2\n").unwrap();
        fs::write(dir.join("notes.txt"), "ignored\n").unwrap();

        let view = ProjectView::scan(&dir).unwrap();
        assert!(view.has_project_toml);
        assert!(!view.has_manifest_toml);
        assert_eq!(
            view.julia_files,
            vec![PathBuf::from("main.jl"), PathBuf::from("src/helper.jl")]
        );

        let original = view.read_script(Path::new("main.jl")).unwrap();
        assert_eq!(original, "x = 1\n");

        view.save_script(Path::new("main.jl"), "x = 42\n").unwrap();
        assert_eq!(view.read_script(Path::new("main.jl")).unwrap(), "x = 42\n");
        assert_eq!(
            fs::read_to_string(dir.join("Project.toml")).unwrap(),
            "name = \"Demo\"\n"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
