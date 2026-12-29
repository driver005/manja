use std::fs;
use std::path::{Path, PathBuf};

pub(super) struct Audit;

impl Audit {
    pub(super) fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("canonical workspace root")
    }

    pub(super) fn rust_files(root: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        if !root.is_dir() {
            return files;
        }
        let mut stack = vec![root.to_path_buf()];
        while let Some(directory) = stack.pop() {
            for entry in fs::read_dir(&directory).expect("read directory") {
                let entry = entry.expect("read directory entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                    files.push(path);
                }
            }
        }
        files.sort();
        files
    }

    pub(super) fn directories(root: &Path) -> Vec<PathBuf> {
        let mut directories = Vec::new();
        if !root.is_dir() {
            return directories;
        }
        let mut stack = vec![root.to_path_buf()];
        while let Some(directory) = stack.pop() {
            for entry in fs::read_dir(&directory).expect("read directory") {
                let entry = entry.expect("read directory entry");
                let path = entry.path();
                if path.is_dir() {
                    directories.push(path.clone());
                    stack.push(path);
                }
            }
        }
        directories.sort();
        directories
    }
}
