import { open } from '@tauri-apps/plugin-dialog';
import {
  Activity,
  AlertTriangle,
  ExternalLink,
  FolderOpen,
  LayoutGrid,
  LogOut,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Settings,
  Shield,
  Terminal as TerminalIcon,
  Trash2,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api } from './api';
import { AccountModal, type AccountModalState } from './components/AccountModal';
import { SessionsView } from './components/SessionsView';
import { SettingsModal } from './components/SettingsModal';
import { TerminalPane, type TerminalBufferStore } from './components/TerminalPane';
import type { AccountInfo, AppSettings, DashboardState, GuiSessionInfo } from './types';

type ViewMode = 'tabs' | 'grid' | 'sessions';

function planBadgeClass(plan: string): string {
  if (plan === 'Pro (Paid)') {
    return 'border-orange-500/40 bg-orange-500/15 text-orange-300 font-semibold';
  }
  if (plan === 'Pro') {
    return 'border-amber-500/30 bg-amber-500/10 text-amber-300';
  }
  return 'border-slate-700 bg-slate-800/80 text-slate-400';
}

function barColors(pct: number): { bar: string; text: string } {
  if (pct >= 50) return { bar: 'bg-emerald-500', text: 'text-emerald-300' };
  if (pct >= 20) return { bar: 'bg-orange-400', text: 'text-orange-300' };
  return { bar: 'bg-red-500', text: 'text-red-400' };
}

function gridColsClass(count: number): string {
  if (count <= 1) return 'grid-cols-1';
  if (count <= 4) return 'grid-cols-2';
  return 'grid-cols-3';
}

export default function App() {
  const [state, setState] = useState<DashboardState | null>(null);
  const [sessions, setSessions] = useState<GuiSessionInfo[]>([]);
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [maximizedSessionId, setMaximizedSessionId] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<ViewMode>('grid');
  const [cwd, setCwd] = useState<string>('');
  const [modal, setModal] = useState<AccountModalState>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [refreshingWeekly, setRefreshingWeekly] = useState(false);
  const [toast, setToast] = useState<{ text: string; error?: boolean } | null>(null);

  const buffersRef = useRef<Map<string, string>>(new Map());
  const listenersRef = useRef<Map<string, Set<(chunk: string) => void>>>(new Map());

  const bufferStore = useMemo<TerminalBufferStore>(
    () => ({
      get: (id) => buffersRef.current.get(id) ?? '',
      subscribe: (id, fn) => {
        let set = listenersRef.current.get(id);
        if (!set) {
          set = new Set();
          listenersRef.current.set(id, set);
        }
        set.add(fn);
        return () => {
          listenersRef.current.get(id)?.delete(fn);
        };
      },
    }),
    [],
  );

  const showToast = useCallback((text: string, error = false) => {
    setToast({ text, error });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 4200);
    return () => clearTimeout(timer);
  }, [toast]);

  const loadState = useCallback(async () => {
    try {
      const next = await api.getState();
      setState(next);
      setSessions(next.guiSessions);
      setCwd((prev) => prev || next.settings.defaultCwd || next.paths.realHome);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  }, [showToast]);

  useEffect(() => {
    void loadState();
  }, [loadState]);

  useEffect(() => {
    let unsubData: (() => void) | undefined;
    let unsubExit: (() => void) | undefined;

    void api.onPtyData(({ sessionId, data }) => {
      const prev = buffersRef.current.get(sessionId) ?? '';
      const combined = prev.length > 200_000 ? prev.slice(-150_000) + data : prev + data;
      buffersRef.current.set(sessionId, combined);
      listenersRef.current.get(sessionId)?.forEach((cb) => cb(data));
    }).then((fn) => {
      unsubData = fn;
    });

    void api.onPtyExit(({ sessionId, code }) => {
      setSessions((prev) =>
        prev.map((s) => (s.sessionId === sessionId ? { ...s, running: false, exitCode: code } : s)),
      );
      void loadState();
    }).then((fn) => {
      unsubExit = fn;
    });

    return () => {
      unsubData?.();
      unsubExit?.();
    };
  }, [loadState]);

  const handleRefreshWeekly = async (accountId: string | null, force = true) => {
    setRefreshingWeekly(true);
    try {
      const next = await api.refreshWeekly(accountId, force);
      setState(next);
      showToast('Weekly-Limits aktualisiert.');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setRefreshingWeekly(false);
    }
  };

  useEffect(() => {
    if (!state) return;
    if (state.accounts.some((a) => (a.loggedIn || a.isMain) && a.weekly.needsRefresh)) {
      void api.refreshWeekly(null, false).then((next) => setState(next)).catch(() => {});
    }
    // Run only once on initial state hydration when needed
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [Boolean(state)]);

  const startInGui = async (accountId: string) => {
    try {
      const sess = await api.startPtySession({
        accountId,
        cwd: cwd || undefined,
      });
      setSessions((prev) => [...prev, sess]);
      setActiveSessionId(sess.sessionId);
      setMaximizedSessionId(null);
      if (viewMode === 'sessions') setViewMode('tabs');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const startGridInGui = async () => {
    if (!state) return;
    const savedIds = state.accounts.filter((a) => !a.isMain).map((a) => a.id);
    if (savedIds.length === 0) {
      showToast('Noch keine Accounts hinterlegt.', true);
      return;
    }
    try {
      const created = await api.startPtyGrid({
        accountIds: savedIds,
        cwd: cwd || undefined,
      });
      setSessions((prev) => [...prev, ...created]);
      if (created[0]) setActiveSessionId(created[0].sessionId);
      setMaximizedSessionId(null);
      setViewMode('grid');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const startExternal = async (accountId: string) => {
    try {
      const msg = await api.startExternalAccount(accountId, cwd || undefined);
      showToast(msg);
      void loadState();
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const startExternalGrid = async () => {
    try {
      const msg = await api.startExternalGrid(cwd || undefined);
      showToast(msg);
      void loadState();
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const closeGuiSession = async (sessionId: string) => {
    await api.ptyKill(sessionId);
    buffersRef.current.delete(sessionId);
    listenersRef.current.delete(sessionId);
    setSessions((prev) => {
      const next = prev.filter((s) => s.sessionId !== sessionId);
      if (activeSessionId === sessionId) {
        setActiveSessionId(next[next.length - 1]?.sessionId ?? null);
      }
      if (maximizedSessionId === sessionId) {
        setMaximizedSessionId(null);
      }
      return next;
    });
  };

  const restartGuiSession = async (sess: GuiSessionInfo) => {
    await closeGuiSession(sess.sessionId);
    await startInGui(sess.accountId);
  };

  const pickCwd = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === 'string') {
      setCwd(selected);
    }
  };

  const savedCount = state?.accounts.filter((a) => !a.isMain).length ?? 0;
  const visibleSessions =
    maximizedSessionId && viewMode === 'grid'
      ? sessions.filter((s) => s.sessionId === maximizedSessionId)
      : sessions;

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0b0e14] text-slate-100">
      {/* Sidebar */}
      <aside className="flex w-80 shrink-0 flex-col border-r border-slate-800/90 bg-[#0f141e]">
        <div className="flex items-center justify-between border-b border-slate-800/80 px-4 py-3.5">
          <div>
            <div className="flex items-center gap-2">
              <span className="inline-block h-2.5 w-2.5 rounded-full bg-orange-500 shadow-[0_0_10px_rgba(249,115,22,0.8)]" />
              <h1 className="text-sm font-bold tracking-tight text-slate-100">CodeForge</h1>
              <span className="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] font-medium text-slate-400">
                Antigravity
              </span>
            </div>
            <p className="mt-0.5 text-[11px] text-slate-500">
              {state?.agy.platform ?? '—'} ·{' '}
              {state?.agy.found ? (
                <span className="text-emerald-400">agy bereit</span>
              ) : (
                <span className="text-red-400">agy fehlt</span>
              )}
            </p>
          </div>
          <button
            type="button"
            onClick={() => setSettingsOpen(true)}
            title="Einstellungen"
            className="rounded-lg border border-slate-800 bg-[#141a26] p-2 text-slate-300 hover:border-slate-700 hover:text-white"
          >
            <Settings className="h-4 w-4" />
          </button>
        </div>

        {/* Action buttons */}
        <div className="grid grid-cols-2 gap-2 border-b border-slate-800/80 p-3">
          <button
            type="button"
            onClick={() => setModal({ kind: 'add' })}
            className="inline-flex items-center justify-center gap-1.5 rounded-lg bg-orange-600 px-3 py-2 text-xs font-semibold text-white transition-colors hover:bg-orange-500"
          >
            <Plus className="h-3.5 w-3.5" />
            Account
          </button>
          <button
            type="button"
            onClick={() => void startGridInGui()}
            disabled={savedCount === 0}
            className="inline-flex items-center justify-center gap-1.5 rounded-lg border border-orange-500/40 bg-orange-500/10 px-3 py-2 text-xs font-semibold text-orange-200 transition-colors hover:bg-orange-500/20 disabled:opacity-40"
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            Grid ({savedCount})
          </button>
        </div>

        {/* Accounts list */}
        <div className="flex-1 space-y-2.5 overflow-y-auto p-3">
          <div className="flex items-center justify-between px-1">
            <span className="text-[11px] font-semibold tracking-wider text-slate-500 uppercase">
              Accounts
            </span>
            <button
              type="button"
              onClick={() => void handleRefreshWeekly(null, true)}
              disabled={refreshingWeekly}
              className="inline-flex items-center gap-1 text-[11px] text-slate-400 hover:text-orange-300 disabled:opacity-50"
            >
              <RefreshCw className={`h-3 w-3 ${refreshingWeekly ? 'animate-spin' : ''}`} />
              Limits
            </button>
          </div>

          {state?.accounts.map((acc) => (
            <AccountCard
              key={acc.id}
              account={acc}
              onStartGui={() => void startInGui(acc.id)}
              onStartExternal={() => void startExternal(acc.id)}
              onRename={() => setModal({ kind: 'rename', account: acc })}
              onPlan={() => setModal({ kind: 'plan', account: acc })}
              onLogout={() => setModal({ kind: 'logout', account: acc })}
              onDelete={() => setModal({ kind: 'delete', account: acc })}
            />
          ))}

          {state && state.accounts.filter((a) => !a.isMain).length === 0 && (
            <div className="rounded-xl border border-dashed border-slate-800 p-4 text-center text-xs text-slate-400">
              Noch keine eigenen Accounts angelegt. Klicke auf <strong>+ Account</strong>.
            </div>
          )}
        </div>

        {/* Footer info */}
        <div className="border-t border-slate-800/80 px-3 py-2.5 text-[11px] text-slate-500">
          <button
            type="button"
            onClick={() => void startExternalGrid()}
            disabled={savedCount === 0}
            className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-800 bg-[#141a26] px-3 py-1.5 text-xs text-slate-300 hover:border-slate-700 hover:text-white disabled:opacity-40"
          >
            <ExternalLink className="h-3.5 w-3.5 text-orange-400" />
            {state?.agy.platform === 'windows'
              ? 'Externes Grid (wt.exe)'
              : 'Externes Grid (tmux)'}
          </button>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex min-w-0 flex-1 flex-col">
        {/* Top bar */}
        <header className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800/90 bg-[#0f141e]/80 px-4 py-2.5">
          <div className="flex min-w-0 flex-1 items-center gap-2">
            <div className="flex min-w-0 max-w-md flex-1 items-center gap-1.5 rounded-lg border border-slate-800 bg-[#0b0e14] px-2.5 py-1.5">
              <FolderOpen className="h-3.5 w-3.5 shrink-0 text-slate-400" />
              <input
                type="text"
                value={cwd}
                onChange={(e) => setCwd(e.target.value)}
                placeholder="Arbeitsverzeichnis"
                className="min-w-0 flex-1 bg-transparent text-xs text-slate-200 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void pickCwd()}
                className="rounded px-1.5 py-0.5 text-[11px] text-orange-400 hover:bg-slate-800"
              >
                Waehlen
              </button>
            </div>
          </div>

          <div className="flex items-center gap-1.5">
            <div className="inline-flex rounded-lg border border-slate-800 bg-[#0b0e14] p-0.5 text-xs">
              <button
                type="button"
                onClick={() => {
                  setMaximizedSessionId(null);
                  setViewMode('grid');
                }}
                className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors ${
                  viewMode === 'grid'
                    ? 'bg-orange-600 text-white'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                Grid
              </button>
              <button
                type="button"
                onClick={() => {
                  setMaximizedSessionId(null);
                  setViewMode('tabs');
                }}
                className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors ${
                  viewMode === 'tabs'
                    ? 'bg-orange-600 text-white'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                <TerminalIcon className="h-3.5 w-3.5" />
                Tabs ({sessions.length})
              </button>
              <button
                type="button"
                onClick={() => {
                  void loadState();
                  setViewMode('sessions');
                }}
                className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors ${
                  viewMode === 'sessions'
                    ? 'bg-orange-600 text-white'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                <Activity className="h-3.5 w-3.5" />
                Sessions
              </button>
            </div>
          </div>
        </header>

        {!state?.agy.found && state && (
          <div className="flex items-center justify-between gap-3 border-b border-amber-500/30 bg-amber-500/10 px-4 py-2 text-xs text-amber-200">
            <div className="flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 shrink-0 text-amber-400" />
              <span>
                <code>agy</code> wurde nicht automatisch gefunden. Bitte in den Einstellungen den
                Pfad zu <code>agy</code> / <code>agy.exe</code> hinterlegen.
              </span>
            </div>
            <button
              type="button"
              onClick={() => setSettingsOpen(true)}
              className="shrink-0 rounded border border-amber-400/40 px-2.5 py-1 font-medium hover:bg-amber-400/20"
            >
              Einstellungen
            </button>
          </div>
        )}

        {/* Tab strip in tabs mode */}
        {viewMode === 'tabs' && sessions.length > 0 && (
          <div className="flex items-center gap-1 overflow-x-auto border-b border-slate-800/80 bg-[#0d1119] px-3 py-1.5">
            {sessions.map((sess) => {
              const isAct = sess.sessionId === activeSessionId;
              return (
                <button
                  key={sess.sessionId}
                  type="button"
                  onClick={() => setActiveSessionId(sess.sessionId)}
                  className={`inline-flex items-center gap-2 rounded-md border px-2.5 py-1 text-xs transition-colors ${
                    isAct
                      ? 'border-orange-500/60 bg-orange-500/15 text-orange-200'
                      : 'border-slate-800 bg-[#121722] text-slate-400 hover:text-slate-200'
                  }`}
                >
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      sess.running ? 'bg-emerald-400' : 'bg-slate-500'
                    }`}
                  />
                  <span>{sess.accountName}</span>
                </button>
              );
            })}
          </div>
        )}

        {/* Workspace body */}
        <div className="relative min-h-0 flex-1 overflow-hidden">
          {viewMode === 'sessions' && state ? (
            <SessionsView
              guiSessions={sessions}
              externalSessions={state.externalSessions}
              platform={state.agy.platform}
              onFocusGui={(sid) => {
                setActiveSessionId(sid);
                setViewMode('tabs');
              }}
              onKillGui={(sid) => void closeGuiSession(sid)}
              onKillExternal={(name) =>
                void api
                  .killExternalSession(name)
                  .then(() => loadState())
                  .catch((e) => showToast(String(e), true))
              }
              onRefresh={() => void loadState()}
            />
          ) : sessions.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center p-8 text-center">
              <div className="max-w-lg space-y-5">
                <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-orange-500/30 bg-orange-500/10">
                  <TerminalIcon className="h-7 w-7 text-orange-400" />
                </div>
                <div>
                  <h2 className="text-xl font-semibold text-slate-100">
                    Antigravity Multi-Account Workspace
                  </h2>
                  <p className="mt-1.5 text-sm text-slate-400">
                    Starte links einen Account im eingebauten Terminal oder oeffne alle gespeicherten
                    Accounts gleichzeitig im Grid — nativ unter Windows &amp; Linux.
                  </p>
                </div>
                <div className="flex flex-wrap justify-center gap-3">
                  <button
                    type="button"
                    onClick={() => void startGridInGui()}
                    disabled={savedCount === 0}
                    className="inline-flex items-center gap-2 rounded-lg bg-orange-600 px-4 py-2.5 text-sm font-semibold text-white hover:bg-orange-500 disabled:opacity-40"
                  >
                    <LayoutGrid className="h-4 w-4" />
                    Alle Accounts im Grid starten ({savedCount})
                  </button>
                  <button
                    type="button"
                    onClick={() => setModal({ kind: 'add' })}
                    className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-[#121722] px-4 py-2.5 text-sm font-medium text-slate-200 hover:bg-slate-800"
                  >
                    <Plus className="h-4 w-4" />
                    Account hinzufuegen
                  </button>
                </div>
              </div>
            </div>
          ) : viewMode === 'grid' ? (
            <div
              className={`grid h-full gap-2.5 p-2.5 ${
                maximizedSessionId ? 'grid-cols-1' : gridColsClass(visibleSessions.length)
              }`}
              style={{ gridAutoRows: 'minmax(0, 1fr)' }}
            >
              {visibleSessions.map((sess) => (
                <TerminalPane
                  key={sess.sessionId}
                  session={sess}
                  bufferStore={bufferStore}
                  active={sess.sessionId === activeSessionId}
                  isGrid
                  maximized={maximizedSessionId === sess.sessionId}
                  onFocus={() => setActiveSessionId(sess.sessionId)}
                  onToggleMaximize={() =>
                    setMaximizedSessionId((prev) =>
                      prev === sess.sessionId ? null : sess.sessionId,
                    )
                  }
                  onClose={() => void closeGuiSession(sess.sessionId)}
                  onRestart={() => void restartGuiSession(sess)}
                />
              ))}
            </div>
          ) : (
            <div className="h-full p-2.5">
              {sessions.map((sess) => {
                const isAct =
                  sess.sessionId === (activeSessionId ?? sessions[sessions.length - 1]?.sessionId);
                return (
                  <div key={sess.sessionId} className={isAct ? 'h-full' : 'hidden'}>
                    <TerminalPane
                      session={sess}
                      bufferStore={bufferStore}
                      active={isAct}
                      isGrid={false}
                      maximized={false}
                      onFocus={() => setActiveSessionId(sess.sessionId)}
                      onToggleMaximize={() => {}}
                      onClose={() => void closeGuiSession(sess.sessionId)}
                      onRestart={() => void restartGuiSession(sess)}
                    />
                  </div>
                );
              })}
            </div>
          )}

          {toast && (
            <div
              className={`fixed right-4 bottom-4 z-50 rounded-lg border px-4 py-2.5 text-xs font-medium shadow-xl ${
                toast.error
                  ? 'border-red-500/40 bg-red-950/90 text-red-200'
                  : 'border-slate-700 bg-[#161d2b] text-slate-100'
              }`}
            >
              {toast.text}
            </div>
          )}
        </div>
      </main>

      <AccountModal
        key={modal ? `${modal.kind}-${'account' in modal ? modal.account.id : 'new'}` : 'closed'}
        modal={modal}
        onClose={() => setModal(null)}
        onAdd={async (name, startNow) => {
          const created = await api.createAccount(name);
          await loadState();
          showToast(`Account "${created.name}" angelegt.`);
          if (startNow) {
            await startInGui(created.id);
          }
        }}
        onRename={async (id, name) => {
          await api.renameAccount(id, name);
          await loadState();
          showToast('Account umbenannt.');
        }}
        onSetPlan={async (id, plan) => {
          await api.setAccountPlan(id, plan);
          await loadState();
          showToast(`Plan auf "${plan}" gesetzt.`);
        }}
        onLogout={async (id) => {
          await api.logoutAccount(id);
          await loadState();
          showToast('Account abgemeldet.');
        }}
        onDelete={async (id) => {
          await api.deleteAccount(id);
          await loadState();
          showToast('Account geloescht.');
        }}
      />

      {state && (
        <SettingsModal
          key={settingsOpen ? 'open' : 'closed'}
          openModal={settingsOpen}
          settings={state.settings}
          agy={state.agy}
          paths={state.paths}
          onClose={() => setSettingsOpen(false)}
          onSave={async (next: AppSettings) => {
            const updated = await api.saveSettings(next);
            setState(updated);
            showToast('Einstellungen gespeichert.');
          }}
        />
      )}
    </div>
  );
}

interface AccountCardProps {
  account: AccountInfo;
  onStartGui: () => void;
  onStartExternal: () => void;
  onRename: () => void;
  onPlan: () => void;
  onLogout: () => void;
  onDelete: () => void;
}

function AccountCard({
  account,
  onStartGui,
  onStartExternal,
  onRename,
  onPlan,
  onLogout,
  onDelete,
}: AccountCardProps) {
  return (
    <div className="group rounded-xl border border-slate-800/90 bg-[#131926] p-3 transition-colors hover:border-slate-700">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <span className="truncate text-xs font-semibold text-slate-100">{account.name}</span>
            <span
              className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] ${planBadgeClass(
                account.plan,
              )}`}
            >
              {account.plan}
            </span>
          </div>
          <div
            className={`mt-0.5 truncate text-[11px] ${
              account.email ? 'text-emerald-400' : 'text-slate-500'
            }`}
          >
            {account.email || (account.isMain ? 'Hauptprofil' : 'nicht angemeldet')}
          </div>
        </div>

        <button
          type="button"
          onClick={onStartGui}
          title="Im Terminal starten"
          className="inline-flex shrink-0 items-center gap-1 rounded-lg bg-orange-600/90 px-2.5 py-1.5 text-[11px] font-semibold text-white hover:bg-orange-500"
        >
          <Play className="h-3 w-3 fill-current" />
          Start
        </button>
      </div>

      {/* Weekly Limits */}
      {(account.loggedIn || account.isMain) && (
        <div className="mt-2.5 space-y-1.5 border-t border-slate-800/80 pt-2">
          {account.weekly.items.length === 0 ? (
            <div className="text-[11px] text-slate-500">
              Weekly: nicht verfuegbar
              {account.weekly.resetLabel ? ` · ${account.weekly.resetLabel}` : ''}
            </div>
          ) : (
            <>
              {account.weekly.items.map((item) => {
                const colors = barColors(item.percent);
                return (
                  <div key={item.group} className="space-y-0.5">
                    <div className="flex items-center justify-between text-[11px]">
                      <span className="text-slate-400">{item.group}</span>
                      <span className={`font-mono font-medium ${colors.text}`}>
                        {item.percent}%
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-slate-800">
                      <div
                        className={`h-full rounded-full ${colors.bar}`}
                        style={{ width: `${item.percent}%` }}
                      />
                    </div>
                  </div>
                );
              })}
              {account.weekly.resetLabel && (
                <div className="text-[10px] text-slate-500">{account.weekly.resetLabel}</div>
              )}
            </>
          )}
        </div>
      )}

      {/* Quick actions */}
      <div className="mt-2 flex items-center justify-end gap-1 border-t border-slate-800/60 pt-1.5 opacity-80 group-hover:opacity-100">
        <button
          type="button"
          onClick={onStartExternal}
          title="In externem Terminal starten"
          className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-200"
        >
          <ExternalLink className="h-3 w-3" />
        </button>
        {!account.isMain && (
          <>
            <button
              type="button"
              onClick={onPlan}
              title="Plan aendern"
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-200"
            >
              <Shield className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={onRename}
              title="Umbenennen"
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-200"
            >
              <Pencil className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={onLogout}
              title="Abmelden (Token loeschen)"
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-amber-300"
            >
              <LogOut className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={onDelete}
              title="Account loeschen"
              className="rounded p-1 text-slate-400 hover:bg-red-500/15 hover:text-red-300"
            >
              <Trash2 className="h-3 w-3" />
            </button>
          </>
        )}
      </div>
    </div>
  );
}
