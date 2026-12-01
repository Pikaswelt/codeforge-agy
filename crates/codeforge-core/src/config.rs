use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const WEEKLY_COOLDOWN_SECS: i64 = 3600;

#[derive(Debug, Clone)]
pub struct CodeForgePaths {
    pub real_home: PathBuf,
    pub codeforge_home: PathBuf,
    pub accounts_root: PathBuf,
    pub weekly_cache_dir: PathBuf,
    pub settings_file: PathBuf,
}

impl CodeForgePaths {
    pub fn detect() -> Self {
        let real_home = std::env::var_os("CODEFORGE_REAL_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));

        let codeforge_home = std::env::var_os("CODEFORGE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| real_home.join(".codeforge"));

        Self::from_roots(real_home, codeforge_home)
    }

    pub fn from_roots(real_home: PathBuf, codeforge_home: PathBuf) -> Self {
        let accounts_root = codeforge_home.join("agy-accounts");
        let weekly_cache_dir = codeforge_home.join("weekly-limits");
        let settings_file = codeforge_home.join("gui-settings.json");
        Self {
            real_home,
            codeforge_home,
            accounts_root,
            weekly_cache_dir,
            settings_file,
        }
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        ensure_private_dir(&self.codeforge_home)?;
        ensure_private_dir(&self.accounts_root)?;
        ensure_private_dir(&self.weekly_cache_dir)?;
        Ok(())
    }

    pub fn weekly_cache_file(&self, id: &str) -> PathBuf {
        if id == "-" {
            self.weekly_cache_dir.join("_main")
        } else {
            self.weekly_cache_dir.join(id)
        }
    }

    pub fn home_for(&self, id: &str) -> PathBuf {
        if id == "-" {
            self.real_home.clone()
        } else {
            self.accounts_root.join(id)
        }
    }

    pub fn chat_history_dir(&self, account_id: &str) -> PathBuf {
        let dir_name = if account_id == "-" { "_main" } else { account_id };
        self.codeforge_home.join("chat-history").join(dir_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub agy_path: String,
    #[serde(default)]
    pub default_cwd: String,
    #[serde(default = "default_true")]
    pub dangerous_skip_permissions: bool,
    #[serde(default)]
    pub extra_args: String,
    #[serde(default = "default_shell_pref")]
    pub windows_shell: String, // "wt" | "powershell" | "cmd"
    #[serde(default)]
    pub username: String,
    #[serde(default = "default_model")]
    pub default_model: String,
    #[serde(default = "default_effort")]
    pub default_effort: String,
    #[serde(default = "default_mode")]
    pub default_mode: String,
}

fn default_true() -> bool {
    true
}

fn default_shell_pref() -> String {
    "wt".to_string()
}

fn default_model() -> String {
    "gemini-4-hydrogen-high".to_string()
}

fn default_effort() -> String {
    "high".to_string()
}

fn default_mode() -> String {
    "accept-edits".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            agy_path: String::new(),
            default_cwd: String::new(),
            dangerous_skip_permissions: true,
            extra_args: String::new(),
            windows_shell: default_shell_pref(),
            username: String::new(),
            default_model: default_model(),
            default_effort: default_effort(),
            default_mode: default_mode(),
        }
    }
}

impl AppSettings {
    pub fn load(paths: &CodeForgePaths) -> Self {
        std::fs::read_to_string(&paths.settings_file)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &CodeForgePaths) -> Result<()> {
        paths.ensure_dirs()?;
        let json = serde_json::to_string_pretty(self)?;
        write_private_file(&paths.settings_file, json.as_bytes())?;
        Ok(())
    }

    pub fn resolved_cwd(&self, paths: &CodeForgePaths) -> PathBuf {
        let trimmed = self.default_cwd.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_dir() {
                return p;
            }
        }
        paths.real_home.clone()
    }

    pub fn agy_args(&self, extra: &[String]) -> Vec<String> {
        let mut args = Vec::new();
        if self.dangerous_skip_permissions {
            args.push("--dangerously-skip-permissions".to_string());
        }
        if !self.extra_args.trim().is_empty() {
            args.extend(split_shell_words(&self.extra_args));
        }
        args.extend(extra.iter().cloned());
        args
    }
}

pub fn split_shell_words(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escape = false;

    for ch in input.chars() {
        if escape {
            current.push(ch);
            escape = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escape = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

pub fn ensure_private_dir(path: &Path) -> Result<()> {
    let existed = path.exists();
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(windows)]
    if !existed {
        apply_windows_private_acl(path, true);
    }
    let _ = existed;
    Ok(())
}

pub fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err.into());
    }
    #[cfg(windows)]
    apply_windows_private_acl(path, false);
    Ok(())
}

#[cfg(windows)]
fn apply_windows_private_acl(path: &Path, is_dir: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let username = std::env::var("USERNAME").unwrap_or_default();
    if username.is_empty() {
        return;
    }
    let principal = match std::env::var("USERDOMAIN") {
        Ok(dom) if !dom.is_empty() => format!("{}\\{}", dom, username),
        _ => username,
    };
    let grant = if is_dir {
        format!("{}:(OI)(CI)F", principal)
    } else {
        format!("{}:F", principal)
    };
    let _ = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r", &grant])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_args() {
        assert_eq!(
            split_shell_words(r#"--model "gemini 3" -c"#),
            vec!["--model", "gemini 3", "-c"]
        );
    }
}
