use crate::accounts::{account_name, list_account_ids, validate_account_id};
use crate::config::{write_private_file, CodeForgePaths};
use crate::env::{apply_env_to_command, command_for_agy, discover_agy, isolated_env_pairs};
use crate::usage::strip_ansi;
use anyhow::Result;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyModelInfo {
    pub id: String,
    pub label: String,
    pub group: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: String, // "context" | "add" | "del"
    pub line_no: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatToolStep {
    pub id: String,
    pub name: String,
    pub kind: String, // "read" | "edit" | "exec" | "search"
    pub title: String,
    pub summary: String,
    pub status: String, // "running" | "done" | "error"
    pub output: String,
    #[serde(default)]
    pub diff: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatTurn {
    pub id: String,
    pub prompt: String,
    pub reasoning: String,
    pub response: String,
    #[serde(default)]
    pub tools: Vec<ChatToolStep>,
    pub status: String, // "running" | "done" | "error" | "aborted"
    pub error: Option<String>,
    pub model: String,
    pub effort: String,
    pub mode: String,
    pub duration_secs: f64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub thinking_tokens: u64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    pub conversation_id: String,
    pub account_id: String,
    pub account_name: String,
    pub title: String,
    pub preview: String,
    pub cwd: String,
    pub step_count: i64,
    pub updated_at: i64,
    pub model: String,
    pub source: String, // "gui" | "cli"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationDetail {
    pub conversation_id: String,
    pub account_id: String,
    pub account_name: String,
    pub title: String,
    pub cwd: String,
    pub model: String,
    pub effort: String,
    pub mode: String,
    pub updated_at: i64,
    pub turns: Vec<ChatTurn>,
}

pub fn default_agy_models() -> Vec<AgyModelInfo> {
    vec![
        ("gemini-4-hydrogen-high", "Gemini 4 Hydrogen (High)"),
        ("gemini-4-hydrogen-xhigh", "Gemini 4 Hydrogen (XHigh)"),
        ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
        ("gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)"),
        ("gemini-4-neon-high", "Gemini 4 Neon (High)"),
        ("gemini-4-neon-xhigh", "Gemini 4 Neon (XHigh)"),
        ("gemini-4-neon-medium", "Gemini 4 Neon (Medium)"),
        ("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
        ("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
        ("gemini-4-carbon-medium", "Gemini 4 Carbon (Medium)"),
        ("gemini-4-carbon-low", "Gemini 4 Carbon (Low)"),
        ("gemini-pro-orchestrator-neon", "Orchestrator (Neon)"),
        ("gemini-pro-orchestrator", "Orchestrator (Carbon)"),
        ("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
        ("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)"),
        ("claude-opus-5-5-low", "Claude Opus 5.5 (Low)"),
        ("claude-sonnet-5-5-high", "Claude Sonnet 5.5 (High)"),
        ("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)"),
        ("claude-sonnet-5-5-low", "Claude Sonnet 5.5 (Low)"),
    ]
    .into_iter()
    .map(|(id, label)| AgyModelInfo {
        id: id.to_string(),
        label: label.to_string(),
        group: infer_model_group(id),
    })
    .collect()
}

fn infer_model_group(id: &str) -> String {
    let low = id.to_ascii_lowercase();
    if low.contains("claude") {
        "Claude".to_string()
    } else if low.contains("orchestrator") {
        "Orchestrator".to_string()
    } else if low.contains("gpt") {
        "GPT".to_string()
    } else {
        "Gemini".to_string()
    }
}

pub fn parse_agy_models_output(raw: &str) -> Vec<AgyModelInfo> {
    let normalized = raw.replace('\r', "\n");
    let clean = strip_ansi(&normalized);
    let mut models = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Fetching")
            || trimmed.starts_with("Error:")
        {
            continue;
        }
        // Strip leading spinner glyphs if any remained before the model id.
        let cleaned_line = trimmed
            .trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
            .trim();
        if let Some((id_part, label_part)) = cleaned_line.split_once("  ") {
            let id = id_part.trim();
            let label = label_part.trim();
            if !id.is_empty()
                && !id.contains(' ')
                && !label.is_empty()
                && seen.insert(id.to_string())
            {
                models.push(AgyModelInfo {
                    id: id.to_string(),
                    label: label.to_string(),
                    group: infer_model_group(id),
                });
            }
        }
    }
    models
}

pub fn fetch_agy_models(
    paths: &CodeForgePaths,
    custom_agy_path: Option<&str>,
    account_id: &str,
) -> Vec<AgyModelInfo> {
    let discovery = discover_agy(custom_agy_path, paths);
    let Some(bin_str) = discovery.path else {
        return default_agy_models();
    };
    let args = vec!["models".to_string()];
    let mut cmd = command_for_agy(Path::new(&bin_str), &args);
    let env_pairs = isolated_env_pairs(paths, account_id);
    apply_env_to_command(&mut cmd, &env_pairs);
    cmd.env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    if let Ok(mut child) = cmd.spawn() {
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if status.success() {
                        if let Some(mut stdout) = child.stdout.take() {
                            use std::io::Read;
                            let mut raw = String::new();
                            if stdout.read_to_string(&mut raw).is_ok() {
                                let parsed = parse_agy_models_output(&raw);
                                if !parsed.is_empty() {
                                    return parsed;
                                }
                            }
                        }
                    }
                    break;
                }
                Ok(None) => {
                    if start.elapsed() >= Duration::from_secs(6) {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }
                Err(_) => break,
            }
        }
    }

    default_agy_models()
}

fn transcript_path(paths: &CodeForgePaths, account_id: &str, conversation_id: &str) -> PathBuf {
    let safe_conv: String = conversation_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    paths
        .chat_history_dir(account_id)
        .join(format!("{}.json", safe_conv))
}

pub fn save_conversation_transcript(
    paths: &CodeForgePaths,
    detail: &ConversationDetail,
) -> Result<()> {
    validate_account_id(&detail.account_id)?;
    let file = transcript_path(paths, &detail.account_id, &detail.conversation_id);
    let json = serde_json::to_string_pretty(detail)?;
    write_private_file(&file, json.as_bytes())
}

pub fn read_saved_transcript(
    paths: &CodeForgePaths,
    account_id: &str,
    conversation_id: &str,
) -> Option<ConversationDetail> {
    let file = transcript_path(paths, account_id, conversation_id);
    std::fs::read_to_string(file)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
}

fn parse_workspace_uri(raw: &str) -> String {
    if let Ok(arr) = serde_json::from_str::<Vec<String>>(raw) {
        if let Some(first) = arr.first() {
            if let Some(stripped) = first.strip_prefix("file://") {
                #[cfg(windows)]
                {
                    let trimmed = stripped.trim_start_matches('/');
                    return trimmed.replace('/', "\\");
                }
                #[cfg(not(windows))]
                {
                    return stripped.to_string();
                }
            }
            return first.clone();
        }
    }
    String::new()
}

fn parse_sqlite_timestamp(raw: &str) -> i64 {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw.trim()) {
        return dt.timestamp_millis();
    }
    // Format from agy SQLite: "2026-12-01 18:09:38.631046902+00:00"
    let normalized = raw.trim().replace(' ', "T");
    if let Ok(dt) = DateTime::parse_from_rfc3339(&normalized) {
        return dt.timestamp_millis();
    }
    Utc::now().timestamp_millis()
}

pub fn list_conversations(
    paths: &CodeForgePaths,
    filter_account_id: Option<&str>,
) -> Vec<ConversationSummary> {
    let account_ids: Vec<String> = match filter_account_id {
        Some(id) => vec![id.to_string()],
        None => {
            let mut ids = vec!["-".to_string()];
            ids.extend(list_account_ids(paths));
            ids
        }
    };

    let mut merged: HashMap<(String, String), ConversationSummary> = HashMap::new();

    for acc_id in account_ids {
        let acc_name = account_name(paths, &acc_id);

        // 1. Read native Antigravity summary DB (includes CLI & headless sessions).
        let db_path = paths
            .home_for(&acc_id)
            .join(".gemini")
            .join("antigravity-cli")
            .join("conversation_summaries.db");
        if db_path.is_file() {
            if let Ok(conn) =
                Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT conversation_id, title, preview, step_count, last_modified_time, workspace_uris
                     FROM conversation_summaries
                     ORDER BY last_modified_time DESC
                     LIMIT 60",
                ) {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, String>(5)?,
                        ))
                    }) {
                        for row in rows.flatten() {
                            let (conv_id, title, preview, step_count, modified, ws) = row;
                            let clean_title = if !title.trim().is_empty() {
                                title.trim().to_string()
                            } else if !preview.trim().is_empty() {
                                preview.trim().chars().take(64).collect()
                            } else {
                                format!("Sitzung {}", &conv_id[..conv_id.len().min(8)])
                            };
                            merged.insert(
                                (acc_id.clone(), conv_id.clone()),
                                ConversationSummary {
                                    conversation_id: conv_id,
                                    account_id: acc_id.clone(),
                                    account_name: acc_name.clone(),
                                    title: clean_title,
                                    preview: preview.trim().to_string(),
                                    cwd: parse_workspace_uri(&ws),
                                    step_count,
                                    updated_at: parse_sqlite_timestamp(&modified),
                                    model: String::new(),
                                    source: "cli".to_string(),
                                },
                            );
                        }
                    }
                }
            }
        }

        // 2. Overlay rich local GUI transcripts (richer title, model, turns).
        let hist_dir = paths.chat_history_dir(&acc_id);
        if let Ok(entries) = std::fs::read_dir(&hist_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Ok(raw) = std::fs::read_to_string(&p) else {
                    continue;
                };
                let Ok(detail) = serde_json::from_str::<ConversationDetail>(&raw) else {
                    continue;
                };
                let preview = detail
                    .turns
                    .last()
                    .map(|t| t.prompt.chars().take(120).collect::<String>())
                    .unwrap_or_default();
                let title = if !detail.title.trim().is_empty() {
                    detail.title.clone()
                } else if !preview.is_empty() {
                    preview.chars().take(64).collect()
                } else {
                    format!(
                        "Chat {}",
                        &detail.conversation_id[..detail.conversation_id.len().min(8)]
                    )
                };
                merged.insert(
                    (acc_id.clone(), detail.conversation_id.clone()),
                    ConversationSummary {
                        conversation_id: detail.conversation_id,
                        account_id: acc_id.clone(),
                        account_name: acc_name.clone(),
                        title,
                        preview,
                        cwd: detail.cwd,
                        step_count: detail.turns.len() as i64,
                        updated_at: detail.updated_at,
                        model: detail.model,
                        source: "gui".to_string(),
                    },
                );
            }
        }
    }

    let mut list: Vec<ConversationSummary> = merged.into_values().collect();
    list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    list
}

pub fn load_conversation(
    paths: &CodeForgePaths,
    account_id: &str,
    conversation_id: &str,
) -> Result<ConversationDetail> {
    validate_account_id(account_id)?;
    if let Some(saved) = read_saved_transcript(paths, account_id, conversation_id) {
        return Ok(saved);
    }

    let acc_name = account_name(paths, account_id);
    let db_path = paths
        .home_for(account_id)
        .join(".gemini")
        .join("antigravity-cli")
        .join("conversation_summaries.db");

    let mut title = String::new();
    let mut cwd = String::new();
    let mut updated_at = Utc::now().timestamp_millis();
    let mut turns = Vec::new();

    if db_path.is_file() {
        let conn = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if let Ok(row) = conn.query_row(
            "SELECT title, preview, last_modified_time, workspace_uris
             FROM conversation_summaries WHERE conversation_id = ?1",
            [conversation_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        ) {
            title = if !row.0.trim().is_empty() {
                row.0
            } else {
                row.1
            };
            updated_at = parse_sqlite_timestamp(&row.2);
            cwd = parse_workspace_uri(&row.3);
        }

        if let Ok(mut stmt) = conn.prepare(
            "SELECT chunk_index, user_body, agent_body
             FROM conversations_fts
             WHERE conversation_id = ?1 AND chunk_index >= 0
             ORDER BY chunk_index ASC",
        ) {
            if let Ok(rows) = stmt.query_map([conversation_id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            }) {
                for row in rows.flatten() {
                    let (chunk_idx, user_body, agent_body) = row;
                    let u = user_body.trim().to_string();
                    let a = agent_body.trim().to_string();
                    if u.is_empty() && a.is_empty() {
                        continue;
                    }
                    turns.push(ChatTurn {
                        id: format!("fts-{}-{}", conversation_id, chunk_idx),
                        prompt: u,
                        reasoning: String::new(),
                        response: a,
                        tools: Vec::new(),
                        status: "done".to_string(),
                        error: None,
                        model: String::new(),
                        effort: String::new(),
                        mode: String::new(),
                        duration_secs: 0.0,
                        input_tokens: 0,
                        output_tokens: 0,
                        thinking_tokens: 0,
                        created_at: updated_at,
                    });
                }
            }
        };
    }

    if title.is_empty() {
        title = format!(
            "Sitzung {}",
            &conversation_id[..conversation_id.len().min(8)]
        );
    }

    Ok(ConversationDetail {
        conversation_id: conversation_id.to_string(),
        account_id: account_id.to_string(),
        account_name: acc_name,
        title,
        cwd,
        model: String::new(),
        effort: String::new(),
        mode: String::new(),
        updated_at,
        turns,
    })
}

pub fn delete_conversation(
    paths: &CodeForgePaths,
    account_id: &str,
    conversation_id: &str,
) -> Result<()> {
    validate_account_id(account_id)?;
    let file = transcript_path(paths, account_id, conversation_id);
    if file.is_file() {
        std::fs::remove_file(file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_models_with_spinner_output() {
        let raw = "\r⠋ Fetching available models...\r⠙ Fetching available models...\rgemini-4-hydrogen-high    Gemini 4 Hydrogen (High)\nclaude-opus-5-5-high      Claude Opus 5.5 (High)\n";
        let list = parse_agy_models_output(raw);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "gemini-4-hydrogen-high");
        assert_eq!(list[0].label, "Gemini 4 Hydrogen (High)");
        assert_eq!(list[1].group, "Claude");
    }
}
