import { Icon } from "@shared/ui/Icon";
import type { SecretSummary } from "@shared/types";

interface KeyListProps {
  title: string;
  secrets: SecretSummary[];
  query: string;
  onQuery: (q: string) => void;
  selectedId: string | null;
  onSelect: (id: string) => void;
  onAddKey: () => void;
}

export function KeyList({
  title,
  secrets,
  query,
  onQuery,
  selectedId,
  onSelect,
  onAddKey,
}: KeyListProps) {
  return (
    <section className="flex w-[19rem] shrink-0 flex-col border-r border-base-700 bg-base-950">
      <header className="flex items-center justify-between px-4 pb-2 pt-4">
        <div className="flex items-baseline gap-2">
          <h2 className="text-[13px] font-semibold text-white">{title}</h2>
          <span className="text-[11px] tabular-nums text-zinc-600">{secrets.length}</span>
        </div>
        <button onClick={onAddKey} className="btn-primary !px-2 !py-1" title="New key">
          <Icon name="plus" className="h-3.5 w-3.5" strokeWidth={2.2} />
          New
        </button>
      </header>

      <div className="px-3 pb-2">
        <div className="relative">
          <Icon
            name="search"
            className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-600"
          />
          <input
            value={query}
            onChange={(e) => onQuery(e.target.value)}
            placeholder="Filter keys…"
            className="input !py-1.5 !pl-8 !text-[12px]"
          />
        </div>
      </div>

      <div className="flex-1 overflow-y-auto px-2 pb-2">
        {secrets.length === 0 ? (
          <div className="mt-16 flex flex-col items-center gap-2 px-6 text-center">
            <Icon name="key" className="h-7 w-7 text-base-600" />
            <p className="text-[12px] text-zinc-600">
              {query ? "No keys match that filter" : "Nothing stored here yet"}
            </p>
          </div>
        ) : (
          secrets.map((s) => {
            const active = selectedId === s.id;
            return (
              <button
                key={s.id}
                onClick={() => onSelect(s.id)}
                className={`mb-0.5 flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-left transition-colors ${
                  active ? "bg-accent-600/15" : "hover:bg-base-850"
                }`}
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    {s.favorite && (
                      <Icon
                        name="starFilled"
                        className="h-3 w-3 shrink-0 text-accent-400"
                        strokeWidth={0}
                      />
                    )}
                    <span
                      className={`truncate font-mono text-[12.5px] ${
                        active ? "text-white" : "text-zinc-200"
                      }`}
                    >
                      {s.name}
                    </span>
                  </div>
                  <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-zinc-600">
                    <span>
                      {s.valueCount} value{s.valueCount === 1 ? "" : "s"}
                    </span>
                    {s.category && (
                      <>
                        <span className="text-base-600">·</span>
                        <span className="truncate">{s.category}</span>
                      </>
                    )}
                  </div>
                </div>
                <Icon
                  name="chevronRight"
                  className={`h-3.5 w-3.5 shrink-0 transition-opacity ${
                    active ? "text-accent-400 opacity-100" : "text-zinc-600 opacity-0"
                  }`}
                />
              </button>
            );
          })
        )}
      </div>
    </section>
  );
}
