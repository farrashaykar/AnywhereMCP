//! Paths are relative to a directory capability. The private-path filter is
//! additional hygiene, not a substitute for selecting a non-sensitive checkout.
use crate::config::{digest, secret};
use anyhow::{Result, ensure};
use cap_std::fs::{Dir, File};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 128 * 1024;

fn permitted(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    !n.is_empty()
        && !n.starts_with('.')
        && !n.ends_with([' ', '.'])
        && !n.contains([':', '\\', '/', '~'])
        && !n.chars().any(char::is_control)
        && !matches!(
            n.as_str(),
            "node_modules"
                | "target"
                | "vendor"
                | "id_rsa"
                | "id_ed25519"
                | "credentials"
                | "secrets"
        )
        && ![".key", ".pem", ".p12", ".db", ".sqlite", ".env", ".pfx"]
            .iter()
            .any(|ext| n.ends_with(ext))
        && !["secret", "credential", "password"]
            .iter()
            .any(|word| n.contains(word))
        && !matches!(
            n.split('.').next().unwrap_or(""),
            "con" | "prn" | "aux" | "nul"
        )
        && !((n.starts_with("com") || n.starts_with("lpt"))
            && n.as_bytes().get(3).is_some_and(u8::is_ascii_digit))
}

pub fn valid_relative_path(path: &str) -> bool {
    path.len() <= 512 && path.split('/').all(permitted)
}

fn checked(root: &Dir, path: &str, creating: bool) -> Result<PathBuf> {
    ensure!(valid_relative_path(path), "Invalid workspace path");
    let mut full = PathBuf::new();
    for part in path.split('/') {
        full.push(part);
        match root.symlink_metadata(&full) {
            Ok(meta) => ensure!(
                meta.is_dir() || meta.is_file(),
                "Only regular files and directories are available"
            ),
            Err(e)
                if creating
                    && full == Path::new(path)
                    && e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => anyhow::bail!("Path unavailable"),
        }
    }
    Ok(full)
}

fn read(file: File) -> Result<String> {
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_BYTES,
        "Expected a text file up to 128 KiB"
    );
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        ensure!(meta.nlink() == 1, "Hard links are not supported");
    }
    let mut text = String::new();
    file.take(MAX_BYTES + 1).read_to_string(&mut text)?;
    ensure!(
        text.len() <= MAX_BYTES as usize && !text.contains('\0'),
        "Expected a text file up to 128 KiB"
    );
    Ok(text)
}

pub fn remove_created(root: &Dir, path: &str, hash: &str) -> Result<()> {
    let target = checked(root, path, false)?;
    ensure!(
        digest(read(root.open(&target)?)?) == hash,
        "File changed. Refusing to remove it"
    );
    root.remove_file(target)?;
    Ok(())
}

pub fn run(root: &Dir, tool: &str, args: &Value) -> Result<Value> {
    let path = args["path"].as_str().unwrap_or("");
    if tool == "list_files" {
        let dir = if path.is_empty() {
            root.try_clone()?
        } else {
            root.open_dir(checked(root, path, false)?)?
        };
        let mut entries = Vec::new();
        for entry in dir.entries()? {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let typ = entry.file_type()?;
            if permitted(&name) && (typ.is_dir() || typ.is_file()) {
                entries.push(if typ.is_dir() {
                    format!("{name}/")
                } else {
                    name
                });
                if entries.len() > 500 {
                    break;
                }
            }
        }
        entries.sort();
        let truncated = entries.len() > 500;
        entries.truncate(500);
        return Ok(json!({"entries":entries,"truncated":truncated}));
    }
    let target = checked(root, path, tool == "write_file")?;
    if tool == "read_file" {
        let text = read(root.open(target)?)?;
        return Ok(json!({"content":text,"sha256":digest(&text)}));
    }
    ensure!(tool == "write_file", "Unknown tool");
    let body = args["content"].as_str().unwrap_or("");
    ensure!(
        body.len() <= MAX_BYTES as usize && !body.contains('\0'),
        "Invalid text"
    );
    let expected = args["expected_sha256"].as_str().unwrap_or("");
    let parent = root.open_dir(
        target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let name = target.file_name().unwrap();
    let tmp = format!(".amcp-{}", secret());
    let mut writer = cap_std::fs::OpenOptions::new();
    writer.write(true).create_new(true);
    let mut file = parent.open_with(&tmp, &writer)?;
    let result = (|| -> Result<()> {
        file.write_all(body.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if expected == "new" {
            // Link only if the destination is still absent.
            parent.hard_link(&tmp, &parent, name)?;
            parent.remove_file(&tmp)?;
        } else {
            let original = parent.open(name)?;
            let permissions = original.metadata()?.permissions();
            ensure!(
                digest(read(original)?) == expected,
                "File changed. Read the latest revision first"
            );
            parent.set_permissions(&tmp, permissions)?;
            parent.rename(&tmp, &parent, name)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = parent.remove_file(&tmp);
    }
    result?;
    Ok(json!({"path":path,"sha256":digest(body),"bytes":body.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_special_and_parent_paths() {
        let d = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(d.path(), cap_std::ambient_authority()).unwrap();
        for path in [
            "../x",
            "/etc/hosts",
            "a//b",
            ".git/config",
            "a:b",
            "NUL",
            "file.pem",
            "dir\\file",
            "a/../b",
            ".env",
            "com1.txt",
        ] {
            assert!(checked(&root, path, true).is_err(), "{path}");
        }
    }
    #[test]
    fn create_then_require_revision() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = Dir::open_ambient_dir(d.path(), cap_std::ambient_authority())?;
        let mut args = json!({"path":"app.rs","content":"one","expected_sha256":"new"});
        let first = run(&root, "write_file", &args)?;
        assert!(run(&root, "write_file", &args).is_err());
        args["expected_sha256"] = first["sha256"].clone();
        args["content"] = json!("two");
        run(&root, "write_file", &args)?;
        assert!(run(&root, "write_file", &args).is_err());
        assert_eq!(run(&root, "read_file", &args)?["content"], "two");
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn reject_links() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = Dir::open_ambient_dir(d.path(), cap_std::ambient_authority())?;
        root.write("file", "hello")?;
        root.hard_link("file", &root, "link")?;
        root.symlink("file", "alias")?;
        for name in ["link", "alias"] {
            assert!(run(&root, "read_file", &json!({"path":name})).is_err());
        }
        Ok(())
    }
}
