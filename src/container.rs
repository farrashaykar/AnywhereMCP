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

#[cfg(windows)]
const DEFAULT_SOCKET: &str = "//./pipe/docker_engine";
#[cfg(not(windows))]
const DEFAULT_SOCKET: &str = "/var/run/docker.sock";

fn default_socket() -> PathBuf {
    DEFAULT_SOCKET.into()
}

// Docker CLI takes the host as a URL. Unix uses a filesystem path and Windows
// uses a named pipe path; both are re-emitted in Docker's canonical form.
#[cfg(not(windows))]
fn socket_host(socket: &Path) -> Option<String> {
    unix_socket_host(socket)
}

#[cfg(windows)]
fn socket_host(socket: &Path) -> Option<String> {
    windows_socket_host(socket)
}

#[cfg(any(not(windows), test))]
fn unix_socket_host(socket: &Path) -> Option<String> {
    let raw = socket.to_str()?;
    if !raw.starts_with('/') || raw.contains('\0') {
        return None;
    }
    Some(format!("unix://{raw}"))
}

#[cfg(any(windows, test))]
fn windows_socket_host(socket: &Path) -> Option<String> {
    let raw = socket.to_str()?;
    let raw = strip_ascii_prefix(raw, "npipe://").unwrap_or(raw);
    let normalized = raw.replace('\\', "/");
    let name = strip_ascii_prefix(&normalized, "//./pipe/")
        .or_else(|| strip_ascii_prefix(&normalized, "//?/pipe/"))?;
    if !valid_pipe_name(name) {
        return None;
    }
    Some(format!("npipe:////./pipe/{name}"))
}

#[cfg(any(windows, test))]
fn strip_ascii_prefix<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let bytes = value.as_bytes();
    let prefix = prefix.as_bytes();
    if bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix) {
        value.get(prefix.len()..)
    } else {
        None
    }
}

#[cfg(any(windows, test))]
fn valid_pipe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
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
            socket_host(&self.socket).is_some() && (32..=4096).contains(&self.memory_mib),
            "Invalid Docker socket or memory limit"
        );
        ensure!(
            argv.first()
                .is_some_and(|s| s.starts_with('/') && !s.contains('\0')),
            "Use an absolute command path inside the image"
        );
        Ok(())
    }

    pub fn start(
        &self,
        program: &Path,
        argv: &[String],
        seconds: u64,
    ) -> Result<(Command, Cleanup)> {
        let host =
            socket_host(&self.socket).ok_or_else(|| anyhow::anyhow!("Invalid Docker socket"))?;
        let name = format!("amcp-{}", &crate::config::secret()[..24]);
        let socket = format!("--host={host}");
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
        let cleanup = Cleanup {
            program: program.to_owned(),
            socket,
            name,
            done: false,
        };
        Ok((command, cleanup))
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

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

    fn argv() -> Vec<String> {
        vec!["/bin/sh".into()]
    }

    fn container_with_socket(socket: &str) -> Container {
        Container {
            image: IMAGE.into(),
            memory_mib: 128,
            socket: socket.into(),
        }
    }

    fn valid_container() -> Container {
        Container {
            image: IMAGE.into(),
            memory_mib: 128,
            socket: default_socket(),
        }
    }

    #[test]
    fn unix_sockets_require_absolute_paths() {
        assert_eq!(
            unix_socket_host(Path::new("/var/run/docker.sock")).as_deref(),
            Some("unix:///var/run/docker.sock")
        );
        assert_eq!(
            unix_socket_host(Path::new("/run/user/1000/docker.sock")).as_deref(),
            Some("unix:///run/user/1000/docker.sock")
        );
        for bad in [
            "",
            "docker.sock",
            "./docker.sock",
            "var/run/docker.sock",
            "unix:///var/run/docker.sock",
            "/tmp/docker\0.sock",
        ] {
            assert!(unix_socket_host(Path::new(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn windows_named_pipes_are_normalized() {
        for good in [
            "//./pipe/docker_engine",
            r"\\.\pipe\docker_engine",
            r"\\?\pipe\docker_engine",
            "//./PIPE/docker_engine",
            "npipe:////./pipe/docker_engine",
            "//./pipe/my-engine_1.0",
        ] {
            let expected = if good.contains("my-engine") {
                "npipe:////./pipe/my-engine_1.0"
            } else {
                "npipe:////./pipe/docker_engine"
            };
            assert_eq!(
                windows_socket_host(Path::new(good)).as_deref(),
                Some(expected),
                "{good:?}"
            );
        }
        for bad in [
            "",
            "docker_engine",
            "./pipe/docker_engine",
            "/var/run/docker.sock",
            r"C:\pipe\docker_engine",
            "//./pipe/",
            "//./pipe/.",
            "//./pipe/..",
            "//./pipe/../docker_engine",
            "//./pipe/foo/bar",
            "//./pipe/foo bar",
            "//./pipe/foo\nbar",
            "//./pipe/foo\0bar",
            "tcp://127.0.0.1:2375",
            "npipe://./pipe/docker_engine",
            "npipe:///./pipe/docker_engine",
        ] {
            assert!(windows_socket_host(Path::new(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn default_socket_is_valid_for_platform() {
        let container = valid_container();
        assert_eq!(container.socket, default_socket());
        assert!(container.validate(&argv()).is_ok());
        let host = socket_host(&default_socket()).unwrap();
        #[cfg(windows)]
        assert_eq!(host, "npipe:////./pipe/docker_engine");
        #[cfg(not(windows))]
        assert_eq!(host, "unix:///var/run/docker.sock");
    }

    #[test]
    fn serde_defaults_and_round_trips_socket() {
        let parsed: Container =
            toml::from_str(&format!("image = \"{IMAGE}\"\nmemory_mib = 128\n")).unwrap();
        assert_eq!(parsed.socket, default_socket());
        assert!(parsed.validate(&argv()).is_ok());

        let serialized = toml::to_string(&container_with_socket("//./pipe/docker_engine")).unwrap();
        assert!(serialized.contains("socket = \"//./pipe/docker_engine\""));
        let reparsed: Container = toml::from_str(&serialized).unwrap();
        assert_eq!(reparsed.socket, PathBuf::from("//./pipe/docker_engine"));
        assert!(reparsed.validate(&argv()).is_ok());
    }

    #[test]
    fn validation_keeps_image_memory_and_command_rules() {
        let valid = valid_container();
        assert!(valid.validate(&argv()).is_ok());

        let mut bad_image = valid.clone();
        bad_image.image = IMAGE.trim_start_matches("sha256:").into();
        assert!(bad_image.validate(&argv()).is_err());
        bad_image.image = format!("sha256:{}", "A".repeat(64));
        assert!(bad_image.validate(&argv()).is_err());
        bad_image.image = format!("sha256:{}", "a".repeat(63));
        assert!(bad_image.validate(&argv()).is_err());

        let mut limits = valid.clone();
        for bad in [31, 4097] {
            limits.memory_mib = bad;
            assert!(limits.validate(&argv()).is_err());
        }
        for good in [32, 4096] {
            limits.memory_mib = good;
            assert!(limits.validate(&argv()).is_ok());
        }

        for bad in [
            vec![],
            vec!["bin/sh".to_string()],
            vec!["./sh".to_string()],
            vec!["/bin/sh\0".to_string()],
        ] {
            assert!(valid.validate(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn validation_uses_platform_socket_syntax() {
        let mut container = valid_container();
        #[cfg(windows)]
        {
            container.socket = "/var/run/docker.sock".into();
            assert!(container.validate(&argv()).is_err());
            container.socket = "//./pipe/../escape".into();
            assert!(container.validate(&argv()).is_err());
            container.socket = r"\\.\pipe\docker_engine".into();
            assert!(container.validate(&argv()).is_ok());
        }
        #[cfg(not(windows))]
        {
            container.socket = "docker.sock".into();
            assert!(container.validate(&argv()).is_err());
            container.socket = "/run/docker.sock".into();
            assert!(container.validate(&argv()).is_ok());
        }
    }

    #[test]
    fn start_passes_platform_host_argument() {
        let container = valid_container();
        let (command, mut cleanup) = container.start(Path::new("docker"), &argv(), 10).unwrap();
        cleanup.done = true;
        let args: Vec<String> = command
            .as_std()
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        #[cfg(windows)]
        let expected = "--host=npipe:////./pipe/docker_engine";
        #[cfg(not(windows))]
        let expected = "--host=unix:///var/run/docker.sock";
        assert_eq!(args.first().map(String::as_str), Some(expected));
        assert_eq!(args.get(1).map(String::as_str), Some("run"));

        assert!(
            container_with_socket("relative.sock")
                .start(Path::new("docker"), &argv(), 10)
                .is_err()
        );
    }
}
