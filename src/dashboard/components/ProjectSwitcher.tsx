import { useEffect, useRef, useState } from "react";
import { api } from "@shared/api";
import { DEFAULT_PROJECT_ID, type ProjectSummary } from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { useToast } from "@shared/ui/Toast";

interface ProjectSwitcherProps {
  projects: ProjectSummary[];
  currentId: string;
  onSelect: (id: string) => void;
  /** Re-fetch the project list after a create / rename / delete. */
  onChanged: () => void;
}

export function ProjectSwitcher({
  projects,
  currentId,
  onSelect,
  onChanged,
}: ProjectSwitcherProps) {
  const [open, setOpen] = useState(false);
  const [menuFor, setMenuFor] = useState<string | null>(null);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [confirmingId, setConfirmingId] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [busy, setBusy] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const toast = useToast();

  const current = projects.find((p) => p.id === currentId) ?? projects[0] ?? null;

  function reset() {
    setMenuFor(null);
    setRenamingId(null);
    setConfirmingId(null);
    setCreating(false);
    setNewName("");
    setDraft("");
  }

  function close() {
    setOpen(false);
    reset();
  }

  // Close on click-outside / Escape so the popover never traps the pointer or keyboard.
  useEffect(() => {
    if (!open) return;
    function onPointerDown(e: MouseEvent) {
      if (!rootRef.current?.contains(e.target as Node)) close();
    }
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") close();
    }
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  async function run(action: () => Promise<unknown>, success: string) {
    if (busy) return;
    setBusy(true);
    try {
      await action();
      reset();
      onChanged();
      toast.show(success, "success");
    } catch (e) {
      toast.show(String(e), "error");
    } finally {
      setBusy(false);
    }
  }

  async function createProject() {
    const name = newName.trim();
    if (!name) return;
    setBusy(true);
    try {
      const id = await api.createProject(name);
      reset();
      onChanged();
      onSelect(id);
      setOpen(false);
      toast.show("Project created", "success");
    } catch (e) {
      toast.show(String(e), "error");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div ref={rootRef} className="relative px-2 pb-2">
      <button
        onClick={() => (open ? close() : setOpen(true))}
        className="flex w-full items-center gap-2 rounded-lg border border-base-700 bg-base-850 px-2.5 py-1.5 text-left transition-colors hover:border-base-600 hover:bg-base-800"
      >
        <Icon name="folder" className="h-4 w-4 shrink-0 text-accent-400" />
        <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-zinc-200">
          {current?.name ?? "Default"}
        </span>
        <Icon
          name="chevronDown"
          className={`h-3.5 w-3.5 shrink-0 text-zinc-600 transition-transform ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      {open && (
        <div className="popover absolute left-2 right-2 top-full z-30 mt-1 overflow-hidden">
          <div className="max-h-[280px] overflow-y-auto py-1">
            {projects.map((p) => {
              const undeletable = p.id === DEFAULT_PROJECT_ID || p.keyCount > 0;
              const deleteHint =
                p.id === DEFAULT_PROJECT_ID
                  ? "The Default project can't be deleted"
                  : p.keyCount > 0
                  ? `Project has ${p.keyCount} key${p.keyCount === 1 ? "" : "s"} — move or delete them first`
                  : undefined;

              if (renamingId === p.id) {
                return (
                  <div key={p.id} className="px-2 py-1">
                    <input
                      autoFocus
                      value={draft}
                      onChange={(e) => setDraft(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          const name = draft.trim();
                          if (name && name !== p.name)
                            run(() => api.renameProject(p.id, name), "Project renamed");
                          else reset();
                        } else if (e.key === "Escape") {
                          e.preventDefault();
                          e.stopPropagation();
                          reset();
                        }
                      }}
                      className="input py-1 text-[12.5px]"
                    />
                  </div>
                );
              }

              return (
                <div key={p.id} className="group/row relative">
                  <button
                    onClick={() => {
                      onSelect(p.id);
                      close();
                    }}
                    className={`flex w-full items-center gap-2 px-3 py-1.5 text-left transition-colors ${
                      p.id === currentId ? "bg-accent-600/15" : "hover:bg-base-800"
                    }`}
                  >
                    <Icon
                      name="folder"
                      className={`h-3.5 w-3.5 shrink-0 ${
                        p.id === currentId ? "text-accent-400" : "text-zinc-600"
                      }`}
                    />
                    <span
                      className={`min-w-0 flex-1 truncate text-[12.5px] ${
                        p.id === currentId ? "text-accent-300" : "text-zinc-300"
                      }`}
                    >
                      {p.name}
                    </span>
                    <span className="chip shrink-0 tabular-nums group-hover/row:invisible">
                      {p.keyCount}
                    </span>
                  </button>

                  <button
                    onClick={() => setMenuFor(menuFor === p.id ? null : p.id)}
                    title="Project options"
                    className="btn-icon absolute right-1.5 top-1/2 h-6 w-6 -translate-y-1/2 invisible group-hover/row:visible"
                  >
                    <Icon name="more" className="h-4 w-4" />
                  </button>

                  {menuFor === p.id && (
                    <div className="flex items-center gap-1.5 border-t border-base-700 bg-base-900 px-3 py-1.5">
                      {confirmingId === p.id ? (
                        <>
                          <span className="flex-1 text-[11.5px] text-zinc-500">
                            Delete “{p.name}”?
                          </span>
                          <button
                            onClick={() =>
                              run(() => api.deleteProject(p.id), "Project deleted")
                            }
                            disabled={busy}
                            className="btn-danger px-2 py-0.5 text-[11.5px]"
                          >
                            Delete
                          </button>
                          <button
                            onClick={() => setConfirmingId(null)}
                            className="btn-quiet px-2 py-0.5 text-[11.5px]"
                          >
                            Cancel
                          </button>
                        </>
                      ) : (
                        <>
                          <button
                            onClick={() => {
                              setDraft(p.name);
                              setRenamingId(p.id);
                            }}
                            className="btn-quiet px-2 py-0.5 text-[11.5px]"
                          >
                            <Icon name="pencil" className="h-3 w-3" />
                            Rename
                          </button>
                          <button
                            onClick={() => setConfirmingId(p.id)}
                            disabled={undeletable}
                            title={deleteHint}
                            className="btn-quiet px-2 py-0.5 text-[11.5px] hover:text-danger-500"
                          >
                            <Icon name="trash" className="h-3 w-3" />
                            Delete
                          </button>
                        </>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>

          <div className="border-t border-base-700 p-1">
            {creating ? (
              <input
                autoFocus
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    createProject();
                  } else if (e.key === "Escape") {
                    e.preventDefault();
                    e.stopPropagation();
                    setCreating(false);
                    setNewName("");
                  }
                }}
                placeholder="Project name…"
                className="input py-1 text-[12.5px]"
              />
            ) : (
              <button
                onClick={() => {
                  reset();
                  setCreating(true);
                }}
                className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-[12.5px] text-zinc-400 transition-colors hover:bg-base-800 hover:text-zinc-200"
              >
                <Icon name="plus" className="h-3.5 w-3.5" strokeWidth={2.2} />
                New project
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
