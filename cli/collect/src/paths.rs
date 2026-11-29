//! Where the config file is when `--config` and `QLOUDPULSE_COLLECT_CONFIG` name none: `qloudpulse-collect.toml` in
//! the qloudpulse config directory (`$XDG_CONFIG_HOME/qloudpulse` or `~/.config/qloudpulse`, `%APPDATA%\qloudpulse`
//! on Windows), the directory `qloudpulse-stack` keeps its `credentials` in.
//!
//! A `qloudpulse-collect.toml` in the working folder is never used on its own: only when it is named. A config
//! decides the program `[deliver.command]` runs, where bundles go, what is redacted, the key pseudonyms are made
//! with, the public key bundles are encrypted to, the role assumed and where files are written, so a file that merely
//! happens to be in the folder (a shared folder, a cloned repository) must decide none of it. With one there and no
//! config named, the client refuses ([`Unnamed::InWorkingFolder`]) rather than pick the default silently: a setup
//! from before this rule would otherwise get another key, and with it other pseudonyms.
//!
//! The files a config names by relative path sit beside it. What the client writes as it runs goes to the state
//! directory instead ([`state_dir`]), unless the config names `work_dir` or `output_dir`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The config file's name, in the config directory.
pub const CONFIG_FILE: &str = "qloudpulse-collect.toml";

/// The environment variable that names the config file, as `--config` does.
pub const CONFIG_ENV: &str = "QLOUDPULSE_COLLECT_CONFIG";

/// Why no config file can be chosen when none is named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unnamed {
    /// [`CONFIG_FILE`] is in the working folder, where it is used only when named. `default` is the config
    /// directory's file, when there is a home to find it in.
    InWorkingFolder { default: Option<PathBuf> },
    /// No home directory, so no config directory.
    NoHome,
}

impl std::fmt::Display for Unnamed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unnamed::InWorkingFolder { default } => {
                write!(
                    f,
                    "{CONFIG_FILE} is in this folder, and a config in the working folder is used only when you name \
                     it. To keep using it: --config ./{CONFIG_FILE}, or {CONFIG_ENV}=./{CONFIG_FILE} (the key and the \
                     view token it names stay where they are, so no pseudonym changes). To use "
                )?;
                match default {
                    Some(d) => write!(
                        f,
                        "the default instead: --config {}, or run from another folder.",
                        d.display()
                    ),
                    None => write!(f, "another one: --config <file>."),
                }
            }
            Unnamed::NoHome => write!(
                f,
                "no config file is named, and there is no home directory to find the default in; name one with \
                 --config <file> or {CONFIG_ENV}"
            ),
        }
    }
}

impl std::error::Error for Unnamed {}

/// The config file to use when none is named: the config directory's. Refused while [`CONFIG_FILE`] is in the
/// working folder, unless that is the config directory's own file.
pub fn default_config() -> Result<PathBuf, Unnamed> {
    let here = Path::new(CONFIG_FILE);
    resolve(
        here.is_file(),
        |default| same_file(here, default),
        |name| std::env::var_os(name),
        cfg!(windows),
    )
}

/// Whether two paths are one file, links followed. A path that cannot be read is no file's twin.
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// [`default_config`] with the working folder's file, the environment and the platform given. `is_default` says
/// whether the working folder's file is the path it is given, the default one.
fn resolve(
    in_working_folder: bool,
    is_default: impl Fn(&Path) -> bool,
    var: impl Fn(&str) -> Option<OsString>,
    windows: bool,
) -> Result<PathBuf, Unnamed> {
    let default = config_dir(var, windows).map(|d| d.join(CONFIG_FILE));
    if in_working_folder && !default.as_deref().is_some_and(is_default) {
        return Err(Unnamed::InWorkingFolder { default });
    }
    default.ok_or(Unnamed::NoHome)
}

/// The qloudpulse config directory, as `qloudpulse_stack::credentials::config_dir` finds it. Kept here too because
/// a build without the `upload` feature has no qloudpulse-stack in it. A relative value counts as unset.
fn config_dir(var: impl Fn(&str) -> Option<OsString>, windows: bool) -> Option<PathBuf> {
    let absolute = |v: OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    let base = if windows {
        var("APPDATA").and_then(absolute)?
    } else {
        var("XDG_CONFIG_HOME")
            .and_then(absolute)
            .or_else(|| var("HOME").and_then(absolute).map(|h| h.join(".config")))?
    };
    Some(base.join("qloudpulse"))
}

/// The qloudpulse state directory, for what the client writes as it runs (raw snapshots, bundles, the delivery
/// state): `$XDG_STATE_HOME/qloudpulse` or `~/.local/state/qloudpulse`, `%LOCALAPPDATA%\qloudpulse` on Windows. Never
/// the config directory: what is there is config and secrets you back up, not data that churns. `None` with no home,
/// and always in this crate's unit tests, so they never write to the real one.
pub fn state_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    state_dir_from(|name| std::env::var_os(name), cfg!(windows))
}

fn state_dir_from(var: impl Fn(&str) -> Option<OsString>, windows: bool) -> Option<PathBuf> {
    let absolute = |v: OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    let base = if windows {
        var("LOCALAPPDATA").and_then(absolute)?
    } else {
        var("XDG_STATE_HOME")
            .and_then(absolute)
            .or_else(|| var("HOME").and_then(absolute).map(|h| h.join(".local").join("state")))?
    };
    Some(base.join("qloudpulse"))
}

/// Where a source keeps its files in the state directory: one directory per `source_id`, so two configs on one
/// machine never share bundles or a delivery state.
pub fn source_state_dir(state_dir: &Path, source_id: &str) -> PathBuf {
    state_dir.join("collect").join(source_id)
}

/// Creates the config file's directory if it is missing: 0700 on Unix, since the key and the view token go there.
pub fn create_parent(config: &Path) -> std::io::Result<()> {
    let Some(dir) = config.parent().filter(|d| !d.as_os_str().is_empty()) else {
        return Ok(());
    };
    if dir.exists() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

/// What the client writes into every data folder it creates, as `.gitignore`: the `*` covers the file itself too, so
/// `git status` shows nothing of the folder.
pub const DATA_DIR_GITIGNORE: &str = "\
# Written by qloudpulse-collect. Raw snapshots and bundles hold your account data and do not belong in a git
# repository, whichever one this folder happens to be in.
*
";

/// Creates a folder the client keeps data in (raw snapshots, bundles and their delivery state), with its parents.
/// Two things make it safe wherever a config puts it:
///
/// - It is private to the user: 0700 on Unix, set again on a folder that was already there. On Windows the
///   profile folder's own ACL is what protects it.
/// - It ignores itself: a `.gitignore` holding `*`, so a `git add -A` in a repository the folder is in takes
///   nothing from it. One that is already there, yours or an earlier run's, is left as it is.
pub fn create_data_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir)?.permissions().mode() & 0o777;
        if mode != 0o700 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    let ignore = dir.join(".gitignore");
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&ignore) {
        Ok(mut file) => std::io::Write::write_all(&mut file, DATA_DIR_GITIGNORE.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

/// The git work tree `path` is in, if any: the nearest folder above it that holds a `.git` (a folder, or the file a
/// linked work tree and a submodule have). Found by looking, without running git, so it does not know what the
/// repository ignores.
pub fn git_work_tree(path: &Path) -> Option<PathBuf> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = dir.canonicalize().ok()?;
    dir.ancestors().find(|d| d.join(".git").exists()).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs.iter().map(|(k, v)| (k.to_string(), (*v).into())).collect();
        move |name| map.get(name).cloned()
    }

    /// The working folder's file is not the default one.
    fn other(_: &Path) -> bool {
        false
    }

    #[test]
    fn a_file_in_the_working_folder_is_refused_not_used() {
        let found = resolve(
            true,
            other,
            env(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/home/u")]),
            false,
        );
        let default = PathBuf::from("/xdg/qloudpulse/qloudpulse-collect.toml");
        assert_eq!(
            found,
            Err(Unnamed::InWorkingFolder {
                default: Some(default.clone())
            })
        );
        // What to do is in the message: name it to keep it, or name the default.
        let said = found.unwrap_err().to_string();
        assert!(said.contains("--config ./qloudpulse-collect.toml"), "{said}");
        assert!(
            said.contains("QLOUDPULSE_COLLECT_CONFIG=./qloudpulse-collect.toml"),
            "{said}"
        );
        assert!(said.contains(&format!("--config {}", default.display())), "{said}");
    }

    #[test]
    fn the_config_directory_is_the_working_folder() {
        // Run from ~/.config/qloudpulse itself: the file there is the default, not a stray one.
        let found = resolve(true, |_| true, env(&[("HOME", "/home/u")]), false);
        assert_eq!(
            found,
            Ok(PathBuf::from("/home/u/.config/qloudpulse/qloudpulse-collect.toml"))
        );
    }

    #[test]
    fn xdg_config_home_then_home_dot_config() {
        let xdg = resolve(
            false,
            other,
            env(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/home/u")]),
            false,
        );
        assert_eq!(xdg, Ok(PathBuf::from("/xdg/qloudpulse/qloudpulse-collect.toml")));
        let home = resolve(false, other, env(&[("HOME", "/home/u")]), false);
        assert_eq!(
            home,
            Ok(PathBuf::from("/home/u/.config/qloudpulse/qloudpulse-collect.toml"))
        );
    }

    #[test]
    fn a_relative_xdg_config_home_counts_as_unset() {
        let found = resolve(
            false,
            other,
            env(&[("XDG_CONFIG_HOME", "rel"), ("HOME", "/home/u")]),
            false,
        );
        assert_eq!(
            found,
            Ok(PathBuf::from("/home/u/.config/qloudpulse/qloudpulse-collect.toml"))
        );
    }

    #[test]
    fn appdata_on_windows() {
        let found = resolve(
            false,
            other,
            env(&[("APPDATA", "/appdata"), ("XDG_CONFIG_HOME", "/xdg")]),
            true,
        );
        assert_eq!(found, Ok(PathBuf::from("/appdata/qloudpulse/qloudpulse-collect.toml")));
    }

    #[test]
    fn no_home_is_refused_and_never_the_working_folder() {
        assert_eq!(resolve(false, other, env(&[]), false), Err(Unnamed::NoHome));
        let said = Unnamed::NoHome.to_string();
        assert!(said.contains("--config") && said.contains(CONFIG_ENV), "{said}");
        // A file in the working folder is not picked up for want of a home either.
        let found = resolve(true, other, env(&[]), false);
        assert_eq!(found, Err(Unnamed::InWorkingFolder { default: None }));
        assert!(found.unwrap_err().to_string().contains("--config <file>"));
    }

    #[test]
    fn same_file_follows_links_and_takes_no_missing_path() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join(CONFIG_FILE);
        std::fs::write(&file, "").unwrap();
        assert!(same_file(&file, &tmp.path().join(".").join(CONFIG_FILE)));
        assert!(!same_file(&file, &tmp.path().join("missing.toml")));
    }

    #[test]
    fn state_dir_is_xdg_state_home_then_local_state() {
        let xdg = state_dir_from(env(&[("XDG_STATE_HOME", "/st"), ("HOME", "/home/u")]), false);
        assert_eq!(xdg, Some(PathBuf::from("/st/qloudpulse")));
        let home = state_dir_from(env(&[("XDG_STATE_HOME", "rel"), ("HOME", "/home/u")]), false);
        assert_eq!(home, Some(PathBuf::from("/home/u/.local/state/qloudpulse")));
        let windows = state_dir_from(env(&[("LOCALAPPDATA", "/local"), ("HOME", "/home/u")]), true);
        assert_eq!(windows, Some(PathBuf::from("/local/qloudpulse")));
        assert_eq!(state_dir_from(env(&[]), false), None);
        assert_eq!(state_dir(), None, "unit tests never touch the real state directory");
    }

    #[test]
    fn create_parent_makes_a_private_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("a/qloudpulse/qloudpulse-collect.toml");
        create_parent(&config).unwrap();
        let dir = config.parent().unwrap();
        assert!(dir.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        create_parent(&config).unwrap();
        create_parent(Path::new(CONFIG_FILE)).unwrap();
    }

    #[test]
    fn a_data_dir_is_private_and_ignores_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("state/collect/main/bundles");
        create_data_dir(&dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(".gitignore")).unwrap(),
            DATA_DIR_GITIGNORE
        );
        assert!(DATA_DIR_GITIGNORE.lines().any(|l| l == "*"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir), 0o700);
            assert_eq!(
                mode(&tmp.path().join("state")),
                0o700,
                "the parents it made are private too"
            );
        }
    }

    #[test]
    fn a_data_dir_that_was_there_is_made_private_and_keeps_its_own_gitignore() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("bundles");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(".gitignore"), "*.tgz\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        create_data_dir(&dir).unwrap();
        create_data_dir(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(".gitignore")).unwrap(), "*.tgz\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
    }

    /// With git itself, where there is one: nothing of a data folder shows up as untracked.
    #[test]
    fn git_sees_nothing_in_a_data_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(tmp.path())
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .output()
        };
        if !git(&["init", "-q"]).is_ok_and(|o| o.status.success()) {
            return; // no git on this machine
        }
        let dir = tmp.path().join("bundles");
        create_data_dir(&dir).unwrap();
        std::fs::write(dir.join("qloudpulse-main-2026112107.tgz"), b"x").unwrap();
        std::fs::write(tmp.path().join("seen.txt"), b"x").unwrap();
        let status = git(&["status", "--porcelain", "--untracked-files=all"]).unwrap();
        assert_eq!(String::from_utf8_lossy(&status.stdout), "?? seen.txt\n");
    }

    #[test]
    fn the_git_work_tree_a_file_is_in() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join("a/b")).unwrap();
        assert_eq!(git_work_tree(&repo.join("a/b/qloudpulse-collect.key")), None);
        std::fs::create_dir(repo.join(".git")).unwrap();
        assert_eq!(
            git_work_tree(&repo.join("a/b/qloudpulse-collect.key")),
            Some(repo.clone())
        );
        assert_eq!(git_work_tree(&repo.join("qloudpulse-collect.key")), Some(repo.clone()));
        // A linked work tree and a submodule have a file named .git.
        let linked = root.join("linked");
        std::fs::create_dir(&linked).unwrap();
        std::fs::write(linked.join(".git"), "gitdir: elsewhere\n").unwrap();
        assert_eq!(git_work_tree(&linked.join("k.key")), Some(linked));
        assert_eq!(
            git_work_tree(&root.join("missing/k.key")),
            None,
            "a folder that is not there"
        );
    }
}
