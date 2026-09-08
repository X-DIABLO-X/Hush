import type { ProjectSummary } from "@shared/types";
import { Icon, type IconName } from "@shared/ui/Icon";
import { Brand } from "./Brand";
import { ProjectSwitcher } from "./ProjectSwitcher";

export type FilterState =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "category"; value: string };

interface SidebarProps {
  filter: FilterState;
  onFilter: (f: FilterState) => void;
  categories: { name: string; count: number }[];
  totalCount: number;
  favoriteCount: number;
  projects: ProjectSummary[];
  currentProjectId: string;
  onSelectProject: (id: string) => void;
  onProjectsChanged: () => void;
  activeView: "vault" | "settings" | "agents";
  onOpenSettings: () => void;
  onOpenAgents: () => void;
  /** Agents waiting for a human decision — badged so it's visible from any view. */
  pendingAgentCount: number;
  onLock: () => void;
}

function isSame(a: FilterState, b: FilterState) {
  if (a.kind !== b.kind) return false;
  if (a.kind === "category" && b.kind === "category") return a.value === b.value;
  return true;
}

export function Sidebar({
  filter,
  onFilter,
  categories,
  totalCount,
  favoriteCount,
  projects,
  currentProjectId,
  onSelectProject,
  onProjectsChanged,
  activeView,
  onOpenSettings,
  onOpenAgents,
  pendingAgentCount,
  onLock,
}: SidebarProps) {
  const inVault = activeView === "vault";

  return (
    <aside className="flex w-56 shrink-0 flex-col border-r border-base-700 bg-base-900">
      <div className="px-4 pb-3 pt-4">
        <Brand small />
      </div>

      <ProjectSwitcher
        projects={projects}
        currentId={currentProjectId}
        onSelect={onSelectProject}
        onChanged={onProjectsChanged}
      />

      <nav className="flex flex-col gap-0.5 px-2">
        <NavItem
          label="All Secrets"
          icon="layers"
          count={totalCount}
          active={inVault && isSame(filter, { kind: "all" })}
          onClick={() => onFilter({ kind: "all" })}
        />
        <NavItem
          label="Favorites"
          icon="star"
          count={favoriteCount}
          active={inVault && isSame(filter, { kind: "favorites" })}
          onClick={() => onFilter({ kind: "favorites" })}
        />
      </nav>

      {categories.length > 0 && (
        <>
          <div className="section-label mx-2 mb-1 mt-5">Categories</div>
          <nav className="flex flex-col gap-0.5 overflow-y-auto px-2">
            {categories.map((c) => (
              <NavItem
                key={c.name}
                label={c.name}
                icon="tag"
                count={c.count}
                active={inVault && isSame(filter, { kind: "category", value: c.name })}
                onClick={() => onFilter({ kind: "category", value: c.name })}
              />
            ))}
          </nav>
        </>
      )}

      <div className="mt-auto flex flex-col gap-0.5 p-2">
        <NavItem
          label="Settings"
          icon="settings"
          active={activeView === "settings"}
          onClick={onOpenSettings}
        />
        <NavItem
          label="Agents"
          icon="plug"
          badge={pendingAgentCount}
          active={activeView === "agents"}
          onClick={onOpenAgents}
        />
        <button
          onClick={onLock}
          className="flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-[13px] font-medium text-zinc-400 transition-colors hover:bg-base-800 hover:text-danger-500"
        >
          <Icon name="lock" className="h-4 w-4" />
          Lock now
        </button>
      </div>
    </aside>
  );
}

function NavItem({
  label,
  icon,
  count,
  badge,
  active,
  onClick,
}: {
  label: string;
  icon: IconName;
  count?: number;
  /** Like `count`, but for things that want attention — dot included. */
  badge?: number;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className={`group flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-[13px] font-medium transition-colors ${
        active
          ? "bg-accent-600/15 text-accent-300"
          : "text-zinc-400 hover:bg-base-800 hover:text-zinc-200"
      }`}
    >
      <Icon name={icon} className="h-4 w-4 shrink-0" />
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {badge !== undefined && badge > 0 && (
        <span className="flex shrink-0 items-center gap-1 text-[11px] tabular-nums text-warn-500">
          <span className="h-1.5 w-1.5 rounded-full bg-warn-500" />
          {badge}
        </span>
      )}
      {count !== undefined && count > 0 && (
        <span
          className={`text-[11px] tabular-nums ${
            active ? "text-accent-400/80" : "text-zinc-600"
          }`}
        >
          {count}
        </span>
      )}
    </button>
  );
}
