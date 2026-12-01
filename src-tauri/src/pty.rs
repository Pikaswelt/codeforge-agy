use codeforge_core::{
    account_name, discover_agy, isolated_env_pairs, AppSettings, CodeForgePaths,
};
use parking_lot::Mutex;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiSessionInfo {
    pub session_id: String,
    pub account_id: String,
    pub account_name: String,
    pub cwd: String,
    pub started_at: i64,
    pub running: bool,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PtyDataEvent {
    session_id: String,
    data: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PtyExitEvent {
    session_id: String,
    code: i32,
}

struct PtyHandle {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
}

struct GuiSession {
    info: Mutex<GuiSessionInfo>,
    pty: Mutex<Option<PtyHandle>>,
}

pub struct GuiPtyManager {
    sessions: Mutex<HashMap<String, Arc<GuiSession>>>,
}

impl GuiPtyManager {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn list(&self) -> Vec<GuiSessionInfo> {
        let guard = self.sessions.lock();
        let mut out: Vec<GuiSessionInfo> = guard
            .values()
            .map(|s| s.info.lock().clone())
            .collect();
        out.sort_by_key(|s| s.started_at);
        out
    }

    pub fn spawn(
        &self,
        app: AppHandle,
        paths: &CodeForgePaths,
        settings: &AppSettings,
        account_id: &str,
        cwd: Option<&str>,
        cols: u16,
        rows: u16,
        extra_args: &[String],
    ) -> anyhow::Result<GuiSessionInfo> {
        let discovery = discover_agy(Some(&settings.agy_path), paths);
        let Some(bin_path) = discovery.path else {
            anyhow::bail!("`agy` wurde nicht gefunden. Bitte in den Einstellungen pruefen.");
        };

        let work_dir = cwd
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(Path::new)
            .filter(|p| p.is_dir())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| settings.resolved_cwd(paths));

        let args = settings.agy_args(extra_args);
        let mut cmd = build_pty_command(Path::new(&bin_path), &args);
        cmd.cwd(&work_dir);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        for (k, v) in isolated_env_pairs(paths, account_id) {
            cmd.env(k, v);
        }

        let pty_system = native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows: rows.max(6),
            cols: cols.max(20),
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        let session_id = Uuid::new_v4().to_string();
        let info = GuiSessionInfo {
            session_id: session_id.clone(),
            account_id: account_id.to_string(),
            account_name: account_name(paths, account_id),
            cwd: work_dir.to_string_lossy().to_string(),
            started_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0),
            running: true,
            exit_code: None,
        };

        let session = Arc::new(GuiSession {
            info: Mutex::new(info.clone()),
            pty: Mutex::new(Some(PtyHandle {
                master: pair.master,
                writer,
                child,
            })),
        });

        self.sessions.lock().insert(session_id.clone(), session.clone());

        let reader_session = session.clone();
        let reader_app = app.clone();
        let sid = session_id.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            let mut pending_utf8 = Vec::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        pending_utf8.extend_from_slice(&buf[..n]);
                        let text = drain_valid_utf8(&mut pending_utf8);
                        if !text.is_empty() {
                            let _ = reader_app.emit(
                                "pty:data",
                                PtyDataEvent {
                                    session_id: sid.clone(),
                                    data: text,
                                },
                            );
                        }
                    }
                    Err(_) => break,
                }
            }
            if !pending_utf8.is_empty() {
                let tail = String::from_utf8_lossy(&pending_utf8).into_owned();
                let _ = reader_app.emit(
                    "pty:data",
                    PtyDataEvent {
                        session_id: sid.clone(),
                        data: tail,
                    },
                );
            }

            let exit_code = reader_session
                .pty
                .lock()
                .as_mut()
                .and_then(|h| h.child.wait().ok())
                .map(|s| s.exit_code() as i32)
                .unwrap_or(0);

            {
                let mut guard = reader_session.info.lock();
                guard.running = false;
                guard.exit_code = Some(exit_code);
            }
            let _ = reader_app.emit(
                "pty:exit",
                PtyExitEvent {
                    session_id: sid,
                    code: exit_code,
                },
            );
        });

        Ok(info)
    }

    pub fn write(&self, session_id: &str, data: &str) -> anyhow::Result<()> {
        let session = self
            .sessions
            .lock()
            .get(session_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Session nicht gefunden."))?;
        let mut pty_guard = session.pty.lock();
        let Some(handle) = pty_guard.as_mut() else {
            anyhow::bail!("Session ist bereits beendet.");
        };
        handle.writer.write_all(data.as_bytes())?;
        handle.writer.flush()?;
        Ok(())
    }

    pub fn resize(&self, session_id: &str, cols: u16, rows: u16) -> anyhow::Result<()> {
        let Some(session) = self.sessions.lock().get(session_id).cloned() else {
            return Ok(());
        };
        let pty_guard = session.pty.lock();
        if let Some(handle) = pty_guard.as_ref() {
            let _ = handle.master.resize(PtySize {
                rows: rows.max(4),
                cols: cols.max(10),
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        Ok(())
    }

    pub fn kill(&self, session_id: &str) -> bool {
        let Some(session) = self.sessions.lock().remove(session_id) else {
            return false;
        };
        let mut pty_guard = session.pty.lock();
        if let Some(mut handle) = pty_guard.take() {
            let _ = handle.child.kill();
            let _ = handle.child.wait();
        }
        true
    }
}

fn build_pty_command(bin: &Path, args: &[String]) -> CommandBuilder {
    #[cfg(windows)]
    {
        let ext = bin
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "cmd" || ext == "bat" {
            let mut cmd = CommandBuilder::new("cmd.exe");
            cmd.arg("/C");
            cmd.arg(bin);
            for a in args {
                cmd.arg(a);
            }
            return cmd;
        }
    }
    let mut cmd = CommandBuilder::new(bin);
    for a in args {
        cmd.arg(a);
    }
    cmd
}

fn drain_valid_utf8(buf: &mut Vec<u8>) -> String {
    match std::str::from_utf8(buf) {
        Ok(s) => {
            let out = s.to_string();
            buf.clear();
            out
        }
        Err(err) => {
            let valid_up_to = err.valid_up_to();
            let mut out = String::from_utf8_lossy(&buf[..valid_up_to]).into_owned();
            if let Some(err_len) = err.error_len() {
                out.push('\u{FFFD}');
                buf.drain(..valid_up_to + err_len);
            } else {
                buf.drain(..valid_up_to);
            }
            out
        }
    }
}
