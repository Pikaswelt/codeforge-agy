import { open } from '@tauri-apps/plugin-dialog';
import {
  Brain,
  ChevronDown,
  ChevronRight,
  FolderOpen,
  Maximize2,
  Minimize2,
  MoreHorizontal,
  Plus,
  Send,
  Square,
  Terminal as TerminalIcon,
  X,
} from 'lucide-react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import type { AccountInfo, AgyModelInfo, ChatToolStep, ChatTurn } from '../types';
import { MarkdownView } from './MarkdownView';

export interface ChatPaneState {
  paneId: string;
  kind: 'chat';
  accountId: string;
  accountName: string;
  cwd: string;
  title: string;
  conversationId: string | null;
  model: string;
  effort: string;
  mode: string;
  turns: ChatTurn[];
  activeTurnId: string | null;
  startedTurnAt: number | null;
}

const EFFORTS = [
  { id: 'low', label: 'Low' },
  { id: 'medium', label: 'Medium' },
  { id: 'high', label: 'High' },
  { id: 'xhigh', label: 'XHigh' },
  { id: 'max', label: 'Max' },
] as const;

const MODES = [
  { id: 'accept-edits', label: 'accept edits on', color: 'text-violet-400' },
  { id: 'auto', label: 'auto mode', color: 'text-sky-400' },
  { id: 'plan', label: 'plan mode', color: 'text-amber-400' },
  { id: 'bypass', label: 'bypass permissions', color: 'text-emerald-400' },
] as const;

function formatTokens(n: number): string {
  if (!n) return '0';
  if (n >= 1000) return `${(n / 1000).toFixed(1)}k`;
  return String(n);
}

function AntigravityMark() {
  return (
    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-orange-500/30 bg-gradient-to-br from-orange-500/20 via-amber-500/10 to-sky-500/20 shadow-inner">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none">
        <defs>
          <linearGradient id="agy-grad" x1="2" y1="2" x2="22" y2="22" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stopColor="#fbbf24" />
            <stop offset="55%" stopColor="#f97316" />
            <stop offset="100%" stopColor="#38bdf8" />
          </linearGradient>
        </defs>
        <path
          d="M12 3L20.5 19.5H16.2L12 11.2L7.8 19.5H3.5L12 3Z"
          fill="url(#agy-grad)"
        />
        <circle cx="12" cy="17.5" r="1.8" fill="#f8fafc" />
      </svg>
    </div>
  );
}

function ToolStepView({ tool }: { tool: ChatToolStep }) {
  const [expanded, setExpanded] = useState(tool.diff.length > 0);
  const dotColor =
    tool.status === 'error'
      ? 'bg-red-400'
      : tool.status === 'running'
        ? 'bg-amber-400 animate-pulse'
        : 'bg-emerald-400';

  const hasDetails = tool.diff.length > 0 || tool.output.trim().length > 0;

  return (
    <div className="space-y-1 font-mono text-[12px]">
      <button
        type="button"
        onClick={() => hasDetails && setExpanded((v) => !v)}
        className="flex w-full items-center gap-2 text-left hover:opacity-90"
      >
        <span className={`h-2 w-2 shrink-0 rounded-full ${dotColor}`} />
        <span className="truncate font-semibold text-slate-100">{tool.title}</span>
        {hasDetails && (
          <span className="ml-auto text-slate-500">
            {expanded ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          </span>
        )}
      </button>

      <div className="flex items-start gap-2 pl-1 text-[11.5px] text-slate-400">
        <span className="select-none text-slate-600">└</span>
        <span className="truncate">
          {tool.status === 'running'
            ? tool.summary || 'Running...'
            : tool.diff.length > 0
              ? `${tool.summary} (${tool.diff.filter((d) => d.kind === 'add').length} + / ${tool.diff.filter((d) => d.kind === 'del').length} -)`
              : tool.summary}
        </span>
      </div>

      {expanded && tool.diff.length > 0 && (
        <div className="ml-3 overflow-hidden rounded-md border border-white/[0.07] bg-[#080a0e]">
          {tool.diff.map((d, idx) => (
            <div
              key={idx}
              className={`flex gap-3 px-2.5 py-0.5 text-[11.5px] leading-5 ${
                d.kind === 'add'
                  ? 'bg-emerald-500/15 text-emerald-200'
                  : d.kind === 'del'
                    ? 'bg-red-500/12 text-red-300'
                    : 'text-slate-400'
              }`}
            >
              <span className="w-7 shrink-0 select-none text-right text-slate-500">
                {d.lineNo ?? ''}
              </span>
              <span className="w-3 shrink-0 select-none">
                {d.kind === 'add' ? '+' : d.kind === 'del' ? '-' : ' '}
              </span>
              <span className="min-w-0 flex-1 whitespace-pre-wrap break-all">{d.text}</span>
            </div>
          ))}
        </div>
      )}

      {expanded && tool.diff.length === 0 && tool.output.trim().length > 0 && (
        <pre className="ml-3 max-h-44 overflow-auto rounded-md border border-white/[0.07] bg-[#080a0e] p-2.5 text-[11px] leading-relaxed text-slate-300">
          {tool.output.trim()}
        </pre>
      )}
    </div>
  );
}

function ReasoningBlock({ reasoning, active }: { reasoning: string; active: boolean }) {
  const [openReasoning, setOpenReasoning] = useState(false);
  if (!reasoning.trim()) return null;

  return (
    <div className="rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-1.5">
      <button
        type="button"
        onClick={() => setOpenReasoning((v) => !v)}
        className="flex w-full items-center gap-2 text-left text-[11px] text-slate-400 hover:text-slate-200"
      >
        <Brain className={`h-3.5 w-3.5 text-violet-400 ${active ? 'animate-pulse' : ''}`} />
        <span>{active ? 'Denkt nach...' : 'Reasoning'}</span>
        <span className="ml-auto">
          {openReasoning ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
        </span>
      </button>
      {openReasoning && (
        <pre className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap font-mono text-[11px] leading-relaxed text-slate-400">
          {reasoning}
        </pre>
      )}
    </div>
  );
}

interface ChatPaneProps {
  pane: ChatPaneState;
  accounts: AccountInfo[];
  models: AgyModelInfo[];
  active: boolean;
  maximized: boolean;
  canMaximize: boolean;
  onFocus: () => void;
  onSend: (prompt: string) => void;
  onAbort: () => void;
  onUpdatePane: (patch: Partial<ChatPaneState>) => void;
  onAddPane: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
  onOpenTerminal: () => void;
}

export function ChatPane({
  pane,
  accounts,
  models,
  active,
  maximized,
  canMaximize,
  onFocus,
  onSend,
  onAbort,
  onUpdatePane,
  onAddPane,
  onToggleMaximize,
  onClose,
  onOpenTerminal,
}: ChatPaneProps) {
  const [input, setInput] = useState('');
  const [elapsed, setElapsed] = useState(0);
  const [menuOpen, setMenuOpen] = useState(false);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const running = Boolean(pane.activeTurnId);
  const runningTurn = running
    ? pane.turns.find((t) => t.id === pane.activeTurnId) ?? pane.turns[pane.turns.length - 1]
    : null;

  useEffect(() => {
    if (!running || !pane.startedTurnAt) {
      setElapsed(0);
      return;
    }
    const tick = () => setElapsed(Math.max(0, Math.floor((Date.now() - pane.startedTurnAt!) / 1000)));
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, [running, pane.startedTurnAt]);

  useEffect(() => {
    const el = scrollRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [pane.turns]);

  useEffect(() => {
    if (!running) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Escape' && active) {
        onAbort();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [running, active, onAbort]);

  const cycleMode = () => {
    const idx = MODES.findIndex((m) => m.id === pane.mode);
    const next = MODES[(idx + 1) % MODES.length];
    onUpdatePane({ mode: next.id });
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Tab' && e.shiftKey) {
      e.preventDefault();
      cycleMode();
      return;
    }
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      if (!running && input.trim()) {
        onSend(input.trim());
        setInput('');
      }
    }
  };

  const pickCwd = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === 'string') {
      onUpdatePane({ cwd: selected });
    }
  };

  const currentModeObj = MODES.find((m) => m.id === pane.mode) ?? MODES[0];
  const currentModelLabel =
    models.find((m) => m.id === pane.model)?.label || pane.model || 'gemini-4-hydrogen-high';

  const groupedModels = models.reduce<Record<string, AgyModelInfo[]>>((acc, m) => {
    const g = m.group || 'Sonstige';
    if (!acc[g]) acc[g] = [];
    acc[g].push(m);
    return acc;
  }, {});

  return (
    <div
      onMouseDown={onFocus}
      className={`flex h-full min-h-0 flex-col overflow-hidden rounded-xl border bg-[#0c0e13] transition-colors ${
        active ? 'border-white/[0.16]' : 'border-white/[0.07] hover:border-white/[0.12]'
      }`}
    >
      {/* Pane Titlebar */}
      <div className="relative flex h-9 shrink-0 items-center justify-between border-b border-white/[0.06] bg-[#101218] px-3 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <span className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded text-[11px] text-orange-400">
            ✳
          </span>
          <span className="truncate font-medium text-slate-200">{pane.accountName}</span>
          <span className="truncate text-[11px] text-slate-500">
            {pane.title || pane.cwd.split(/[\\/]/).filter(Boolean).pop() || 'Chat'}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1 text-slate-400">
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              setMenuOpen((v) => !v);
            }}
            title="Optionen"
            className="rounded p-1 hover:bg-white/[0.06] hover:text-slate-100"
          >
            <MoreHorizontal className="h-3.5 w-3.5" />
          </button>
          {canMaximize && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onToggleMaximize();
              }}
              title={maximized ? 'Wiederherstellen' : 'Maximieren'}
              className="rounded p-1 hover:bg-white/[0.06] hover:text-slate-100"
            >
              {maximized ? (
                <Minimize2 className="h-3.5 w-3.5" />
              ) : (
                <Maximize2 className="h-3.5 w-3.5" />
              )}
            </button>
          )}
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onAddPane();
            }}
            title="Neues Chat-Fenster"
            className="rounded p-1 hover:bg-white/[0.06] hover:text-slate-100"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onClose();
            }}
            title="Pane schliessen"
            className="rounded p-1 hover:bg-red-500/20 hover:text-red-300"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        {menuOpen && (
          <div
            onClick={(e) => e.stopPropagation()}
            className="absolute top-9 right-3 z-30 w-56 rounded-lg border border-white/[0.1] bg-[#13161e] p-1.5 shadow-2xl"
          >
            <div className="px-2 py-1 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
              Account wechseln
            </div>
            {accounts.map((acc) => (
              <button
                key={acc.id}
                type="button"
                onClick={() => {
                  onUpdatePane({
                    accountId: acc.id,
                    accountName: acc.name,
                    conversationId: null,
                  });
                  setMenuOpen(false);
                }}
                className={`flex w-full items-center justify-between rounded px-2 py-1.5 text-left text-xs ${
                  acc.id === pane.accountId
                    ? 'bg-white/[0.08] text-white'
                    : 'text-slate-300 hover:bg-white/[0.05]'
                }`}
              >
                <span className="truncate">{acc.name}</span>
                {acc.email && <span className="truncate text-[10px] text-slate-500">{acc.email}</span>}
              </button>
            ))}
            <div className="my-1 border-t border-white/[0.06]" />
            <button
              type="button"
              onClick={() => {
                setMenuOpen(false);
                onOpenTerminal();
              }}
              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs text-slate-300 hover:bg-white/[0.05]"
            >
              <TerminalIcon className="h-3.5 w-3.5 text-orange-400" />
              Als interaktives Terminal oeffnen
            </button>
          </div>
        )}
      </div>

      {/* Scrollable Transcript Body */}
      <div
        ref={scrollRef}
        onClick={() => {
          if (menuOpen) setMenuOpen(false);
        }}
        className="min-h-0 flex-1 space-y-5 overflow-y-auto px-4 py-4"
      >
        {/* Welcome Banner */}
        <div className="flex items-center gap-4 rounded-lg border border-white/[0.05] bg-white/[0.015] px-4 py-3">
          <AntigravityMark />
          <div className="min-w-0 font-mono text-xs">
            <div className="flex items-center gap-2">
              <span className="font-semibold text-white">Antigravity CLI</span>
              <span className="text-slate-500">headless</span>
            </div>
            <div className="truncate text-slate-400">
              {currentModelLabel} · Effort {pane.effort} · {pane.accountName}
            </div>
            <div className="truncate text-slate-500">{pane.cwd}</div>
          </div>
        </div>

        {pane.turns.map((turn) => (
          <div key={turn.id} className="space-y-3">
            {/* User prompt line */}
            {turn.prompt && (
              <div className="flex items-start gap-2 font-mono text-[13px] font-medium text-white">
                <span className="select-none text-slate-500">&gt;</span>
                <span className="whitespace-pre-wrap break-words">{turn.prompt}</span>
              </div>
            )}

            {/* Reasoning / Thinking */}
            <ReasoningBlock reasoning={turn.reasoning} active={turn.status === 'running'} />

            {/* Tool Steps */}
            {turn.tools.length > 0 && (
              <div className="space-y-2.5 pl-0.5">
                {turn.tools.map((tool) => (
                  <ToolStepView key={tool.id} tool={tool} />
                ))}
              </div>
            )}

            {/* Assistant Markdown Response */}
            {turn.response && (
              <div className="flex items-start gap-2.5">
                <span className="mt-1.5 h-2 w-2 shrink-0 rounded-full bg-slate-200" />
                <div className="min-w-0 flex-1">
                  <MarkdownView content={turn.response} />
                </div>
              </div>
            )}

            {/* Error */}
            {turn.error && (
              <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-300">
                {turn.error}
              </div>
            )}

            {/* Status / Metrics line */}
            {turn.status === 'running' ? (
              <div className="flex items-center gap-2 font-mono text-xs text-orange-300">
                <span className="animate-spin">✦</span>
                <span>Working...</span>
                <span className="text-slate-500">
                  (
                  <button
                    type="button"
                    onClick={onAbort}
                    className="underline decoration-slate-600 hover:text-slate-200"
                  >
                    esc to interrupt
                  </button>{' '}
                  · {elapsed}s · ↓ {formatTokens(turn.outputTokens + turn.thinkingTokens)} tokens)
                </span>
              </div>
            ) : (
              (turn.durationSecs > 0 || turn.outputTokens > 0) && (
                <div className="font-mono text-[11px] text-slate-500">
                  ✓ {turn.durationSecs.toFixed(1)}s · ↓ {formatTokens(turn.outputTokens)} out
                  {turn.thinkingTokens > 0 ? ` · ${formatTokens(turn.thinkingTokens)} think` : ''}
                  {turn.status === 'aborted' ? ' · abgebrochen' : ''}
                </div>
              )
            )}
          </div>
        ))}

        {running && !runningTurn && (
          <div className="flex items-center gap-2 font-mono text-xs text-orange-300">
            <span className="animate-spin">✦</span>
            <span>Starting agy... ({elapsed}s)</span>
          </div>
        )}
      </div>

      {/* Bottom Composer */}
      <div className="shrink-0 border-t border-white/[0.06] bg-[#0a0c10] px-3 py-2.5">
        <div className="flex items-end gap-2">
          <span className="pb-1.5 font-mono text-sm text-slate-500">&gt;</span>
          <textarea
            ref={textareaRef}
            rows={1}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder='Try "git diff", oder Prompt eingeben...'
            className="max-h-32 min-h-[28px] flex-1 resize-none bg-transparent py-1 font-mono text-xs text-slate-100 placeholder-slate-500 focus:outline-none"
          />
          {running ? (
            <button
              type="button"
              onClick={onAbort}
              title="Abbrechen (Esc)"
              className="inline-flex h-7 items-center gap-1 rounded-md border border-red-500/40 bg-red-500/15 px-2.5 text-[11px] font-medium text-red-200 hover:bg-red-500/25"
            >
              <Square className="h-3 w-3 fill-current" />
              Stop
            </button>
          ) : (
            <button
              type="button"
              disabled={!input.trim()}
              onClick={() => {
                if (input.trim()) {
                  onSend(input.trim());
                  setInput('');
                }
              }}
              className="inline-flex h-7 items-center gap-1 rounded-md bg-white/[0.08] px-2.5 text-[11px] font-medium text-slate-200 hover:bg-orange-600 hover:text-white disabled:opacity-35"
            >
              <Send className="h-3 w-3" />
            </button>
          )}
        </div>

        {/* Mode + Model + Reasoning Effort + CWD bar */}
        <div className="mt-2 flex flex-wrap items-center gap-2 border-t border-white/[0.05] pt-2 text-[11px]">
          <button
            type="button"
            onClick={cycleMode}
            title="Modus wechseln (Shift+Tab)"
            className={`inline-flex items-center gap-1 font-mono ${currentModeObj.color} hover:opacity-80`}
          >
            <span>&raquo;</span>
            <span>{currentModeObj.label}</span>
            <span className="text-slate-600">(shift+tab)</span>
          </button>

          <div className="ml-auto flex flex-wrap items-center gap-1.5">
            <select
              value={pane.model}
              onChange={(e) => onUpdatePane({ model: e.target.value })}
              title="Antigravity Modell"
              className="max-w-[190px] rounded border border-white/[0.08] bg-[#12151d] px-2 py-0.5 text-[11px] text-slate-200 focus:border-orange-500/60 focus:outline-none"
            >
              {Object.entries(groupedModels).map(([group, list]) => (
                <optgroup key={group} label={group}>
                  {list.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </optgroup>
              ))}
              {!models.some((m) => m.id === pane.model) && pane.model && (
                <option value={pane.model}>{pane.model}</option>
              )}
            </select>

            <select
              value={pane.effort}
              onChange={(e) => onUpdatePane({ effort: e.target.value })}
              title="Reasoning Effort (--effort)"
              className="rounded border border-white/[0.08] bg-[#12151d] px-2 py-0.5 text-[11px] text-slate-200 focus:border-orange-500/60 focus:outline-none"
            >
              {EFFORTS.map((eff) => (
                <option key={eff.id} value={eff.id}>
                  Effort: {eff.label}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() => void pickCwd()}
              title={pane.cwd}
              className="inline-flex max-w-[140px] items-center gap-1 truncate rounded border border-white/[0.08] bg-[#12151d] px-2 py-0.5 text-[11px] text-slate-400 hover:text-slate-200"
            >
              <FolderOpen className="h-3 w-3 shrink-0" />
              <span className="truncate">{pane.cwd.split(/[\\/]/).filter(Boolean).pop() || pane.cwd}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
