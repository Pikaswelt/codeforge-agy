export interface WeeklyLimitItem {
  group: string;
  remaining: string;
  percent: number;
  resetEpoch?: number | null;
}

export interface WeeklyLimitStatus {
  items: WeeklyLimitItem[];
  fetchedAt?: number | null;
  geminiResetEpoch?: number | null;
  resetLabel?: string | null;
  needsRefresh: boolean;
}

export interface AccountInfo {
  id: string;
  name: string;
  email: string;
  plan: 'Free' | 'Pro' | 'Pro (Paid)' | string;
  isMain: boolean;
  loggedIn: boolean;
  homePath: string;
  weekly: WeeklyLimitStatus;
}

export interface AgyDiscovery {
  found: boolean;
  path: string | null;
  source: string;
  platform: 'windows' | 'linux' | 'macos' | string;
}

export interface AppSettings {
  agyPath: string;
  defaultCwd: string;
  dangerousSkipPermissions: boolean;
  extraArgs: string;
  windowsShell: string;
}

export interface PathsInfo {
  realHome: string;
  accountsRoot: string;
  weeklyCacheDir: string;
}

export interface GuiSessionInfo {
  sessionId: string;
  accountId: string;
  accountName: string;
  cwd: string;
  startedAt: number;
  running: boolean;
  exitCode?: number | null;
}

export interface ExternalSessionInfo {
  name: string;
  label: string;
  createdEpoch: number;
  attached: boolean;
  panes: number;
}

export interface DashboardState {
  accounts: AccountInfo[];
  agy: AgyDiscovery;
  settings: AppSettings;
  paths: PathsInfo;
  guiSessions: GuiSessionInfo[];
  externalSessions: ExternalSessionInfo[];
}

export interface PtyDataEvent {
  sessionId: string;
  data: string;
}

export interface PtyExitEvent {
  sessionId: string;
  code: number;
}
