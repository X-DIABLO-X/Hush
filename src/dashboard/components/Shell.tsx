import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@shared/api";
import {
  DEFAULT_PROJECT_ID,
  VAULT_CHANGED_EVENT,
  type ProjectSummary,
  type SecretSummary,
} from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { useToast } from "@shared/ui/Toast";
import { Sidebar, type FilterState } from "./Sidebar";
import { KeyList } from "./KeyList";
import { DetailPanel } from "./DetailPanel";
import { SettingsPage } from "./SettingsPage";
import { AgentsPage } from "./AgentsPage";
import { AddKeyModal } from "./AddKeyModal";

/** How often the sidebar badge re-checks for agents waiting on approval. */
const AGENT_POLL_MS = 3000;

export function Shell({ onLocked }: { onLocked: () => void }) {
  const [view, setView] = useState<"vault" | "settings" | "agents">("vault");
  const [pendingAgents, setPendingAgents] = useState(0);
  const [filter, setFilter] = useState<FilterState>({ kind: "all" });
  const [secrets, setSecrets] = useState<SecretSummary[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showAddKey, setShowAddKey] = useState(false);
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [projectId, setProjectId] = useState(DEFAULT_PROJECT_ID);
  const toast = useToast();

  const refreshProjects = useCallback(() => {
    api.listProjects().then(setProjects);
  }, []);

  // Key counts live on the project rows, so any change to the key list refreshes both.
  const refresh = useCallback(() => {
    api.listSecrets(projectId, null, false).then(setSecrets);
    refreshProjects();
  }, [projectId, refreshProjects]);

  // The active project is remembered in Settings so the popups open on the same one.
  useEffect(() => {
    api.getSettings().then((s) => setProjectId(s.currentProjectId || DEFAULT_PROJECT_ID));
    refreshProjects();
  }, [refreshProjects]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  // Pick up writes made outside this window — an MCP agent creating a project or storing a
  // key, or the Quick Save popup — without waiting for the user to navigate away and back.
  useEffect(() => {
    const unlisten = listen(VAULT_CHANGED_EVENT, () => refresh());
    return () => {
      unlisten.then((f) => f());
    };
  }, [refresh]);

  const selectProject = useCallback(
    async (id: string) => {
      setProjectId(id);
      setSelectedId(null);
      setFilter({ kind: "all" });
      setQuery("");
      try {
        const settings = await api.getSettings();
        await api.updateSettings({ ...settings, currentProjectId: id });
      } catch (e) {
        toast.show(String(e), "error");
      }
    },
    [toast]
  );

  // A deleted (or renamed-away) project must never leave the dashboard pointing at nothing.
  useEffect(() => {
    if (projects.length && !projects.some((p) => p.id === projectId)) {
      selectProject(projects[0].id);
    }
  }, [projects, projectId, selectProject]);

  useEffect(() => {
    if (selectedId && !secrets.some((s) => s.id === selectedId)) setSelectedId(null);
  }, [secrets, selectedId]);

  // Kept at Shell level so the "Agents" badge is live from any view, not just that page.
  useEffect(() => {
    const check = () =>
      api
        .listPendingConnections()
        .then((rows) => setPendingAgents(rows.length))
        .catch(() => setPendingAgents(0));
    check();
    const timer = setInterval(check, AGENT_POLL_MS);
    return () => clearInterval(timer);
  }, []);

  const categories = useMemo(() => {
    const counts = new Map<string, number>();
    for (const s of secrets) {
      if (s.category) counts.set(s.category, (counts.get(s.category) ?? 0) + 1);
    }
    return [...counts.entries()]
      .map(([name, count]) => ({ name, count }))
      .sort((a, b) => a.name.localeCompare(b.name));
  }, [secrets]);

  const scoped = useMemo(() => {
    return secrets.filter((s) => {
      if (filter.kind === "favorites") return s.favorite;
      if (filter.kind === "category") return s.category === filter.value;
      return true;
    });
  }, [secrets, filter]);

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return scoped;
    return scoped.filter((s) => s.name.toLowerCase().includes(q));
  }, [scoped, query]);

  async function handleLock() {
    await api.lockVault();
    onLocked();
  }

  const title =
    filter.kind === "all"
      ? "All Secrets"
      : filter.kind === "favorites"
      ? "Favorites"
      : filter.value;

  const selected = secrets.find((s) => s.id === selectedId) ?? null;
  const totalValues = secrets.reduce((n, s) => n + s.valueCount, 0);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-base-950 text-zinc-300">
      <div className="flex min-h-0 flex-1">
      <Sidebar
        filter={filter}
        onFilter={(f) => {
          setFilter(f);
          setView("vault");
          setQuery("");
        }}
        categories={categories}
        totalCount={secrets.length}
        favoriteCount={secrets.filter((s) => s.favorite).length}
        projects={projects}
        currentProjectId={projectId}
        onSelectProject={selectProject}
        onProjectsChanged={refreshProjects}
        activeView={view}
        onOpenSettings={() => setView("settings")}
        onOpenAgents={() => setView("agents")}
        pendingAgentCount={pendingAgents}
        onLock={handleLock}
      />

      {view === "settings" ? (
        <SettingsPage onClose={() => setView("vault")} />
      ) : view === "agents" ? (
        <AgentsPage onClose={() => setView("vault")} />
      ) : (
        <>
          <KeyList
            title={title}
            secrets={visible}
            query={query}
            onQuery={setQuery}
            selectedId={selectedId}
            onSelect={setSelectedId}
            onAddKey={() => setShowAddKey(true)}
          />
          <DetailPanel
            secretId={selectedId}
            onChanged={refresh}
            onDeleted={() => {
              setSelectedId(null);
              refresh();
            }}
          />
        </>
      )}
      </div>

      <footer className="statusbar">
        {selected ? (
          <span className="flex min-w-0 items-center gap-1.5">
            <Icon name="key" className="h-3.5 w-3.5 shrink-0" />
            <span className="truncate font-mono text-zinc-400">{selected.name}</span>
            <span>·</span>
            <span>
              {selected.valueCount} value{selected.valueCount === 1 ? "" : "s"}
            </span>
          </span>
        ) : (
          <span className="flex items-center gap-1.5">
            <span className="kbd">↵</span>
            <span>select a key to view its values</span>
          </span>
        )}

        <span className="ml-auto flex items-center gap-1.5">
          <span className="h-1.5 w-1.5 rounded-full bg-success-500" />
          Unlocked · {secrets.length} {secrets.length === 1 ? "key" : "keys"} · {totalValues}{" "}
          {totalValues === 1 ? "value" : "values"}
        </span>
      </footer>

      {showAddKey && (
        <AddKeyModal
          projectId={projectId}
          categories={categories.map((c) => c.name)}
          onClose={() => setShowAddKey(false)}
          onCreated={(id) => {
            setShowAddKey(false);
            refresh();
            setSelectedId(id);
            toast.show("Key created", "success");
          }}
        />
      )}
    </div>
  );
}
