import { open } from '@tauri-apps/plugin-dialog';
import { FolderOpen, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import type { AgyDiscovery, AppSettings, PathsInfo } from '../types';

interface SettingsModalProps {
  openModal: boolean;
  settings: AppSettings;
  agy: AgyDiscovery;
  paths: PathsInfo;
  onClose: () => void;
  onSave: (next: AppSettings) => Promise<void>;
}

export function SettingsModal({
  openModal,
  settings,
  agy,
  paths,
  onClose,
  onSave,
}: SettingsModalProps) {
  const [form, setForm] = useState<AppSettings>(settings);
  const [busy, setBusy] = useState(false);

  if (!openModal) return null;

  const pickFolder = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === 'string') {
      setForm((prev) => ({ ...prev, defaultCwd: selected }));
    }
  };

  const pickAgyFile = async () => {
    const selected = await open({ directory: false, multiple: false });
    if (typeof selected === 'string') {
      setForm((prev) => ({ ...prev, agyPath: selected }));
    }
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      await onSave(form);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="w-full max-w-lg rounded-xl border border-slate-800 bg-[#121722] p-5 shadow-2xl">
        <div className="mb-4 flex items-center justify-between">
          <h3 className="text-base font-semibold text-slate-100">Einstellungen</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4">
          <div className="rounded-lg border border-slate-800 bg-[#0b0e14] p-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-slate-400">Erkannter agy-Pfad ({agy.platform}):</span>
              <span
                className={`rounded px-1.5 py-0.5 text-[11px] font-medium ${
                  agy.found
                    ? 'bg-emerald-500/15 text-emerald-300'
                    : 'bg-red-500/15 text-red-300'
                }`}
              >
                {agy.found ? `gefunden (${agy.source})` : 'nicht gefunden'}
              </span>
            </div>
            <div className="mt-1 truncate font-mono text-[11px] text-slate-200">
              {agy.path ?? '— bitte PATH pruefen oder unten manuell setzen —'}
            </div>
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Eigener Pfad zu agy / agy.exe (optional)
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={form.agyPath}
                onChange={(e) => setForm({ ...form, agyPath: e.target.value })}
                placeholder="Leer lassen fuer automatische Erkennung"
                className="min-w-0 flex-1 rounded-lg border border-slate-700 bg-[#0b0e14] px-3 py-2 text-xs text-slate-100 focus:border-orange-500 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void pickAgyFile()}
                className="rounded-lg border border-slate-700 bg-slate-800/70 px-3 py-2 text-xs text-slate-200 hover:bg-slate-700"
              >
                <FolderOpen className="h-4 w-4" />
              </button>
            </div>
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Standard-Arbeitsverzeichnis
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={form.defaultCwd}
                onChange={(e) => setForm({ ...form, defaultCwd: e.target.value })}
                placeholder={paths.realHome}
                className="min-w-0 flex-1 rounded-lg border border-slate-700 bg-[#0b0e14] px-3 py-2 text-xs text-slate-100 focus:border-orange-500 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void pickFolder()}
                className="rounded-lg border border-slate-700 bg-slate-800/70 px-3 py-2 text-xs text-slate-200 hover:bg-slate-700"
              >
                <FolderOpen className="h-4 w-4" />
              </button>
            </div>
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Zusaetzliche Start-Argumente fuer agy
            </label>
            <input
              type="text"
              value={form.extraArgs}
              onChange={(e) => setForm({ ...form, extraArgs: e.target.value })}
              placeholder="z. B. -c"
              className="w-full rounded-lg border border-slate-700 bg-[#0b0e14] px-3 py-2 text-xs text-slate-100 focus:border-orange-500 focus:outline-none"
            />
          </div>

          <label className="flex cursor-pointer items-center gap-2.5 text-xs text-slate-300">
            <input
              type="checkbox"
              checked={form.dangerousSkipPermissions}
              onChange={(e) =>
                setForm({ ...form, dangerousSkipPermissions: e.target.checked })
              }
              className="rounded border-slate-600 accent-orange-500"
            />
            Mit <code className="rounded bg-slate-800 px-1 py-0.5">--dangerously-skip-permissions</code> starten
          </label>

          <div className="space-y-1 rounded-lg border border-slate-800/80 bg-[#0b0e14] p-3 text-[11px] text-slate-400">
            <div className="truncate">
              <span className="text-slate-500">Accounts:</span> {paths.accountsRoot}
            </div>
            <div className="truncate">
              <span className="text-slate-500">Weekly-Cache:</span> {paths.weeklyCacheDir}
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-slate-700 px-3.5 py-2 text-xs font-medium text-slate-300 hover:bg-slate-800"
            >
              Abbrechen
            </button>
            <button
              type="submit"
              disabled={busy}
              className="rounded-lg bg-orange-600 px-4 py-2 text-xs font-semibold text-white hover:bg-orange-500 disabled:opacity-50"
            >
              {busy ? 'Speichere...' : 'Speichern'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
