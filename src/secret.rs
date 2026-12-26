//! Host-side secrets live in a private env file, never in the console or database.
//! The daemon applies it at startup; systemd also reads it via EnvironmentFile.

use anyhow::{Context, Result, bail, ensure};
use std::{fs, path::Path};

const FILE: &str = "service.env";

fn valid_name(name: &str) -> bool {
    name.starts_with("AMCP_")
        && name.len() > 5
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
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
    let path = home.join(FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path)?;
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=').context("Malformed service.env line")?;
        ensure!(valid_name(name), "Malformed service.env name");
        entries.push((name.to_owned(), unquote(value)?));
    }
    Ok(entries)
}

pub fn set(home: &Path, name: &str, value: &str) -> Result<()> {
    ensure!(valid_name(name), "Use a name like AMCP_TELEGRAM_TOKEN");
    ensure!(!value.is_empty(), "Empty value");
    let mut entries = read(home)?;
    match entries.iter_mut().find(|(n, _)| n == name) {
        Some(entry) => entry.1 = value.to_owned(),
        None => entries.push((name.to_owned(), value.to_owned())),
    }
    let mut text = String::from("# Managed by anywheremcp secret set. Keep this file private.\n");
    for (n, v) in &entries {
        text.push_str(&format!("{n}={}\n", quote(v)));
    }
    let path = home.join(FILE);
    fs::write(&path, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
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
    ensure!(!value.is_empty(), "Empty value");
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
        fs::write(dir.path().join(FILE), "# note\n\nAMCP_A=\"1\"\n").unwrap();
        assert_eq!(
            read(dir.path()).unwrap(),
            vec![("AMCP_A".into(), "1".into())]
        );
    }
}
