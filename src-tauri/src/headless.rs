use codeforge_core::{
    account_name, apply_env_to_command, command_for_agy, discover_agy, isolated_env_pairs,
    load_conversation, save_conversation_transcript, AppSettings, ChatToolStep, ChatTurn,
    CodeForgePaths, ConversationDetail, DiffLine,
};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessEventPayload {
    pane_id: String,
    turn_id: String,
    event: Value,
}

struct ActiveTurn {
    aborted: Arc<AtomicBool>,
    child_pid: Mutex<Option<u32>>,
}

pub struct HeadlessManager {
    turns: Mutex<HashMap<String, Arc<ActiveTurn>>>,
}

impl HeadlessManager {
    pub fn new() -> Self {
        Self {
            turns: Mutex::new(HashMap::new()),
        }
    }

    pub fn abort(&self, turn_id: &str) -> bool {
        let Some(turn) = self.turns.lock().get(turn_id).cloned() else {
            return false;
        };
        turn.aborted.store(true, Ordering::SeqCst);
        if let Some(pid) = *turn.child_pid.lock() {
            kill_pid(pid);
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_turn(
        &self,
        app: AppHandle,
        paths: CodeForgePaths,
        settings: AppSettings,
        pane_id: String,
        account_id: String,
        cwd: String,
        prompt: String,
        model: String,
        effort: String,
        mode: String,
        conversation_id: Option<String>,
        existing_turns: Vec<ChatTurn>,
    ) -> anyhow::Result<String> {
        let discovery = discover_agy(Some(&settings.agy_path), &paths);
        let Some(bin_path) = discovery.path else {
            anyhow::bail!("`agy` wurde nicht gefunden. Bitte in den Einstellungen pruefen.");
        };

        let work_dir = {
            let trimmed = cwd.trim();
            let p = Path::new(trimmed);
            if !trimmed.is_empty() && p.is_dir() {
                p.to_path_buf()
            } else {
                settings.resolved_cwd(&paths)
            }
        };

        let turn_id = Uuid::new_v4().to_string();
        let active_turn = Arc::new(ActiveTurn {
            aborted: Arc::new(AtomicBool::new(false)),
            child_pid: Mutex::new(None),
        });
        self.turns
            .lock()
            .insert(turn_id.clone(), active_turn.clone());

        let turns_map = &self.turns;
        let _ = turns_map;

        let mut args = vec!["--output-format".to_string(), "stream-json".to_string()];
        if !model.trim().is_empty() && model.trim() != "default" {
            args.push("--model".to_string());
            args.push(model.trim().to_string());
        }
        if !effort.trim().is_empty() {
            args.push("--effort".to_string());
            args.push(effort.trim().to_string());
        }
        if let Some(cid) = conversation_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            args.push("--conversation".to_string());
            args.push(cid.to_string());
        }
        match mode.trim() {
            "bypass" => args.push("--dangerously-skip-permissions".to_string()),
            "accept-edits" | "acceptEdits" => {
                args.push("--mode".to_string());
                args.push("accept-edits".to_string());
            }
            "plan" => {
                args.push("--mode".to_string());
                args.push("plan".to_string());
            }
            "auto" => {
                args.push("--mode".to_string());
                args.push("auto".to_string());
            }
            _ => {
                if settings.dangerous_skip_permissions {
                    args.push("--dangerously-skip-permissions".to_string());
                }
            }
        }
        args.push(format!("-p={}", prompt));

        let mut cmd = command_for_agy(Path::new(&bin_path), &args);
        cmd.current_dir(&work_dir);
        let env_pairs = isolated_env_pairs(&paths, &account_id);
        apply_env_to_command(&mut cmd, &env_pairs);
        cmd.env("NO_COLOR", "1")
            .env("FORCE_COLOR", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }

        let mut child: Child = cmd.spawn()?;
        *active_turn.child_pid.lock() = Some(child.id());

        let tid = turn_id.clone();
        let pid_pane = pane_id.clone();
        let started_at = chrono::Utc::now().timestamp_millis();
        let work_dir_str = work_dir.to_string_lossy().to_string();

        std::thread::spawn(move || {
            let t0 = Instant::now();
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();

            let err_handle = stderr.map(|se| {
                std::thread::spawn(move || {
                    let mut buf = String::new();
                    let mut reader = BufReader::new(se);
                    use std::io::Read;
                    let _ = reader.read_to_string(&mut buf);
                    buf
                })
            });

            let mut resolved_conv_id = conversation_id.filter(|s| !s.is_empty());
            let mut turn_record = ChatTurn {
                id: tid.clone(),
                prompt: prompt.clone(),
                reasoning: String::new(),
                response: String::new(),
                tools: Vec::new(),
                status: "running".to_string(),
                error: None,
                model: model.clone(),
                effort: effort.clone(),
                mode: mode.clone(),
                duration_secs: 0.0,
                input_tokens: 0,
                output_tokens: 0,
                thinking_tokens: 0,
                created_at: started_at,
            };

            if let Some(out) = stdout {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    if active_turn.aborted.load(Ordering::SeqCst) {
                        let _ = child.kill();
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let events = process_stream_line(
                        trimmed,
                        &mut resolved_conv_id,
                        &mut turn_record,
                    );
                    for ev in events {
                        let _ = app.emit(
                            "headless:event",
                            HeadlessEventPayload {
                                pane_id: pid_pane.clone(),
                                turn_id: tid.clone(),
                                event: ev,
                            },
                        );
                    }
                }
            }

            let status = child.wait();
            *active_turn.child_pid.lock() = None;
            let stderr_text = err_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default();

            turn_record.duration_secs = t0.elapsed().as_secs_f64();
            if active_turn.aborted.load(Ordering::SeqCst) {
                turn_record.status = "aborted".to_string();
            } else if turn_record.error.is_some() {
                turn_record.status = "error".to_string();
            } else if let Ok(st) = status {
                if !st.success() && turn_record.response.trim().is_empty() {
                    turn_record.status = "error".to_string();
                    let msg = stderr_text.trim();
                    turn_record.error = Some(if msg.is_empty() {
                        format!("agy beendet mit Code {}", st.code().unwrap_or(1))
                    } else {
                        msg.chars().take(600).collect()
                    });
                } else {
                    turn_record.status = "done".to_string();
                }
            } else {
                turn_record.status = "done".to_string();
            }

            let final_conv_id = resolved_conv_id.unwrap_or_else(|| tid.clone());
            let mut full_turns = if let Ok(prev_detail) =
                load_conversation(&paths, &account_id, &final_conv_id)
            {
                if prev_detail.turns.is_empty() {
                    existing_turns
                } else {
                    prev_detail.turns
                }
            } else {
                existing_turns
            };
            full_turns.push(turn_record.clone());

            let title = full_turns
                .first()
                .map(|t| {
                    let clean = t.prompt.trim().replace('\n', " ");
                    clean.chars().take(64).collect::<String>()
                })
                .unwrap_or_else(|| "Neuer Chat".to_string());

            let detail = ConversationDetail {
                conversation_id: final_conv_id.clone(),
                account_id: account_id.clone(),
                account_name: account_name(&paths, &account_id),
                title,
                cwd: work_dir_str,
                model: model.clone(),
                effort: effort.clone(),
                mode: mode.clone(),
                updated_at: chrono::Utc::now().timestamp_millis(),
                turns: full_turns,
            };
            let _ = save_conversation_transcript(&paths, &detail);

            let _ = app.emit(
                "headless:event",
                HeadlessEventPayload {
                    pane_id: pid_pane,
                    turn_id: tid,
                    event: json!({
                        "type": "turn_finished",
                        "conversationId": final_conv_id,
                        "turn": turn_record,
                    }),
                },
            );
        });

        Ok(turn_id)
    }
}

fn kill_pid(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn process_stream_line(
    trimmed: &str,
    conv_id: &mut Option<String>,
    turn: &mut ChatTurn,
) -> Vec<Value> {
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        let clean = codeforge_core::usage::strip_ansi(trimmed);
        if clean.is_empty() {
            return vec![];
        }
        turn.response.push_str(&clean);
        turn.response.push('\n');
        return vec![json!({ "type": "text", "text": format!("{}\n", clean) })];
    };

    if let Some(cid) = val.get("conversation_id").and_then(|v| v.as_str()) {
        if !cid.is_empty() {
            *conv_id = Some(cid.to_string());
        }
    }

    let mut out = Vec::new();
    match val.get("event").and_then(|v| v.as_str()).unwrap_or("") {
        "init" => {
            if let Some(cid) = conv_id.as_deref() {
                out.push(json!({ "type": "init", "conversationId": cid }));
            }
        }
        "step_update" => {
            if let Some(su) = val.get("step_update") {
                if let Some(cid) = su.get("conversation_id").and_then(|v| v.as_str()) {
                    if !cid.is_empty() {
                        *conv_id = Some(cid.to_string());
                    }
                }
                let step_type = su.get("step_type").and_then(|v| v.as_str()).unwrap_or("");
                let state = su.get("state").and_then(|v| v.as_str()).unwrap_or("");
                let step_idx = su.get("step_index").and_then(|v| v.as_u64()).unwrap_or(0);

                if let Some(u) = su.get("usage") {
                    update_usage(turn, u);
                    out.push(json!({
                        "type": "usage",
                        "inputTokens": turn.input_tokens,
                        "outputTokens": turn.output_tokens,
                        "thinkingTokens": turn.thinking_tokens,
                    }));
                }

                if step_type == "agent_response" {
                    if let Some(thinking) = su.get("thinking_delta").and_then(|v| v.as_str()) {
                        if !thinking.is_empty() {
                            turn.reasoning.push_str(thinking);
                            out.push(json!({ "type": "reasoning", "text": thinking }));
                        }
                    }
                    if let Some(delta) = su.get("text_delta").and_then(|v| v.as_str()) {
                        if !delta.is_empty() {
                            turn.response.push_str(delta);
                            out.push(json!({ "type": "text", "text": delta }));
                        }
                    }
                } else if step_type == "thinking" || step_type == "reasoning" {
                    if let Some(delta) = su
                        .get("thinking_delta")
                        .or_else(|| su.get("text_delta"))
                        .and_then(|v| v.as_str())
                    {
                        if !delta.is_empty() {
                            turn.reasoning.push_str(delta);
                            out.push(json!({ "type": "reasoning", "text": delta }));
                        }
                    }
                } else if step_type == "tool" {
                    let tool_info = su.get("tool_info").cloned().unwrap_or(Value::Null);
                    let tool_name = su
                        .get("tool_name")
                        .and_then(|v| v.as_str())
                        .or_else(|| tool_info.get("name").and_then(|v| v.as_str()))
                        .unwrap_or("tool");
                    let tool_id = format!("agy-step-{}", step_idx);
                    let params = tool_info.get("parameters").unwrap_or(&Value::Null);

                    if state == "ACTIVE" {
                        let step = build_tool_step(&tool_id, tool_name, params);
                        if let Some(pos) = turn.tools.iter().position(|t| t.id == tool_id) {
                            turn.tools[pos] = step.clone();
                        } else {
                            turn.tools.push(step.clone());
                        }
                        out.push(json!({ "type": "tool_start", "tool": step }));
                    } else if state == "DONE" {
                        let output = tool_info
                            .get("output")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .chars()
                            .take(20_000)
                            .collect::<String>();
                        let ok = tool_info.get("error").is_none();
                        let status_str = if ok { "done" } else { "error" };

                        if let Some(existing) = turn.tools.iter_mut().find(|t| t.id == tool_id) {
                            existing.status = status_str.to_string();
                            existing.output = output.clone();
                        } else {
                            let mut step = build_tool_step(&tool_id, tool_name, params);
                            step.status = status_str.to_string();
                            step.output = output.clone();
                            turn.tools.push(step);
                        }
                        out.push(json!({
                            "type": "tool_done",
                            "id": tool_id,
                            "status": status_str,
                            "output": output,
                        }));
                    }
                }
            }
        }
        "result" => {
            if let Some(res) = val.get("result") {
                if let Some(cid) = res.get("conversation_id").and_then(|v| v.as_str()) {
                    if !cid.is_empty() {
                        *conv_id = Some(cid.to_string());
                    }
                }
                if let Some(u) = res.get("usage") {
                    update_usage(turn, u);
                }
                if let Some(dur) = res.get("duration_seconds").and_then(|v| v.as_f64()) {
                    turn.duration_secs = dur;
                }
                if turn.response.trim().is_empty() {
                    if let Some(resp) = res.get("response").and_then(|v| v.as_str()) {
                        if !resp.is_empty() {
                            turn.response = resp.to_string();
                            out.push(json!({ "type": "text", "text": resp }));
                        }
                    }
                }
                let status = res.get("status").and_then(|v| v.as_str()).unwrap_or("SUCCESS");
                if status != "SUCCESS" {
                    let msg = res
                        .get("error")
                        .and_then(|e| {
                            e.as_str()
                                .or_else(|| e.get("message").and_then(|m| m.as_str()))
                        })
                        .unwrap_or("Antigravity CLI meldete einen Fehler.");
                    turn.error = Some(msg.to_string());
                    out.push(json!({ "type": "error", "message": msg }));
                }
            }
        }
        "error" => {
            let msg = val
                .get("message")
                .or_else(|| val.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or("Antigravity CLI Fehler");
            turn.error = Some(msg.to_string());
            out.push(json!({ "type": "error", "message": msg }));
        }
        _ => {}
    }
    out
}

fn update_usage(turn: &mut ChatTurn, u: &Value) {
    if let Some(v) = u.get("input_tokens").and_then(|x| x.as_u64()) {
        turn.input_tokens = v;
    }
    if let Some(v) = u.get("output_tokens").and_then(|x| x.as_u64()) {
        turn.output_tokens = v;
    }
    if let Some(v) = u.get("thinking_tokens").and_then(|x| x.as_u64()) {
        turn.thinking_tokens = v;
    }
}

fn build_tool_step(id: &str, name: &str, params: &Value) -> ChatToolStep {
    let kind = match name {
        "run_command" | "send_command_input" => "exec",
        "write_to_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file"
        | "notebook_edit" => "edit",
        "grep_search" | "find_by_name" | "list_dir" => "search",
        _ => "read",
    }
    .to_string();

    let file_path = params
        .get("AbsolutePath")
        .or_else(|| params.get("TargetFile"))
        .or_else(|| params.get("Path"))
        .or_else(|| params.get("DirectoryPath"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let short_path = short_display_path(file_path);

    let (title, summary) = match name {
        "read_file" | "view_file" => (
            format!("Read({})", short_path),
            format!("Liest {}", short_path),
        ),
        "write_to_file" => (
            format!("Write({})", short_path),
            format!("Schreibt {}", short_path),
        ),
        "replace_file_content" | "multi_replace_file_content" | "sed_file" => (
            format!("Update({})", short_path),
            format!("Bearbeitet {}", short_path),
        ),
        "run_command" => {
            let cmd = params
                .get("CommandLine")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            (
                format!("Bash({})", cmd.chars().take(72).collect::<String>()),
                "Fuehrt Befehl aus...".to_string(),
            )
        }
        "list_dir" => (
            format!("List({})", short_path),
            format!("Listet {}", short_path),
        ),
        "grep_search" => (
            format!(
                "Search({})",
                params.get("Query").and_then(|v| v.as_str()).unwrap_or("")
            ),
            "Durchsucht Dateien".to_string(),
        ),
        "find_by_name" => (
            format!(
                "Find({})",
                params.get("Pattern").and_then(|v| v.as_str()).unwrap_or("")
            ),
            "Sucht Dateien".to_string(),
        ),
        _ => (
            name.to_string(),
            serde_json::to_string(params)
                .unwrap_or_default()
                .chars()
                .take(120)
                .collect(),
        ),
    };

    let diff = extract_diff_lines(name, params);

    ChatToolStep {
        id: id.to_string(),
        name: name.to_string(),
        kind,
        title,
        summary,
        status: "running".to_string(),
        output: String::new(),
        diff,
    }
}

fn short_display_path(raw: &str) -> String {
    if raw.is_empty() {
        return ".".to_string();
    }
    let parts: Vec<&str> = raw.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    if parts.len() <= 3 {
        raw.to_string()
    } else {
        parts[parts.len() - 3..].join("/")
    }
}

fn extract_diff_lines(name: &str, params: &Value) -> Vec<DiffLine> {
    let mut lines = Vec::new();
    match name {
        "replace_file_content" | "sed_file" => {
            let target = params
                .get("TargetContent")
                .or_else(|| params.get("Target"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let repl = params
                .get("ReplacementContent")
                .or_else(|| params.get("Replacement"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let start = params
                .get("StartLine")
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as u32;
            push_diff_block(&mut lines, target, repl, start);
        }
        "multi_replace_file_content" => {
            if let Some(chunks) = params.get("ReplacementChunks").and_then(|v| v.as_array()) {
                for ch in chunks.iter().take(4) {
                    let target = ch
                        .get("TargetContent")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let repl = ch
                        .get("ReplacementContent")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let start = ch.get("StartLine").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                    push_diff_block(&mut lines, target, repl, start);
                }
            }
        }
        "write_to_file" => {
            let content = params
                .get("CodeContent")
                .or_else(|| params.get("Content"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            for (idx, line) in content.lines().take(18).enumerate() {
                lines.push(DiffLine {
                    kind: "add".to_string(),
                    line_no: Some((idx + 1) as u32),
                    text: line.to_string(),
                });
            }
        }
        _ => {}
    }
    lines.truncate(32);
    lines
}

fn push_diff_block(out: &mut Vec<DiffLine>, target: &str, repl: &str, start_line: u32) {
    for (i, line) in target.lines().take(10).enumerate() {
        out.push(DiffLine {
            kind: "del".to_string(),
            line_no: Some(start_line + i as u32),
            text: line.to_string(),
        });
    }
    for (i, line) in repl.lines().take(14).enumerate() {
        out.push(DiffLine {
            kind: "add".to_string(),
            line_no: Some(start_line + i as u32),
            text: line.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headless_tool_diff_and_result() {
        let mut cid = None;
        let mut turn = ChatTurn {
            id: "t1".into(),
            prompt: "fix bug".into(),
            reasoning: String::new(),
            response: String::new(),
            tools: Vec::new(),
            status: "running".into(),
            error: None,
            model: "gemini-4-hydrogen-high".into(),
            effort: "high".into(),
            mode: "accept-edits".into(),
            duration_secs: 0.0,
            input_tokens: 0,
            output_tokens: 0,
            thinking_tokens: 0,
            created_at: 0,
        };

        let init = r#"{"event":"init","conversation_id":"conv-123"}"#;
        assert!(!process_stream_line(init, &mut cid, &mut turn).is_empty());
        assert_eq!(cid.as_deref(), Some("conv-123"));

        let tool_active = r#"{"event":"step_update","step_update":{"step_index":2,"step_type":"tool","state":"ACTIVE","tool_name":"replace_file_content","tool_info":{"parameters":{"TargetFile":"/tmp/a.ts","StartLine":41,"TargetContent":"old()","ReplacementContent":"new()"}}}}"#;
        let evs = process_stream_line(tool_active, &mut cid, &mut turn);
        assert_eq!(evs.len(), 1);
        assert_eq!(turn.tools.len(), 1);
        assert_eq!(turn.tools[0].diff.len(), 2);
        assert_eq!(turn.tools[0].diff[0].kind, "del");
        assert_eq!(turn.tools[0].diff[1].kind, "add");

        let delta = r#"{"event":"step_update","step_update":{"step_index":3,"step_type":"agent_response","thinking_delta":"hmm","text_delta":"Done!"}}"#;
        let evs2 = process_stream_line(delta, &mut cid, &mut turn);
        assert_eq!(evs2.len(), 2);
        assert_eq!(turn.reasoning, "hmm");
        assert_eq!(turn.response, "Done!");
    }
}
