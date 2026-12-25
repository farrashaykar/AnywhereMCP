use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    Allow,
    Ask,
    Deny,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub rules: BTreeMap<String, Rule>,
    pub lease_minutes: u32,
    pub no_lease: bool,
    pub readonly: bool,
    pub approval_minutes: u32,
    pub paused: bool,
}
impl Default for Policy {
    fn default() -> Self {
        use Rule::*;
        let rules = [
            ("list_files", Allow),
            ("read_file", Ask),
            ("write_file", Ask),
            ("memory_search", Ask),
            ("memory_save", Ask),
            ("handoff_read", Ask),
            ("handoff_create", Ask),
            ("git_status", Ask),
            ("git_diff", Ask),
            ("run_task", Deny),
            ("browser_snapshot", Deny),
            ("connector_call", Deny),
            ("desktop", Deny),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v))
        .collect();
        Self {
            rules,
            lease_minutes: 60,
            no_lease: false,
            readonly: true,
            approval_minutes: 5,
            paused: false,
        }
    }
}
impl Policy {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=1440).contains(&self.lease_minutes),
            "Lease must be 1 to 1440 minutes"
        );
        ensure!(
            (1..=60).contains(&self.approval_minutes),
            "Approval must be 1 to 60 minutes"
        );
        ensure!(
            self.rules.keys().eq(Self::default().rules.keys()),
            "Invalid or missing tool rule"
        );
        Ok(())
    }

    pub fn resolve(&self, tool: &str, read_only: bool) -> Rule {
        if self.paused
            || (read_only
                && !matches!(
                    tool,
                    "read_file"
                        | "list_files"
                        | "memory_search"
                        | "handoff_read"
                        | "git_status"
                        | "git_diff"
                ))
        {
            return Rule::Deny;
        }
        self.rules.get(tool).copied().unwrap_or(Rule::Deny)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_implicit_grants() {
        let mut p = Policy::default();
        assert_eq!(p.resolve("unknown", false), Rule::Deny);
        for tool in [
            "write_file",
            "run_task",
            "browser_snapshot",
            "memory_save",
            "connector_call",
        ] {
            p.rules.insert(tool.into(), Rule::Allow);
            assert_eq!(p.resolve(tool, true), Rule::Deny);
        }
        p.paused = true;
        assert!(p.rules.keys().all(|t| p.resolve(t, false) == Rule::Deny));
    }

    #[test]
    fn invalid_ttl_and_missing_rules_are_rejected() {
        let mut p = Policy {
            approval_minutes: 0,
            ..Policy::default()
        };
        assert!(p.validate().is_err());
        p.approval_minutes = 1;
        p.lease_minutes = 1441;
        assert!(p.validate().is_err());
        p.lease_minutes = 1;
        p.rules.remove("write_file");
        assert!(p.validate().is_err());
    }
}
