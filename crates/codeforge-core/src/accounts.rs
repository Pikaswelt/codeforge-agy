use crate::config::{ensure_private_dir, write_private_file, CodeForgePaths};
use crate::usage::{load_weekly_status, WeeklyLimitStatus};
use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountPlan {
    Free,
    Pro,
    #[serde(rename = "Pro (Paid)")]
    ProPaid,
}

impl AccountPlan {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountPlan::Free => "Free",
            AccountPlan::Pro => "Pro",
            AccountPlan::ProPaid => "Pro (Paid)",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pro (paid)" | "pro_paid" | "paid" => AccountPlan::ProPaid,
            "pro" => AccountPlan::Pro,
            _ => AccountPlan::Free,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub id: String,
    pub name: String,
    pub email: String,
    pub plan: String,
    pub is_main: bool,
    pub logged_in: bool,
    pub home_path: String,
    pub weekly: WeeklyLimitStatus,
}

pub fn validate_account_id(id: &str) -> Result<()> {
    if id == "-" {
        return Ok(());
    }
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        bail!("Ungueltige Account-ID: {}", id);
    }
    Ok(())
}

pub fn account_name(paths: &CodeForgePaths, id: &str) -> String {
    if id == "-" {
        return "Hauptlogin".to_string();
    }
    let name_file = paths.home_for(id).join(".codeforge-name");
    std::fs::read_to_string(name_file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| id.to_string())
}

pub fn account_email(paths: &CodeForgePaths, id: &str) -> String {
    let home = paths.home_for(id);
    let log_dir = home.join(".gemini").join("antigravity-cli").join("log");
    if !log_dir.is_dir() {
        return String::new();
    }

    let mut logs: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&log_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("log") {
                return None;
            }
            let mtime = e.metadata().ok()?.modified().ok()?;
            Some((mtime, p))
        })
        .collect();

    // Newest 5 files, then inspect oldest->newest so the final match is the most recent login/logout.
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    logs.truncate(5);
    logs.reverse();

    static AUTH_RE: OnceLock<Regex> = OnceLock::new();
    let re = AUTH_RE.get_or_init(|| {
        Regex::new(r"(authenticated successfully as ([^\s]+@[^\s]+)|Logging out current user)")
            .unwrap()
    });

    let mut result = String::new();
    for (_, file) in logs {
        let text = read_tail_utf8(&file, 512 * 1024);
        for line in text.lines() {
            if let Some(caps) = re.captures(line) {
                if let Some(email) = caps.get(2) {
                    result = email.as_str().to_string();
                } else {
                    result.clear();
                }
            }
        }
    }
    result
}

fn read_tail_utf8(path: &Path, max_bytes: u64) -> String {
    let Ok(mut f) = File::open(path) else {
        return String::new();
    };
    let Ok(meta) = f.metadata() else {
        return String::new();
    };
    let len = meta.len();
    if len > max_bytes {
        let _ = f.seek(SeekFrom::Start(len - max_bytes));
    }
    let mut buf = Vec::new();
    if f.read_to_end(&mut buf).is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&buf).into_owned()
}

pub fn account_plan(paths: &CodeForgePaths, id: &str) -> AccountPlan {
    let home = paths.home_for(id);
    if let Ok(raw) = std::fs::read_to_string(home.join(".codeforge-plan")) {
        if !raw.trim().is_empty() {
            return AccountPlan::from_str_lossy(&raw);
        }
    }

    let nux = home
        .join(".gemini")
        .join("antigravity-cli")
        .join("cache")
        .join("nux_state.json");
    if let Ok(raw) = std::fs::read_to_string(nux) {
        static RE_PAID: OnceLock<Regex> = OnceLock::new();
        static RE_PRO: OnceLock<Regex> = OnceLock::new();
        static RE_FREE: OnceLock<Regex> = OnceLock::new();
        if RE_PAID
            .get_or_init(|| Regex::new(r"\[[^\]]*\b77\b").unwrap())
            .is_match(&raw)
        {
            return AccountPlan::ProPaid;
        }
        if RE_PRO
            .get_or_init(|| Regex::new(r"\[[^\]]*\b48\b").unwrap())
            .is_match(&raw)
        {
            return AccountPlan::Pro;
        }
        if RE_FREE
            .get_or_init(|| Regex::new(r"\[[^\]]*\b(?:73|75)\b").unwrap())
            .is_match(&raw)
        {
            return AccountPlan::Free;
        }
    }
    AccountPlan::Free
}

/// Lists saved account IDs sorted by creation/mtime ascending, deduplicated by lowercase email.
pub fn list_account_ids(paths: &CodeForgePaths) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(&paths.accounts_root) else {
        return Vec::new();
    };

    let mut dirs: Vec<(SystemTime, String)> = entries
        .flatten()
        .filter_map(|e| {
            let ft = e.file_type().ok()?;
            if !ft.is_dir() {
                return None;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || validate_account_id(&name).is_err() {
                return None;
            }
            let meta = e.metadata().ok()?;
            let ts = meta
                .created()
                .or_else(|_| meta.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Some((ts, name))
        })
        .collect();

    dirs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut seen_emails = HashSet::new();
    let mut out = Vec::new();
    for (_, id) in dirs {
        let email = account_email(paths, &id);
        if !email.is_empty() {
            let key = email.to_ascii_lowercase();
            if !seen_emails.insert(key) {
                continue;
            }
        }
        out.push(id);
    }
    out
}

pub fn has_token_file(paths: &CodeForgePaths, id: &str) -> bool {
    paths
        .home_for(id)
        .join(".gemini")
        .join("antigravity-cli")
        .join("antigravity-oauth-token")
        .is_file()
}

pub fn is_email_in_accounts(paths: &CodeForgePaths, target: &str) -> bool {
    let target = target.trim().to_ascii_lowercase();
    if target.is_empty() {
        return false;
    }
    list_account_ids(paths)
        .into_iter()
        .any(|id| account_email(paths, &id).to_ascii_lowercase() == target)
}

pub fn build_account_info(paths: &CodeForgePaths, id: &str) -> AccountInfo {
    let email = account_email(paths, id);
    let logged_in = !email.is_empty() || has_token_file(paths, id);
    let weekly = if !email.is_empty() || id == "-" {
        load_weekly_status(paths, id)
    } else {
        WeeklyLimitStatus::default()
    };

    AccountInfo {
        id: id.to_string(),
        name: account_name(paths, id),
        email,
        plan: account_plan(paths, id).as_str().to_string(),
        is_main: id == "-",
        logged_in,
        home_path: paths.home_for(id).to_string_lossy().to_string(),
        weekly,
    }
}

pub fn list_accounts(paths: &CodeForgePaths, include_main: bool) -> Vec<AccountInfo> {
    let mut out = Vec::new();
    if include_main {
        let main_email = account_email(paths, "-");
        if main_email.is_empty() || !is_email_in_accounts(paths, &main_email) {
            out.push(build_account_info(paths, "-"));
        }
    }
    for id in list_account_ids(paths) {
        out.push(build_account_info(paths, &id));
    }
    out
}

pub fn slugify_account_id(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = true;
    for ch in name.chars() {
        let low = ch.to_ascii_lowercase();
        if low.is_ascii_alphanumeric() {
            slug.push(low);
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "account".to_string()
    } else {
        trimmed
    }
}

pub fn add_account(paths: &CodeForgePaths, raw_name: &str) -> Result<AccountInfo> {
    paths.ensure_dirs()?;
    let trimmed = raw_name.trim();
    let display_name = if trimmed.is_empty() {
        format!("Account {}", list_account_ids(paths).len() + 1)
    } else {
        trimmed.to_string()
    };

    let base = slugify_account_id(&display_name);
    let mut id = base.clone();
    let mut n = 2usize;
    while paths.accounts_root.join(&id).exists() {
        id = format!("{}-{}", base, n);
        n += 1;
    }

    let home = paths.home_for(&id);
    ensure_private_dir(&home)?;
    write_private_file(&home.join(".codeforge-name"), display_name.as_bytes())?;
    let _ = seed_account(&paths.real_home, &home);
    Ok(build_account_info(paths, &id))
}

pub fn rename_account(paths: &CodeForgePaths, id: &str, new_name: &str) -> Result<()> {
    if id == "-" {
        bail!("Der Hauptlogin kann nicht umbenannt werden.");
    }
    validate_account_id(id)?;
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        bail!("Name darf nicht leer sein.");
    }
    let home = paths.home_for(id);
    if !home.is_dir() {
        bail!("Account \"{}\" nicht gefunden.", id);
    }
    write_private_file(&home.join(".codeforge-name"), trimmed.as_bytes())
}

pub fn set_account_plan(paths: &CodeForgePaths, id: &str, plan: AccountPlan) -> Result<()> {
    validate_account_id(id)?;
    let home = paths.home_for(id);
    if !home.is_dir() {
        bail!("Account \"{}\" nicht gefunden.", id);
    }
    write_private_file(&home.join(".codeforge-plan"), plan.as_str().as_bytes())
}

pub fn logout_account(paths: &CodeForgePaths, id: &str) -> Result<()> {
    if id == "-" {
        bail!("Hauptlogin wird nicht ueber CodeForge abgemeldet.");
    }
    validate_account_id(id)?;
    let home = paths.home_for(id);
    let token = home
        .join(".gemini")
        .join("antigravity-cli")
        .join("antigravity-oauth-token");
    if token.exists() {
        std::fs::remove_file(token)?;
    }
    let cache = paths.weekly_cache_file(id);
    if cache.exists() {
        let _ = std::fs::remove_file(cache);
    }
    Ok(())
}

pub fn remove_account(paths: &CodeForgePaths, id: &str) -> Result<()> {
    if id == "-" {
        bail!("Der Hauptlogin kann nicht geloescht werden.");
    }
    validate_account_id(id)?;
    let home = paths.home_for(id);
    if home.is_dir() {
        std::fs::remove_dir_all(&home)
            .with_context(|| format!("Konnte {} nicht loeschen", home.display()))?;
    }
    let cache = paths.weekly_cache_file(id);
    if cache.exists() {
        let _ = std::fs::remove_file(cache);
    }
    Ok(())
}

pub fn resolve_account(paths: &CodeForgePaths, query: &str) -> Result<String> {
    let q = query.trim();
    if q == "0" || q == "-" || q.eq_ignore_ascii_case("main") || q.eq_ignore_ascii_case("hauptlogin")
    {
        return Ok("-".to_string());
    }
    let ids = list_account_ids(paths);
    if let Ok(num) = q.parse::<usize>() {
        if num >= 1 && num <= ids.len() {
            return Ok(ids[num - 1].clone());
        }
    }
    let low = q.to_ascii_lowercase();
    for id in &ids {
        if id == q
            || account_name(paths, id).to_ascii_lowercase() == low
            || account_email(paths, id).to_ascii_lowercase() == low
        {
            return Ok(id.clone());
        }
    }
    bail!("Account \"{}\" nicht gefunden.", query)
}

/// Shares preferences, skills, plugins, and MCP config from the main home without copying login data.
pub fn seed_account(real_home: &Path, account_home: &Path) -> Result<()> {
    let real_gemini = real_home.join(".gemini");
    let target_gemini = account_home.join(".gemini");
    ensure_private_dir(&target_gemini.join("antigravity-cli"))?;
    ensure_private_dir(&target_gemini.join("config"))?;

    let src_settings = real_gemini.join("antigravity-cli").join("settings.json");
    let dst_settings = target_gemini.join("antigravity-cli").join("settings.json");
    if src_settings.is_file() && !dst_settings.exists() {
        let _ = std::fs::copy(&src_settings, &dst_settings);
    }

    let shared = [
        ("GEMINI.md", false),
        ("config/skills", true),
        ("config/plugins", true),
        ("config/mcp_config.json", false),
        ("antigravity-cli/bin", true),
    ];

    for (rel, is_dir) in shared {
        let src = real_gemini.join(rel);
        let dst = target_gemini.join(rel);
        if !src.exists() || dst.exists() {
            continue;
        }
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        #[cfg(unix)]
        {
            let _ = is_dir;
            let _ = std::os::unix::fs::symlink(&src, &dst);
        }
        #[cfg(windows)]
        {
            let linked = if is_dir {
                std::os::windows::fs::symlink_dir(&src, &dst).is_ok()
            } else {
                std::os::windows::fs::symlink_file(&src, &dst).is_ok()
            };
            // On Windows without Developer Mode / admin rights, fall back to copying config files/dirs.
            if !linked {
                if is_dir {
                    let _ = copy_dir_recursive(&src, &dst);
                } else {
                    let _ = std::fs::copy(&src, &dst);
                }
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            let _ = std::fs::copy(entry.path(), target);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn account_lifecycle_and_email_detection() {
        let tmp = tempdir().unwrap();
        let paths = CodeForgePaths::from_roots(tmp.path().join("home"), tmp.path().join("cf"));
        let created = add_account(&paths, "Alt Account 1").unwrap();
        assert_eq!(created.id, "alt-account-1");
        assert_eq!(created.name, "Alt Account 1");
        assert_eq!(created.plan, "Free");

        let log_dir = paths
            .home_for(&created.id)
            .join(".gemini")
            .join("antigravity-cli")
            .join("log");
        std::fs::create_dir_all(&log_dir).unwrap();
        std::fs::write(
            log_dir.join("cli-1.log"),
            "2026-12-01 authenticated successfully as test@example.com\n",
        )
        .unwrap();

        assert_eq!(account_email(&paths, &created.id), "test@example.com");
        set_account_plan(&paths, &created.id, AccountPlan::ProPaid).unwrap();
        assert_eq!(account_plan(&paths, &created.id), AccountPlan::ProPaid);

        rename_account(&paths, &created.id, "Main Alt").unwrap();
        assert_eq!(account_name(&paths, &created.id), "Main Alt");
        assert_eq!(resolve_account(&paths, "main alt").unwrap(), created.id);

        remove_account(&paths, &created.id).unwrap();
        assert!(list_account_ids(&paths).is_empty());
    }
}
