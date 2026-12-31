//! A persistent lock and an edge-triggered cancellation signal serve
//! different purposes. Unlocking never revives an older in-flight request.
use crate::{App, store::Store};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

impl Store {
    pub fn locked(&self) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings WHERE key='emergency')",
            [],
            |r| r.get(0),
        )?)
    }
    fn lock_access(&self) -> Result<usize> {
        let tx = self.0.unchecked_transaction()?;
        let revoked = tx.execute("UPDATE agents SET revoked=1 WHERE revoked=0", [])?;
        tx.execute_batch(
            "
            INSERT OR REPLACE INTO settings VALUES('emergency','true');
            UPDATE settings SET value=json_set(value,'$.paused',json('true')) WHERE key='policy';
            UPDATE approvals SET state='expired',args='{}' WHERE state IN ('pending','approved');
            UPDATE workflows SET next_at=NULL,minutes=0,
                state=CASE WHEN state='running' THEN 'stopping' ELSE state END;
            DELETE FROM channels;
            UPDATE connectors SET enabled=0;",
        )?;
        self.audit("Owner", "kill_switch", "locked")?;
        tx.commit()?;
        Ok(revoked)
    }
    pub fn unlock(&self) -> Result<Value> {
        let tx = self.0.unchecked_transaction()?;
        ensure!(
            tx.execute("DELETE FROM settings WHERE key='emergency'", [])? == 1,
            "Gateway is not locked"
        );
        self.audit("Owner", "kill_switch", "unlocked, access paused")?;
        tx.commit()?;
        Ok(json!({"locked":false,"paused":true}))
    }
}

pub async fn activate(app: &App) -> Result<Value> {
    let revoked = {
        let db = app.db.lock().await;
        let count = db.lock_access()?;
        app.stop.send_replace(());
        count
    };
    app.reverse
        .mark_stopped(Some("Emergency lock active".into()));
    crate::quick::emergency_stop(app).await;
    app.desktop.handle(&json!({"action":"stop"}), true).await?;
    Ok(json!({"locked":true,"revoked":revoked}))
}
