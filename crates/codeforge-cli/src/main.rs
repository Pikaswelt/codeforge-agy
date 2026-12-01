use anyhow::Result;
use chrono::{DateTime, Local, TimeZone, Utc};
use codeforge_core::{
    add_account, discover_agy, kill_external_session, list_accounts, list_external_sessions,
    logout_account, refresh_all_weekly, remove_account, rename_account, resolve_account,
    run_agy_direct, set_account_plan, start_external_account, start_external_grid, AccountInfo,
    AccountPlan, AppSettings, CodeForgePaths,
};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;

const C_BOLD: &str = "\x1b[1m";
const C_DIM: &str = "\x1b[2m";
const C_OR: &str = "\x1b[38;5;208m";
const C_GR: &str = "\x1b[32m";
const C_RED: &str = "\x1b[31m";
const C_OFF: &str = "\x1b[0m";

fn main() {
    if let Err(err) = run() {
        eprintln!("{C_RED}{err}{C_OFF}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let paths = CodeForgePaths::detect();
    paths.ensure_dirs()?;
    let settings = AppSettings::load(&paths);

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return interactive_menu(&paths, &settings);
    }

    let cmd = args[0].as_str();
    let rest = &args[1..];
    match cmd {
        "__run" => {
            let id = rest.first().map(String::as_str).unwrap_or("-");
            let extra = if rest.len() > 1 { &rest[1..] } else { &[] };
            let cwd = std::env::current_dir().ok();
            let code = run_agy_direct(&paths, &settings, id, extra, cwd.as_deref())?;
            std::process::exit(code);
        }
        "main" => {
            let extra = strip_double_dash(rest);
            start_account_cli(&paths, &settings, "-", extra, false)
        }
        "start" => {
            let mut external = false;
            let mut positional: Vec<String> = Vec::new();
            let mut extra: Vec<String> = Vec::new();
            let mut after_dash = false;
            for item in rest {
                if after_dash {
                    extra.push(item.clone());
                } else if item == "--" {
                    after_dash = true;
                } else if item == "--external" || item == "-e" {
                    external = true;
                } else {
                    positional.push(item.clone());
                }
            }
            let id = if let Some(target) = positional.first() {
                resolve_account(&paths, target)?
            } else {
                match pick_account(&paths, true)? {
                    Some(id) => id,
                    None => return Ok(()),
                }
            };
            start_account_cli(&paths, &settings, &id, &extra, external)
        }
        "grid" => start_grid_cli(&paths, &settings),
        "sessions" | "ps" => sessions_menu(),
        "add" => add_account_prompt(&paths, &settings),
        "list" | "ls" => {
            print_accounts(&paths, false);
            Ok(())
        }
        "rm" | "remove" => remove_account_prompt(&paths),
        "rename" => rename_account_prompt(&paths),
        "logout" => logout_account_prompt(&paths),
        "plan" => set_plan_prompt(&paths),
        "usage" => {
            let force = rest.iter().any(|a| a == "--refresh" || a == "-r");
            if force {
                println!("{C_DIM}Aktualisiere Weekly-Limits...{C_OFF}");
                refresh_all_weekly(&paths, Some(&settings.agy_path), true);
            }
            print_accounts(&paths, true);
            Ok(())
        }
        "gui" => launch_gui(),
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        other if other.chars().all(|c| c.is_ascii_digit()) => {
            let id = resolve_account(&paths, other)?;
            let extra = strip_double_dash(rest);
            start_account_cli(&paths, &settings, &id, extra, false)
        }
        _ => {
            print_usage();
            std::process::exit(1);
        }
    }
}

fn strip_double_dash(args: &[String]) -> &[String] {
    if args.first().map(String::as_str) == Some("--") {
        &args[1..]
    } else {
        args
    }
}

fn start_account_cli(
    paths: &CodeForgePaths,
    settings: &AppSettings,
    id: &str,
    extra: &[String],
    force_external: bool,
) -> Result<()> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| paths.real_home.clone());
    #[cfg(not(windows))]
    {
        let _ = force_external;
        if which::which("tmux").is_ok() {
            start_external_account(paths, settings, id, &cwd, extra, true)?;
            return Ok(());
        }
        let code = run_agy_direct(paths, settings, id, extra, Some(&cwd))?;
        if code != 0 {
            std::process::exit(code);
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        if force_external {
            let msg = start_external_account(paths, settings, id, &cwd, extra, false)?;
            println!("{C_GR}{msg}{C_OFF}");
            return Ok(());
        }
        let code = run_agy_direct(paths, settings, id, extra, Some(&cwd))?;
        if code != 0 {
            std::process::exit(code);
        }
        Ok(())
    }
}

fn start_grid_cli(paths: &CodeForgePaths, settings: &AppSettings) -> Result<()> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| paths.real_home.clone());
    let msg = start_external_grid(paths, settings, &cwd, true)?;
    #[cfg(windows)]
    println!("{C_GR}{msg}{C_OFF}");
    #[cfg(not(windows))]
    let _ = msg;
    Ok(())
}

fn launch_gui() -> Result<()> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            #[cfg(windows)]
            {
                candidates.push(dir.join("CodeForge.exe"));
                candidates.push(dir.join("codeforge-agy-gui.exe"));
                candidates.push(dir.join("codeforge-gui.exe"));
            }
            #[cfg(not(windows))]
            {
                candidates.push(dir.join("codeforge-agy-gui"));
                candidates.push(dir.join("codeforge-gui"));
            }
        }
    }
    for name in ["codeforge-agy-gui", "codeforge-gui", "CodeForge"] {
        if let Ok(p) = which::which(name) {
            candidates.push(p);
        }
    }
    for bin in candidates {
        if bin.is_file() {
            Command::new(bin).spawn()?;
            return Ok(());
        }
    }
    anyhow::bail!("GUI-Binary nicht gefunden. Bitte Desktop-App installieren oder mit `npm run dev` starten.")
}

fn format_plan(plan: &str) -> String {
    match plan {
        "Pro (Paid)" => format!("{C_OR}{C_BOLD}Pro (Paid){C_OFF}"),
        "Pro" => format!("{C_OR}Pro{C_OFF}"),
        _ => format!("{C_DIM}{plan}{C_OFF}"),
    }
}

fn format_bar(pct: u8, width: usize) -> String {
    let col = if pct >= 50 {
        C_GR
    } else if pct >= 20 {
        C_OR
    } else {
        C_RED
    };
    let filled = ((pct as usize) * width + 50) / 100;
    let filled = filled.min(width);
    let mut bar = String::new();
    if pct > 0 && filled == 0 {
        bar.push_str(col);
        bar.push('▌');
        bar.push_str(C_OFF);
        bar.push_str(C_DIM);
        for _ in 1..width {
            bar.push('░');
        }
        bar.push_str(C_OFF);
    } else {
        if filled > 0 {
            bar.push_str(col);
            for _ in 0..filled {
                bar.push('█');
            }
            bar.push_str(C_OFF);
        }
        let empty = width - filled;
        if empty > 0 {
            bar.push_str(C_DIM);
            for _ in 0..empty {
                bar.push('░');
            }
            bar.push_str(C_OFF);
        }
    }
    format!("{bar} {col}{pct:>3}%{C_OFF}")
}

fn print_account_entry(num: &str, acc: &AccountInfo, show_weekly: bool) {
    let sub = if acc.is_main {
        if acc.email.is_empty() {
            "ohne eigenen Account-Ordner"
        } else {
            acc.email.as_str()
        }
    } else if acc.email.is_empty() {
        "nicht angemeldet"
    } else {
        acc.email.as_str()
    };
    let sub_col = if acc.email.is_empty() { C_DIM } else { C_GR };
    println!(
        "  {C_OR}{num}){C_OFF} {:<18} {sub_col}{:<30}{C_OFF} {}",
        acc.name,
        sub,
        format_plan(&acc.plan)
    );

    if show_weekly && (!acc.email.is_empty() || acc.is_main) {
        if acc.weekly.items.is_empty() {
            let suffix = acc
                .weekly
                .reset_label
                .as_deref()
                .map(|s| format!(" {C_DIM}({s}){C_OFF}"))
                .unwrap_or_default();
            println!(
                "     {C_DIM}└─ Weekly:{C_OFF} {C_DIM}nicht verfuegbar{C_OFF}{suffix}"
            );
        } else {
            let parts: Vec<String> = acc
                .weekly
                .items
                .iter()
                .map(|it| format!("{C_DIM}{}{C_OFF} {}", it.group, format_bar(it.percent, 8)))
                .collect();
            let suffix = acc
                .weekly
                .reset_label
                .as_deref()
                .map(|s| format!(" {C_DIM}({s}){C_OFF}"))
                .unwrap_or_default();
            println!(
                "     {C_DIM}└─ Weekly{C_OFF}   {}{suffix}",
                parts.join("   ")
            );
        }
    }
}

fn print_accounts(paths: &CodeForgePaths, include_main: bool) {
    let accounts = list_accounts(paths, include_main);
    let mut idx = 1usize;
    for acc in &accounts {
        if acc.is_main {
            print_account_entry("0", acc, true);
        } else {
            print_account_entry(&idx.to_string(), acc, acc.logged_in);
            idx += 1;
        }
    }
    if idx == 1 {
        println!("  {C_DIM}Noch keine Accounts hinterlegt (Einstellungen).{C_OFF}");
    }
}

fn prompt_line(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut buf = String::new();
    io::stdin().read_line(&mut buf)?;
    Ok(buf.trim().to_string())
}

fn pick_account(paths: &CodeForgePaths, allow_main: bool) -> Result<Option<String>> {
    let accounts = list_accounts(paths, allow_main);
    if accounts.is_empty() {
        eprintln!("{C_RED}Noch keine Accounts hinterlegt. In den Einstellungen (2) einen anlegen.{C_OFF}");
        return Ok(None);
    }
    let has_main = accounts.iter().any(|a| a.is_main);
    let saved: Vec<&AccountInfo> = accounts.iter().filter(|a| !a.is_main).collect();

    if let Some(main) = accounts.iter().find(|a| a.is_main) {
        print_account_entry("0", main, true);
    }
    for (i, acc) in saved.iter().enumerate() {
        print_account_entry(&(i + 1).to_string(), acc, acc.logged_in);
    }

    let choice = prompt_line("Account-Nummer (Enter = zurueck): ")?;
    if choice.is_empty() || matches!(choice.as_str(), "q" | "Q" | "b" | "B") {
        return Ok(None);
    }
    if choice == "0" && has_main {
        return Ok(Some("-".to_string()));
    }
    if let Ok(num) = choice.parse::<usize>() {
        if num >= 1 && num <= saved.len() {
            return Ok(Some(saved[num - 1].id.clone()));
        }
    }
    eprintln!("{C_RED}Ungueltige Auswahl.{C_OFF}");
    Ok(None)
}

fn add_account_prompt(paths: &CodeForgePaths, settings: &AppSettings) -> Result<()> {
    let name = prompt_line("Name fuer den Account (z.B. Main, Alt 2): ")?;
    let acc = add_account(paths, &name)?;
    println!("{C_GR}Account \"{}\" angelegt.{C_OFF}", acc.name);
    let yn = prompt_line("Jetzt mit Google anmelden (agy starten)? [J/n] ")?;
    if !matches!(yn.to_ascii_lowercase().as_str(), "n" | "nein") {
        start_account_cli(paths, settings, &acc.id, &[], false)?;
    }
    Ok(())
}

fn rename_account_prompt(paths: &CodeForgePaths) -> Result<()> {
    let Some(id) = pick_account(paths, false)? else {
        return Ok(());
    };
    let name = prompt_line("Neuer Name: ")?;
    if !name.is_empty() {
        rename_account(paths, &id, &name)?;
        println!("{C_GR}Umbenannt.{C_OFF}");
    }
    Ok(())
}

fn logout_account_prompt(paths: &CodeForgePaths) -> Result<()> {
    let Some(id) = pick_account(paths, false)? else {
        return Ok(());
    };
    let yn = prompt_line("Login wirklich loeschen? [j/N] ")?;
    if matches!(yn.to_ascii_lowercase().as_str(), "j" | "ja" | "y" | "yes") {
        logout_account(paths, &id)?;
        println!("{C_GR}Abgemeldet.{C_OFF}");
    }
    Ok(())
}

fn remove_account_prompt(paths: &CodeForgePaths) -> Result<()> {
    let Some(id) = pick_account(paths, false)? else {
        return Ok(());
    };
    let yn = prompt_line("Account samt Login loeschen? [j/N] ")?;
    if matches!(yn.to_ascii_lowercase().as_str(), "j" | "ja" | "y" | "yes") {
        remove_account(paths, &id)?;
        println!("{C_GR}Geloescht.{C_OFF}");
    }
    Ok(())
}

fn set_plan_prompt(paths: &CodeForgePaths) -> Result<()> {
    let Some(id) = pick_account(paths, false)? else {
        return Ok(());
    };
    println!("  {C_OR}1){C_OFF} Free");
    println!("  {C_OR}2){C_OFF} Pro");
    println!("  {C_OR}3){C_OFF} Pro (Paid)");
    let key = prompt_line("Plan: ")?;
    let plan = match key.as_str() {
        "1" => AccountPlan::Free,
        "2" => AccountPlan::Pro,
        "3" => AccountPlan::ProPaid,
        _ => return Ok(()),
    };
    set_account_plan(paths, &id, plan)?;
    println!("{C_GR}Plan auf \"{}\" gesetzt.{C_OFF}", plan.as_str());
    Ok(())
}

fn sessions_menu() -> Result<()> {
    loop {
        let rows = list_external_sessions();
        println!();
        println!("  {C_OR}{C_BOLD}Laufende Sessions{C_OFF}");
        println!();
        if rows.is_empty() {
            println!("  {C_DIM}Keine laufenden tmux-Sessions.{C_OFF}\n");
            return Ok(());
        }
        for (i, row) in rows.iter().enumerate() {
            let dt = Utc
                .timestamp_opt(row.created_epoch, 0)
                .single()
                .map(|t| DateTime::<Local>::from(t).format("%d.%m. %H:%M").to_string())
                .unwrap_or_else(|| "-".to_string());
            let state = if row.attached {
                format!("{C_GR}verbunden{C_OFF}")
            } else {
                format!("{C_DIM}im Hintergrund{C_OFF}")
            };
            println!(
                "  {C_OR}{}){C_OFF} {:<26} {C_DIM}{} Pane(s) · seit {dt}{C_OFF} {state}",
                i + 1,
                row.label,
                row.panes
            );
        }
        println!();
        let choice = prompt_line("Nummer = oeffnen, x<Nummer> = beenden, Enter = zurueck: ")?;
        if choice.is_empty() {
            return Ok(());
        }
        if let Some(rest) = choice.strip_prefix(['x', 'X']) {
            if let Ok(n) = rest.parse::<usize>() {
                if n >= 1 && n <= rows.len() {
                    if kill_external_session(&rows[n - 1].name)? {
                        println!("{C_GR}Beendet.{C_OFF}");
                    }
                    continue;
                }
            }
            eprintln!("{C_RED}Ungueltige Auswahl.{C_OFF}");
            continue;
        }
        if let Ok(n) = choice.parse::<usize>() {
            if n >= 1 && n <= rows.len() {
                #[cfg(not(windows))]
                codeforge_core::launcher::attach_tmux_session(&rows[n - 1].name)?;
                continue;
            }
        }
        eprintln!("{C_RED}Ungueltige Auswahl.{C_OFF}");
    }
}

fn settings_menu(paths: &CodeForgePaths, settings: &AppSettings) -> Result<()> {
    loop {
        println!();
        println!(
            "  {C_OR}{C_BOLD}Einstellungen{C_OFF} {C_DIM}· Accounts in {}{C_OFF}",
            paths.accounts_root.display()
        );
        println!();
        print_accounts(paths, false);
        println!();
        println!("  {C_OR}1){C_OFF} Account hinzufuegen");
        println!("  {C_OR}2){C_OFF} Account umbenennen");
        println!("  {C_OR}3){C_OFF} Account abmelden (Login loeschen)");
        println!("  {C_OR}4){C_OFF} Account loeschen");
        println!("  {C_OR}5){C_OFF} Account-Plan aendern (Free / Pro / Pro (Paid))");
        println!("  {C_OR}6){C_OFF} Weekly-Limits jetzt aktualisieren");
        println!("  {C_OR}b){C_OFF} Zurueck");
        println!();
        let key = prompt_line("Auswahl: ")?;
        match key.as_str() {
            "1" => add_account_prompt(paths, settings)?,
            "2" => rename_account_prompt(paths)?,
            "3" => logout_account_prompt(paths)?,
            "4" => remove_account_prompt(paths)?,
            "5" => set_plan_prompt(paths)?,
            "6" => {
                println!("{C_DIM}Aktualisiere Weekly-Limits...{C_OFF}");
                refresh_all_weekly(paths, Some(&settings.agy_path), true);
            }
            "b" | "B" | "q" | "Q" | "" => return Ok(()),
            _ => eprintln!("{C_RED}Unbekannte Auswahl.{C_OFF}"),
        }
    }
}

fn interactive_menu(paths: &CodeForgePaths, settings: &AppSettings) -> Result<()> {
    let disc = discover_agy(Some(&settings.agy_path), paths);
    if !disc.found {
        eprintln!("{C_RED}Warnung: `agy` wurde nicht im PATH gefunden.{C_OFF}");
    }
    loop {
        let count = list_external_sessions().len();
        let saved_count = codeforge_core::list_account_ids(paths).len();
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        println!();
        println!(
            "  {C_OR}{C_BOLD}CodeForge{C_OFF} {C_DIM}· Antigravity ({}) · {cwd}{C_OFF}",
            disc.platform
        );
        println!();
        println!("  {C_OR}1){C_OFF} Account auswaehlen und starten");
        println!("  {C_OR}2){C_OFF} Einstellungen (Accounts verwalten)");
        println!("  {C_OR}3){C_OFF} Alle Accounts im Grid starten {C_DIM}({saved_count}){C_OFF}");
        println!("  {C_OR}4){C_OFF} Laufende Sessions {C_DIM}({count}){C_OFF}");
        println!("  {C_OR}5){C_OFF} GUI oeffnen");
        println!("  {C_OR}q){C_OFF} Beenden");
        println!();
        let key = prompt_line("Auswahl: ")?;
        match key.as_str() {
            "1" => {
                if let Some(id) = pick_account(paths, true)? {
                    start_account_cli(paths, settings, &id, &[], false)?;
                }
            }
            "2" => settings_menu(paths, settings)?,
            "3" => {
                if let Err(e) = start_grid_cli(paths, settings) {
                    eprintln!("{C_RED}{e}{C_OFF}");
                }
            }
            "4" => sessions_menu()?,
            "5" => {
                if let Err(e) = launch_gui() {
                    eprintln!("{C_RED}{e}{C_OFF}");
                }
            }
            "q" | "Q" | "0" => return Ok(()),
            _ => eprintln!("{C_RED}Unbekannte Auswahl.{C_OFF}"),
        }
    }
}

fn print_usage() {
    println!(
        "\
codeforge              Interaktives Menue
codeforge start [N]    Account starten (Nummer, Name oder ID; --external fuer wt/tmux)
codeforge main         agy mit Hauptlogin starten
codeforge grid         alle Accounts im Grid starten (Windows Terminal / tmux)
codeforge sessions     laufende Sessions anzeigen / oeffnen
codeforge add          Account hinterlegen
codeforge list         Accounts anzeigen
codeforge rename       Account umbenennen
codeforge logout       Account-Token loeschen
codeforge rm           Account loeschen
codeforge plan         Account-Plan aendern
codeforge usage        Weekly-Limits anzeigen (--refresh fuer Neuabruf)
codeforge gui          Desktop-GUI starten
Weitere Argumente nach -- gehen an agy, z.B.: codeforge start 2 -- -c"
    );
}
