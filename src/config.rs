use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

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
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(home, fs::Permissions::from_mode(0o700))?;
        }
        fs::write(home.join("config.toml"), toml::to_string_pretty(self)?)?;
        fs::write(home.join("admin.key"), secret())?;
        Ok(())
    }

    pub fn load(home: &Path) -> Result<Self> {
        let content =
            fs::read_to_string(home.join("config.toml")).context("Run anywheremcp init first")?;
        let cfg: Self = toml::from_str(&content)?;
        cfg.check(home)?;
        Ok(cfg)
    }
}
