use crate::accounts::seed_account;
use crate::config::CodeForgePaths;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyDiscovery {
    pub found: bool,
    pub path: Option<String>,
    pub source: String,
    pub platform: &'static str,
}

pub fn discover_agy(custom_path: Option<&str>, paths: &CodeForgePaths) -> AgyDiscovery {
    let platform = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };

    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return AgyDiscovery {
                found: true,
                path: Some(p.to_string_lossy().to_string()),
                source: "settings".to_string(),
                platform,
            };
        }
        if let Ok(resolved) = which::which(custom) {
            return AgyDiscovery {
                found: true,
                path: Some(resolved.to_string_lossy().to_string()),
                source: "settings".to_string(),
                platform,
            };
        }
    }

    if let Ok(env_bin) = std::env::var("CODEFORGE_AGY_BIN") {
        let p = PathBuf::from(env_bin.trim());
        if p.is_file() {
            return AgyDiscovery {
                found: true,
                path: Some(p.to_string_lossy().to_string()),
                source: "env".to_string(),
                platform,
            };
        }
    }

    if let Ok(found) = which::which("agy") {
        return AgyDiscovery {
            found: true,
            path: Some(found.to_string_lossy().to_string()),
            source: "PATH".to_string(),
            platform,
        };
    }

    for candidate in platform_candidates(paths) {
        if candidate.is_file() {
            return AgyDiscovery {
                found: true,
                path: Some(candidate.to_string_lossy().to_string()),
                source: "probe".to_string(),
                platform,
            };
        }
    }

    AgyDiscovery {
        found: false,
        path: None,
        source: "missing".to_string(),
        platform,
    }
}

fn platform_candidates(paths: &CodeForgePaths) -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        for name in ["agy.exe", "agy.cmd", "agy.bat"] {
            out.push(paths.real_home.join(".local").join("bin").join(name));
            out.push(
                paths
                    .real_home
                    .join(".gemini")
                    .join("antigravity-cli")
                    .join("bin")
                    .join(name),
            );
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let l = PathBuf::from(local);
            out.push(l.join("Programs").join("antigravity").join("agy.exe"));
            out.push(l.join("Programs").join("Antigravity").join("agy.exe"));
            out.push(l.join("antigravity").join("agy.exe"));
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            let a = PathBuf::from(appdata);
            out.push(a.join("npm").join("agy.cmd"));
            out.push(a.join("npm").join("agy.exe"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            out.push(PathBuf::from(pf).join("Antigravity").join("agy.exe"));
        }
    }
    #[cfg(not(windows))]
    {
        out.push(paths.real_home.join(".local/bin/agy"));
        out.push(paths.real_home.join(".gemini/antigravity-cli/bin/agy"));
        out.push(PathBuf::from("/usr/local/bin/agy"));
        out.push(PathBuf::from("/usr/bin/agy"));
    }
    out
}

/// Builds environment variables that isolate `agy` OAuth storage per account on both Windows & Linux.
///
/// On Windows, `agy` stores credentials in the shared Windows Credential Manager unless it detects
/// an SSH session (`SSH_CONNECTION`/`SSH_CLIENT`/`SSH_TTY`) — in which case it writes
/// `antigravity-oauth-token` inside `$HOME/.gemini/antigravity-cli/`.
pub fn isolated_env_pairs(paths: &CodeForgePaths, id: &str) -> Vec<(String, String)> {
    let mut env = BTreeMap::new();
    if id == "-" {
        env.insert(
            "HOME".to_string(),
            paths.real_home.to_string_lossy().to_string(),
        );
        #[cfg(windows)]
        env.insert(
            "USERPROFILE".to_string(),
            paths.real_home.to_string_lossy().to_string(),
        );
        return env.into_iter().collect();
    }

    let home = paths.home_for(id);
    let _ = seed_account(&paths.real_home, &home);
    let home_str = home.to_string_lossy().to_string();

    env.insert("HOME".to_string(), home_str.clone());
    env.insert("USERPROFILE".to_string(), home_str);
    env.insert(
        "SSH_CONNECTION".to_string(),
        "127.0.0.1 0 127.0.0.1 0".to_string(),
    );
    env.insert("SSH_CLIENT".to_string(), "127.0.0.1 0 0".to_string());
    env.insert("SSH_TTY".to_string(), "codeforge-agy".to_string());

    let gitconfig = paths.real_home.join(".gitconfig");
    if gitconfig.exists() && std::env::var_os("GIT_CONFIG_GLOBAL").is_none() {
        env.insert(
            "GIT_CONFIG_GLOBAL".to_string(),
            gitconfig.to_string_lossy().to_string(),
        );
    }
    let npmrc = paths.real_home.join(".npmrc");
    if npmrc.exists() && std::env::var_os("NPM_CONFIG_USERCONFIG").is_none() {
        env.insert(
            "NPM_CONFIG_USERCONFIG".to_string(),
            npmrc.to_string_lossy().to_string(),
        );
    }
    env.into_iter().collect()
}

pub fn apply_env_to_command(cmd: &mut Command, pairs: &[(String, String)]) {
    // On Windows environment variables are case-insensitive; remove conflicting keys first.
    #[cfg(windows)]
    {
        for (k, _) in pairs {
            for (existing_k, _) in std::env::vars() {
                if existing_k.eq_ignore_ascii_case(k) && existing_k != *k {
                    cmd.env_remove(&existing_k);
                }
            }
        }
    }
    for (k, v) in pairs {
        cmd.env(k, v);
    }
}

pub fn command_for_agy(agy_bin: &Path, args: &[String]) -> Command {
    #[cfg(windows)]
    {
        let ext = agy_bin
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "cmd" || ext == "bat" {
            let mut cmd = Command::new("cmd.exe");
            cmd.arg("/C").arg(agy_bin);
            cmd.args(args);
            return cmd;
        }
    }
    let mut cmd = Command::new(agy_bin);
    cmd.args(args);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_env_sets_ssh_and_home() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = CodeForgePaths::from_roots(tmp.path().join("home"), tmp.path().join("cf"));
        std::fs::create_dir_all(paths.home_for("alt1")).unwrap();
        let pairs: BTreeMap<String, String> =
            isolated_env_pairs(&paths, "alt1").into_iter().collect();
        assert_eq!(
            pairs.get("HOME").unwrap(),
            &paths.home_for("alt1").to_string_lossy().to_string()
        );
        assert_eq!(
            pairs.get("USERPROFILE").unwrap(),
            &paths.home_for("alt1").to_string_lossy().to_string()
        );
        assert_eq!(pairs.get("SSH_TTY").unwrap(), "codeforge-agy");
        assert!(pairs.contains_key("SSH_CONNECTION"));
    }
}
