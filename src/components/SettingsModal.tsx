import { open } from '@tauri-apps/plugin-dialog';
import { FolderOpen, X } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import type { AgyDiscovery, AgyModelInfo, AppSettings, PathsInfo } from '../types';

interface SettingsModalProps {
  openModal: boolean;
  settings: AppSettings;
  agy: AgyDiscovery;
  models: AgyModelInfo[];
  paths: PathsInfo;
  onClose: () => void;
  onSave: (next: AppSettings) => Promise<void>;
}

export function SettingsModal({
  openModal,
  settings,
  agy,
  models,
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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-xs">
      <div className="w-full max-w-lg rounded-xl border border-white/[0.1] bg-[#101218] p-5 shadow-2xl">
        <div className="mb-4 flex items-center justify-between">
          <h3 className="text-sm font-semibold text-white">Einstellungen</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-400 hover:bg-white/[0.06] hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3.5">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-300">
              Eigener Benutzername (Anzeige unten links)
            </label>
            <input
              type="text"
              value={form.username}
              onChange={(e) => setForm({ ...form, username: e.target.value })}
              placeholder="z. B. CrazyPika"
              className="w-full rounded-lg border border-white/[0.1] bg-[#08090c] px-3 py-2 text-xs text-slate-100 focus:border-orange-500 focus:outline-none"
            />
          </div>

          <div className="rounded-lg border border-white/[0.07] bg-[#08090c] p-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-slate-400">Erkannter agy-Pfad ({agy.platform}):</span>
              <span
                className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${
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
            <label className="mb-1 block text-xs font-medium text-slate-300">
              Eigener Pfad zu agy / agy.exe (optional)
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={form.agyPath}
                onChange={(e) => setForm({ ...form, agyPath: e.target.value })}
                placeholder="Leer lassen fuer automatische Erkennung"
                className="min-w-0 flex-1 rounded-lg border border-white/[0.1] bg-[#08090c] px-3 py-2 text-xs text-slate-100 focus:border-orange-500 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void pickAgyFile()}
                className="rounded-lg border border-white/[0.1] bg-white/[0.04] px-3 py-2 text-xs text-slate-200 hover:bg-white/[0.08]"
              >
                <FolderOpen className="h-4 w-4" />
              </button>
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-300">
              Standard-Arbeitsverzeichnis
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={form.defaultCwd}
                onChange={(e) => setForm({ ...form, defaultCwd: e.target.value })}
                placeholder={paths.realHome}
                className="min-w-0 flex-1 rounded-lg border border-white/[0.1] bg-[#08090c] px-3 py-2 text-xs text-slate-100 focus:border-orange-500 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void pickFolder()}
                className="rounded-lg border border-white/[0.1] bg-white/[0.04] px-3 py-2 text-xs text-slate-200 hover:bg-white/[0.08]"
              >
                <FolderOpen className="h-4 w-4" />
              </button>
            </div>
          </div>

          <div className="grid grid-cols-3 gap-2">
            <div>
              <label className="mb-1 block text-[11px] font-medium text-slate-400">Standard-Modell</label>
              <select
                value={form.defaultModel}
                onChange={(e) => setForm({ ...form, defaultModel: e.target.value })}
                className="w-full rounded-lg border border-white/[0.1] bg-[#08090c] px-2 py-1.5 text-xs text-slate-200 focus:outline-none"
              >
                {models.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="mb-1 block text-[11px] font-medium text-slate-400">Effort</label>
              <select
                value={form.defaultEffort}
                onChange={(e) => setForm({ ...form, defaultEffort: e.target.value })}
                className="w-full rounded-lg border border-white/[0.1] bg-[#08090c] px-2 py-1.5 text-xs text-slate-200 focus:outline-none"
              >
                <option value="low">low</option>
                <option value="medium">medium</option>
                <option value="high">high</option>
                <option value="xhigh">xhigh</option>
                <option value="max">max</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-[11px] font-medium text-slate-400">Modus</label>
              <select
                value={form.defaultMode}
                onChange={(e) => setForm({ ...form, defaultMode: e.target.value })}
                className="w-full rounded-lg border border-white/[0.1] bg-[#08090c] px-2 py-1.5 text-xs text-slate-200 focus:outline-none"
              >
                <option value="accept-edits">accept-edits</option>
                <option value="auto">auto</option>
                <option value="plan">plan</option>
                <option value="bypass">bypass</option>
              </select>
            </div>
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
            Terminals mit <code className="rounded bg-white/[0.07] px-1 py-0.5">--dangerously-skip-permissions</code> starten
          </label>

          <div className="space-y-1 rounded-lg border border-white/[0.06] bg-[#08090c] p-2.5 text-[11px] text-slate-400">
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
              className="rounded-lg border border-white/[0.1] px-3.5 py-2 text-xs font-medium text-slate-300 hover:bg-white/[0.06]"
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
