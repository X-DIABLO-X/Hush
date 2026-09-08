import { useEffect, useRef, useState } from "react";
import type { ProjectSummary } from "../types";
import { Icon } from "./Icon";

interface ProjectPillProps {
  projects: ProjectSummary[];
  currentId: string;
  onSelect: (id: string) => void;
}

/**
 * Compact project switcher for the two hotkey popups.
 *
 * Deliberately mouse-only: the trigger is not tabbable and swallows the focus it would
 * otherwise take on mousedown, so Quick Access's arrow/Enter navigation and Quick Save's
 * Tab-to-chain flow keep working exactly as before while this is on screen. When the
 * popover is open it claims Escape at the document capture phase so closing it doesn't
 * also dismiss the whole window.
 */
export function ProjectPill({ projects, currentId, onSelect }: ProjectPillProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  const current = projects.find((p) => p.id === currentId) ?? projects[0] ?? null;

  useEffect(() => {
    if (!open) return;
    function onPointerDown(e: MouseEvent) {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    }
    function onKeyDownCapture(e: KeyboardEvent) {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setOpen(false);
      }
    }
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDownCapture, true);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDownCapture, true);
    };
  }, [open]);

  if (projects.length === 0) return null;

  return (
    <div ref={rootRef} className="relative shrink-0">
      <button
        type="button"
        tabIndex={-1}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => setOpen((o) => !o)}
        title="Switch project"
        className="flex max-w-[150px] items-center gap-1.5 rounded-md border border-base-700 bg-base-800 px-2 py-1 text-[11.5px] font-medium text-zinc-400 transition-colors hover:border-base-600 hover:text-zinc-200"
      >
        <Icon name="folder" className="h-3.5 w-3.5 shrink-0 text-accent-400" />
        <span className="min-w-0 truncate">{current?.name ?? "Default"}</span>
        <Icon
          name="chevronDown"
          className={`h-3 w-3 shrink-0 text-zinc-600 transition-transform ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      {open && (
        <div className="popover absolute right-0 top-full z-30 mt-1.5 max-h-[220px] w-52 overflow-y-auto py-1">
          {projects.map((p) => (
            <button
              key={p.id}
              type="button"
              tabIndex={-1}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                onSelect(p.id);
                setOpen(false);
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
              <span className="chip shrink-0 tabular-nums">{p.keyCount}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
