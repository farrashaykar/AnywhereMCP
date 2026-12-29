use anyhow::{Context, Result, ensure};
use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
};

const MAX_STATE_FILE_BYTES: u64 = 256 * 1024;
#[cfg(unix)]
const PRIVATE_FILES: &[&str] = &[
    "config.toml",
    "admin.key",
    "service.env",
    "jobs.toml",
    "desktop.toml",
    "tunnel.toml",
    "tunnel-server.json",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub workspace: PathBuf,
    pub admin_port: u16,
    pub mcp_port: u16,
    #[serde(default)]
    pub public_host: Option<String>,
}

pub fn secret() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}

pub fn digest(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data))
}

fn open_state_dir(home: &Path) -> Result<Dir> {
    let meta = fs::symlink_metadata(home).context("Missing state directory")?;
    ensure!(
        !meta.file_type().is_symlink() && meta.is_dir(),
        "State directory must be a regular directory"
    );
    Ok(Dir::open_ambient_dir(home, cap_std::ambient_authority())?)
}

pub fn read_optional_private_file(
    home: &Path,
    name: &str,
    require_private_mode: bool,
) -> Result<Option<String>> {
    let dir = open_state_dir(home)?;
    let lmeta = match dir.symlink_metadata(name) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    ensure!(
        !lmeta.file_type().is_symlink() && lmeta.is_file(),
        "{name} must be a regular file"
    );
    let file = dir.open(name)?;
    let fmeta = file.metadata()?;
    ensure!(fmeta.is_file(), "{name} must be a regular file");
    ensure!(
        fmeta.len() <= MAX_STATE_FILE_BYTES,
        "{name} exceeds size limit"
    );
    #[cfg(unix)]
    {
        use cap_std::fs::{MetadataExt, PermissionsExt};
        ensure!(
            fmeta.dev() == lmeta.dev() && fmeta.ino() == lmeta.ino(),
            "{name} changed while opening"
        );
        if require_private_mode {
            ensure!(
                fmeta.permissions().mode() & 0o077 == 0,
                "Unsafe permissions on {name}. Set mode 0600 or run anywheremcp start."
            );
        }
    }
    #[cfg(not(unix))]
    let _ = require_private_mode;
    let mut text = String::new();
    file.take(MAX_STATE_FILE_BYTES + 1)
        .read_to_string(&mut text)?;
    ensure!(
        text.len() <= MAX_STATE_FILE_BYTES as usize,
        "{name} exceeds size limit"
    );
    Ok(Some(text))
}

pub fn read_private_file(home: &Path, name: &str, require_private_mode: bool) -> Result<String> {
    read_optional_private_file(home, name, require_private_mode)?
        .with_context(|| format!("Missing {name}"))
}

pub fn write_private_atomic(home: &Path, name: &str, content: &[u8]) -> Result<()> {
    let dir = open_state_dir(home)?;
    if let Ok(meta) = dir.symlink_metadata(name) {
        ensure!(
            !meta.file_type().is_symlink() && meta.is_file(),
            "{name} must be a regular file"
        );
    }
    let tmp = format!(".{name}.{}.tmp", secret());
    let mut options = cap_std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| -> Result<()> {
        let mut file = dir.open_with(&tmp, &options)?;
        file.write_all(content)?;
        file.sync_all()?;
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            file.set_permissions(cap_std::fs::Permissions::from_mode(0o600))?;
        }
        drop(file);
        dir.rename(&tmp, &dir, name)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = dir.remove_file(&tmp);
    }
    result
}

pub fn remove_private_file(home: &Path, name: &str) -> Result<()> {
    let dir = open_state_dir(home)?;
    match dir.symlink_metadata(name) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_symlink() && meta.is_file(),
                "{name} must be a regular file"
            );
            dir.remove_file(name)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

pub fn create_state_dir(home: &Path) -> Result<()> {
    if home.exists() {
        open_state_dir(home)?;
    } else {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(home)?;
    }
    #[cfg(unix)]
    private_mode(home, 0o700)?;
    Ok(())
}

pub fn read_admin_key(home: &Path) -> Result<String> {
    let admin = read_private_file(home, "admin.key", true)?;
    ensure!(
        admin.len() == 64 && admin.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid owner key"
    );
    Ok(admin)
}

#[cfg(unix)]
fn private_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    Ok(())
}

impl Config {
    pub fn check(&self, home: &Path) -> Result<()> {
        ensure!(
            self.workspace.is_absolute() && self.workspace.is_dir(),
            "Choose an existing absolute workspace directory"
        );
        let root = self.workspace.canonicalize()?;
        let state = home.canonicalize()?;
        ensure!(
            root.parent().is_some() && !root.starts_with(&state) && !state.starts_with(&root),
            "Keep the state directory and workspace separate. A filesystem root cannot be a workspace"
        );
        ensure!(
            self.mcp_port != 0 && self.admin_port != 0 && self.mcp_port != self.admin_port,
            "Specify two different nonzero ports"
        );
        Ok(())
    }

    pub fn init(&self, home: &Path) -> Result<()> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(home)?;
        self.check(home)?;
        ensure!(
            fs::read_dir(home)?.next().is_none(),
            "Choose an empty state directory. Existing settings were left intact"
        );
        #[cfg(unix)]
        private_mode(home, 0o700)?;
        write_private_atomic(
            home,
            "config.toml",
            toml::to_string_pretty(self)?.as_bytes(),
        )?;
        write_private_atomic(home, "admin.key", secret().as_bytes())?;
        Ok(())
    }

    pub fn load(home: &Path) -> Result<Self> {
        Self::protect(home).context("Run anywheremcp init first")?;
        let content =
            read_private_file(home, "config.toml", true).context("Run anywheremcp init first")?;
        let cfg: Self = toml::from_str(&content)?;
        cfg.check(home)?;
        Ok(cfg)
    }

    fn protect(home: &Path) -> Result<()> {
        let dir = open_state_dir(home)?;
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            private_mode(home, 0o700)?;
            for name in PRIVATE_FILES {
                if dir
                    .symlink_metadata(name)
                    .is_ok_and(|meta| !meta.file_type().is_symlink() && meta.is_file())
                {
                    dir.set_permissions(name, cap_std::fs::Permissions::from_mode(0o600))?;
                }
            }
        }
        #[cfg(not(unix))]
        let _ = dir;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, PathBuf, Config) {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().join("workspace");
        fs::create_dir(&workspace).unwrap();
        let home = root.path().join("state");
        let config = Config {
            workspace: workspace.canonicalize().unwrap(),
            admin_port: 18932,
            mcp_port: 18931,
            public_host: None,
        };
        (root, home, config)
    }

    #[test]
    fn init_writes_private_state_files() {
        let (_root, home, config) = setup();
        config.init(&home).unwrap();
        assert!(home.join("config.toml").is_file());
        assert!(home.join("admin.key").is_file());
        assert_eq!(
            fs::read_to_string(home.join("admin.key")).unwrap().len(),
            64
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&home), 0o700);
            assert_eq!(mode(&home.join("config.toml")), 0o600);
            assert_eq!(mode(&home.join("admin.key")), 0o600);
        }
    }

    #[test]
    fn load_tightens_loose_state_permissions() {
        let (_root, home, config) = setup();
        config.init(&home).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).unwrap();
            fs::set_permissions(home.join("admin.key"), fs::Permissions::from_mode(0o644)).unwrap();
        }
        let loaded = Config::load(&home).unwrap();
        assert_eq!(loaded.mcp_port, 18931);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&home), 0o700);
            assert_eq!(mode(&home.join("admin.key")), 0o600);
            assert_eq!(mode(&home.join("config.toml")), 0o600);
        }
    }

    #[cfg(unix)]
    #[test]
    fn load_tightens_before_config_errors_and_skips_symlinks() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (root, home, config) = setup();
        config.init(&home).unwrap();
        let outside = root.path().join("outside.env");
        fs::write(&outside, "AMCP_TEST=1\n").unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o644)).unwrap();
        symlink(&outside, home.join("service.env")).unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(home.join("admin.key"), fs::Permissions::from_mode(0o644)).unwrap();
        fs::write(home.join("config.toml"), "not valid toml").unwrap();
        assert!(Config::load(&home).is_err());
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&home), 0o700);
        assert_eq!(mode(&home.join("admin.key")), 0o600);
        assert_eq!(mode(&outside), 0o644);
    }

    #[cfg(unix)]
    #[test]
    fn read_admin_key_rejects_symlinks_and_loose_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (root, home, config) = setup();
        config.init(&home).unwrap();
        let key = home.join("admin.key");
        assert_eq!(read_admin_key(&home).unwrap().len(), 64);

        fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_admin_key(&home).is_err());
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();

        let outside = root.path().join("outside.key");
        fs::write(&outside, "a".repeat(64)).unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o600)).unwrap();
        fs::remove_file(&key).unwrap();
        symlink(&outside, &key).unwrap();
        assert!(read_admin_key(&home).is_err());

        let linked_home = root.path().join("linked-state");
        symlink(&home, &linked_home).unwrap();
        assert!(Config::load(&linked_home).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn protect_tightens_jobs_and_desktop_configs_and_rejects_symlinks() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (root, home, config) = setup();
        config.init(&home).unwrap();
        let jobs = home.join("jobs.toml");
        fs::write(&jobs, "").unwrap();
        fs::set_permissions(&jobs, fs::Permissions::from_mode(0o644)).unwrap();
        Config::load(&home).unwrap();
        assert_eq!(
            fs::metadata(&jobs).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let outside = root.path().join("outside.toml");
        fs::write(&outside, "").unwrap();
        fs::remove_file(&jobs).unwrap();
        symlink(&outside, &jobs).unwrap();
        assert!(read_optional_private_file(&home, "jobs.toml", false).is_err());
    }
}
