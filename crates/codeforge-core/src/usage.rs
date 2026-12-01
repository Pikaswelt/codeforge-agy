use crate::accounts::{account_email, has_token_file, list_account_ids};
use crate::config::{write_private_file, CodeForgePaths, WEEKLY_COOLDOWN_SECS};
use crate::env::{apply_env_to_command, command_for_agy, discover_agy, isolated_env_pairs};
use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::process::{Child, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyLimitItem {
    pub group: String,
    pub remaining: String,
    pub percent: u8,
    pub reset_epoch: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyLimitStatus {
    pub items: Vec<WeeklyLimitItem>,
    pub fetched_at: Option<i64>,
    pub gemini_reset_epoch: Option<i64>,
    pub reset_label: Option<String>,
    pub needs_refresh: bool,
}

pub fn strip_ansi(input: &str) -> String {
    static ANSI_RE: OnceLock<Regex> = OnceLock::new();
    let re = ANSI_RE.get_or_init(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]").unwrap());
    re.replace_all(input, "").into_owned()
}

pub fn parse_percent(pct: &str) -> u8 {
    let cleaned = pct.trim().trim_end_matches('%').replace(',', ".");
    let val = cleaned.parse::<f64>().unwrap_or(0.0);
    val.round().clamp(0.0, 100.0) as u8
}

pub fn parse_weekly_lines(raw: &str) -> Vec<WeeklyLimitItem> {
    static PCT_RE: OnceLock<Regex> = OnceLock::new();
    static RESET_RE: OnceLock<Regex> = OnceLock::new();
    let pct_re = PCT_RE.get_or_init(|| Regex::new(r"[0-9]+([.,][0-9]+)?%").unwrap());
    let reset_re = RESET_RE.get_or_init(|| {
        Regex::new(r"[0-9]{4}-[0-9]{2}-[0-9]{2}(?:[T \t]+)[0-9]{2}:[0-9]{2}(?::[0-9]{2})?(?:[ \t]*(?:[Zz]|[+-][0-9]{2}:?[0-9]{2}|[A-Za-z][A-Za-z0-9_/+:-]*))?").unwrap()
    });

    let mut out = Vec::new();
    for raw_line in raw.lines() {
        let line = strip_ansi(raw_line);
        let lower = line.to_ascii_lowercase();
        let Some(idx) = lower.find("weekly limit") else {
            continue;
        };
        if idx == 0 {
            continue;
        }
        let mut group = line[..idx].trim().to_string();
        let rest = &line[idx..];
        let Some(pct_match) = pct_re.find(rest) else {
            continue;
        };
        let remaining = pct_match.as_str().to_string();
        let after = &rest[pct_match.end()..];
        let reset_epoch = reset_re
            .find(after)
            .and_then(|m| parse_reset_epoch(m.as_str().trim()));

        let low_grp = group.to_ascii_lowercase();
        if low_grp.starts_with("gemini") {
            group = "Gemini".to_string();
        } else if low_grp.contains("claude") && low_grp.contains("gpt") {
            group = "Claude/GPT".to_string();
        } else if low_grp.ends_with(" models") && group.len() > 7 {
            group.truncate(group.len() - 7);
            group = group.trim().to_string();
        }

        out.push(WeeklyLimitItem {
            group,
            percent: parse_percent(&remaining),
            remaining,
            reset_epoch,
        });
    }
    out
}

pub fn parse_reset_epoch(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.timestamp());
    }
    let normalized = trimmed.replace('\t', " ");
    for fmt in [
        "%Y-%m-%d %H:%M:%S %z",
        "%Y-%m-%d %H:%M %z",
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%dT%H:%M%z",
    ] {
        if let Ok(dt) = DateTime::parse_from_str(&normalized, fmt) {
            return Some(dt.timestamp());
        }
    }
    if normalized.ends_with(" UTC") || normalized.ends_with(" Z") || normalized.ends_with('Z') {
        let stripped = normalized
            .trim_end_matches("UTC")
            .trim_end_matches('Z')
            .trim();
        for fmt in [
            "%Y-%m-%d %H:%M:%S",
            "%Y-%m-%d %H:%M",
            "%Y-%m-%dT%H:%M:%S",
            "%Y-%m-%dT%H:%M",
        ] {
            if let Ok(naive) = NaiveDateTime::parse_from_str(stripped, fmt) {
                return Some(Utc.from_utc_datetime(&naive).timestamp());
            }
        }
    }
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(&normalized, fmt) {
            if let Some(dt) = Local.from_local_datetime(&naive).earliest() {
                return Some(dt.timestamp());
            }
            return Some(Utc.from_utc_datetime(&naive).timestamp());
        }
    }
    None
}

pub fn format_reset_countdown(gemini_reset_epoch: i64, now_epoch: i64) -> String {
    let diff = gemini_reset_epoch - now_epoch;
    if diff <= 0 {
        return "Gemini-Reset faellig".to_string();
    }
    let days = diff / 86400;
    let hours = (diff % 86400) / 3600;
    let mins = ((diff % 3600) / 60).max(1);
    if days > 0 {
        let d_word = if days == 1 { "Tag" } else { "Tagen" };
        format!("Gemini-Reset in {} {}, {} Std.", days, d_word, hours)
    } else if hours > 0 {
        format!("Gemini-Reset in {} Std.", hours)
    } else {
        format!("Gemini-Reset in {} Min.", mins)
    }
}

pub fn load_weekly_status(paths: &CodeForgePaths, id: &str) -> WeeklyLimitStatus {
    let now = Utc::now().timestamp();
    let file = paths.weekly_cache_file(id);
    let Ok(raw) = std::fs::read_to_string(file) else {
        return WeeklyLimitStatus {
            needs_refresh: true,
            ..Default::default()
        };
    };

    let mut lines = raw.lines();
    let fetched_at = lines.next().and_then(|l| l.trim().parse::<i64>().ok());
    let mut items = Vec::new();
    let mut gemini_reset_epoch = None;
    let mut has_gemini = false;

    for line in lines {
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 2 {
            continue;
        }
        let group = parts[0].trim().to_string();
        let remaining = parts[1].trim().to_string();
        if group.is_empty() || remaining.is_empty() {
            continue;
        }
        let reset_epoch = parts.get(2).and_then(|v| v.trim().parse::<i64>().ok());
        if group == "Gemini" {
            has_gemini = true;
            if reset_epoch.is_some() {
                gemini_reset_epoch = reset_epoch;
            }
        }
        items.push(WeeklyLimitItem {
            group,
            percent: parse_percent(&remaining),
            remaining,
            reset_epoch,
        });
    }

    let age = fetched_at.map(|ts| now - ts).unwrap_or(i64::MAX);
    let mut needs_refresh = fetched_at.unwrap_or(0) <= 0 || age >= WEEKLY_COOLDOWN_SECS;
    if has_gemini && gemini_reset_epoch.is_none() {
        needs_refresh = true;
    }
    if let Some(ts) = gemini_reset_epoch {
        if ts > 86400 && ts <= now {
            needs_refresh = true;
        }
    }

    let reset_label = gemini_reset_epoch
        .filter(|&ts| ts > 86400)
        .map(|ts| format_reset_countdown(ts, now));

    WeeklyLimitStatus {
        items,
        fetched_at,
        gemini_reset_epoch,
        reset_label,
        needs_refresh,
    }
}

pub fn refresh_weekly_one(
    paths: &CodeForgePaths,
    id: &str,
    custom_agy_path: Option<&str>,
    force: bool,
) -> WeeklyLimitStatus {
    let current = load_weekly_status(paths, id);
    if !force && !current.needs_refresh {
        return current;
    }
    if id != "-" && !has_token_file(paths, id) {
        return current;
    }
    let discovery = discover_agy(custom_agy_path, paths);
    let Some(bin_str) = discovery.path else {
        return current;
    };

    let args = vec!["-p".to_string(), "/usage".to_string()];
    let mut cmd = command_for_agy(std::path::Path::new(&bin_str), &args);
    let env_pairs = isolated_env_pairs(paths, id);
    apply_env_to_command(&mut cmd, &env_pairs);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    if let Ok(mut child) = cmd.spawn() {
        if let Some(raw_out) = wait_with_timeout(&mut child, Duration::from_secs(14)) {
            let items = parse_weekly_lines(&raw_out);
            let now = Utc::now().timestamp();
            let cache_file = paths.weekly_cache_file(id);
            if !items.is_empty() {
                let mut content = format!("{}\n", now);
                for it in &items {
                    if let Some(ts) = it.reset_epoch {
                        content.push_str(&format!("{}|{}|{}\n", it.group, it.remaining, ts));
                    } else {
                        content.push_str(&format!("{}|{}\n", it.group, it.remaining));
                    }
                }
                let _ = write_private_file(&cache_file, content.as_bytes());
            } else if current.items.is_empty() {
                let _ = write_private_file(&cache_file, format!("{}\n", now).as_bytes());
            }
        }
    }

    load_weekly_status(paths, id)
}

pub fn refresh_all_weekly(
    paths: &CodeForgePaths,
    custom_agy_path: Option<&str>,
    force: bool,
) -> usize {
    let mut refreshed = 0usize;
    let main_email = account_email(paths, "-");
    if !main_email.is_empty() {
        refresh_weekly_one(paths, "-", custom_agy_path, force);
        refreshed += 1;
    }
    for id in list_account_ids(paths) {
        if account_email(paths, &id).is_empty() && !has_token_file(paths, &id) {
            continue;
        }
        refresh_weekly_one(paths, &id, custom_agy_path, force);
        refreshed += 1;
    }
    refreshed
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Option<String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let mut out = String::new();
                if let Some(mut stdout) = child.stdout.take() {
                    use std::io::Read;
                    let _ = stdout.read_to_string(&mut out);
                }
                if let Some(mut stderr) = child.stderr.take() {
                    use std::io::Read;
                    let mut err_buf = String::new();
                    if stderr.read_to_string(&mut err_buf).is_ok() && !err_buf.is_empty() {
                        out.push('\n');
                        out.push_str(&err_buf);
                    }
                }
                return Some(out);
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_weekly_limits_and_reset_dates() {
        let sample = "\
\x1b[32mGemini 3 Pro Models\x1b[0m Weekly Limit Remaining 85% (resets 2026-12-05T10:30:00Z)
Claude/GPT Models Weekly Limit Remaining 42.5%
";
        let items = parse_weekly_lines(sample);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].group, "Gemini");
        assert_eq!(items[0].remaining, "85%");
        assert_eq!(items[0].percent, 85);
        assert!(items[0].reset_epoch.is_some());
        assert_eq!(items[1].group, "Claude/GPT");
        assert_eq!(items[1].percent, 43);
        assert!(items[1].reset_epoch.is_none());
    }
}
