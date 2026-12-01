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
  plan: string;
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
  username: string;
  defaultModel: string;
  defaultEffort: string;
  defaultMode: string;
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

export interface AgyModelInfo {
  id: string;
  label: string;
  group: string;
}

export interface DiffLine {
  kind: 'context' | 'add' | 'del' | string;
  lineNo?: number | null;
  text: string;
}

export interface ChatToolStep {
  id: string;
  name: string;
  kind: 'read' | 'edit' | 'exec' | 'search' | string;
  title: string;
  summary: string;
  status: 'running' | 'done' | 'error' | string;
  output: string;
  diff: DiffLine[];
}

export interface ChatTurn {
  id: string;
  prompt: string;
  reasoning: string;
  response: string;
  tools: ChatToolStep[];
  status: 'running' | 'done' | 'error' | 'aborted' | string;
  error?: string | null;
  model: string;
  effort: string;
  mode: string;
  durationSecs: number;
  inputTokens: number;
  outputTokens: number;
  thinkingTokens: number;
  createdAt: number;
}

export interface ConversationSummary {
  conversationId: string;
  accountId: string;
  accountName: string;
  title: string;
  preview: string;
  cwd: string;
  stepCount: number;
  updatedAt: number;
  model: string;
  source: 'gui' | 'cli' | string;
}

export interface ConversationDetail {
  conversationId: string;
  accountId: string;
  accountName: string;
  title: string;
  cwd: string;
  model: string;
  effort: string;
  mode: string;
  updatedAt: number;
  turns: ChatTurn[];
}

export interface DashboardState {
  accounts: AccountInfo[];
  agy: AgyDiscovery;
  settings: AppSettings;
  paths: PathsInfo;
  guiSessions: GuiSessionInfo[];
  externalSessions: ExternalSessionInfo[];
  conversations: ConversationSummary[];
}

export interface PtyDataEvent {
  sessionId: string;
  data: string;
}

export interface PtyExitEvent {
  sessionId: string;
  code: number;
}

export interface HeadlessEventPayload {
  paneId: string;
  turnId: string;
  event: Record<string, unknown>;
}
