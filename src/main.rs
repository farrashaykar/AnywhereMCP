mod access;
mod ai;
mod channels;
mod config;
mod connectors;
mod container;
mod desktop;
mod emergency;
mod hardware;
mod harness;
mod history;
mod limits;
mod mcp;
mod oauth;
mod policy;
mod quick;
mod release;
mod remote;
mod secret;
mod server;
mod store;
mod tunnel;
mod update;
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
    home: PathBuf,
    admin: String,
    jobs: harness::Jobs,
    desktop: desktop::Desktop,
    vault: connectors::Vault,
    oauth: std::sync::RwLock<Option<oauth::Resource>>,
    tools: Vec<Value>,
    stop: tokio::sync::watch::Sender<()>,
    slots: tokio::sync::Semaphore,
    sessions: limits::Sessions,
    ai: ai::Ai,
    channels: channels::Channels,
    reverse: tunnel::Tunnel,
    quick: quick::QuickTunnel,
    hardware: Value,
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
    Init {
        workspace: PathBuf,
        #[arg(long, default_value_t = 8931)]
        mcp_port: u16,
        #[arg(long, default_value_t = 8932)]
        admin_port: u16,
    },
    /// Serve the MCP and owner APIs on loopback. No graphical session is required.
    Start {
        /// Accepted as a no-op for compatibility; no browser console is served.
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
    AdminKey,
    /// Store a host-side secret in the private env file. Input is hidden.
    Secret {
        #[arg(value_parser = ["set"])]
        action: String,
        name: String,
    },
    /// Verify the local configuration without contacting any service.
    Doctor,
    /// Bridge a local MCP client to the daemon using AMCP_TOKEN.
    Stdio,
    /// Print a compact JSON summary of the gateway.
    Status,
    /// Issue a token. Unspecified settings use owner defaults.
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
    Revoke {
        id: i64,
    },
    /// Register an existing tunnel endpoint, or pass "off" to forget it.
    Tunnel {
        url: String,
        #[arg(long, conflicts_with = "remove")]
        add: bool,
        #[arg(long)]
        remove: bool,
    },
    /// Show or change shared access limits for all transports.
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
    ReleaseSlot {
        id: i64,
    },
    Approvals,
    /// List channels, or enable or disable one for new requests.
    Channels {
        #[arg(value_parser=["telegram","whatsapp","webhook","ntfy"], requires="mode")]
        channel: Option<String>,
        #[arg(value_parser=["on","off"],requires="channel")]
        mode: Option<String>,
    },
    Approve {
        id: String,
    },
    Reject {
        id: String,
    },
    /// Print policy or replace it with a complete JSON policy.
    Policy {
        file: Option<PathBuf>,
    },
    /// Revoke all agents, cancel managed jobs and lock access.
    KillSwitch,
    /// Clear the emergency lock, leaving access paused.
    Unlock,
    Pause,
    Resume,
    Logs,
    /// List workflows, or save a workflow from a JSON file.
    Workflows {
        file: Option<PathBuf>,
    },
    /// Start, stop or delete an owner workflow.
    Workflow {
        #[arg(value_parser=["run","stop","delete"])]
        action: String,
        id: i64,
    },
    /// Show model settings or apply a settings JSON file.
    Models {
        file: Option<PathBuf>,
    },
    /// Rebuild embeddings or clear the index without deleting notes.
    Index {
        #[arg(long)]
        clear: bool,
    },
    /// Search workspace notes and handoffs.
    Search {
        query: String,
        #[arg(long,value_parser=["keyword","semantic","hybrid"])]
        mode: Option<String>,
    },
    /// Ask the configured chat model. Memory is opt-in.
    Chat {
        text: String,
        #[arg(long)]
        context: bool,
    },
}

#[derive(Parser)]
struct TunnelCli {
    /// Private state directory, outside the shared checkout.
    #[arg(long, global = true, env = "AMCP_HOME")]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: TunnelCommand,
}

#[derive(Subcommand)]
enum TunnelCommand {
    /// Serve the public TLS endpoint and WebSocket relay on a VPS.
    Serve {
        /// Public DNS hostname served by this tunnel.
        #[arg(long)]
        host: String,
        /// PEM certificate chain.
        #[arg(long)]
        cert: PathBuf,
        /// PEM private key.
        #[arg(long)]
        key: PathBuf,
        /// Listening address. The public endpoint expects port 443 unless you publish another port.
        #[arg(long, default_value = "0.0.0.0:443")]
        bind: String,
    },
    /// Pair this gateway with a tunnel server, or reconnect using saved credentials.
    Connect {
        /// One-time `anywheremcp://tunnel?...` invite printed by `tunnel serve`.
        #[arg(long, conflicts_with_all = ["server", "host", "code"])]
        invite: Option<String>,
        #[arg(long)]
        server: Option<String>,
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        code: Option<String>,
    },
    /// Stop the built-in tunnel connection.
    Disconnect {
        #[arg(long)]
        forget: bool,
    },
    /// Print the built-in tunnel status.
    Status,
}

const HELP: &str = "\
Self-hosted MCP gateway for scoped access to development workspaces

Usage: anywheremcp [OPTIONS] <COMMAND>

Setup:
  init          Prepare a new workspace and generate the owner credential
  start         Serve on loopback (use --init on first run)
  admin-key     Print the owner key to this terminal
  secret set    Store a host-side secret in the private env file
  doctor        Verify the local configuration without contacting any service

Daily:
  status        Print a compact JSON summary of the gateway
  approvals     List pending approval requests
  approve       Approve a pending request
  reject        Reject a pending request
  logs          Show recent activity
  search        Search workspace notes and handoffs
  chat          Ask the configured chat model

Access:
  issue         Issue an agent token
  revoke        Revoke an agent token
  tunnel        Register an existing tunnel endpoint, or pass \"off\" to forget it
    tunnel serve       Run the built-in TLS tunnel server on a VPS
    tunnel connect     Pair or reconnect this gateway to the built-in tunnel
    tunnel disconnect  Stop the built-in tunnel
    tunnel status      Print the built-in tunnel status
  limits        Show or change shared access limits for all transports
  release-slot  Release an idle agent slot without revoking its token
  channels      List channels, or enable or disable one for new requests
  policy        Print policy or replace it with a complete JSON policy
  pause         Pause access for all agents
  resume        Resume access for all agents

Advanced:
  stdio         Bridge a local MCP client to the daemon using AMCP_TOKEN
  kill-switch   Revoke all agents, cancel managed jobs and lock access
  unlock        Clear the emergency lock, leaving access paused
  workflows     List workflows, or save a workflow from a JSON file
  workflow      Start, stop or delete an owner workflow
  models        Show model settings or apply a settings JSON file
  index         Rebuild embeddings or clear the index without deleting notes

Options:
      --home <HOME>  Private state directory [env: AMCP_HOME]
  -h, --help         Print help
  -V, --version      Print version

Get started: anywheremcp start --init
";

fn is_top_level_help(args: &[std::ffi::OsString]) -> bool {
    let mut skip_home = false;
    for arg in args {
        let text = arg.to_string_lossy();
        if skip_home {
            skip_home = false;
            continue;
        }
        if text == "--home" {
            skip_home = true;
            continue;
        }
        if text == "-h" || text == "--help" || text == "help" {
            return true;
        }
        if !text.starts_with('-') {
            return false;
        }
    }
    false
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

fn default_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(|s| PathBuf::from(s).join(".anywheremcp"))
}

fn tunnel_management(args: &[std::ffi::OsString]) -> bool {
    let mut index = 0;
    while index < args.len() {
        let text = args[index].to_string_lossy();
        if text.as_ref() == "--home" {
            index += 2;
            continue;
        }
        if text.as_ref().starts_with("--home=") {
            index += 1;
            continue;
        }
        if text.as_ref() == "tunnel" {
            return args.get(index + 1).is_some_and(|next| {
                matches!(
                    next.to_string_lossy().as_ref(),
                    "serve" | "connect" | "disconnect" | "status"
                )
            });
        }
        if !text.as_ref().starts_with('-') {
            return false;
        }
        index += 1;
    }
    false
}

fn tunnel_arguments(args: &[std::ffi::OsString]) -> Vec<std::ffi::OsString> {
    let mut out = Vec::with_capacity(args.len());
    let mut index = 0;
    let mut removed = false;
    while index < args.len() {
        let text = args[index].to_string_lossy();
        if text.as_ref() == "--home" {
            out.push(args[index].clone());
            index += 1;
            if let Some(value) = args.get(index) {
                out.push(value.clone());
                index += 1;
            }
            continue;
        }
        if !removed && text.as_ref() == "tunnel" {
            removed = true;
            index += 1;
            continue;
        }
        out.push(args[index].clone());
        index += 1;
    }
    out
}

fn tunnel_connect_args(
    invite: Option<String>,
    server: Option<String>,
    host: Option<String>,
    code: Option<String>,
) -> Result<Value> {
    match invite {
        Some(invite) => {
            let invite = tunnel::parse_pairing_invite(&invite)?;
            Ok(json!({
                "server": invite.server,
                "host": invite.host,
                "code": invite.code,
            }))
        }
        None => Ok(json!({"server": server, "host": host, "code": code})),
    }
}

async fn owner_call(home: &std::path::Path, op: &str, args: Value) -> Result<Value> {
    let cfg = Config::load(home)?;
    let admin = config::read_admin_key(home)?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let reply = client
        .post(format!("http://127.0.0.1:{}/api/{op}", cfg.admin_port))
        .bearer_auth(&admin)
        .json(&args)
        .send()
        .await?;
    let ok = reply.status().is_success();
    let text = reply.text().await?;
    ensure!(ok, "{text}");
    Ok(serde_json::from_str(&text)?)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.is_empty() || is_top_level_help(&args) {
        print!("{HELP}");
        return Ok(());
    }
    if tunnel_management(&args) {
        let cli = TunnelCli::parse_from(
            std::iter::once(std::ffi::OsString::from("anywheremcp")).chain(tunnel_arguments(&args)),
        );
        let home = cli.home.or_else(default_home).context("Pass --home")?;
        let result = match cli.command {
            TunnelCommand::Serve {
                host,
                cert,
                key,
                bind,
            } => return tunnel::serve(host, bind, cert, key, home).await,
            TunnelCommand::Connect {
                invite,
                server,
                host,
                code,
            } => {
                owner_call(
                    &home,
                    "tunnel_connect",
                    tunnel_connect_args(invite, server, host, code)?,
                )
                .await?
            }
            TunnelCommand::Disconnect { forget } => {
                owner_call(&home, "tunnel_disconnect", json!({"forget":forget})).await?
            }
            TunnelCommand::Status => {
                let state = owner_call(&home, "state", json!({})).await?;
                state["reverse_tunnel"].clone()
            }
        };
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    let cli = Cli::parse();
    let home = cli.home.or_else(default_home).context("Pass --home")?;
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
    let admin = config::read_admin_key(&home)?;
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
            let _ = no_dashboard;
            secret::apply(&home)?;
            println!(
                "Owner API http://127.0.0.1:{}/api - use the desktop app or CLI; owner key: anywheremcp admin-key",
                cfg.admin_port
            );
            return server::serve(cfg, &home, admin).await;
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
            println!(
                "Workspace and configuration valid. Registered jobs: {count}\nLocal listeners: MCP http://127.0.0.1:{}/mcp, owner http://127.0.0.1:{}/api\nBoth listeners bind loopback only. Keep the owner API private; publish only /mcp through an approved HTTPS route.",
                cfg.mcp_port, cfg.admin_port
            );
            if let Some(host) = &cfg.public_host {
                println!("Configured public host allowlist entry: {host}");
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn connect_command(args: &[&str]) -> Result<Value> {
        let cli =
            TunnelCli::try_parse_from(std::iter::once("anywheremcp").chain(args.iter().copied()))
                .context("Invalid tunnel CLI arguments")?;
        match cli.command {
            TunnelCommand::Connect {
                invite,
                server,
                host,
                code,
            } => tunnel_connect_args(invite, server, host, code),
            _ => anyhow::bail!("Expected tunnel connect"),
        }
    }

    #[test]
    fn tunnel_connect_cli_parses_explicit_fields_and_invite() {
        let code = "a".repeat(64);
        let explicit = connect_command(&[
            "connect",
            "--server",
            "wss://relay.example.org/tunnel",
            "--host",
            "mcp.example.org",
            "--code",
            &code,
        ])
        .unwrap();
        assert_eq!(explicit["server"], "wss://relay.example.org/tunnel");
        assert_eq!(explicit["host"], "mcp.example.org");
        assert_eq!(explicit["code"], code);

        let invite = tunnel::pairing_invite(
            "wss://relay.example.org:9443/tunnel",
            "mcp.example.org",
            &code,
        )
        .unwrap();
        let from_invite = connect_command(&["connect", "--invite", &invite]).unwrap();
        assert_eq!(from_invite["server"], "wss://relay.example.org:9443/tunnel");
        assert_eq!(from_invite["host"], "mcp.example.org");
        assert_eq!(from_invite["code"], code);
        assert_eq!(from_invite.as_object().unwrap().len(), 3);
    }

    #[test]
    fn tunnel_connect_cli_rejects_invite_with_explicit_fields_or_bad_code() {
        let code = "a".repeat(64);
        let invite =
            tunnel::pairing_invite("wss://relay.example.org/tunnel", "mcp.example.org", &code)
                .unwrap();
        assert!(connect_command(&["connect", "--invite", &invite, "--code", &code]).is_err());
        assert!(
            connect_command(&["connect", "--invite", &invite, "--host", "mcp.example.org"])
                .is_err()
        );
        let bad = invite.replacen(&code, &"g".repeat(64), 1);
        let error = connect_command(&["connect", "--invite", &bad])
            .unwrap_err()
            .to_string();
        assert!(!error.contains(&code));
        assert!(!error.contains(&"g".repeat(64)));
    }
}
