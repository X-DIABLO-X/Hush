import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@shared/api";
import { VAULT_CHANGED_EVENT, type SecretDetail } from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { useToast } from "@shared/ui/Toast";

interface DetailPanelProps {
  secretId: string | null;
  onChanged: () => void;
  onDeleted: () => void;
}

export function DetailPanel({ secretId, onChanged, onDeleted }: DetailPanelProps) {
  const [detail, setDetail] = useState<SecretDetail | null>(null);
  const [revealed, setRevealed] = useState<Record<string, string>>({});
  const [editing, setEditing] = useState<string | null>(null);
  const [draftValue, setDraftValue] = useState("");
  const [draftLabel, setDraftLabel] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [adding, setAdding] = useState(false);
  const [newValue, setNewValue] = useState("");
  const [newLabel, setNewLabel] = useState("");
  const toast = useToast();

  const load = useCallback(() => {
    if (!secretId) {
      setDetail(null);
      return;
    }
    api.getSecret(secretId).then(setDetail);
  }, [secretId]);

  useEffect(() => {
    setRevealed({});
    setEditing(null);
    setConfirmDelete(false);
    setAdding(false);
    setNewValue("");
    setNewLabel("");
    load();
  }, [secretId, load]);

  // Reload if this key is edited elsewhere (an MCP agent, say) while it's open. Revealed
  // plaintext is dropped rather than left showing a value that may no longer be current.
  useEffect(() => {
    const unlisten = listen(VAULT_CHANGED_EVENT, () => {
      setRevealed({});
      load();
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [load]);

  if (!secretId || !detail) {
    return (
      <section className="flex flex-1 flex-col items-center justify-center gap-3 bg-base-950">
        <Icon name="shield" className="h-9 w-9 text-base-700" strokeWidth={1.3} />
        <p className="text-[13px] text-zinc-600">Select a key to see its values</p>
      </section>
    );
  }

  const secret = detail;

  async function toggleReveal(id: string) {
    if (revealed[id] !== undefined) {
      setRevealed((r) => {
        const next = { ...r };
        delete next[id];
        return next;
      });
      return;
    }
    const value = await api.revealValue(id);
    setRevealed((r) => ({ ...r, [id]: value }));
  }

  async function copy(id: string) {
    await api.copyValue(id);
    setCopiedId(id);
    setTimeout(() => setCopiedId((c) => (c === id ? null : c)), 1400);
  }

  async function startEdit(id: string, label: string | null) {
    const value = revealed[id] ?? (await api.revealValue(id));
    setRevealed((r) => ({ ...r, [id]: value }));
    setDraftValue(value);
    setDraftLabel(label ?? "");
    setEditing(id);
  }

  async function saveEdit(id: string) {
    await api.updateValue(id, draftValue, draftLabel.trim() || null);
    setEditing(null);
    setRevealed((r) => ({ ...r, [id]: draftValue }));
    load();
    onChanged();
    toast.show("Value updated", "success");
  }

  async function addValue() {
    if (!newValue.trim()) return;
    await api.addValue(secret.id, newValue, newLabel.trim() || null);
    setNewValue("");
    setNewLabel("");
    setAdding(false);
    load();
    onChanged();
    toast.show("Value added", "success");
  }

  return (
    <section className="flex flex-1 flex-col overflow-y-auto bg-base-950">
      <header className="sticky top-0 z-10 border-b border-base-700 bg-base-950/95 px-6 py-4 backdrop-blur">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0 flex-1">
            <input
              key={secret.id}
              defaultValue={secret.name}
              onBlur={async (e) => {
                const name = e.target.value.trim();
                if (!name || name === secret.name) return;
                await api.renameKey(secret.id, name);
                load();
                onChanged();
              }}
              className="w-full truncate rounded-md bg-transparent px-1 py-0.5 font-mono text-[17px] font-semibold text-white outline-none transition-colors hover:bg-base-850 focus:bg-base-850 focus:ring-2 focus:ring-accent-500/25"
            />
            <div className="mt-1 flex items-center gap-2 pl-1">
              <input
                key={`${secret.id}-cat`}
                defaultValue={secret.category ?? ""}
                placeholder="Add a category…"
                onBlur={async (e) => {
                  const next = e.target.value.trim() || null;
                  if (next === (secret.category ?? null)) return;
                  await api.setCategory(secret.id, next);
                  load();
                  onChanged();
                }}
                className="w-40 rounded bg-transparent text-[11.5px] text-zinc-500 outline-none placeholder:text-zinc-700 hover:text-zinc-400 focus:text-zinc-300"
              />
              <span className="text-[11.5px] text-zinc-700">·</span>
              <span className="text-[11.5px] text-zinc-600">
                {secret.values.length} value{secret.values.length === 1 ? "" : "s"}
              </span>
            </div>
          </div>

          <div className="flex items-center gap-1">
            <button
              onClick={async () => {
                await api.setFavorite(secret.id, !secret.favorite);
                load();
                onChanged();
              }}
              className={`btn-icon ${secret.favorite ? "text-accent-400" : ""}`}
              title={secret.favorite ? "Remove from favorites" : "Add to favorites"}
            >
              <Icon
                name={secret.favorite ? "starFilled" : "star"}
                className="h-4 w-4"
                strokeWidth={secret.favorite ? 0 : 1.7}
              />
            </button>
            {confirmDelete ? (
              <div className="flex items-center gap-1">
                <button
                  onClick={async () => {
                    await api.deleteKey(secret.id);
                    toast.show("Key deleted");
                    onDeleted();
                  }}
                  className="btn-danger"
                >
                  Delete key
                </button>
                <button onClick={() => setConfirmDelete(false)} className="btn-quiet">
                  Cancel
                </button>
              </div>
            ) : (
              <button
                onClick={() => setConfirmDelete(true)}
                className="btn-icon hover:text-danger-500"
                title="Delete key"
              >
                <Icon name="trash" className="h-4 w-4" />
              </button>
            )}
          </div>
        </div>
      </header>

      <div className="flex flex-col gap-2 px-6 py-5">
        {secret.values.map((v) => {
          const isRevealed = revealed[v.id] !== undefined;
          const isEditing = editing === v.id;

          return (
            <div key={v.id} className="card group px-4 py-3">
              {isEditing ? (
                <div className="flex flex-col gap-2">
                  <div className="flex gap-2">
                    <input
                      value={draftLabel}
                      onChange={(e) => setDraftLabel(e.target.value)}
                      placeholder="Label"
                      className="input w-36 !py-1.5"
                    />
                    <input
                      autoFocus
                      value={draftValue}
                      onChange={(e) => setDraftValue(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") saveEdit(v.id);
                        if (e.key === "Escape") setEditing(null);
                      }}
                      className="input flex-1 !py-1.5 font-mono"
                    />
                  </div>
                  <div className="flex justify-end gap-1.5">
                    <button onClick={() => setEditing(null)} className="btn-quiet">
                      Cancel
                    </button>
                    <button onClick={() => saveEdit(v.id)} className="btn-primary">
                      Save
                    </button>
                  </div>
                </div>
              ) : (
                <div className="flex items-center gap-3">
                  <div className="min-w-0 flex-1">
                    {v.label && (
                      <div className="mb-1 text-[10px] font-semibold uppercase tracking-wider text-zinc-600">
                        {v.label}
                      </div>
                    )}
                    <div
                      className={`truncate font-mono text-[13px] ${
                        isRevealed ? "text-zinc-100" : "text-zinc-500"
                      }`}
                    >
                      {isRevealed ? revealed[v.id] : "•".repeat(Math.min(v.valueLen, 32))}
                    </div>
                  </div>

                  <div className="flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100 focus-within:opacity-100">
                    <button
                      onClick={() => toggleReveal(v.id)}
                      className="btn-icon"
                      title={isRevealed ? "Hide" : "Reveal"}
                    >
                      <Icon name={isRevealed ? "eyeOff" : "eye"} className="h-4 w-4" />
                    </button>
                    <button
                      onClick={() => startEdit(v.id, v.label)}
                      className="btn-icon"
                      title="Edit"
                    >
                      <Icon name="pencil" className="h-4 w-4" />
                    </button>
                    <button
                      onClick={async () => {
                        await api.deleteValue(v.id);
                        load();
                        onChanged();
                      }}
                      className="btn-icon hover:text-danger-500"
                      title="Delete value"
                    >
                      <Icon name="trash" className="h-4 w-4" />
                    </button>
                  </div>

                  <button
                    onClick={() => copy(v.id)}
                    className={`btn ${
                      copiedId === v.id
                        ? "bg-success-500/15 text-success-500"
                        : "border border-base-600 bg-base-850 text-zinc-300 hover:bg-base-800 hover:text-white"
                    }`}
                    title="Copy to clipboard"
                  >
                    <Icon
                      name={copiedId === v.id ? "check" : "copy"}
                      className="h-3.5 w-3.5"
                    />
                    {copiedId === v.id ? "Copied" : "Copy"}
                  </button>
                </div>
              )}
            </div>
          );
        })}

        {adding ? (
          <div className="card flex items-center gap-2 px-4 py-3">
            <input
              value={newLabel}
              onChange={(e) => setNewLabel(e.target.value)}
              placeholder="Label"
              className="input w-36 !py-1.5"
            />
            <input
              autoFocus
              value={newValue}
              onChange={(e) => setNewValue(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") addValue();
                if (e.key === "Escape") setAdding(false);
              }}
              placeholder="Secret value"
              className="input flex-1 !py-1.5 font-mono"
            />
            <button onClick={() => setAdding(false)} className="btn-quiet">
              Cancel
            </button>
            <button onClick={addValue} disabled={!newValue.trim()} className="btn-primary">
              Add
            </button>
          </div>
        ) : (
          <button
            onClick={() => setAdding(true)}
            className="flex items-center justify-center gap-1.5 rounded-xl border border-dashed border-base-700 px-4 py-2.5 text-[12.5px] text-zinc-500 transition-colors hover:border-base-500 hover:bg-base-900 hover:text-zinc-300"
          >
            <Icon name="plus" className="h-3.5 w-3.5" />
            Add another value
          </button>
        )}
      </div>
    </section>
  );
}
