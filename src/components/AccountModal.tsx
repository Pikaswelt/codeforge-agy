import { X } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import type { AccountInfo } from '../types';

export type AccountModalState =
  | { kind: 'add' }
  | { kind: 'rename'; account: AccountInfo }
  | { kind: 'plan'; account: AccountInfo }
  | { kind: 'logout'; account: AccountInfo }
  | { kind: 'delete'; account: AccountInfo }
  | null;

interface AccountModalProps {
  modal: AccountModalState;
  onClose: () => void;
  onAdd: (name: string, startNow: boolean) => Promise<void>;
  onRename: (id: string, name: string) => Promise<void>;
  onSetPlan: (id: string, plan: string) => Promise<void>;
  onLogout: (id: string) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
}

const PLANS = ['Free', 'Pro', 'Pro (Paid)'] as const;

export function AccountModal({
  modal,
  onClose,
  onAdd,
  onRename,
  onSetPlan,
  onLogout,
  onDelete,
}: AccountModalProps) {
  const [text, setText] = useState(modal?.kind === 'rename' ? modal.account.name : '');
  const [startNow, setStartNow] = useState(true);
  const [selectedPlan, setSelectedPlan] = useState(
    modal?.kind === 'plan' ? modal.account.plan : 'Free',
  );
  const [busy, setBusy] = useState(false);

  if (!modal) return null;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      if (modal.kind === 'add') {
        await onAdd(text, startNow);
      } else if (modal.kind === 'rename') {
        await onRename(modal.account.id, text);
      } else if (modal.kind === 'plan') {
        await onSetPlan(modal.account.id, selectedPlan);
      } else if (modal.kind === 'logout') {
        await onLogout(modal.account.id);
      } else if (modal.kind === 'delete') {
        await onDelete(modal.account.id);
      }
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="w-full max-w-md rounded-xl border border-slate-800 bg-[#121722] p-5 shadow-2xl">
        <div className="mb-4 flex items-center justify-between">
          <h3 className="text-base font-semibold text-slate-100">
            {modal.kind === 'add' && 'Neuen Account anlegen'}
            {modal.kind === 'rename' && `Account umbenennen (${modal.account.name})`}
            {modal.kind === 'plan' && `Plan aendern (${modal.account.name})`}
            {modal.kind === 'logout' && `Abmelden (${modal.account.name})`}
            {modal.kind === 'delete' && `Account loeschen (${modal.account.name})`}
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4">
          {modal.kind === 'add' && (
            <>
              <div>
                <label className="mb-1.5 block text-xs font-medium text-slate-300">
                  Name (z. B. Main, Alt 2, Arbeit)
                </label>
                <input
                  autoFocus
                  type="text"
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  placeholder="Account-Name"
                  className="w-full rounded-lg border border-slate-700 bg-[#0b0e14] px-3 py-2 text-sm text-slate-100 focus:border-orange-500 focus:outline-none"
                />
              </div>
              <label className="flex cursor-pointer items-center gap-2 text-xs text-slate-300">
                <input
                  type="checkbox"
                  checked={startNow}
                  onChange={(e) => setStartNow(e.target.checked)}
                  className="rounded border-slate-600 accent-orange-500"
                />
                Direkt im Terminal starten, um Google-Login durchzufuehren
              </label>
            </>
          )}

          {modal.kind === 'rename' && (
            <div>
              <label className="mb-1.5 block text-xs font-medium text-slate-300">Neuer Name</label>
              <input
                autoFocus
                type="text"
                value={text}
                onChange={(e) => setText(e.target.value)}
                required
                className="w-full rounded-lg border border-slate-700 bg-[#0b0e14] px-3 py-2 text-sm text-slate-100 focus:border-orange-500 focus:outline-none"
              />
            </div>
          )}

          {modal.kind === 'plan' && (
            <div className="space-y-2">
              {PLANS.map((plan) => (
                <button
                  key={plan}
                  type="button"
                  onClick={() => setSelectedPlan(plan)}
                  className={`flex w-full items-center justify-between rounded-lg border px-3 py-2.5 text-sm transition-colors ${
                    selectedPlan === plan
                      ? 'border-orange-500 bg-orange-500/10 text-orange-200'
                      : 'border-slate-800 bg-[#0b0e14] text-slate-300 hover:border-slate-700'
                  }`}
                >
                  <span>{plan}</span>
                  {selectedPlan === plan && (
                    <span className="h-2 w-2 rounded-full bg-orange-400" />
                  )}
                </button>
              ))}
            </div>
          )}

          {modal.kind === 'logout' && (
            <p className="text-sm text-slate-300">
              Nur das gespeicherte OAuth-Token von{' '}
              <span className="font-semibold text-slate-100">{modal.account.name}</span> wird
              geloescht. Der Profil-Ordner und die Einstellungen bleiben erhalten.
            </p>
          )}

          {modal.kind === 'delete' && (
            <p className="text-sm text-slate-300">
              Der komplette Profil-Ordner von{' '}
              <span className="font-semibold text-red-300">{modal.account.name}</span> inklusive
              gespeichertem Login und Logs wird dauerhaft geloescht.
            </p>
          )}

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
              className={`rounded-lg px-4 py-2 text-xs font-semibold text-white transition-colors disabled:opacity-50 ${
                modal.kind === 'delete' || modal.kind === 'logout'
                  ? 'bg-red-600 hover:bg-red-500'
                  : 'bg-orange-600 hover:bg-orange-500'
              }`}
            >
              {busy
                ? 'Bitte warten...'
                : modal.kind === 'delete'
                  ? 'Endgueltig loeschen'
                  : modal.kind === 'logout'
                    ? 'Abmelden'
                    : 'Speichern'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
