import { invoke } from "@tauri-apps/api/core";
import type {
  ConnectionInfo,
  FlatValueRow,
  McpServerInfo,
  ProjectSummary,
  SecretDetail,
  SecretSummary,
  Settings,
  UnlockResult,
  VaultStatus,
} from "./types";

export const api = {
  vaultStatus: () => invoke<VaultStatus>("vault_status"),
  pinLength: () => invoke<number>("pin_length"),
  initVault: (pin: string) => invoke<void>("init_vault", { pin }),
  unlockVault: (pin: string) => invoke<UnlockResult>("unlock_vault", { pin }),
  lockVault: () => invoke<void>("lock_vault"),
  changePin: (oldPin: string, newPin: string) =>
    invoke<void>("change_pin", { oldPin, newPin }),

  listProjects: () => invoke<ProjectSummary[]>("list_projects"),
  createProject: (name: string) => invoke<string>("create_project", { name }),
  renameProject: (id: string, name: string) =>
    invoke<void>("rename_project", { id, name }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),

  listSecrets: (
    projectId: string,
    category?: string | null,
    favoritesOnly?: boolean
  ) =>
    invoke<SecretSummary[]>("list_secrets", {
      projectId,
      category: category ?? null,
      favoritesOnly: favoritesOnly ?? false,
    }),
  getSecret: (id: string) => invoke<SecretDetail>("get_secret", { id }),
  searchFlat: (projectId: string, query: string) =>
    invoke<FlatValueRow[]>("search_flat", { projectId, query }),

  createKey: (projectId: string, name: string, category?: string | null) =>
    invoke<string>("create_key", {
      projectId,
      name,
      category: category ?? null,
    }),
  renameKey: (id: string, name: string) =>
    invoke<void>("rename_key", { id, name }),
  setFavorite: (id: string, favorite: boolean) =>
    invoke<void>("set_favorite", { id, favorite }),
  setCategory: (id: string, category: string | null) =>
    invoke<void>("set_category", { id, category }),
  deleteKey: (id: string) => invoke<void>("delete_key", { id }),

  addValue: (keyId: string, value: string, label?: string | null) =>
    invoke<string>("add_value", { keyId, value, label: label ?? null }),
  addValueByName: (
    projectId: string,
    keyName: string,
    value: string,
    label?: string | null,
    category?: string | null
  ) =>
    invoke<string>("add_value_by_name", {
      projectId,
      keyName,
      value,
      label: label ?? null,
      category: category ?? null,
    }),
  updateValue: (id: string, value: string, label?: string | null) =>
    invoke<void>("update_value", { id, value, label: label ?? null }),
  deleteValue: (id: string) => invoke<void>("delete_value", { id }),

  copyValue: (id: string) => invoke<void>("copy_value", { id }),
  revealValue: (id: string) => invoke<string>("reveal_value", { id }),

  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: Settings) =>
    invoke<void>("update_settings", { settings }),

  exportVault: (path: string, pin: string) =>
    invoke<void>("export_vault", { path, pin }),
  importVault: (path: string, pin: string) =>
    invoke<number>("import_vault", { path, pin }),

  getMcpServerInfo: () => invoke<McpServerInfo>("get_mcp_server_info"),
  listPendingConnections: () =>
    invoke<ConnectionInfo[]>("list_pending_connections"),
  listApprovedConnections: () =>
    invoke<ConnectionInfo[]>("list_approved_connections"),
  approveConnection: (id: string) => invoke<void>("approve_connection", { id }),
  denyConnection: (id: string) => invoke<void>("deny_connection", { id }),
  revokeConnection: (id: string) => invoke<void>("revoke_connection", { id }),

  hideWindow: (label: string) => invoke<void>("hide_window", { label }),
  setWindowHeight: (label: string, height: number) =>
    invoke<void>("set_window_height", { label, height }),
  showDashboard: () => invoke<void>("show_dashboard"),
  notifyActivity: () => invoke<void>("notify_activity"),
};
