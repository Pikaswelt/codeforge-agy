# CodeForge (`codeforge-agy`)

Plattformuebergreifender **Antigravity (`agy`) Multi-Account-Manager**, Launcher & **Desktop-GUI** (Tauri v2 + Rust + React) fuer **Windows & Linux**.

Ersetzt das reine Linux-Bash-Skript `codeforge` durch einen gemeinsamen Rust-Core (`codeforge-core`), eine native CLI (`codeforge`) und eine Desktop-App mit eingebauten Terminals (Tabs & Grid).

## Features

- **Windows & Linux Support:**
  - Isolierte Account-Ordner unter `~/.codeforge/agy-accounts/` bzw. `%USERPROFILE%\.codeforge\agy-accounts\` (kompatibel zu bestehenden Server-Profilen).
  - Sichere Ordner-Rechte (`chmod 700` unter Linux, `icacls` unter Windows).
  - Isoliert `agy`-Logins auch unter Windows sauber pro Account (`HOME`, `USERPROFILE`, `SSH_CONNECTION`, `SSH_CLIENT`, `SSH_TTY`), sodass jeder Account sein eigenes OAuth-Token behaelt statt den globalen Windows Credential Manager zu teilen.
  - Uebernimmt Preferences (`settings.json`), `GEMINI.md`, Skills, Plugins und MCP-Config vom Hauptprofil (Symlinks unter Linux, sicheres Kopieren ohne Admin-Rechte unter Windows).
- **Desktop-GUI (Tauri v2 + xterm.js + portable-pty):**
  - Accounts verwalten (anlegen, umbenennen, abmelden, loeschen, Plan `Free` / `Pro` / `Pro (Paid)`).
  - **Weekly Limits** (`agy -p /usage`) mit Fortschrittsbalken & `Gemini-Reset`-Countdown.
  - **Eingebaute Terminals (Tabs & Auto-Grid):** Alle Accounts mit einem Klick im Grid starten (ConPTY unter Windows, PTY unter Linux), Pane maximieren, neu starten, Arbeitsverzeichnis waehlen.
  - **Sessions-Ansicht:** GUI-Terminals sowie laufende Linux-`tmux`-Sessions (`cf-*`) im Blick und verwaltbar.
- **Cross-Platform CLI (`codeforge`):**
  - Interaktives Menue + Unterbefehle (`start`, `main`, `grid`, `sessions`, `add`, `list`, `rename`, `logout`, `rm`, `plan`, `usage`, `gui`).
  - Unter Linux persistente `tmux`-Sessions (`cf-*`), unter Windows direkter Start sowie `wt.exe` (Windows Terminal Tabs & Split-Pane-Grid).

## Entwicklung & Build

Voraussetzungen: Node.js 20+, Rust (`cargo`), unter Linux `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`.

```bash
npm install
npm run lint
npm run build
cargo test --workspace
cargo check --workspace

# Desktop-GUI lokal entwickeln
npm run dev

# CLI bauen & testen
cargo run --bin codeforge -- --help
```

## Release-Builds (Windows & Linux)

- **Windows Installer & CLI:** `npm run dist:win` + `cargo build --release --bin codeforge`
- **Linux AppImage / .deb & CLI:** `npm run dist:linux` + `cargo build --release --bin codeforge`
- **GitHub Actions:** `.github/workflows/ci.yml` prueft Linux + Windows bei jedem Push; `.github/workflows/release.yml` baut alle Pakete bei Tags `v*`.
