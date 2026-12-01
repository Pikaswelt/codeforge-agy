import {
  Activity,
  ExternalLink,
  History,
  LayoutGrid,
  MessageSquare,
  Play,
  Plus,
  RefreshCw,
  Search,
  Terminal as TerminalIcon,
  Trash2,
  X,
} from 'lucide-react';
import { useState } from 'react';
import type {
  AccountInfo,
  AgyDiscovery,
  ConversationSummary,
  ExternalSessionInfo,
  GuiSessionInfo,
} from '../types';

export type RightTab = 'dashboard' | 'history' | 'sessions';

interface RightPanelProps {
  tab: RightTab;
  onChangeTab: (tab: RightTab) => void;
  onClose: () => void;
  accounts: AccountInfo[];
  agy: AgyDiscovery;
  conversations: ConversationSummary[];
  guiSessions: GuiSessionInfo[];
  externalSessions: ExternalSessionInfo[];
  activeChatsCount: number;
  refreshingWeekly: boolean;
  onRefreshWeekly: () => void;
  onNewChat: (accountId: string) => void;
  onNewTerminal: (accountId: string) => void;
  onStartExternal: (accountId: string) => void;
  onStartExternalGrid: () => void;
  onOpenConversation: (conv: ConversationSummary) => void;
  onDeleteConversation: (conv: ConversationSummary) => void;
  onFocusPty: (sessionId: string) => void;
  onKillPty: (sessionId: string) => void;
  onKillExternal: (name: string) => void;
}

function formatRelative(ts: number): string {
  if (!ts) return '—';
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 60) return `${diffSec}s`;
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}m`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h`;
  return `${Math.floor(hrs / 24)}d`;
}

export function RightPanel({
  tab,
  onChangeTab,
  onClose,
  accounts,
  agy,
  conversations,
  guiSessions,
  externalSessions,
  activeChatsCount,
  refreshingWeekly,
  onRefreshWeekly,
  onNewChat,
  onNewTerminal,
  onStartExternal,
  onStartExternalGrid,
  onOpenConversation,
  onDeleteConversation,
  onFocusPty,
  onKillPty,
  onKillExternal,
}: RightPanelProps) {
  const [search, setSearch] = useState('');
  const [accountFilter, setAccountFilter] = useState<string>('all');

  const loggedAccounts = accounts.filter((a) => a.loggedIn || !a.isMain);
  const totalSessions = activeChatsCount + guiSessions.length + externalSessions.length;

  const avgGemini = (() => {
    const vals = loggedAccounts
      .flatMap((a) => a.weekly.items.filter((i) => i.group === 'Gemini').map((i) => i.percent));
    if (vals.length === 0) return null;
    return Math.round(vals.reduce((s, v) => s + v, 0) / vals.length);
  })();

  const filteredConversations = conversations.filter((c) => {
    if (accountFilter !== 'all' && c.accountId !== accountFilter) return false;
    if (!search.trim()) return true;
    const q = search.trim().toLowerCase();
    return (
      c.title.toLowerCase().includes(q) ||
      c.preview.toLowerCase().includes(q) ||
      c.accountName.toLowerCase().includes(q) ||
      c.cwd.toLowerCase().includes(q)
    );
  });

  const barAccounts = accounts.filter((a) => a.loggedIn || a.weekly.items.length > 0);

  return (
    <aside className="flex h-full min-h-0 w-[370px] xl:w-[410px] shrink-0 flex-col overflow-hidden rounded-xl border border-white/[0.07] bg-[#0c0e13]">
      {/* Right panel tab header matching ref_gui */}
      <div className="flex h-9 shrink-0 items-center justify-between border-b border-white/[0.06] bg-[#101218] px-2 text-xs">
        <div className="flex min-w-0 items-center gap-1">
          <button
            type="button"
            onClick={() => onChangeTab('dashboard')}
            className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
              tab === 'dashboard'
                ? 'bg-white/[0.08] text-white'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <LayoutGrid className="h-3 w-3 text-indigo-400" />
            Dashboard
          </button>
          <button
            type="button"
            onClick={() => onChangeTab('history')}
            className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
              tab === 'history'
                ? 'bg-white/[0.08] text-white'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <History className="h-3 w-3 text-amber-400" />
            Verlauf
            <span className="rounded bg-amber-500/20 px-1 text-[10px] text-amber-300">
              {conversations.length}
            </span>
          </button>
          <button
            type="button"
            onClick={() => onChangeTab('sessions')}
            className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
              tab === 'sessions'
                ? 'bg-white/[0.08] text-white'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Activity className="h-3 w-3 text-emerald-400" />
            Sessions
            {totalSessions > 0 && (
              <span className="rounded bg-emerald-500/20 px-1 text-[10px] text-emerald-300">
                {totalSessions}
              </span>
            )}
          </button>
        </div>

        <div className="flex items-center gap-0.5 text-slate-400">
          <button
            type="button"
            onClick={() => onNewChat(accounts[0]?.id ?? '-')}
            title="Neuer Chat"
            className="rounded p-1 hover:bg-white/[0.06] hover:text-slate-100"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={onClose}
            title="Panel schliessen"
            className="rounded p-1 hover:bg-white/[0.06] hover:text-slate-100"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Pseudo URL/Status bar like ref_gui */}
      <div className="flex h-8 shrink-0 items-center justify-between gap-2 border-b border-white/[0.05] bg-[#0a0c10] px-3 text-[11px]">
        <div className="flex min-w-0 flex-1 items-center gap-2 rounded border border-white/[0.06] bg-white/[0.02] px-2 py-0.5 font-mono text-slate-300">
          <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${agy.found ? 'bg-emerald-400' : 'bg-red-400'}`} />
          <span className="truncate">antigravity://{agy.platform}/accounts</span>
        </div>
        <button
          type="button"
          onClick={onRefreshWeekly}
          disabled={refreshingWeekly}
          title="Weekly-Limits neu abrufen"
          className="rounded p-1 text-slate-400 hover:bg-white/[0.06] hover:text-slate-100 disabled:opacity-40"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${refreshingWeekly ? 'animate-spin' : ''}`} />
        </button>
      </div>

      {/* Body */}
      <div className="min-h-0 flex-1 overflow-y-auto p-4">
        {tab === 'dashboard' && (
          <div className="space-y-5">
            <div className="space-y-1">
              <div className="flex items-center justify-between text-[11px]">
                <span className="inline-flex items-center gap-1.5 text-slate-400">
                  <span className={`h-1.5 w-1.5 rounded-full ${agy.found ? 'bg-emerald-400' : 'bg-amber-400'}`} />
                  {agy.found ? 'Antigravity CLI operational' : 'agy CLI nicht gefunden'}
                </span>
                <span className="font-mono text-slate-500">{agy.platform}</span>
              </div>
              <div className="flex items-center gap-2 pt-0.5">
                <h2 className="text-base font-semibold text-white">Account Overview</h2>
                <span className="rounded-full border border-indigo-400/30 bg-indigo-500/15 px-2 py-0.5 text-[10px] font-medium text-indigo-300">
                  {agy.found ? 'Ready' : 'Setup'}
                </span>
              </div>
            </div>

            {/* 3 Metric Cards */}
            <div className="grid grid-cols-3 gap-2">
              <div className="rounded-lg border border-white/[0.07] bg-[#11141c] p-2.5">
                <div className="text-[10px] text-slate-500">Accounts</div>
                <div className="mt-1 text-lg font-semibold text-white">
                  {accounts.filter((a) => a.loggedIn).length}
                  <span className="text-xs text-slate-500">/{accounts.length}</span>
                </div>
              </div>
              <div className="rounded-lg border border-white/[0.07] bg-[#11141c] p-2.5">
                <div className="text-[10px] text-slate-500">Chats</div>
                <div className="mt-1 text-lg font-semibold text-white">{conversations.length}</div>
              </div>
              <div className="rounded-lg border border-white/[0.07] bg-[#11141c] p-2.5">
                <div className="text-[10px] text-slate-500">Gemini Ø</div>
                <div className="mt-1 text-lg font-semibold text-white">
                  {avgGemini !== null ? `${avgGemini}%` : '—'}
                </div>
              </div>
            </div>

            {/* Mini Bar Visualizer (Weekly Limits across accounts) */}
            {barAccounts.length > 0 && (
              <div className="space-y-2">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-slate-400">Weekly Limits · Verbleibend</span>
                  <span className="font-semibold text-slate-200">{barAccounts.length} aktiv</span>
                </div>
                <div className="flex h-16 items-end gap-2 rounded-lg border border-white/[0.06] bg-[#090b10] px-3 pt-2.5 pb-1.5">
                  {barAccounts.map((acc) => {
                    const gem = acc.weekly.items.find((i) => i.group === 'Gemini')?.percent ?? 0;
                    const claude = acc.weekly.items.find((i) => i.group === 'Claude/GPT')?.percent;
                    return (
                      <div
                        key={acc.id}
                        title={`${acc.name}: Gemini ${gem}%${claude !== undefined ? ` · Claude/GPT ${claude}%` : ''}`}
                        className="flex h-full flex-1 flex-col items-center justify-end gap-1"
                      >
                        <div className="flex w-full flex-1 items-end justify-center gap-1">
                          <div
                            className="w-2.5 rounded-t bg-indigo-500/85 transition-all"
                            style={{ height: `${Math.max(12, gem)}%` }}
                          />
                          {claude !== undefined && (
                            <div
                              className="w-2.5 rounded-t bg-orange-400/85 transition-all"
                              style={{ height: `${Math.max(12, claude)}%` }}
                            />
                          )}
                        </div>
                        <span className="w-full truncate text-center text-[9px] text-slate-500">
                          {acc.name.slice(0, 6)}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {/* Accounts table (Route access style, NO Pro) */}
            <div className="space-y-1.5">
              <div className="text-[11px] font-medium text-slate-400">Accounts · Schnellstart</div>
              <div className="divide-y divide-white/[0.05] overflow-hidden rounded-lg border border-white/[0.07] bg-[#10131a]">
                {accounts.map((acc) => {
                  const gem = acc.weekly.items.find((i) => i.group === 'Gemini');
                  const cl = acc.weekly.items.find((i) => i.group === 'Claude/GPT');
                  return (
                    <div
                      key={acc.id}
                      className="flex items-center justify-between gap-2 px-3 py-2 text-xs hover:bg-white/[0.03]"
                    >
                      <div className="min-w-0">
                        <div className="truncate font-medium text-slate-200">{acc.name}</div>
                        <div className="truncate text-[10px] text-slate-500">
                          {acc.email || (acc.isMain ? 'Hauptprofil' : 'nicht angemeldet')}
                        </div>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        {gem && (
                          <span className="rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                            G {gem.percent}%
                          </span>
                        )}
                        {cl && (
                          <span className="rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
                            C {cl.percent}%
                          </span>
                        )}
                        <button
                          type="button"
                          onClick={() => onNewChat(acc.id)}
                          title="Headless Chat starten"
                          className="rounded border border-white/[0.08] bg-white/[0.04] px-2 py-0.5 text-[10px] text-slate-200 hover:bg-orange-600 hover:text-white"
                        >
                          Chat
                        </button>
                        <button
                          type="button"
                          onClick={() => onNewTerminal(acc.id)}
                          title="Terminal oeffnen"
                          className="rounded p-1 text-slate-400 hover:bg-white/[0.06] hover:text-white"
                        >
                          <TerminalIcon className="h-3 w-3" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>

            {/* Latest Conversations */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[11px]">
                <span className="font-medium text-slate-400">Latest</span>
                <button
                  type="button"
                  onClick={() => onChangeTab('history')}
                  className="text-slate-500 hover:text-slate-200"
                >
                  Alle ansehen
                </button>
              </div>
              <div className="space-y-1.5">
                {conversations.slice(0, 4).map((c) => (
                  <button
                    key={`${c.accountId}-${c.conversationId}`}
                    type="button"
                    onClick={() => onOpenConversation(c)}
                    className="flex w-full items-center justify-between gap-2 rounded-lg border border-white/[0.06] bg-[#10131a] px-3 py-2 text-left hover:border-white/[0.14]"
                  >
                    <div className="flex min-w-0 items-center gap-2.5">
                      <MessageSquare className="h-3.5 w-3.5 shrink-0 text-slate-400" />
                      <div className="min-w-0">
                        <div className="truncate text-xs font-medium text-slate-200">{c.title}</div>
                        <div className="truncate text-[10px] text-slate-500">{c.accountName}</div>
                      </div>
                    </div>
                    <span className="shrink-0 font-mono text-[10px] text-slate-500">
                      {formatRelative(c.updatedAt)}
                    </span>
                  </button>
                ))}
                {conversations.length === 0 && (
                  <div className="rounded-lg border border-dashed border-white/[0.07] p-3 text-center text-[11px] text-slate-500">
                    Noch keine gespeicherten Chats.
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {tab === 'history' && (
          <div className="space-y-3">
            <div className="flex gap-2">
              <div className="flex min-w-0 flex-1 items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#0a0c10] px-2.5 py-1.5">
                <Search className="h-3.5 w-3.5 shrink-0 text-slate-500" />
                <input
                  type="text"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Chats durchsuchen..."
                  className="min-w-0 flex-1 bg-transparent text-xs text-slate-200 placeholder-slate-500 focus:outline-none"
                />
              </div>
              <select
                value={accountFilter}
                onChange={(e) => setAccountFilter(e.target.value)}
                className="rounded-lg border border-white/[0.08] bg-[#0a0c10] px-2 py-1 text-xs text-slate-300 focus:outline-none"
              >
                <option value="all">Alle</option>
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1.5">
              {filteredConversations.map((conv) => (
                <div
                  key={`${conv.accountId}-${conv.conversationId}`}
                  className="group flex items-start justify-between gap-2 rounded-lg border border-white/[0.06] bg-[#10131a] p-2.5 hover:border-white/[0.14]"
                >
                  <button
                    type="button"
                    onClick={() => onOpenConversation(conv)}
                    className="min-w-0 flex-1 text-left"
                  >
                    <div className="flex items-center gap-1.5">
                      <span className="truncate text-xs font-medium text-slate-100">
                        {conv.title}
                      </span>
                      <span className="shrink-0 rounded bg-white/[0.06] px-1.5 py-0.5 text-[10px] text-slate-400">
                        {conv.accountName}
                      </span>
                    </div>
                    {conv.preview && conv.preview !== conv.title && (
                      <div className="mt-0.5 truncate text-[11px] text-slate-400">
                        {conv.preview}
                      </div>
                    )}
                    <div className="mt-1 flex items-center gap-2 font-mono text-[10px] text-slate-500">
                      <span>{formatRelative(conv.updatedAt)}</span>
                      <span>·</span>
                      <span>{conv.stepCount} Steps</span>
                      {conv.cwd && (
                        <>
                          <span>·</span>
                          <span className="truncate">{conv.cwd}</span>
                        </>
                      )}
                    </div>
                  </button>
                  {conv.source === 'gui' && (
                    <button
                      type="button"
                      onClick={() => onDeleteConversation(conv)}
                      title="Aus Verlauf entfernen"
                      className="rounded p-1 text-slate-500 opacity-0 hover:bg-red-500/15 hover:text-red-300 group-hover:opacity-100"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
              ))}
              {filteredConversations.length === 0 && (
                <div className="rounded-lg border border-dashed border-white/[0.07] p-6 text-center text-xs text-slate-500">
                  Keine passenden Chats gefunden.
                </div>
              )}
            </div>
          </div>
        )}

        {tab === 'sessions' && (
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-slate-300">Laufende Terminals &amp; CLI</span>
              <button
                type="button"
                onClick={onStartExternalGrid}
                className="inline-flex items-center gap-1 rounded-md border border-white/[0.08] bg-white/[0.04] px-2.5 py-1 text-[11px] text-slate-200 hover:bg-white/[0.08]"
              >
                <ExternalLink className="h-3 w-3 text-orange-400" />
                {agy.platform === 'windows' ? 'wt.exe Grid' : 'tmux Grid'}
              </button>
            </div>

            <div className="space-y-2">
              <div className="text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
                Eingebaute Terminals ({guiSessions.length})
              </div>
              {guiSessions.map((s) => (
                <div
                  key={s.sessionId}
                  className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.07] bg-[#10131a] px-3 py-2 text-xs"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${
                          s.running ? 'bg-emerald-400' : 'bg-slate-500'
                        }`}
                      />
                      <span className="truncate font-medium text-slate-200">{s.accountName}</span>
                    </div>
                    <div className="truncate text-[10px] text-slate-500">{s.cwd}</div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      onClick={() => onFocusPty(s.sessionId)}
                      className="rounded p-1 text-slate-400 hover:bg-white/[0.06] hover:text-white"
                    >
                      <Play className="h-3 w-3" />
                    </button>
                    <button
                      type="button"
                      onClick={() => onKillPty(s.sessionId)}
                      className="rounded p-1 text-slate-400 hover:bg-red-500/15 hover:text-red-300"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                </div>
              ))}
              {guiSessions.length === 0 && (
                <div className="rounded-lg border border-dashed border-white/[0.06] p-3 text-center text-[11px] text-slate-500">
                  Keine offenen Terminal-Panes.
                </div>
              )}
            </div>

            <div className="space-y-2">
              <div className="text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
                Externe Sessions ({externalSessions.length})
              </div>
              {externalSessions.map((ext) => (
                <div
                  key={ext.name}
                  className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.07] bg-[#10131a] px-3 py-2 text-xs"
                >
                  <div className="min-w-0">
                    <div className="truncate font-medium text-slate-200">{ext.label}</div>
                    <div className="font-mono text-[10px] text-slate-500">
                      {ext.name} · {ext.panes} Pane(s)
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => onKillExternal(ext.name)}
                    className="rounded p-1 text-slate-400 hover:bg-red-500/15 hover:text-red-300"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
              {externalSessions.length === 0 && (
                <div className="rounded-lg border border-dashed border-white/[0.06] p-3 text-center text-[11px] text-slate-500">
                  {agy.platform === 'windows'
                    ? 'Unter Windows laufen externe Sessions direkt in wt.exe.'
                    : 'Keine laufenden tmux-Sessions (cf-*).'}
                </div>
              )}
            </div>

            <div className="space-y-1.5 border-t border-white/[0.06] pt-3">
              <div className="text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
                Extern starten pro Account
              </div>
              <div className="flex flex-wrap gap-1.5">
                {accounts.map((a) => (
                  <button
                    key={a.id}
                    type="button"
                    onClick={() => onStartExternal(a.id)}
                    className="rounded-md border border-white/[0.07] bg-[#10131a] px-2.5 py-1 text-[11px] text-slate-300 hover:border-white/[0.15] hover:text-white"
                  >
                    {a.name}
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}
