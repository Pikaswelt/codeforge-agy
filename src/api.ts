import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AccountInfo,
  AgyModelInfo,
  AppSettings,
  ChatTurn,
  ConversationDetail,
  ConversationSummary,
  DashboardState,
  GuiSessionInfo,
  HeadlessEventPayload,
  PtyDataEvent,
  PtyExitEvent,
} from './types';

export const api = {
  getState: () => invoke<DashboardState>('get_state'),
  createAccount: (name: string) => invoke<AccountInfo>('create_account', { name }),
  renameAccount: (id: string, name: string) => invoke<void>('rename_account_cmd', { id, name }),
  logoutAccount: (id: string) => invoke<void>('logout_account_cmd', { id }),
  deleteAccount: (id: string) => invoke<void>('delete_account_cmd', { id }),
  refreshWeekly: (accountId: string | null, force: boolean) =>
    invoke<DashboardState>('refresh_weekly_cmd', { accountId, force }),
  saveSettings: (settings: AppSettings) => invoke<DashboardState>('save_settings_cmd', { settings }),

  fetchModels: (accountId: string) => invoke<AgyModelInfo[]>('fetch_models_cmd', { accountId }),
  listConversations: (accountId?: string | null) =>
    invoke<ConversationSummary[]>('list_conversations_cmd', { accountId: accountId ?? null }),
  loadConversation: (accountId: string, conversationId: string) =>
    invoke<ConversationDetail>('load_conversation_cmd', { accountId, conversationId }),
  deleteConversation: (accountId: string, conversationId: string) =>
    invoke<void>('delete_conversation_cmd', { accountId, conversationId }),
  startHeadlessTurn: (params: {
    paneId: string;
    accountId: string;
    cwd: string;
    prompt: string;
    model: string;
    effort: string;
    mode: string;
    conversationId?: string | null;
    existingTurns?: ChatTurn[];
  }) => invoke<string>('start_headless_turn_cmd', params),
  abortHeadlessTurn: (turnId: string) =>
    invoke<boolean>('abort_headless_turn_cmd', { turnId }),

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
  onHeadlessEvent: (cb: (ev: HeadlessEventPayload) => void): Promise<UnlistenFn> =>
    listen<HeadlessEventPayload>('headless:event', (e) => cb(e.payload)),
};
