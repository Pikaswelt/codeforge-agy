use crate::accounts::{account_name, list_account_ids};
use crate::config::{AppSettings, CodeForgePaths};
use crate::env::{apply_env_to_command, command_for_agy, discover_agy, isolated_env_pairs};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

const TMUX_PREFIX: &str = "cf-";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalSessionInfo {
    pub name: String,
    pub label: String,
    pub created_epoch: i64,
    pub attached: bool,
    pub panes: u32,
}

pub fn list_external_sessions() -> Vec<ExternalSessionInfo> {
    #[cfg(windows)]
    {
        Vec::new()
    }
    #[cfg(not(windows))]
    {
        if which::which("tmux").is_err() {
            return Vec::new();
        }
        let Ok(out) = Command::new("tmux")
            .args([
                "list-sessions",
                "-F",
                "#{session_name}|#{@cf_session}|#{session_created}|#{session_attached}|#{window_panes}",
            ])
            .output()
        else {
            return Vec::new();
        };
        if !out.status.success() {
            return Vec::new();
        }
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| {
                let parts: Vec<&str> = line.split('|').collect();
                if parts.len() < 5 {
                    return None;
                }
                let name = parts[0].to_string();
                if !name.starts_with(TMUX_PREFIX) {
                    return None;
                }
                let label = if parts[1].trim().is_empty() {
                    name.clone()
                } else {
                    parts[1].to_string()
                };
                Some(ExternalSessionInfo {
                    name,
                    label,
                    created_epoch: parts[2].trim().parse().unwrap_or(0),
                    attached: parts[3].trim().parse::<u32>().unwrap_or(0) > 0,
                    panes: parts[4].trim().parse().unwrap_or(1),
                })
            })
            .collect()
    }
}

pub fn kill_external_session(name: &str) -> Result<bool> {
    if !name.starts_with(TMUX_PREFIX) {
        bail!("Ungueltiger Session-Name.");
    }
    #[cfg(windows)]
    {
        Ok(false)
    }
    #[cfg(not(windows))]
    {
        let status = Command::new("tmux")
            .args(["kill-session", "-t", &format!("={}", name)])
            .status()?;
        Ok(status.success())
    }
}

pub fn run_agy_direct(
    paths: &CodeForgePaths,
    settings: &AppSettings,
    id: &str,
    extra_args: &[String],
    cwd: Option<&Path>,
) -> Result<i32> {
    let discovery = discover_agy(Some(&settings.agy_path), paths);
    let Some(bin) = discovery.path else {
        bail!("agy wurde nicht gefunden (PATH oder Einstellungen pruefen).");
    };
    let args = settings.agy_args(extra_args);
    let mut cmd = command_for_agy(Path::new(&bin), &args);
    let env_pairs = isolated_env_pairs(paths, id);
    apply_env_to_command(&mut cmd, &env_pairs);
    if let Some(dir) = cwd {
        if dir.is_dir() {
            cmd.current_dir(dir);
        }
    }
    let status = cmd.status()?;
    Ok(status.code().unwrap_or(1))
}

#[cfg_attr(not(windows), allow(unused_variables))]
pub fn start_external_account(
    paths: &CodeForgePaths,
    settings: &AppSettings,
    id: &str,
    cwd: &Path,
    extra_args: &[String],
    attach_in_terminal: bool,
) -> Result<String> {
    let label = account_name(paths, id);

    #[cfg(windows)]
    {
        let _ = attach_in_terminal;
        let discovery = discover_agy(Some(&settings.agy_path), paths);
        let Some(bin) = discovery.path else {
            bail!("agy wurde nicht gefunden (PATH oder Einstellungen pruefen).");
        };
        let args = settings.agy_args(extra_args);
        let cmdline = windows_cmd_invocation(paths, id, &bin, &args);

        if which::which("wt.exe").is_ok() {
            Command::new("wt.exe")
                .args([
                    "-w",
                    "0",
                    "new-tab",
                    "--title",
                    &format!("FancyCode - {}", label),
                    "-d",
                    &cwd.to_string_lossy(),
                    "cmd.exe",
                    "/K",
                    &cmdline,
                ])
                .spawn()?;
            return Ok(format!("Windows Terminal Tab fuer \"{}\" geoeffnet.", label));
        }

        Command::new("cmd.exe")
            .args([
                "/C",
                "start",
                &format!("FancyCode - {}", label),
                "/D",
                &cwd.to_string_lossy(),
                "cmd.exe",
                "/K",
                &cmdline,
            ])
            .spawn()?;
        Ok(format!("Konsole fuer \"{}\" geoeffnet.", label))
    }

    #[cfg(not(windows))]
    {
        if which::which("tmux").is_err() {
            bail!("tmux fehlt (apt install tmux) oder die eingebauten GUI-Terminals nutzen.");
        }
        let self_bin = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "codeforge".to_string());
        let base = format!("{}{}", TMUX_PREFIX, if id == "-" { "main" } else { id });
        let session = unique_tmux_session(&base);
        let run_cmd = build_cli_run_string(&self_bin, id, extra_args);

        let status = Command::new("tmux")
            .args([
                "new-session",
                "-d",
                "-s",
                &session,
                "-c",
                &cwd.to_string_lossy(),
                "-e",
                &format!("CODEFORGE_REAL_HOME={}", paths.real_home.to_string_lossy()),
                &run_cmd,
            ])
            .status()?;
        if !status.success() {
            bail!("tmux new-session fehlgeschlagen.");
        }
        style_tmux_session(&session, &label, Some(&label));
        if attach_in_terminal {
            attach_tmux_session(&session)?;
        }
        Ok(session)
    }
}

#[cfg_attr(not(windows), allow(unused_variables))]
pub fn start_external_grid(
    paths: &CodeForgePaths,
    settings: &AppSettings,
    cwd: &Path,
    attach_in_terminal: bool,
) -> Result<String> {
    let ids = list_account_ids(paths);
    if ids.is_empty() {
        bail!("Noch keine Accounts hinterlegt.");
    }

    #[cfg(windows)]
    {
        let _ = attach_in_terminal;
        let discovery = discover_agy(Some(&settings.agy_path), paths);
        let Some(bin) = discovery.path else {
            bail!("agy wurde nicht gefunden.");
        };
        let args = settings.agy_args(&[]);

        if which::which("wt.exe").is_ok() {
            let mut wt_args: Vec<String> = Vec::new();
            for (idx, id) in ids.iter().enumerate() {
                if idx > 0 {
                    wt_args.push(";".to_string());
                    wt_args.push("split-pane".to_string());
                    wt_args.push(if idx % 2 == 1 { "-V" } else { "-H" }.to_string());
                } else {
                    wt_args.push("-w".to_string());
                    wt_args.push("0".to_string());
                    wt_args.push("new-tab".to_string());
                }
                let label = account_name(paths, id);
                let cmdline = windows_cmd_invocation(paths, id, &bin, &args);
                wt_args.push("--title".to_string());
                wt_args.push(label);
                wt_args.push("-d".to_string());
                wt_args.push(cwd.to_string_lossy().to_string());
                wt_args.push("cmd.exe".to_string());
                wt_args.push("/K".to_string());
                wt_args.push(cmdline);
            }
            Command::new("wt.exe").args(&wt_args).spawn()?;
            return Ok(format!(
                "Windows Terminal Grid mit {} Accounts gestartet.",
                ids.len()
            ));
        }

        for id in &ids {
            let _ = start_external_account(paths, settings, id, cwd, &[], false)?;
        }
        Ok(format!("{} Fenster gestartet.", ids.len()))
    }

    #[cfg(not(windows))]
    {
        if which::which("tmux").is_err() {
            bail!("tmux fehlt (apt install tmux).");
        }
        let self_bin = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "codeforge".to_string());
        let session = unique_tmux_session(&format!("{}grid", TMUX_PREFIX));
        let first_cmd = build_cli_run_string(&self_bin, &ids[0], &[]);
        let out = Command::new("tmux")
            .args([
                "new-session",
                "-d",
                "-P",
                "-F",
                "#{pane_id}",
                "-s",
                &session,
                "-c",
                &cwd.to_string_lossy(),
                "-e",
                &format!("CODEFORGE_REAL_HOME={}", paths.real_home.to_string_lossy()),
                &first_cmd,
            ])
            .output()?;
        if !out.status.success() {
            bail!("tmux grid fehlgeschlagen.");
        }
        let first_pane = String::from_utf8_lossy(&out.stdout).trim().to_string();
        style_tmux_session(
            &session,
            &format!("Grid ({} Accounts)", ids.len()),
            Some(&account_name(paths, &ids[0])),
        );
        if !first_pane.is_empty() {
            let _ = Command::new("tmux")
                .args([
                    "set",
                    "-p",
                    "-t",
                    &first_pane,
                    "@cf_label",
                    &account_name(paths, &ids[0]),
                ])
                .status();
        }
        for id in &ids[1..] {
            let cmd_str = build_cli_run_string(&self_bin, id, &[]);
            if let Ok(p_out) = Command::new("tmux")
                .args([
                    "split-window",
                    "-P",
                    "-F",
                    "#{pane_id}",
                    "-t",
                    &session,
                    "-c",
                    &cwd.to_string_lossy(),
                    "-e",
                    &format!("CODEFORGE_REAL_HOME={}", paths.real_home.to_string_lossy()),
                    &cmd_str,
                ])
                .output()
            {
                let pane_id = String::from_utf8_lossy(&p_out.stdout).trim().to_string();
                if !pane_id.is_empty() {
                    let _ = Command::new("tmux")
                        .args([
                            "set",
                            "-p",
                            "-t",
                            &pane_id,
                            "@cf_label",
                            &account_name(paths, id),
                        ])
                        .status();
                }
                let _ = Command::new("tmux")
                    .args(["select-layout", "-t", &session, "tiled"])
                    .status();
            }
        }
        let _ = Command::new("tmux")
            .args([
                "select-layout",
                "-t",
                &session,
                "tiled",
                ";",
                "select-pane",
                "-t",
                &format!("{}.0", session),
            ])
            .status();
        if attach_in_terminal {
            attach_tmux_session(&session)?;
        }
        Ok(session)
    }
}

#[cfg(windows)]
fn windows_cmd_invocation(
    paths: &CodeForgePaths,
    id: &str,
    bin: &str,
    args: &[String],
) -> String {
    let env_pairs = isolated_env_pairs(paths, id);
    let mut parts = Vec::new();
    for (k, v) in env_pairs {
        parts.push(format!("set \"{}={}\"", k, v.replace('"', "")));
    }
    let quoted_args: Vec<String> = args
        .iter()
        .map(|a| {
            if a.contains(' ') || a.contains('"') {
                format!("\"{}\"", a.replace('"', "\\\""))
            } else {
                a.clone()
            }
        })
        .collect();
    let bin_part = if bin.contains(' ') {
        format!("\"{}\"", bin)
    } else {
        bin.to_string()
    };
    if quoted_args.is_empty() {
        parts.push(bin_part);
    } else {
        parts.push(format!("{} {}", bin_part, quoted_args.join(" ")));
    }
    parts.join(" && ")
}

#[cfg(not(windows))]
pub fn attach_tmux_session(session: &str) -> Result<()> {
    let arg = format!("={}", session);
    let in_tmux = std::env::var("TMUX")
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    let sub = if in_tmux {
        "switch-client"
    } else {
        "attach-session"
    };
    Command::new("tmux").args([sub, "-t", &arg]).status()?;
    Ok(())
}

#[cfg(not(windows))]
fn unique_tmux_session(base: &str) -> String {
    let mut candidate = base.to_string();
    let mut n = 2usize;
    while Command::new("tmux")
        .args(["has-session", "-t", &format!("={}", candidate)])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        candidate = format!("{}-{}", base, n);
        n += 1;
    }
    candidate
}

#[cfg(not(windows))]
fn build_cli_run_string(self_bin: &str, id: &str, extra_args: &[String]) -> String {
    let mut parts = vec![
        shell_escape(self_bin),
        "__run".to_string(),
        shell_escape(id),
    ];
    for a in extra_args {
        parts.push(shell_escape(a));
    }
    parts.join(" ")
}

#[cfg(not(windows))]
fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(not(windows))]
fn style_tmux_session(session: &str, label: &str, pane_label: Option<&str>) {
    let _ = Command::new("tmux")
        .args([
            "set",
            "-s",
            "escape-time",
            "10",
            ";",
            "set",
            "-t",
            session,
            "@cf_session",
            label,
            ";",
            "set",
            "-t",
            session,
            "mouse",
            "on",
            ";",
            "set",
            "-t",
            session,
            "status-style",
            "bg=colour235,fg=colour250",
            ";",
            "set",
            "-t",
            session,
            "status-left",
            "#[fg=colour208,bold] FancyCode #[default]· #{@cf_session} ",
            ";",
            "set",
            "-t",
            session,
            "status-left-length",
            "60",
            ";",
            "set",
            "-t",
            session,
            "status-right",
            "#[fg=colour244]Ctrl-b d = Hintergrund · Ctrl-b Pfeile = Pane wechseln ",
            ";",
            "set",
            "-t",
            session,
            "status-right-length",
            "80",
            ";",
            "set",
            "-t",
            session,
            "pane-border-status",
            "top",
            ";",
            "set",
            "-t",
            session,
            "pane-border-format",
            " #[bold]#{@cf_label} ",
            ";",
            "set",
            "-t",
            session,
            "pane-active-border-style",
            "fg=colour208",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if let Some(pl) = pane_label {
        let _ = Command::new("tmux")
            .args(["set", "-p", "-t", session, "@cf_label", pl])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(not(windows))]
use std::process::Stdio;
