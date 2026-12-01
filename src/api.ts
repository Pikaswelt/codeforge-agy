import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AccountInfo,
  AppSettings,
  DashboardState,
  GuiSessionInfo,
  PtyDataEvent,
  PtyExitEvent,
} from './types';

export const api = {
  getState: () => invoke<DashboardState>('get_state'),
  createAccount: (name: string) => invoke<AccountInfo>('create_account', { name }),
  renameAccount: (id: string, name: string) => invoke<void>('rename_account_cmd', { id, name }),
  setAccountPlan: (id: string, plan: string) => invoke<void>('set_account_plan_cmd', { id, plan }),
  logoutAccount: (id: string) => invoke<void>('logout_account_cmd', { id }),
  deleteAccount: (id: string) => invoke<void>('delete_account_cmd', { id }),
  refreshWeekly: (accountId: string | null, force: boolean) =>
    invoke<DashboardState>('refresh_weekly_cmd', { accountId, force }),
  saveSettings: (settings: AppSettings) => invoke<DashboardState>('save_settings_cmd', { settings }),
  startPtySession: (params: {
    accountId: string;
    cwd?: string;
    cols?: number;
    rows?: number;
    extraArgs?: string[];
  }) => invoke<GuiSessionInfo>('start_pty_session', params),
  startPtyGrid: (params: {
    accountIds?: string[];
    cwd?: string;
    cols?: number;
    rows?: number;
  }) => invoke<GuiSessionInfo[]>('start_pty_grid', params),
  ptyWrite: (sessionId: string, data: string) => invoke<void>('pty_write', { sessionId, data }),
  ptyResize: (sessionId: string, cols: number, rows: number) =>
    invoke<void>('pty_resize', { sessionId, cols, rows }),
  ptyKill: (sessionId: string) => invoke<boolean>('pty_kill', { sessionId }),
  startExternalAccount: (accountId: string, cwd?: string) =>
    invoke<string>('start_external_account_cmd', { accountId, cwd }),
  startExternalGrid: (cwd?: string) => invoke<string>('start_external_grid_cmd', { cwd }),
  killExternalSession: (name: string) => invoke<boolean>('kill_external_session_cmd', { name }),
  onPtyData: (cb: (ev: PtyDataEvent) => void): Promise<UnlistenFn> =>
    listen<PtyDataEvent>('pty:data', (e) => cb(e.payload)),
  onPtyExit: (cb: (ev: PtyExitEvent) => void): Promise<UnlistenFn> =>
    listen<PtyExitEvent>('pty:exit', (e) => cb(e.payload)),
};
