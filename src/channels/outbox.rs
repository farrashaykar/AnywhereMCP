use crate::store::{Store, now};
use anyhow::{Result, ensure};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

pub struct Delivery {
    pub nonce: String,
    agent: i64,
    tool: String,
    path: Option<String>,
    expires: i64,
}

impl Delivery {
    pub fn remote_allowed(&self) -> bool {
        can_approve(&self.tool, self.path.as_deref())
    }
    pub fn card(&self) -> String {
        let remaining = (self.expires - now()).max(0);
        let label = match &self.path {
            Some(path) => format!("{}\nPath: {path}", self.tool),
            None => self.tool.clone(),
        };
        let instruction = if self.remote_allowed() {
            "Approve once or reject."
        } else {
            "Review in the local console to approve."
        };
        format!(
            "AnywhereMCP · Agent #{}\n{label}\nExpires in {remaining}s at dispatch.\n{instruction}",
            self.agent
        )
    }
}

// Never present a blind approval for a mutation, a job or a hidden target.
fn can_approve(tool: &str, path: Option<&str>) -> bool {
    matches!(tool, "git_status" | "git_diff")
        || (matches!(tool, "read_file" | "list_files") && path.is_some())
}

fn visible_path(tool: &str, args: &str, share_paths: bool) -> Option<String> {
    if !matches!(tool, "read_file" | "list_files") {
        return None;
    }
    let args: Value = serde_json::from_str(args).ok()?;
    let path = args["path"].as_str().unwrap_or("");
    if path.is_empty() && tool == "list_files" {
        return Some("/ (workspace root)".into());
    }
    if !share_paths
        || path.is_empty()
        || path.len() > 180
        || path.trim() != path
        || !crate::workspace::valid_relative_path(path)
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" .-/".contains(&b))
    {
        return None;
    }
    Some(path.to_owned())
}

impl Store {
    pub fn enabled(&self, name: &str) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM channels WHERE name=?)",
            [name],
            |r| r.get(0),
        )?)
    }

    pub fn set_channel(&self, name: &str, binding: Option<&str>) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        if let Some(value) = binding {
            ensure!(!value.is_empty(), "Missing channel configuration");
            tx.execute(
                "INSERT OR IGNORE INTO channels VALUES(?,?)",
                params![name, value],
            )?;
        } else {
            tx.execute("DELETE FROM channels WHERE name=?", [name])?;
        }
        self.audit(
            "Owner",
            name,
            if binding.is_some() {
                "enabled"
            } else {
                "disabled"
            },
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn reconcile(&self, name: &str, binding: Option<&str>) -> Result<()> {
        // A changed recipient or newly enabled path sharing needs fresh consent.
        let removed = self.0.execute(
            "DELETE FROM channels WHERE name=? AND binding IS NOT ?",
            params![name, binding],
        )?;
        if removed > 0 {
            self.audit("System", name, "configuration changed, disabled")?;
        }
        Ok(())
    }

    pub fn pending_delivery(&self, name: &str, paths: bool) -> Result<Option<Delivery>> {
        self.expire()?;
        let item = self
            .0
            .query_row(
                "SELECT d.nonce,a.agent,a.tool,a.args,a.expires
             FROM deliveries d JOIN approvals a ON a.id=d.request
             WHERE d.channel=? AND d.state='queued' AND a.state='pending'
             ORDER BY a.rowid LIMIT 1",
                [name],
                |r| {
                    let tool: String = r.get(2)?;
                    let args: String = r.get(3)?;
                    Ok(Delivery {
                        nonce: r.get(0)?,
                        agent: r.get(1)?,
                        path: visible_path(&tool, &args, paths),
                        tool,
                        expires: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(item)
    }

    pub fn finish_delivery(&self, name: &str, nonce: &str, message: Option<&str>) -> Result<()> {
        let state = if message.is_some() { "sent" } else { "failed" };
        if self.0.execute("UPDATE deliveries SET state=?,message=? WHERE channel=? AND nonce=? AND state='queued'",
            params![state,message,name,nonce])?==1{
            self.audit(name,"notification",state)?;
        }
        Ok(())
    }

    pub fn button(&self, name: &str, message: &str, button: &str, paths: bool) -> Result<()> {
        let (verb, nonce) = button
            .split_once(':')
            .ok_or_else(|| anyhow::anyhow!("Invalid action"))?;
        ensure!(
            matches!(verb, "approve" | "reject") && !message.is_empty(),
            "Invalid action"
        );
        let (id,tool,args):(String,String,String)=self.0.query_row(
            "SELECT a.id,a.tool,a.args FROM approvals a JOIN deliveries d ON d.request=a.id
             WHERE d.channel=? AND d.nonce=? AND d.message=? AND d.state='sent' AND a.state='pending'",
            params![name,nonce,message],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let allow = verb == "approve";
        let path = visible_path(&tool, &args, paths);
        ensure!(
            !allow || can_approve(&tool, path.as_deref()),
            "Local review required"
        );
        self.decide(&id, allow, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Access;
    use serde_json::json;

    fn setup(tool: &str, args: Value) -> Result<(Store, String)> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(std::path::Path::new(":memory:"), dir.path())?;
        for channel in ["telegram", "whatsapp"] {
            db.set_channel(channel, Some("test"))?;
        }
        let token = db.admin("issue", &json!({"name":"editor","readonly":false}))?;
        let agent = db.authenticate(token["token"].as_str().unwrap())?;
        let Access::Reply(reply) = db.check(&agent, tool, &args)? else {
            panic!("expected approval")
        };
        Ok((db, reply["id"].as_str().unwrap().to_owned()))
    }

    #[test]
    fn first_decision_closes_every_channel() -> Result<()> {
        let (db, id) = setup("git_status", json!({}))?;
        let a = db.pending_delivery("telegram", false)?.unwrap();
        let b = db.pending_delivery("whatsapp", false)?.unwrap();
        assert_ne!(a.nonce, b.nonce);
        db.finish_delivery("telegram", &a.nonce, Some("42"))?;
        db.finish_delivery("whatsapp", &b.nonce, Some("53"))?;
        let click = format!("approve:{}", a.nonce);
        assert!(db.button("telegram", "53", &click, false).is_err());
        assert!(db.button("whatsapp", "53", &click, false).is_err());
        db.button("telegram", "42", &click, false)?;
        assert!(db.button("telegram", "42", &click, false).is_err());
        assert!(
            db.button("whatsapp", "53", &format!("reject:{}", b.nonce), false)
                .is_err()
        );
        assert!(db.decide(&id, false, "Owner").is_err());
        Ok(())
    }

    #[test]
    fn hidden_parameters_cannot_be_approved_remotely() -> Result<()> {
        for (tool, args) in [
            ("write_file", json!({"path":"private","content":"hidden"})),
            ("read_file", json!({"path":"private"})),
            ("memory_save", json!({"body":"hidden"})),
        ] {
            let (db, _) = setup(tool, args)?;
            let d = db.pending_delivery("whatsapp", false)?.unwrap();
            assert!(!d.card().contains("private") && !d.card().contains("hidden"));
            assert!(!d.remote_allowed());
            db.finish_delivery("whatsapp", &d.nonce, Some("test"))?;
            assert!(
                db.button("whatsapp", "test", &format!("approve:{}", d.nonce), false)
                    .is_err()
            );
            db.button("whatsapp", "test", &format!("reject:{}", d.nonce), false)?;
        }
        Ok(())
    }

    #[test]
    fn failed_sends_leave_local_approval_available() -> Result<()> {
        let (db, id) = setup("git_diff", json!({}))?;
        let d = db.pending_delivery("telegram", false)?.unwrap();
        db.finish_delivery("telegram", &d.nonce, None)?;
        assert!(db.pending_delivery("telegram", false)?.is_none());
        assert_eq!(
            db.dashboard()?["approvals"][0]["deliveries"]["telegram"],
            "failed"
        );
        db.decide(&id, true, "Owner")?;
        assert!(db.pending_delivery("whatsapp", false)?.is_none());
        Ok(())
    }

    #[test]
    fn no_protected_or_ambiguous_paths_in_cards() {
        for path in [
            "../file",
            "nested/.env",
            "secret.txt",
            "a.key",
            "note\nApprove",
            "a*d",
            " source",
            "a//b",
        ] {
            assert!(
                visible_path("read_file", &json!({"path":path}).to_string(), true).is_none(),
                "{path}"
            );
        }
    }

    #[test]
    fn disabling_invalidates_in_flight_buttons() -> Result<()> {
        let (db, _) = setup("read_file", json!({"path":"demo.txt"}))?;
        let d = db.pending_delivery("telegram", true)?.unwrap();
        assert!(d.remote_allowed() && d.card().contains("demo.txt"));
        db.finish_delivery("telegram", &d.nonce, Some("42"))?;
        db.reconcile("telegram", Some("new-recipient"))?;
        assert!(!db.enabled("telegram")?);
        db.set_channel("telegram", Some("new-recipient"))?;
        assert!(
            db.button("telegram", "42", &format!("approve:{}", d.nonce), true)
                .is_err()
        );
        Ok(())
    }
}
