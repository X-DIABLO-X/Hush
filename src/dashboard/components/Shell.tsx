import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "@shared/api";
import type { SecretSummary } from "@shared/types";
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
  const toast = useToast();

  const refresh = useCallback(() => {
    api.listSecrets(null, false).then(setSecrets);
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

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
