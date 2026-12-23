//! The saved server address and token, kept in the user's config folder.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// The saved configuration in `config.toml`. Every field is optional: a file that is missing or empty gives the defaults.
pub struct Config {
    /// Address of the server, for example `https://t-rex.example.com`.
    pub server: Option<String>,
    /// The token this computer uses. Keep the file private.
    pub token: Option<String>,
    /// Id of the token on the server, used to revoke it on logout.
    pub token_id: Option<i64>,
}

/// Where the config file lives: `<config dir>/t-rex/config.toml`.
pub fn path() -> Result<PathBuf> {
    let dir = dirs::config_dir().ok_or_else(|| anyhow!("no config folder on this system"))?;
    Ok(dir.join("t-rex").join("config.toml"))
}

/// Reads the configuration file. A missing file is not an error: it gives the default configuration.
pub fn load() -> Result<Config> {
    load_from(&path()?)
}

/// Reads the configuration file at `path`. A missing file gives the default configuration.
pub fn load_from(path: &Path) -> Result<Config> {
    match fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).with_context(|| format!("reading {}", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(err) => Err(err).with_context(|| format!("reading {}", path.display())),
    }
}

/// Writes the config. On Unix the file is only readable by its owner, because it holds a token.
pub fn save(config: &Config) -> Result<()> {
    save_to(&path()?, config)
}

/// Writes the config to `path`, and creates the folder if needed.
pub fn save_to(path: &Path, config: &Config) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let text = toml::to_string_pretty(config).context("writing the config")?;
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .with_context(|| format!("restricting {}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::TempDir;

    fn full() -> Config {
        Config {
            server: Some("https://t-rex.example.com".into()),
            token: Some("trx_test".into()),
            token_id: Some(7),
        }
    }

    #[test]
    fn a_saved_config_is_read_back() {
        let dir = TempDir::new();
        let file = dir.file("config.toml");
        save_to(&file, &full()).unwrap();
        assert_eq!(load_from(&file).unwrap(), full());
    }

    #[test]
    fn the_folder_is_created_when_it_is_missing() {
        let dir = TempDir::new();
        let file = dir.file("nested").join("t-rex").join("config.toml");
        save_to(&file, &Config::default()).unwrap();
        assert!(file.exists());
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let dir = TempDir::new();
        assert_eq!(
            load_from(&dir.file("absent.toml")).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn an_empty_file_gives_the_defaults() {
        let dir = TempDir::new();
        let file = dir.file("config.toml");
        std::fs::write(&file, "").unwrap();
        assert_eq!(load_from(&file).unwrap(), Config::default());
    }

    #[test]
    fn a_file_that_is_not_toml_is_an_error_that_names_the_file() {
        let dir = TempDir::new();
        let file = dir.file("config.toml");
        std::fs::write(&file, "server = [unclosed").unwrap();
        let message = format!("{:#}", load_from(&file).unwrap_err());
        assert!(message.contains("config.toml"), "{message}");
    }

    #[test]
    fn a_path_that_cannot_be_read_is_an_error() {
        // A folder cannot be read as a file.
        let dir = TempDir::new();
        assert!(load_from(dir.as_ref()).is_err());
    }

    #[test]
    fn a_file_that_cannot_be_written_is_an_error() {
        let dir = TempDir::new();
        // The folder of the file is a file.
        let blocker = dir.file("blocker");
        std::fs::write(&blocker, "x").unwrap();
        assert!(save_to(&blocker.join("config.toml"), &full()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_only_readable_by_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new();
        let file = dir.file("config.toml");
        save_to(&file, &full()).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn the_config_lives_in_the_t_rex_folder() {
        let path = path().unwrap();
        assert!(path.ends_with("t-rex/config.toml"), "{}", path.display());
    }
}
