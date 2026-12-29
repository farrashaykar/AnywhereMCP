//! An owner must keep a live preview open. Taking over invalidates the
//! previous session identifier, including any outstanding approvals for it.
use crate::config::secret;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdout, Command},
    sync::Mutex,
    time::timeout,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    python: PathBuf,
    worker: PathBuf,
    program: PathBuf,
    args: Vec<String>,
}
struct Session {
    child: Child,
    output: BufReader<ChildStdout>,
    id: String,
    preview: Instant,
    shared: bool,
}
#[derive(Default)]
pub struct Desktop {
    definition: Option<Definition>,
    session: Mutex<Option<Session>>,
}

impl Session {
    async fn read(&mut self) -> Result<Value> {
        let mut buf = Vec::new();
        (&mut self.output)
            .take(3_000_000)
            .read_until(b'\n', &mut buf)
            .await?;
        ensure!(
            buf.last() == Some(&b'\n'),
            "Desktop closed or image too large"
        );
        Ok(serde_json::from_slice(&buf)?)
    }
    async fn send(&mut self, args: &Value) -> Result<Value> {
        self.child
            .stdin
            .as_mut()
            .context("Session ended")?
            .write_all(format!("{args}\n").as_bytes())
            .await?;
        self.read().await
    }
}
pub fn validate(args: &Value) -> Result<()> {
    let coord = |k: &str, limit: u16| {
        args[k]
            .as_str()
            .and_then(|s| s.parse::<u16>().ok())
            .is_some_and(|n| n < limit)
    };
    let len = args.as_object().context("Expected parameters")?.len();
    ensure!(
        args["session"].as_str().is_some_and(|s| s.len() == 24)
            && match args["action"].as_str() {
                Some("capture") => len == 2,
                Some("click") => len == 4 && coord("x", 960) && coord("y", 600),
                Some("key") =>
                    len == 3
                        && matches!(
                            args["key"].as_str(),
                            Some(
                                "Return"
                                    | "Tab"
                                    | "Escape"
                                    | "Up"
                                    | "Down"
                                    | "Left"
                                    | "Right"
                                    | "space"
                            )
                        ),
                _ => false,
            },
        "Invalid desktop session, action, key or coordinates"
    );
    Ok(())
}
impl Desktop {
    pub fn load(home: &Path) -> Result<Self> {
        let Some(raw) = crate::config::read_optional_private_file(home, "desktop.toml", false)?
        else {
            return Ok(Self::default());
        };
        let definition: Definition = toml::from_str(&raw)?;
        for p in [&definition.worker, &definition.python, &definition.program] {
            ensure!(
                p.is_absolute() && p.is_file(),
                "Use absolute desktop executable and script paths"
            );
        }
        Ok(Self {
            definition: Some(definition),
            session: Mutex::default(),
        })
    }
    pub fn program(&self) -> Option<&Path> {
        self.definition.as_ref().map(|d| d.program.as_path())
    }
    async fn start(&self) -> Result<Session> {
        let d = self.definition.as_ref().context("Missing desktop.toml")?;
        let mut child = Command::new(&d.python)
            .arg("-I")
            .arg(&d.worker)
            .arg(&d.program)
            .args(&d.args)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut session = Session {
            child,
            output,
            id: secret()[..24].into(),
            preview: Instant::now(),
            shared: false,
        };
        ensure!(timeout(Duration::from_secs(7), session.read()).await??["ready"] == true);
        Ok(session)
    }
    pub async fn handle(&self, args: &Value, owner: bool) -> Result<Value> {
        let mut slot = self.session.lock().await;
        if let Some(s) = slot.as_mut()
            && s.shared
            && s.preview.elapsed() >= Duration::from_secs(5)
        {
            s.shared = false;
            s.id = secret()[..24].into();
        }
        let action = args["action"].as_str().context("Missing action")?;
        if owner {
            match action {
                "start" => {
                    ensure!(slot.is_none(), "A desktop is open");
                    *slot = Some(self.start().await?);
                }
                "stop" => {
                    slot.take();
                    return Ok(json!({"active":false}));
                }
                "status" => (),
                "share" | "take_over" => {
                    let s = slot.as_mut().context("Start a desktop first")?;
                    ensure!(args["session"] == s.id, "Session changed");
                    s.id = secret()[..24].into();
                    s.shared = action == "share";
                }
                _ => (),
            }
            if matches!(action, "start" | "status" | "share" | "take_over") {
                return Ok(match slot.as_ref() {
                    Some(s) => json!({"active":true,"session":s.id,"shared":s.shared}),
                    None => json!({"active":false}),
                });
            }
        }
        validate(args)?;
        let s = slot.as_ref().context("Desktop stopped")?;
        ensure!(args["session"] == s.id, "Session changed");
        if !owner {
            ensure!(
                s.shared && s.preview.elapsed() < Duration::from_secs(5),
                "Owner preview required"
            );
        } else if action != "capture" {
            ensure!(!s.shared, "Take over before sending input");
        }
        // Dropping the handle closes the worker's stdin. Never reuse a
        // response after cancellation, timeout or a framing error.
        let mut s = slot.take().unwrap();
        let reply = timeout(Duration::from_secs(3), s.send(args)).await??;
        if owner && action == "capture" {
            s.preview = Instant::now()
        }
        *slot = Some(s);
        Ok(reply)
    }
}
