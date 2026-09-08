import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@shared/api";
import {
  DEFAULT_PROJECT_ID,
  type ProjectSummary,
  type SecretSummary,
  type VaultStatus,
} from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { PinPad } from "@shared/ui/PinPad";
import { ProjectPill } from "@shared/ui/ProjectPill";
import { useAutoHeight } from "@shared/useAutoHeight";

type Mode = "loading" | VaultStatus | "ready";

const MAX_SUGGESTIONS = 4;

function hide() {
  api.hideWindow("quick-save");
}

/** Exact match first, then prefix, then contains — closest key name floats to the top. */
function rankSuggestions(all: SecretSummary[], typed: string): SecretSummary[] {
  const q = typed.trim().toLowerCase();
  if (!q) {
    return [...all]
      .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))
      .slice(0, MAX_SUGGESTIONS);
  }
  return all
    .map((s) => {
      const name = s.name.toLowerCase();
      if (name === q) return { s, score: 0 };
      if (name.startsWith(q)) return { s, score: 1 };
      if (name.includes(q)) return { s, score: 2 };
      return { s, score: -1 };
    })
    .filter((r) => r.score >= 0)
    .sort((a, b) => a.score - b.score || a.s.name.localeCompare(b.s.name))
    .slice(0, MAX_SUGGESTIONS)
    .map((r) => r.s);
}

export default function App() {
  const [mode, setMode] = useState<Mode>("loading");
  const [keyName, setKeyName] = useState("");
  const [label, setLabel] = useState("");
  const [value, setValue] = useState("");
  const [secrets, setSecrets] = useState<SecretSummary[]>([]);
  const [added, setAdded] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pinError, setPinError] = useState<string | null>(null);
  const [pinLength, setPinLength] = useState<number | null>(null);
  const [showSuggestions, setShowSuggestions] = useState(false);
  const [highlight, setHighlight] = useState(-1);
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [projectId, setProjectId] = useState(DEFAULT_PROJECT_ID);

  const keyRef = useRef<HTMLInputElement>(null);
  const valueRef = useRef<HTMLInputElement>(null);
  const rootRef = useAutoHeight("quick-save");

  const refreshSecrets = useCallback(async (pid: string) => {
    setSecrets(await api.listSecrets(pid, null, false));
  }, []);

  const refresh = useCallback(async () => {
    const status = await api.vaultStatus();
    setPinError(null);
    if (status === "unlocked") {
      const settings = await api.getSettings();
      const pid = settings.currentProjectId || DEFAULT_PROJECT_ID;
      setProjectId(pid);
      api.listProjects().then(setProjects);
      setMode("ready");
      refreshSecrets(pid);
      setTimeout(() => keyRef.current?.focus(), 20);
    } else {
      if (status === "locked") api.pinLength().then((n) => setPinLength(n > 0 ? n : null));
      setMode(status);
    }
  }, [refreshSecrets]);

  // A freshly-created window's IPC bridge can occasionally take a beat to come up, leaving the
  // first vaultStatus() call hanging — retry once rather than sitting on a blank screen forever.
  useEffect(() => {
    if (mode !== "loading") return;
    const t = setTimeout(() => refresh(), 1200);
    return () => clearTimeout(t);
  }, [mode, refresh]);

  useEffect(() => {
    refresh();
    const unlisten = listen("qs-shown", () => {
      setKeyName("");
      setLabel("");
      setValue("");
      setAdded([]);
      setError(null);
      setHighlight(-1);
      setShowSuggestions(false);
      refresh();
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [refresh]);

  const trimmedName = keyName.trim();
  const suggestions = useMemo(() => rankSuggestions(secrets, keyName), [secrets, keyName]);
  const exactMatch = useMemo(
    () => secrets.find((s) => s.name.toLowerCase() === trimmedName.toLowerCase()) ?? null,
    [secrets, trimmedName]
  );
  const suggestionsOpen =
    showSuggestions && suggestions.length > 0 && !(exactMatch && suggestions.length === 1);

  // Suggestions are project-scoped, so switching re-reads the key list for the new scope.
  async function selectProject(id: string) {
    setProjectId(id);
    setHighlight(-1);
    refreshSecrets(id);
    keyRef.current?.focus();
    try {
      const settings = await api.getSettings();
      await api.updateSettings({ ...settings, currentProjectId: id });
    } catch {
      // A failed persist only costs the remembered choice; the switch itself still applies.
    }
  }

  function acceptSuggestion(name: string) {
    setKeyName(name);
    setShowSuggestions(false);
    setHighlight(-1);
    valueRef.current?.focus();
  }

  async function commit(closeAfter: boolean) {
    if (!trimmedName || !value.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      await api.addValueByName(projectId, trimmedName, value, label.trim() || null, null);
      setAdded((a) => [...a, label.trim() || trimmedName]);
      setValue("");
      setLabel("");
      refreshSecrets(projectId);
      if (closeAfter) hide();
      else valueRef.current?.focus();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  function handleKeyFieldKeyDown(e: React.KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setShowSuggestions(true);
      setHighlight((h) => Math.min(h + 1, suggestions.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setHighlight((h) => Math.max(h - 1, -1));
    } else if (e.key === "Enter" || e.key === "Tab") {
      if (suggestionsOpen && highlight >= 0) {
        e.preventDefault();
        acceptSuggestion(suggestions[highlight].name);
      } else if (e.key === "Enter") {
        e.preventDefault();
        setShowSuggestions(false);
        valueRef.current?.focus();
      }
    } else if (e.key === "Escape" && suggestionsOpen) {
      e.preventDefault();
      e.stopPropagation();
      setShowSuggestions(false);
      setHighlight(-1);
    }
  }

  function handleValueKeyDown(e: React.KeyboardEvent) {
    if (e.key === "Tab") {
      e.preventDefault();
      commit(false);
    } else if (e.key === "Enter") {
      e.preventDefault();
      commit(true);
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
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          hide();
        }
      }}
      className="flex w-screen flex-col overflow-hidden bg-base-900/95"
    >
      {mode === "loading" && (
        <div className="flex items-center justify-center px-10 py-12">
          <Icon name="shield" className="h-6 w-6 animate-pulse text-base-600" />
        </div>
      )}

      {mode === "ready" && (
        <>
          <header className="flex items-center gap-2 px-4 pb-2.5 pt-3.5">
            <Icon name="plus" className="h-4 w-4 text-accent-500" strokeWidth={2.4} />
            <h2 className="flex-1 text-[13px] font-semibold text-zinc-100">Quick Save</h2>
            {added.length > 0 && (
              <span className="flex items-center gap-1.5 text-[11.5px] text-success-500">
                <Icon name="check" className="h-3.5 w-3.5" strokeWidth={2.4} />
                {added.length} saved
              </span>
            )}
            <ProjectPill
              projects={projects}
              currentId={projectId}
              onSelect={selectProject}
            />
          </header>

          <div className="h-px bg-base-700" />

          <div className="flex flex-col gap-2.5 px-4 py-3.5">
            <div className="relative flex flex-col gap-1.5">
              <span className="field-label">Key</span>
              <input
                ref={keyRef}
                autoFocus
                value={keyName}
                onChange={(e) => {
                  setKeyName(e.target.value);
                  setShowSuggestions(true);
                  setHighlight(-1);
                }}
                onFocus={() => setShowSuggestions(true)}
                onBlur={() => setTimeout(() => setShowSuggestions(false), 120)}
                onKeyDown={handleKeyFieldKeyDown}
                placeholder="GROQ_API_KEY"
                className="input font-mono"
              />

              {suggestionsOpen && (
                <div className="popover absolute left-0 right-0 top-full z-20 mt-1.5 overflow-hidden">
                  {suggestions.map((s, i) => (
                    <button
                      key={s.id}
                      onMouseDown={(e) => e.preventDefault()}
                      onMouseMove={() => setHighlight(i)}
                      onClick={() => acceptSuggestion(s.name)}
                      className={`flex w-full items-center gap-2.5 px-3 py-1.5 text-left transition-colors ${
                        i === highlight ? "bg-base-700" : ""
                      }`}
                    >
                      <Icon name="key" className="h-3.5 w-3.5 shrink-0 text-zinc-600" />
                      <span className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-zinc-100">
                        {s.name}
                      </span>
                      <span className="shrink-0 text-[11px] text-zinc-600">
                        {s.valueCount} value{s.valueCount === 1 ? "" : "s"}
                      </span>
                    </button>
                  ))}
                  <div className="flex items-center gap-1.5 border-t border-base-700 px-3 py-1.5 text-[10.5px] text-zinc-600">
                    <span className="kbd">↑</span>
                    <span className="kbd">↓</span>
                    <span>pick</span>
                    <span className="kbd ml-1">tab</span>
                    <span>accept</span>
                  </div>
                </div>
              )}
            </div>

            <div className="flex gap-2">
              <label className="flex w-28 shrink-0 flex-col gap-1.5">
                <span className="field-label">Label</span>
                <input
                  value={label}
                  onChange={(e) => setLabel(e.target.value)}
                  placeholder="prod"
                  className="input"
                />
              </label>
              <label className="flex min-w-0 flex-1 flex-col gap-1.5">
                <span className="field-label">Value</span>
                <input
                  ref={valueRef}
                  value={value}
                  onChange={(e) => setValue(e.target.value)}
                  onKeyDown={handleValueKeyDown}
                  placeholder="Paste the secret..."
                  className="input font-mono"
                />
              </label>
            </div>

            <div className="flex min-h-[18px] items-center justify-between gap-3">
              {error ? (
                <p className="text-[11.5px] text-danger-500">{error}</p>
              ) : trimmedName ? (
                <p className="hint">
                  {exactMatch ? (
                    <>
                      <Icon name="layers" className="h-3.5 w-3.5 text-accent-400" />
                      Existing key — adds value #{exactMatch.valueCount + 1}
                    </>
                  ) : (
                    <>
                      <Icon name="plus" className="h-3.5 w-3.5" />
                      Creates a new key
                    </>
                  )}
                </p>
              ) : (
                <span />
              )}

              {added.length > 0 && (
                <div className="flex shrink-0 flex-wrap items-center gap-1">
                  {added.slice(-3).map((a, i) => (
                    <span
                      key={i}
                      className="inline-flex items-center gap-1 rounded-md bg-success-500/10 px-1.5 py-0.5 text-[10.5px] text-success-500"
                    >
                      <Icon name="check" className="h-2.5 w-2.5" strokeWidth={2.6} />
                      {a}
                    </span>
                  ))}
                </div>
              )}
            </div>
          </div>

          <footer className="statusbar">
            <span className="flex items-center gap-1.5">
              <span className="kbd">tab</span>
              <span>save &amp; add another</span>
            </span>
            <span className="flex items-center gap-1.5">
              <span className="kbd">↵</span>
              <span>save &amp; close</span>
            </span>
            <span className="ml-auto flex items-center gap-1.5">
              <span className="kbd">esc</span>
              <span>cancel</span>
            </span>
          </footer>
        </>
      )}

      {mode === "locked" && (
        <div className="flex flex-col items-center justify-center px-6 py-10">
          <PinPad
            compact
            title="Hush is locked"
            subtitle="Enter your PIN to save"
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
