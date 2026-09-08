import { useState } from "react";
import { api } from "@shared/api";
import { Modal } from "@shared/ui/Modal";

interface AddKeyModalProps {
  projectId: string;
  categories: string[];
  onClose: () => void;
  onCreated: (id: string) => void;
}

export function AddKeyModal({
  projectId,
  categories,
  onClose,
  onCreated,
}: AddKeyModalProps) {
  const [name, setName] = useState("");
  const [category, setCategory] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit() {
    if (!name.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const id = await api.createKey(projectId, name.trim(), category.trim() || null);
      onCreated(id);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <Modal onClose={onClose} title="New key">
      <div className="flex flex-col gap-3.5">
        <label className="flex flex-col gap-1.5">
          <span className="field-label">Key name</span>
          <input
            autoFocus
            value={name}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && submit()}
            placeholder="GROQ_API_KEY"
            className="input font-mono"
          />
        </label>

        <label className="flex flex-col gap-1.5">
          <span className="field-label">Category · optional</span>
          <input
            value={category}
            onChange={(e) => setCategory(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && submit()}
            placeholder="AI, Work, Personal…"
            list="category-options"
            className="input"
          />
          <datalist id="category-options">
            {categories.map((c) => (
              <option key={c} value={c} />
            ))}
          </datalist>
        </label>

        {error && <p className="text-[12px] text-danger-500">{error}</p>}

        <div className="mt-1 flex justify-end gap-2">
          <button onClick={onClose} className="btn-ghost">
            Cancel
          </button>
          <button onClick={submit} disabled={!name.trim() || busy} className="btn-primary">
            Create key
          </button>
        </div>
      </div>
    </Modal>
  );
}
