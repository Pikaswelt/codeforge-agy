import { FitAddon } from '@xterm/addon-fit';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { WebLinksAddon } from '@xterm/addon-web-links';
import { Terminal } from '@xterm/xterm';
import { Maximize2, Minimize2, RotateCw, Terminal as TerminalIcon, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { api } from '../api';
import type { GuiSessionInfo } from '../types';

export interface TerminalBufferStore {
  get(sessionId: string): string;
  subscribe(sessionId: string, fn: (chunk: string) => void): () => void;
}

interface TerminalPaneProps {
  session: GuiSessionInfo;
  bufferStore: TerminalBufferStore;
  active: boolean;
  isGrid: boolean;
  maximized: boolean;
  onFocus: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
  onRestart: () => void;
}

export function TerminalPane({
  session,
  bufferStore,
  active,
  isGrid,
  maximized,
  onFocus,
  onToggleMaximize,
  onClose,
  onRestart,
}: TerminalPaneProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<Terminal | null>(null);
  const fitRef = useRef<FitAddon | null>(null);

  useEffect(() => {
    const el = hostRef.current;
    if (!el) return;

    const term = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      fontSize: 13,
      fontFamily: '"JetBrains Mono", "Cascadia Mono", Consolas, monospace',
      scrollback: 5000,
      theme: {
        background: '#090c12',
        foreground: '#e2e8f0',
        cursor: '#f97316',
        selectionBackground: 'rgba(249, 115, 22, 0.28)',
        black: '#1e293b',
        red: '#ef4444',
        green: '#22c55e',
        yellow: '#f59e0b',
        blue: '#3b82f6',
        magenta: '#a855f7',
        cyan: '#06b6d4',
        white: '#f8fafc',
      },
    });

    const fit = new FitAddon();
    const unicode = new Unicode11Addon();
    term.loadAddon(fit);
    term.loadAddon(unicode);
    term.loadAddon(new WebLinksAddon());
    term.unicode.activeVersion = '11';

    term.open(el);
    fit.fit();

    const initial = bufferStore.get(session.sessionId);
    if (initial) {
      term.write(initial);
    }

    const unsub = bufferStore.subscribe(session.sessionId, (chunk) => {
      term.write(chunk);
    });

    const dataDisposable = term.onData((data) => {
      void api.ptyWrite(session.sessionId, data);
    });

    const syncSize = () => {
      try {
        fit.fit();
        void api.ptyResize(session.sessionId, term.cols, term.rows);
      } catch {
        // Ignore fit while container is hidden
      }
    };

    const observer = new ResizeObserver(() => {
      requestAnimationFrame(syncSize);
    });
    observer.observe(el);

    termRef.current = term;
    fitRef.current = fit;

    return () => {
      observer.disconnect();
      dataDisposable.dispose();
      unsub();
      term.dispose();
      termRef.current = null;
      fitRef.current = null;
    };
  }, [session.sessionId, bufferStore]);

  useEffect(() => {
    if (active && fitRef.current && termRef.current) {
      requestAnimationFrame(() => {
        try {
          fitRef.current?.fit();
          if (termRef.current) {
            void api.ptyResize(session.sessionId, termRef.current.cols, termRef.current.rows);
            termRef.current.focus();
          }
        } catch {
          // Ignore hidden fit
        }
      });
    }
  }, [active, maximized, isGrid, session.sessionId]);

  return (
    <div
      onMouseDown={onFocus}
      className={`flex h-full min-h-0 flex-col overflow-hidden rounded-lg border bg-[#090c12] transition-colors ${
        active ? 'border-orange-500/70' : 'border-slate-800 hover:border-slate-700'
      }`}
    >
      <div className="flex shrink-0 items-center justify-between gap-2 border-b border-slate-800/90 bg-[#101520] px-3 py-1.5 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <TerminalIcon className="h-3.5 w-3.5 shrink-0 text-orange-400" />
          <span className="truncate font-semibold text-slate-100">{session.accountName}</span>
          <span
            className={`inline-flex items-center gap-1 rounded-full px-1.5 py-0.5 text-[10px] font-medium ${
              session.running
                ? 'bg-emerald-500/15 text-emerald-300'
                : 'bg-slate-800 text-slate-400'
            }`}
          >
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                session.running ? 'bg-emerald-400' : 'bg-slate-500'
              }`}
            />
            {session.running ? 'aktiv' : `beendet (${session.exitCode ?? 0})`}
          </span>
          <span className="hidden truncate text-[11px] text-slate-500 sm:inline">
            {session.cwd}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onRestart();
            }}
            title="Neu starten"
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
          >
            <RotateCw className="h-3.5 w-3.5" />
          </button>
          {isGrid && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onToggleMaximize();
              }}
              title={maximized ? 'Grid wiederherstellen' : 'Pane vergroessern'}
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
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
              onClose();
            }}
            title="Session schliessen"
            className="rounded p-1 text-slate-400 hover:bg-red-500/20 hover:text-red-300"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      <div
        ref={hostRef}
        onClick={() => termRef.current?.focus()}
        className="min-h-0 flex-1 overflow-hidden"
      />
    </div>
  );
}
