<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="CodeForge Logo" width="88" />
</p>

<h1 align="center">CodeForge (<code>codeforge-agy</code>)</h1>

<p align="center">
  <strong>Cross-platform Antigravity (<code>agy</code>) Multi-Account Manager, Headless AI Workspace &amp; CLI for Windows and Linux.</strong><br />
  Built with Tauri v2, Rust, React 19, Tailwind CSS, and xterm.js.
</p>

<p align="center">
  <a href="https://github.com/Pikaswelt/codeforge-agy/releases/latest"><img alt="Latest Release" src="https://img.shields.io/github/v/release/Pikaswelt/codeforge-agy?style=flat-square&color=f97316" /></a>
  <a href="https://github.com/Pikaswelt/codeforge-agy/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Pikaswelt/codeforge-agy/ci.yml?branch=main&style=flat-square&label=CI" /></a>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-0ea5e9?style=flat-square" />
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-22c55e?style=flat-square" /></a>
</p>

---

## Screenshots

### Workspace, Headless `agy` Stream & Account Overview
![CodeForge Main Workspace](docs/screenshots/main.png)

### Chat History & Resume (`conversation_summaries.db` + GUI Transcripts)
![CodeForge Chat History](docs/screenshots/history.png)

### Settings (Custom Username, `agy` Path, Default Model & Reasoning Effort)
![CodeForge Settings](docs/screenshots/settings.png)

---

## Download

Get the prebuilt binaries from the [latest GitHub Release](https://github.com/Pikaswelt/codeforge-agy/releases/latest):

| Platform | Package | Description |
| --- | --- | --- |
| **Windows (x64)** | `CodeForge-Setup-<version>-x64.exe` | NSIS Installer (per-user, no admin required) |
| **Windows (x64)** | `CodeForge-Portable-<version>-x64.exe` | Standalone portable GUI executable |
| **Windows (x64)** | `codeforge-cli-windows-x86_64.exe` | Standalone CLI binary (`codeforge`) |
| **Linux (x64)** | `CodeForge-<version>-x86_64.AppImage` | Portable Linux AppImage |
| **Linux (x64)** | `CodeForge-<version>-amd64.deb` | Debian / Ubuntu package |
| **Linux (x64)** | `codeforge-cli-linux-x86_64` | Standalone CLI binary (`codeforge`) |

---

## Features

- **Windows & Linux Account Isolation:**
  - Stores isolated profiles under `%USERPROFILE%\.codeforge\agy-accounts\` (Windows) or `~/.codeforge/agy-accounts/` (Linux), compatible with existing server profiles.
  - Protects token directories with owner-only permissions (`icacls` on Windows, `chmod 700` on Linux).
  - Isolates `agy` logins per account on Windows via `HOME`, `USERPROFILE`, `SSH_CONNECTION`, `SSH_CLIENT`, and `SSH_TTY` instead of sharing the global Windows Credential Manager.
  - Shares global `settings.json`, `GEMINI.md`, skills, plugins, and `mcp_config.json` from your main profile without copying OAuth credentials.
- **Headless Antigravity (`agy`) Mode in GUI:**
  - Streams `--output-format stream-json` turns directly into stacked or grid panes.
  - Dynamically loads all models available for each account via `agy models`.
  - Supports **Reasoning Effort** (`low`, `medium`, `high`, `xhigh`, `max`) and **Execution Mode** switching (`accept-edits`, `auto`, `plan`, `bypass`) via `Shift+Tab`.
  - Renders collapsible reasoning blocks, tool calls (`Read`, `Update`/`Write` with red/green inline diffs, `Bash`), token/duration metrics, and instant `Esc` interruption.
- **Real Chat History & Resume:**
  - Reads native `conversation_summaries.db` (`conversation_summaries` + `conversations_fts`) and full local GUI transcripts (`~/.codeforge/chat-history/`).
  - Click any conversation to inspect its history and continue it seamlessly via `--conversation <id>`.
- **Weekly Limits & Dashboard:**
  - Fetches `agy -p /usage` per account with caching (`~/.codeforge/weekly-limits/`), Gemini reset countdown, and per-account bar chart.
  - Editable custom username in the bottom-left footer.
- **Embedded Terminals & Grid (`portable-pty` + `xterm.js`):**
  - Open interactive `agy` PTY sessions (ConPTY on Windows, PTY on Linux) in single panes or launch all accounts in a multi-pane Grid.
- **Cross-Platform CLI (`codeforge`):**
  - Interactive menu and subcommands: `start`, `main`, `grid`, `sessions`, `add`, `list`, `rename`, `logout`, `rm`, `usage`, `gui`.
  - Uses persistent `tmux` sessions (`cf-*`) on Linux and Windows Terminal (`wt.exe` tabs & split-pane grids) or `cmd.exe` on Windows.

---

## Development

Requirements: Node.js 20+, Rust (`cargo`), and on Linux `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`.

```bash
git clone https://github.com/Pikaswelt/codeforge-agy.git
cd codeforge-agy

npm install
npm run lint
npm run build
cargo test --workspace
cargo check --workspace

# Run Tauri GUI in dev mode
npm run dev

# Build / run CLI
cargo run --bin codeforge -- --help
```

## License

[MIT](LICENSE)
