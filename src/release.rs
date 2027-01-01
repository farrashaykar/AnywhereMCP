//! Compiled release notes and build identity for the console update section.
use serde_json::{Value, json};

fn latest_notes(changelog: &str) -> Vec<String> {
    let mut in_section = false;
    let mut notes: Vec<String> = Vec::new();
    for line in changelog.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            if in_section {
                break;
            }
            if title.trim() == "Unreleased" {
                in_section = true;
            }
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some(item) = line.strip_prefix("- ") {
            let item = item.trim();
            if !item.is_empty() {
                notes.push(item.to_owned());
            }
        } else if line.starts_with("  ")
            && !line.trim().is_empty()
            && let Some(last) = notes.last_mut()
        {
            last.push(' ');
            last.push_str(line.trim());
        }
    }
    notes
        .into_iter()
        .map(|note| note.replace("**", "").replace('`', ""))
        .collect()
}

pub fn info() -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "commit": option_env!("GITHUB_SHA").unwrap_or("local"),
        "notes": latest_notes(include_str!("../CHANGELOG.md")),
        "update_check": {
            "status": "not_configured",
            "available": null,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_unreleased_notes_and_joins_continuations() {
        let notes = latest_notes(
            "## Unreleased\n\n- First change\n  continued here\n- Second change\n\n## 1.0\n\n- Old\n",
        );
        assert_eq!(notes, vec!["First change continued here", "Second change"]);
    }
}
