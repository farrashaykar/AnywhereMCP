//! Report counts without sharing workspace names or file contents.
use serde_json::json;
use std::{fs, io};

fn main() -> io::Result<()> {
    let mut files = 0;
    let mut folders = 0;
    for item in fs::read_dir(".")? {
        let item = item?;
        if item.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = item.file_type()?;
        files += u64::from(kind.is_file());
        folders += u64::from(kind.is_dir());
    }
    anywheremcp_job::emit(&json!({"files":files,"folders":folders}))
}
