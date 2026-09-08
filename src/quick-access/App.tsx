import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@shared/api";
import {
  DEFAULT_PROJECT_ID,
  type FlatValueRow,
  type ProjectSummary,
  type VaultStatus,
} from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { PinPad } from "@shared/ui/PinPad";
import { ProjectPill } from "@shared/ui/ProjectPill";
import { useAutoHeight } from "@shared/useAutoHeight";

type Mode = "loading" | VaultStatus | "ready";

function hide() {
  api.hideWindow("quick-access");
}

export default function App() {
  const [mode, setMode] = useState<Mode>("loading");
  const [rows, setRows] = useState<FlatValueRow[]>([]);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const [flash, setFlash] = useState(false);
  const [pinError, setPinError] = useState<string | null>(null);
  const [pinLength, setPinLength] = useState<number | null>(null);
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [projectId, setProjectId] = useState(DEFAULT_PROJECT_ID);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const rootRef = useAutoHeight("quick-access");

  const refresh = useCallback(async () => {
    const status = await api.vaultStatus();
    setFlash(false);
    setPinError(null);
    if (status === "unlocked") {
      const settings = await api.getSettings();
      const pid = settings.currentProjectId || DEFAULT_PROJECT_ID;
      setProjectId(pid);
      api.listProjects().then(setProjects);
      setMode("ready");
      setQuery("");
      setRows(await api.searchFlat(pid, ""));
      setSelected(0);
      setTimeout(() => inputRef.current?.focus(), 20);
    } else {
      if (status === "locked") api.pinLength().then((n) => setPinLength(n > 0 ? n : null));
      setMode(status);
    }
  }, []);

  // A freshly-created window's IPC bridge can occasionally take a beat to come up, leaving the
  // first vaultStatus() call hanging — retry once rather than sitting on a blank screen forever.
  useEffect(() => {
    if (mode !== "loading") return;
    const t = setTimeout(() => refresh(), 1200);
    return () => clearTimeout(t);
  }, [mode, refresh]);

  useEffect(() => {
    refresh();
    const unlisten = listen("qa-shown", () => refresh());
    return () => {
      unlisten.then((f) => f());
    };
  }, [refresh]);

  // Also re-runs on a project switch, so the visible results follow the new scope.
  useEffect(() => {
    if (mode !== "ready") return;
    let cancelled = false;
    api.searchFlat(projectId, query).then((r) => {
      if (!cancelled) {
        setRows(r);
        setSelected(0);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [query, mode, projectId]);

  async function selectProject(id: string) {
    setProjectId(id);
    inputRef.current?.focus();
    try {
      const settings = await api.getSettings();
      await api.updateSettings({ ...settings, currentProjectId: id });
    } catch {
      // A failed persist only costs the remembered choice; the switch itself still applies.
    }
  }

  useEffect(() => {
    listRef.current
      ?.querySelector(`[data-idx="${selected}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  async function copyRow(row: FlatValueRow) {
    await api.copyValue(row.valueId);
    setFlash(true);
    setTimeout(hide, 360);
  }

  function handleKeyDown(e: React.KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      hide();
      return;
    }
    if (mode !== "ready") return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelected((s) => (rows.length ? (s + 1) % rows.length : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelected((s) => (rows.length ? (s - 1 + rows.length) % rows.length : 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const row = rows[selected];
      if (row) copyRow(row);
    }
  }

  async function handlePinSubmit(pin: string) {
    setPinError(null);
    const result = await api.unlockVault(pin);
    if (result.ok) {
      refresh();
      return true;
    }
    if (result.lockedForSeconds) setPinError(`Locked — wait ${result.lockedForSeconds}s`);
    else if (result.attemptsRemaining != null)
      setPinError(`Wrong PIN — ${result.attemptsRemaining} left`);
    else setPinError("Wrong PIN");
    return false;
  }

  return (
    <div
      ref={rootRef}
      onKeyDown={handleKeyDown}
      className="flex w-screen flex-col overflow-hidden bg-base-900/95"
    >
      {mode === "loading" && (
        <div className="flex items-center justify-center px-10 py-12">
          <Icon name="shield" className="h-6 w-6 animate-pulse text-base-600" />
        </div>
      )}

      {mode === "ready" && (
        <>
          <div className="flex items-center gap-3 px-5 py-4">
            <Icon name="search" className="h-5 w-5 shrink-0 text-zinc-600" strokeWidth={1.8} />
            <input
              ref={inputRef}
              autoFocus
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search your secrets..."
              className="flex-1 bg-transparent text-[17px] text-zinc-100 outline-none placeholder:text-zinc-600"
            />
            {flash ? (
              <span className="flex items-center gap-1.5 text-[12px] font-medium text-success-500">
                <Icon name="check" className="h-4 w-4" strokeWidth={2.4} />
                Copied
              </span>
            ) : (
              <ProjectPill
                projects={projects}
                currentId={projectId}
                onSelect={selectProject}
              />
            )}
          </div>

          <div className="h-px bg-base-700" />

          <div ref={listRef} className="max-h-[360px] overflow-y-auto p-2">
            {rows.length === 0 ? (
              <div className="flex flex-col items-center gap-2 py-9">
                <Icon name="key" className="h-6 w-6 text-base-600" />
                <p className="text-[12.5px] text-zinc-600">
                  {query ? "Nothing matches that search" : "No secrets stored yet"}
                </p>
              </div>
            ) : (
              rows.map((row, i) => {
                const active = i === selected;
                return (
                  <div
                    key={row.valueId}
                    data-idx={i}
                    onMouseMove={() => setSelected(i)}
                    onClick={() => copyRow(row)}
                    className={`flex cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 ${
                      active ? "border border-base-600 bg-base-800" : "border border-transparent"
                    }`}
                  >
                    <Icon
                      name="key"
                      className={`h-4 w-4 shrink-0 ${active ? "text-zinc-300" : "text-zinc-600"}`}
                    />

                    <div className="flex min-w-0 flex-[0_0_46%] items-center gap-1.5">
                      {row.favorite && (
                        <Icon
                          name="starFilled"
                          className="h-3 w-3 shrink-0 text-accent-400"
                          strokeWidth={0}
                        />
                      )}
                      <span className="truncate font-mono text-[13.5px] font-semibold text-zinc-100">
                        {row.keyName}
                      </span>
                    </div>

                    <div className="min-w-0 flex-1 truncate text-[12.5px] text-zinc-500">
                      {row.label ? `${row.label} · ` : ""}
                      {"•".repeat(Math.min(row.valueLen, 18))}
                      {row.category ? ` · ${row.category}` : ""}
                    </div>
                  </div>
                );
              })
            )}
          </div>

          <footer className="statusbar">
            <span className="flex items-center gap-1.5">
              <span className="kbd">↑</span>
              <span className="kbd">↓</span>
              <span className="ml-0.5">navigate</span>
            </span>
            <span className="flex items-center gap-1.5">
              <span className="kbd">↵</span>
              <span>copy</span>
            </span>
            <span className="flex items-center gap-1.5">
              <span className="kbd">esc</span>
              <span>close</span>
            </span>
            <span className="ml-auto flex items-center gap-1.5">
              <span className="h-1.5 w-1.5 rounded-full bg-success-500" />
              {rows.length} {rows.length === 1 ? "entry" : "entries"}
            </span>
          </footer>
        </>
      )}

      {mode === "locked" && (
        <div className="flex items-center justify-center px-6 py-10">
          <PinPad
            compact
            title="Hush is locked"
            subtitle="Enter your PIN to search"
            length={pinLength}
            error={pinError}
            onSubmit={handlePinSubmit}
          />
        </div>
      )}

      {mode === "uninitialized" && (
        <div className="flex flex-col items-center justify-center gap-3 px-6 py-10 text-center">
          <Icon name="shield" className="h-8 w-8 text-base-600" />
          <p className="text-[13px] text-zinc-400">Hush isn't set up yet</p>
          <button
            className="btn-primary"
            onClick={async () => {
              await api.showDashboard();
              hide();
            }}
          >
            Open dashboard
          </button>
        </div>
      )}
    </div>
  );
}
