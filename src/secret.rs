//! Host-side secrets live in a private env file, never in the console or database.
//! The daemon applies it at startup; systemd also reads it via EnvironmentFile.

use crate::config;
use anyhow::{Context, Result, bail, ensure};
use std::path::Path;

const FILE: &str = "service.env";

fn valid_name(name: &str) -> bool {
    name.starts_with("AMCP_")
        && name.len() > 5
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn valid_value(value: &str) -> bool {
    !value.is_empty() && !value.contains(['\n', '\r', '\0'])
}

fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn unquote(value: &str) -> Result<String> {
    let value = value.trim();
    let Some(inner) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return Ok(value.to_owned());
    };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some(escaped @ ('"' | '\\')) => out.push(escaped),
                _ => bail!("Unsupported escape in service.env"),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

pub fn read(home: &Path) -> Result<Vec<(String, String)>> {
    let Some(text) = config::read_optional_private_file(home, FILE, true)? else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=').context("Malformed service.env line")?;
        ensure!(valid_name(name), "Malformed service.env name");
        let value = unquote(value)?;
        ensure!(valid_value(&value), "Invalid value in service.env");
        entries.push((name.to_owned(), value));
    }
    Ok(entries)
}

fn write_entries(home: &Path, entries: &[(String, String)]) -> Result<()> {
    let mut text = String::from("# Managed by anywheremcp secret set. Keep this file private.\n");
    for (n, v) in entries {
        text.push_str(&format!("{n}={}\n", quote(v)));
    }
    config::write_private_atomic(home, FILE, text.as_bytes())
}

pub fn set_many(home: &Path, updates: &[(String, String)]) -> Result<()> {
    for (name, value) in updates {
        ensure!(valid_name(name), "Use a name like AMCP_TELEGRAM_TOKEN");
        ensure!(
            valid_value(value),
            "Value must be a non-empty single line without NUL bytes"
        );
    }
    let mut entries = read(home)?;
    for (name, value) in updates {
        match entries.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = value.clone(),
            None => entries.push((name.clone(), value.clone())),
        }
    }
    write_entries(home, &entries)
}

pub fn remove_many(home: &Path, names: &[&str]) -> Result<()> {
    for name in names {
        ensure!(valid_name(name), "Use a name like AMCP_TELEGRAM_TOKEN");
    }
    let mut entries = read(home)?;
    entries.retain(|(name, _)| !names.iter().any(|removed| name.as_str() == *removed));
    write_entries(home, &entries)
}

pub fn set(home: &Path, name: &str, value: &str) -> Result<()> {
    set_many(home, &[(name.to_owned(), value.to_owned())])
}

pub fn apply(home: &Path) -> Result<()> {
    for (name, value) in read(home)? {
        // SAFETY: startup runs before any component reads configuration and
        // before workers dispatch; runtime threads are idle at this point.
        unsafe { std::env::set_var(name, value) };
    }
    Ok(())
}

pub fn prompt(name: &str) -> Result<String> {
    ensure!(valid_name(name), "Use a name like AMCP_TELEGRAM_TOKEN");
    eprint!("Value for {name} (input hidden): ");
    let value = read_hidden()?;
    ensure!(
        valid_value(&value),
        "Value must be a non-empty single line without NUL bytes"
    );
    Ok(value)
}

fn plain_line() -> Result<String> {
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::stdin().lock(), &mut line)?;
    Ok(line.trim_end_matches(['\n', '\r']).to_owned())
}

#[cfg(unix)]
fn read_hidden() -> Result<String> {
    use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};
    let Ok(saved) = tcgetattr(std::io::stdin()) else {
        return plain_line();
    };
    let mut quiet = saved.clone();
    quiet.local_modes.remove(LocalModes::ECHO);
    tcsetattr(std::io::stdin(), OptionalActions::Now, &quiet)?;
    let line = plain_line();
    tcsetattr(std::io::stdin(), OptionalActions::Now, &saved)?;
    eprintln!();
    line
}

#[cfg(windows)]
fn read_hidden() -> Result<String> {
    unsafe extern "system" {
        fn GetStdHandle(handle: u32) -> isize;
        fn GetConsoleMode(handle: isize, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: isize, mode: u32) -> i32;
    }
    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;
    // SAFETY: the handle comes from GetStdHandle for this process's stdin and
    // the mode pointer references a local variable for the call's duration.
    unsafe {
        let handle = GetStdHandle(STD_INPUT_HANDLE);
        let mut mode = 0u32;
        if GetConsoleMode(handle, &mut mode) != 0 {
            SetConsoleMode(handle, mode & !ENABLE_ECHO_INPUT);
            let line = plain_line();
            SetConsoleMode(handle, mode);
            eprintln!();
            return line;
        }
    }
    plain_line()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_values_with_spaces_quotes_and_backslashes() {
        let dir = tempfile::tempdir().unwrap();
        let value = "a b\"c\\d";
        set(dir.path(), "AMCP_TEST_VALUE", value).unwrap();
        assert_eq!(
            read(dir.path()).unwrap(),
            vec![("AMCP_TEST_VALUE".into(), value.into())]
        );
        set(dir.path(), "AMCP_TEST_VALUE", "second").unwrap();
        assert_eq!(
            read(dir.path()).unwrap(),
            vec![("AMCP_TEST_VALUE".into(), "second".into())]
        );
        set(dir.path(), "AMCP_OTHER", "x").unwrap();
        assert_eq!(read(dir.path()).unwrap().len(), 2);
    }

    #[test]
    fn rejects_names_outside_the_gateway_namespace() {
        let dir = tempfile::tempdir().unwrap();
        assert!(set(dir.path(), "PATH", "x").is_err());
        assert!(set(dir.path(), "amcp_lower", "x").is_err());
        assert!(set(dir.path(), "AMCP_", "x").is_err());
        assert!(set(dir.path(), "AMCP_OK", "").is_err());
        assert!(!dir.path().join(FILE).exists());
    }

    #[test]
    fn skips_comments_and_blank_lines() {
        let dir = tempfile::tempdir().unwrap();
        config::write_private_atomic(dir.path(), FILE, b"# note\n\nAMCP_A=\"1\"\n").unwrap();
        assert_eq!(
            read(dir.path()).unwrap(),
            vec![("AMCP_A".into(), "1".into())]
        );
    }

    #[test]
    fn rejects_newlines_and_nul_in_values() {
        let dir = tempfile::tempdir().unwrap();
        for bad in ["line1\nAMCP_EVIL=1", "line1\rline2", "has\0nul"] {
            assert!(set(dir.path(), "AMCP_TEST_VALUE", bad).is_err());
        }
        assert!(!dir.path().join(FILE).exists());
        config::write_private_atomic(dir.path(), FILE, b"AMCP_A=\"has\0nul\"\n").unwrap();
        assert!(read(dir.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn writes_private_file_and_rejects_loose_modes_and_symlinks() {
        use std::fs;
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        set(dir.path(), "AMCP_TEST_VALUE", "secret").unwrap();
        let mode = fs::symlink_metadata(dir.path().join(FILE))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![FILE]);

        fs::set_permissions(dir.path().join(FILE), fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read(dir.path()).is_err());

        fs::remove_file(dir.path().join(FILE)).unwrap();
        let outside = dir.path().join("outside.env");
        fs::write(&outside, "AMCP_A=\"1\"\n").unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o644)).unwrap();
        symlink(&outside, dir.path().join(FILE)).unwrap();
        assert!(read(dir.path()).is_err());
        assert!(set(dir.path(), "AMCP_A", "2").is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "AMCP_A=\"1\"\n");
        assert_eq!(
            fs::metadata(&outside).unwrap().permissions().mode() & 0o777,
            0o644
        );
    }
}
