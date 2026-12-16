//! Writing the config file back, for the UI's editors and the sync with qloudpulse: whole or not at all, with the
//! file's mode kept, and only over the text the change was made from.

use crate::config::Config;
use anyhow::{Context, Result};
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The file was edited by someone else between reading it and saving it.
#[derive(Debug)]
pub struct Changed(PathBuf);

impl std::fmt::Display for Changed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} changed on disk after it was read; nothing was saved",
            self.0.display()
        )
    }
}

impl std::error::Error for Changed {}

/// The file itself: a config that is a link, as in a repository of dotfiles, stays one.
fn target(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn directory(file: &Path) -> &Path {
    file.parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Whether [`save`] can replace the config at `path`: its directory takes a new file, and the file itself, when there
/// is one, may be written. A Kubernetes ConfigMap is mounted read-only, and a file made read-only is meant to stay as
/// it is.
pub fn writable(path: &Path) -> bool {
    let file = target(path);
    if let Ok(meta) = std::fs::metadata(&file)
        && (meta.permissions().readonly() || OpenOptions::new().append(true).open(&file).is_err())
    {
        return false;
    }
    let probe = directory(&file).join(format!(".qloudpulse-collect-probe-{}", unique()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn unique() -> String {
    format!("{:016x}", rand::random::<u64>())
}

/// Writes `text` over the config at `path`, unless the file no longer holds `base` ([`Changed`]). A text that does not
/// load is never written. The new file takes the old one's place in one step, so a reader, or a machine that stops
/// half way, finds one or the other.
pub fn save(path: &Path, base: &[u8], text: &str) -> Result<()> {
    Config::parse_at(text.as_bytes(), path).context("the changed config does not load, so it was not saved")?;
    let file = target(path);
    let temporary = file.with_file_name(format!(
        ".{}.{}.new",
        file.file_name().unwrap_or_default().to_string_lossy(),
        unique()
    ));
    let result = replace(path, &file, &temporary, base, text);
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

/// The starter config for a file at `path`, with a source, a key and a view token of its own: what `init` writes.
pub fn starter(path: &Path) -> String {
    let default_dir = crate::paths::default_config_dir();
    crate::config::starter_for(&crate::paths::init_names(path, default_dir.as_deref()))
}

/// Writes the first config at `path`, as `init` does, with the key and the view token it names unless they are there.
/// Refuses to write over a file.
pub fn create(path: &Path, text: &str) -> Result<()> {
    let config = Config::parse_at(text.as_bytes(), path).context("the config does not load, so it was not saved")?;
    crate::paths::create_parent(path).with_context(|| format!("creating the directory for {}", path.display()))?;
    let mut new = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("writing {}", path.display()))?;
    new.write_all(text.as_bytes())
        .and_then(|()| new.sync_all())
        .with_context(|| format!("writing {}", path.display()))?;
    if !config.key_file.exists() {
        crate::pseudonym::Pseudonymizer::create_key(&config.key_file)?;
    }
    if !config.view_token_file.exists() {
        crate::view_token::ViewToken::create(&config.view_token_file)?;
    }
    Ok(())
}

fn replace(path: &Path, file: &Path, temporary: &Path, base: &[u8], text: &str) -> Result<()> {
    let meta = std::fs::metadata(file).with_context(|| format!("reading {}", path.display()))?;
    let mut new = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)
        .with_context(|| format!("writing {}", temporary.display()))?;
    new.write_all(text.as_bytes())
        .and_then(|()| new.set_permissions(meta.permissions()))
        .and_then(|()| new.sync_all())
        .with_context(|| format!("writing {}", temporary.display()))?;
    drop(new);
    // Run as root, the file stays its owner's.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let _ = std::os::unix::fs::chown(temporary, Some(meta.uid()), Some(meta.gid()));
    }
    // Looked at last, so that the moment in which an edit could be lost is as short as it can be.
    let current = std::fs::read(file).with_context(|| format!("reading {}", path.display()))?;
    if current != base {
        return Err(Changed(path.to_path_buf()).into());
    }
    std::fs::rename(temporary, file).with_context(|| format!("replacing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "# mine\nsource_id = \"main\"\n";
    const NEW: &str = "# mine\nsource_id = \"main\"\ncarbon = false\n";

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_first_config_comes_with_its_key_and_never_over_another() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new").join("qloudpulse-collect.toml");
        create(&path, &starter(&path)).unwrap();
        let (config, _) = Config::load(&path).unwrap();
        assert!(config.key_file.exists() && config.view_token_file.exists());
        let key = std::fs::read(&config.key_file).unwrap();
        assert!(create(&path, OLD).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), starter(&path));
        std::fs::remove_file(&path).unwrap();
        create(&path, &starter(&path)).unwrap();
        assert_eq!(
            std::fs::read(&config.key_file).unwrap(),
            key,
            "a key is never made anew"
        );
    }

    #[test]
    fn saves_only_over_what_was_read_and_only_what_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.toml");
        std::fs::write(&path, OLD).unwrap();
        assert!(writable(&path));
        let e = save(&path, b"something else", NEW).unwrap_err();
        assert!(e.downcast_ref::<Changed>().is_some(), "{e:#}");
        let e = save(&path, OLD.as_bytes(), "source_id = \"bad id!\"\n").unwrap_err();
        assert!(format!("{e:#}").contains("does not load"), "{e:#}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), OLD);
        save(&path, OLD.as_bytes(), NEW).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), NEW);
        assert_eq!(files(dir.path()), ["c.toml"], "nothing is left behind");
    }

    #[cfg(unix)]
    #[test]
    fn the_mode_and_a_link_are_kept_and_a_read_only_file_is_not_writable() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let (path, link) = (dir.path().join("real.toml"), dir.path().join("link.toml"));
        std::fs::write(&path, OLD).unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        save(&link, OLD.as_bytes(), NEW).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), NEW);
        assert_eq!(crate::private::mode(&path), 0o640);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o440)).unwrap();
        assert!(!writable(&path) && !writable(&link));
    }
}
