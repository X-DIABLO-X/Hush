export type VaultStatus = "uninitialized" | "locked" | "unlocked";

export type LockMode = "always" | "delay" | "loginOnce" | "never";

export interface LockPolicy {
  mode: LockMode;
  delayMinutes: number;
}

export interface Settings {
  lockPolicy: LockPolicy;
  quickAccessShortcut: string;
  quickSaveShortcut: string;
  autostart: boolean;
  clipboardAutoClear: boolean;
  clipboardClearSeconds: number;
  currentProjectId: string;
}

/** The built-in project every vault starts with; it can be renamed but never deleted. */
export const DEFAULT_PROJECT_ID = "default";

export interface ProjectSummary {
  id: string;
  name: string;
  keyCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface SecretSummary {
  id: string;
  projectId: string;
  name: string;
  category: string | null;
  favorite: boolean;
  valueCount: number;
  updatedAt: string;
}

export interface SecretValueDto {
  id: string;
  label: string | null;
  valueLen: number;
  createdAt: string;
  updatedAt: string;
}

export interface SecretDetail {
  id: string;
  projectId: string;
  name: string;
  category: string | null;
  favorite: boolean;
  values: SecretValueDto[];
}

export interface FlatValueRow {
  keyId: string;
  valueId: string;
  keyName: string;
  label: string | null;
  category: string | null;
  favorite: boolean;
  valueLen: number;
  updatedAt: string;
}

export interface UnlockResult {
  ok: boolean;
  attemptsRemaining: number | null;
  lockedForSeconds: number | null;
}

export type McpConnectionStatus = "pending" | "approved" | "denied";

/** One AI-agent pairing: an MCP client that asked for access to a single project. */
export interface ConnectionInfo {
  id: string;
  projectId: string;
  projectName: string;
  /** Approved project plus any the agent created itself. */
  accessibleProjects: string[];
  clientName: string | null;
  status: McpConnectionStatus;
  createdAt: string;
  approvedAt: string | null;
}

export interface McpServerInfo {
  url: string;
  running: boolean;
}

export const LOCK_MODE_LABEL: Record<LockMode, string> = {
  always: "Ask every time",
  delay: "Ask after a delay of inactivity",
  loginOnce: "Once per Windows login",
  never: "Never (until I lock manually)",
};
