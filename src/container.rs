//! Run a pinned Docker image without mounts, daemon credentials or a network.
//! The image must contain /bin/sh with a working ulimit builtin.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::process::Command;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    image: String,
    memory_mib: u32,
    #[serde(default = "default_socket")]
    socket: PathBuf,
}

fn default_socket() -> PathBuf {
    "/var/run/docker.sock".into()
}

impl Container {
    pub fn validate(&self, argv: &[String]) -> Result<()> {
        let digest = self.image.strip_prefix("sha256:").unwrap_or_default();
        ensure!(
            digest.len() == 64
                && digest
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "Use the local Docker image ID including sha256:"
        );
        ensure!(
            self.socket.is_absolute() && (32..=4096).contains(&self.memory_mib),
            "Invalid Docker socket or memory limit"
        );
        ensure!(
            argv.first()
                .is_some_and(|s| s.starts_with('/') && !s.contains('\0')),
            "Use an absolute command path inside the image"
        );
        Ok(())
    }

    pub fn start(&self, program: &Path, argv: &[String], seconds: u64) -> (Command, Cleanup) {
        let name = format!("amcp-{}", &crate::config::secret()[..24]);
        let socket = format!("--host=unix://{}", self.socket.display());
        let mut command = Command::new(program);
        command
            .arg(&socket)
            .args([
                "run",
                "--rm",
                "--pull=never",
                "--name",
                &name,
                "--network=none",
                "--read-only",
                "--user=65534:65534",
                "--cap-drop=ALL",
                "--security-opt=no-new-privileges",
                "--tmpfs=/tmp:rw,nosuid,nodev,noexec,size=16m",
                "--cpus=1",
                "--pids-limit=48",
                "--ulimit=nproc=48:48",
                "--ulimit=nofile=128:128",
                "--ulimit=fsize=16777216:16777216",
                "--log-driver=none",
            ])
            .arg(format!("--memory={}m", self.memory_mib))
            .arg(format!("--ulimit=cpu={seconds}:{seconds}"))
            .args([
                "--entrypoint=/bin/sh",
                &self.image,
                "-c",
                r#"ulimit -v "$1" || exit 125; shift; exec "$@""#,
                "job",
            ])
            .arg((self.memory_mib * 1024).to_string())
            .args(argv);
        (
            command,
            Cleanup {
                program: program.to_owned(),
                socket,
                name,
                done: false,
            },
        )
    }
}

// A cancelled Docker client can leave the container running. Only target
// the unique name allocated for this invocation.
pub struct Cleanup {
    program: PathBuf,
    socket: String,
    name: String,
    pub done: bool,
}
impl Drop for Cleanup {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        let mut cleanup = Command::new(&self.program);
        cleanup
            .env_clear()
            .arg(&self.socket)
            .args(["rm", "--force", &self.name])
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        tokio::spawn(async move {
            let _ = tokio::time::timeout(Duration::from_secs(8), cleanup.status()).await;
        });
    }
}
