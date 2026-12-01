import { ExternalLink, RefreshCw, Terminal, Trash2 } from 'lucide-react';
import type { ExternalSessionInfo, GuiSessionInfo } from '../types';

interface SessionsViewProps {
  guiSessions: GuiSessionInfo[];
  externalSessions: ExternalSessionInfo[];
  platform: string;
  onFocusGui: (sessionId: string) => void;
  onKillGui: (sessionId: string) => void;
  onKillExternal: (name: string) => void;
  onRefresh: () => void;
}

function formatEpoch(epoch: number, millis = false): string {
  const ts = millis ? epoch : epoch * 1000;
  if (!ts) return '—';
  return new Date(ts).toLocaleString('de-DE', {
    day: '2-digit',
    month: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function SessionsView({
  guiSessions,
  externalSessions,
  platform,
  onFocusGui,
  onKillGui,
  onKillExternal,
  onRefresh,
}: SessionsViewProps) {
  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="mx-auto max-w-4xl space-y-6">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-lg font-semibold text-slate-100">Laufende Sessions</h2>
            <p className="text-xs text-slate-400">
              Eingebaute GUI-Terminals sowie externe CLI-Sessions ({platform}).
            </p>
          </div>
          <button
            type="button"
            onClick={onRefresh}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#121722] px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Aktualisieren
          </button>
        </div>

        <section className="space-y-2">
          <h3 className="text-xs font-semibold tracking-wider text-slate-400 uppercase">
            GUI-Terminals ({guiSessions.length})
          </h3>
          {guiSessions.length === 0 ? (
            <div className="rounded-xl border border-slate-800/80 bg-[#121722]/60 p-4 text-xs text-slate-400">
              Keine geoeffneten GUI-Terminals.
            </div>
          ) : (
            <div className="space-y-2">
              {guiSessions.map((sess) => (
                <div
                  key={sess.sessionId}
                  className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-[#121722] px-4 py-3"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <Terminal className="h-4 w-4 text-orange-400" />
                      <span className="font-medium text-slate-100">{sess.accountName}</span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[11px] ${
                          sess.running
                            ? 'bg-emerald-500/15 text-emerald-300'
                            : 'bg-slate-800 text-slate-400'
                        }`}
                      >
                        {sess.running ? 'aktiv' : `beendet (${sess.exitCode ?? 0})`}
                      </span>
                    </div>
                    <div className="mt-1 truncate text-xs text-slate-400">
                      {sess.cwd} · seit {formatEpoch(sess.startedAt, true)}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      type="button"
                      onClick={() => onFocusGui(sess.sessionId)}
                      className="rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-200 hover:bg-slate-800"
                    >
                      Oeffnen
                    </button>
                    <button
                      type="button"
                      onClick={() => onKillGui(sess.sessionId)}
                      className="rounded-lg border border-red-500/30 bg-red-500/10 p-1.5 text-red-300 hover:bg-red-500/20"
                      title="Session beenden"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="space-y-2">
          <h3 className="text-xs font-semibold tracking-wider text-slate-400 uppercase">
            Externe CLI-Sessions ({externalSessions.length})
          </h3>
          {externalSessions.length === 0 ? (
            <div className="rounded-xl border border-slate-800/80 bg-[#121722]/60 p-4 text-xs text-slate-400">
              {platform === 'windows'
                ? 'Unter Windows laufen externe Sessions direkt in Windows Terminal (wt.exe) oder Konsole-Fenstern.'
                : 'Keine laufenden tmux-Sessions (cf-*).'}
            </div>
          ) : (
            <div className="space-y-2">
              {externalSessions.map((ext) => (
                <div
                  key={ext.name}
                  className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-[#121722] px-4 py-3"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <ExternalLink className="h-4 w-4 text-orange-400" />
                      <span className="font-medium text-slate-100">{ext.label}</span>
                      <span className="rounded bg-slate-800 px-1.5 py-0.5 font-mono text-[11px] text-slate-300">
                        {ext.name}
                      </span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[11px] ${
                          ext.attached
                            ? 'bg-emerald-500/15 text-emerald-300'
                            : 'bg-slate-800 text-slate-400'
                        }`}
                      >
                        {ext.attached ? 'verbunden' : 'im Hintergrund'}
                      </span>
                    </div>
                    <div className="mt-1 text-xs text-slate-400">
                      {ext.panes} Pane(s) · seit {formatEpoch(ext.createdEpoch, false)}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => onKillExternal(ext.name)}
                    className="rounded-lg border border-red-500/30 bg-red-500/10 p-1.5 text-red-300 hover:bg-red-500/20"
                    title="tmux Session beenden"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
