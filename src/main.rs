mod access;
mod ai;
mod channels;
mod config;
mod connectors;
mod container;
mod desktop;
mod emergency;
mod harness;
mod history;
mod limits;
mod mcp;
mod oauth;
mod policy;
mod remote;
mod secret;
mod server;
mod store;
mod workflows;
mod workspace;

use anyhow::{Context, Result, ensure};
use cap_std::fs::Dir;
use clap::{Parser, Subcommand};
use config::Config;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::Mutex,
};

struct Gateway {
    db: Mutex<store::Store>,
    files: Arc<Mutex<Dir>>,
    config: Config,
    admin: String,
    jobs: harness::Jobs,
    desktop: desktop::Desktop,
    vault: connectors::Vault,
    oauth: Option<oauth::Resource>,
    tools: Vec<Value>,
    stop: tokio::sync::watch::Sender<()>,
    slots: tokio::sync::Semaphore,
    sessions: limits::Sessions,
    ai: ai::Ai,
    channels: channels::Channels,
}
type App = Arc<Gateway>;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Private state directory, outside the shared checkout.
    #[arg(long, global = true, env = "AMCP_HOME")]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Prepare a new workspace and generate the owner credential.
    #[command(help_heading = "Setup")]
    Init {
        workspace: PathBuf,
        #[arg(long, default_value_t = 8931)]
        mcp_port: u16,
        #[arg(long, default_value_t = 8932)]
        admin_port: u16,
    },
    /// Serve on loopback. No graphical session is required.
    #[command(help_heading = "Setup")]
    Start {
        #[arg(long)]
        no_dashboard: bool,
        /// Initialize the current directory as the workspace on first run.
        #[arg(long)]
        init: bool,
        /// MCP port for first-run initialization only.
        #[arg(long)]
        mcp_port: Option<u16>,
        /// Owner API port for first-run initialization only.
        #[arg(long)]
        admin_port: Option<u16>,
    },
    /// Print the owner key to this terminal.
    #[command(help_heading = "Setup")]
    AdminKey,
    /// Store a host-side secret in the private env file. Input is hidden.
    #[command(help_heading = "Setup")]
    Secret {
        #[arg(value_parser = ["set"])]
        action: String,
        name: String,
    },
    /// Verify the local configuration without contacting any service.
    #[command(help_heading = "Setup")]
    Doctor,
    /// Bridge a local MCP client to the daemon using AMCP_TOKEN.
    #[command(help_heading = "Advanced")]
    Stdio,
    /// Print a compact JSON summary of the gateway.
    #[command(help_heading = "Daily")]
    Status,
    /// Issue a token. Unspecified settings use owner defaults.
    #[command(help_heading = "Access")]
    Issue {
        name: String,
        #[arg(long)]
        write: bool,
        #[arg(long, conflicts_with = "write")]
        read_only: bool,
        #[arg(long)]
        minutes: Option<u32>,
        /// Keep this credential valid until manually revoked.
        #[arg(long, conflicts_with = "minutes")]
        no_lease: bool,
        /// Restrict access to these tools. Repeat for each grant.
        #[arg(long)]
        tool: Vec<String>,
        /// Grant individual registered jobs by name.
        #[arg(long)]
        job: Vec<String>,
    },
    #[command(help_heading = "Access")]
    Revoke {
        id: i64,
    },
    /// Register an existing tunnel endpoint, or pass "off" to forget it.
    #[command(help_heading = "Access")]
    Tunnel {
        url: String,
        #[arg(long, conflicts_with = "remove")]
        add: bool,
        #[arg(long)]
        remove: bool,
    },
    /// Show or change shared access limits for all transports.
    #[command(help_heading = "Access")]
    Limits {
        #[arg(long)]
        agents: Option<u32>,
        #[arg(long)]
        calls: Option<u32>,
        #[arg(long)]
        tunnels: Option<u32>,
        #[arg(long)]
        idle_seconds: Option<u32>,
    },
    /// Release an idle agent slot. This does not revoke its token.
    #[command(help_heading = "Access")]
    ReleaseSlot {
        id: i64,
    },
    #[command(help_heading = "Daily")]
    Approvals,
    /// List channels, or enable or disable one for new requests.
    #[command(help_heading = "Access")]
    Channels {
        #[arg(value_parser=["telegram","whatsapp","webhook","ntfy"], requires="mode")]
        channel: Option<String>,
        #[arg(value_parser=["on","off"],requires="channel")]
        mode: Option<String>,
    },
    #[command(help_heading = "Daily")]
    Approve {
        id: String,
    },
    #[command(help_heading = "Daily")]
    Reject {
        id: String,
    },
    /// Print policy or replace it with a complete JSON policy.
    #[command(help_heading = "Access")]
    Policy {
        file: Option<PathBuf>,
    },
    /// Revoke all agents, cancel managed jobs and lock access.
    #[command(help_heading = "Advanced")]
    KillSwitch,
    /// Clear the emergency lock, leaving access paused.
    #[command(help_heading = "Advanced")]
    Unlock,
    #[command(help_heading = "Access")]
    Pause,
    #[command(help_heading = "Access")]
    Resume,
    #[command(help_heading = "Daily")]
    Logs,
    /// List workflows, or save a workflow from a JSON file.
    #[command(help_heading = "Advanced")]
    Workflows {
        file: Option<PathBuf>,
    },
    /// Start, stop or delete an owner workflow.
    #[command(help_heading = "Advanced")]
    Workflow {
        #[arg(value_parser=["run","stop","delete"])]
        action: String,
        id: i64,
    },
    /// Show model settings or apply a settings JSON file.
    #[command(help_heading = "Advanced")]
    Models {
        file: Option<PathBuf>,
    },
    /// Rebuild embeddings or clear the index without deleting notes.
    #[command(help_heading = "Advanced")]
    Index {
        #[arg(long)]
        clear: bool,
    },
    /// Search workspace notes and handoffs.
    #[command(help_heading = "Daily")]
    Search {
        query: String,
        #[arg(long,value_parser=["keyword","semantic","hybrid"])]
        mode: Option<String>,
    },
    /// Ask the configured chat model. Memory is opt-in.
    #[command(help_heading = "Daily")]
    Chat {
        text: String,
        #[arg(long)]
        context: bool,
    },
}

fn confirm_init(home: &std::path::Path, workspace: &std::path::Path) -> Result<bool> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        return Ok(false);
    }
    eprint!(
        "No state in {}. Initialize {} as the workspace? [y/N] ",
        home.display(),
        workspace.display()
    );
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(matches!(line.trim(), "y" | "Y" | "yes"))
}

fn open_console(port: u16) {
    use std::io::IsTerminal;
    if std::env::var_os("CI").is_some() || !std::io::stdin().is_terminal() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let url = format!("http://127.0.0.1:{port}/");
        let spawned = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", &url])
                .spawn()
        } else if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg(&url).spawn()
        } else {
            std::process::Command::new("xdg-open").arg(&url).spawn()
        };
        if let Ok(mut child) = spawned {
            let _ = child.wait();
        }
    });
}

#[tokio::main]
async fn main() -> Result<()> {

    let cli = Cli::parse();
    let home = cli
        .home
        .or_else(|| {
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|s| PathBuf::from(s).join(".anywheremcp"))
        })
        .context("Pass --home")?;
    if let Action::Init {
        workspace,
        mcp_port,
        admin_port,
    } = cli.command
    {
        let cfg = Config {
            workspace: workspace.canonicalize()?,
            mcp_port,
            admin_port,
            public_host: None,
        };
        cfg.init(&home)?;
        println!(
            "State created in {}. Run anywheremcp start.",
            home.display()
        );
        return Ok(());
    }
    let cfg = match Config::load(&home) {
        Ok(cfg) => cfg,
        Err(err) => {
            let Action::Start {
                init,
                mcp_port,
                admin_port,
                ..
            } = &cli.command
            else {
                return Err(err);
            };
            let workspace = std::env::current_dir()?;
            if !*init && !confirm_init(&home, &workspace)? {
                anyhow::bail!(
                    "No state in {}. Run anywheremcp init <workspace>, or anywheremcp start --init.",
                    home.display()
                );
            }
            let cfg = Config {
                workspace: workspace.canonicalize()?,
                mcp_port: mcp_port.unwrap_or(8931),
                admin_port: admin_port.unwrap_or(8932),
                public_host: None,
            };
            cfg.init(&home)?;
            println!(
                "Initialized {} (state in {}).",
                cfg.workspace.display(),
                home.display()
            );
            cfg
        }
    };
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(130))
        .build()?;
    if matches!(cli.command, Action::Stdio) {
        let token = std::env::var("AMCP_TOKEN").context("Set AMCP_TOKEN to an agent credential")?;
        let mut input = BufReader::new(tokio::io::stdin()).lines();
        let mut out = tokio::io::stdout();
        while let Some(line) = input.next_line().await? {
            ensure!(line.len() <= 262144, "MCP request too large");
            let response = client
                .post(format!("http://127.0.0.1:{}/mcp", cfg.mcp_port))
                .bearer_auth(&token)
                .header("accept", "application/json, text/event-stream")
                .header("content-type", "application/json")
                .body(line)
                .send()
                .await?
                .error_for_status()?;
            if response.status() != 202 {
                let reply = response.json::<Value>().await?;
                out.write_all(format!("{reply}\n").as_bytes()).await?;
                out.flush().await?;
            }
        }
        return Ok(());
    }
    let admin = std::fs::read_to_string(home.join("admin.key"))?;
    ensure!(
        admin.len() == 64 && admin.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid owner key"
    );
    match cli.command {
        Action::Secret { name, .. } => {
            let value = secret::prompt(&name)?;
            secret::set(&home, &name, &value)?;
            println!(
                "Saved {name} to {}. Restart the gateway to apply.",
                home.join("service.env").display()
            );
            return Ok(());
        }
        Action::Start { no_dashboard, .. } => {
            secret::apply(&home)?;
            if !no_dashboard {
                println!(
                    "Console: http://127.0.0.1:{}/ — owner key: anywheremcp admin-key",
                    cfg.admin_port
                );
                open_console(cfg.admin_port);
            }
            return server::serve(cfg, &home, admin, no_dashboard).await;
        }
        Action::AdminKey => {
            println!("{admin}");
            return Ok(());
        }
        Action::Doctor => {
            secret::apply(&home)?;
            let count = harness::load(&home)?.len();
            channels::Channels::load()?;
            ai::Ai::load()?;
            connectors::Vault::load()?;
            desktop::Desktop::load(&home)?;
            oauth::Resource::load()?;
            println!("Workspace and configuration valid. Registered jobs: {count}");
            return Ok(());
        }
        _ => {}
    }
    let api = |op: &str| {
        client
            .post(format!("http://127.0.0.1:{}/api/{op}", cfg.admin_port))
            .bearer_auth(&admin)
    };
    let (op, args) = match cli.command {
        Action::KillSwitch => ("kill_switch", json!({})),
        Action::Unlock => ("unlock", json!({})),
        Action::Models { file } => (
            "ai",
            match file {
                Some(path) => serde_json::from_slice(&std::fs::read(path)?)?,
                None => json!({}),
            },
        ),
        Action::Index { clear } => (if clear { "clear_index" } else { "rebuild" }, json!({})),
        Action::Search { query, mode } => (
            "search",
            match mode {
                Some(mode) => json!({"query":query,"mode":mode}),
                None => json!({"query":query}),
            },
        ),
        Action::Chat { text, context } => ("chat", json!({"text":text,"context":context})),
        Action::Workflows { file: Some(path) } => (
            "workflow_save",
            serde_json::from_slice(&std::fs::read(path)?)?,
        ),
        Action::Workflows { file: None } => ("workflows", json!({})),
        Action::Workflow { action, id } => (
            match action.as_str() {
                "run" => "workflow_run",
                "stop" => "workflow_stop",
                _ => "workflow_delete",
            },
            json!({"id":id}),
        ),
        Action::Issue {
            name,
            write,
            read_only,
            minutes,
            no_lease,
            tool,
            job,
        } => {
            let scope =
                (!tool.is_empty() || !job.is_empty()).then(|| json!({"tools":tool,"jobs":job}));
            let args = json!({
                "name": name,
                "scope": scope,
                "readonly": (write || read_only).then_some(read_only),
                "minutes": minutes,
                "no_lease": no_lease.then_some(true)
            });
            ("issue", args)
        }
        Action::Channels { channel, mode } => (
            "channels",
            match channel {
                Some(name) => json!({"channel":name,"enabled":mode.as_deref()==Some("on")}),
                None => json!({}),
            },
        ),
        Action::Tunnel { url, add, remove } => {
            let mode = if add {
                "add"
            } else if remove {
                "remove"
            } else {
                "replace"
            };
            let address = if url == "off" { "" } else { url.as_str() };
            ("tunnel", json!({"url":address,"mode":mode}))
        }
        Action::Limits {
            agents,
            calls,
            tunnels,
            idle_seconds,
        } => (
            "limits",
            json!({"agents":agents,"calls":calls,"tunnels":tunnels,"idle_seconds":idle_seconds}),
        ),
        Action::ReleaseSlot { id } => ("release_slot", json!({"id":id})),
        Action::Revoke { id } => ("revoke", json!({"id":id})),
        Action::Approve { id } => ("approve", json!({"id":id})),
        Action::Reject { id } => ("reject", json!({"id":id})),
        Action::Policy { file: Some(path) } => {
            ("policy", serde_json::from_slice(&std::fs::read(path)?)?)
        }
        _ => {
            let mut info = api("state")
                .json(&json!({}))
                .send()
                .await?
                .error_for_status()?
                .json::<Value>()
                .await?;
            let mut p = info["policy"].take();
            let view = match cli.command {
                Action::Pause | Action::Resume => {
                    p["paused"] = json!(matches!(cli.command, Action::Pause));
                    api("policy")
                        .json(&p)
                        .send()
                        .await?
                        .error_for_status()?
                        .json::<Value>()
                        .await?
                }
                Action::Logs => info["events"].take(),
                Action::Approvals => info["approvals"].take(),
                Action::Policy { .. } => p,
                _ => {
                    json!({"locked":info["locked"],"paused":p["paused"],"workspace":info["workspace"],"agents":info["agents"],"endpoint":info["endpoint"]})
                }
            };
            println!("{}", serde_json::to_string_pretty(&view)?);
            return Ok(());
        }
    };
    let reply = api(op).json(&args).send().await?;
    let ok = reply.status().is_success();
    let body = reply.text().await?;
    ensure!(ok, "{body}");
    println!("{body}");
    Ok(())
}
