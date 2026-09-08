import { useEffect, useState } from "react";
import { api } from "@shared/api";
import { LOCK_MODE_LABEL, type LockMode, type Settings } from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { useToast } from "@shared/ui/Toast";
import { ShortcutRecorder } from "./ShortcutRecorder";

const LOCK_MODES: LockMode[] = ["always", "delay", "loginOnce", "never"];

const LOCK_MODE_SHORT: Record<LockMode, string> = {
  always: "Every time",
  delay: "After delay",
  loginOnce: "Per login",
  never: "Never",
};

const LOCK_MODE_HINT: Record<LockMode, string> = {
  always: "Most secure. Hush locks the moment you close it.",
  delay: "Locks itself once you've been idle for a while.",
  loginOnce: "Stays unlocked until you sign out or restart Windows.",
  never: "Stays unlocked until you lock it by hand.",
};

export function SettingsPage({ onClose }: { onClose: () => void }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const toast = useToast();

  useEffect(() => {
    api.getSettings().then(setSettings);
  }, []);

  async function persist(next: Settings) {
    const previous = settings;
    setSettings(next);
    try {
      await api.updateSettings(next);
    } catch (e) {
      setSettings(previous);
      toast.show(String(e), "error");
    }
  }

  if (!settings) {
    return <section className="flex-1 bg-base-950 p-8 text-[13px] text-zinc-600">Loading…</section>;
  }

  return (
    <section className="flex-1 overflow-y-auto bg-base-950">
      <div className="mx-auto max-w-3xl px-8 py-7">
        <div className="mb-6 flex items-start justify-between gap-4">
          <div>
            <h1 className="text-[20px] font-semibold text-zinc-100">Settings</h1>
            <p className="mt-1 text-[12.5px] text-zinc-500">
              Sensible defaults out of the box. Change only what you want.
            </p>
          </div>
          <button onClick={onClose} className="btn-ghost">
            Back to vault
          </button>
        </div>

        <div className="flex flex-col gap-4">
          {/* Lock policy ------------------------------------------------- */}
          <div className="card">
            <div className="card-head">
              <div>
                <h2 className="text-[13.5px] font-semibold text-zinc-100">Lock policy</h2>
                <p className="mt-0.5 text-[12px] text-zinc-500">
                  When Hush should ask for your PIN again.
                </p>
              </div>
              <div className="seg">
                {LOCK_MODES.map((mode) => (
                  <button
                    key={mode}
                    onClick={() =>
                      persist({ ...settings, lockPolicy: { ...settings.lockPolicy, mode } })
                    }
                    className={`seg-item ${
                      settings.lockPolicy.mode === mode ? "seg-item-active" : ""
                    }`}
                    title={LOCK_MODE_LABEL[mode]}
                  >
                    {LOCK_MODE_SHORT[mode]}
                  </button>
                ))}
              </div>
            </div>

            <div className="card-row">
              <p className="text-[12.5px] text-zinc-500">
                {LOCK_MODE_HINT[settings.lockPolicy.mode]}
              </p>
              {settings.lockPolicy.mode === "delay" && (
                <div className="seg">
                  {[1, 5, 15, 30, 60].map((m) => (
                    <button
                      key={m}
                      onClick={() =>
                        persist({
                          ...settings,
                          lockPolicy: { ...settings.lockPolicy, delayMinutes: m },
                        })
                      }
                      className={`seg-item ${
                        settings.lockPolicy.delayMinutes === m ? "seg-item-active" : ""
                      }`}
                    >
                      {m}m
                    </button>
                  ))}
                </div>
              )}
            </div>

            {settings.lockPolicy.mode === "never" && (
              <div className="flex items-start gap-2 border-t border-base-700 px-5 py-3">
                <Icon name="lock" className="mt-0.5 h-3.5 w-3.5 shrink-0 text-warn-500" />
                <p className="text-[11.5px] leading-relaxed text-warn-500/90">
                  Anyone using your unlocked Windows session can read every secret. The key stays
                  bound to your Windows account, but pick a stricter policy on a shared machine.
                </p>
              </div>
            )}
          </div>

          {/* Shortcuts --------------------------------------------------- */}
          <div className="card">
            <div className="card-head">
              <div>
                <h2 className="text-[13.5px] font-semibold text-zinc-100">Global shortcuts</h2>
                <p className="mt-0.5 text-[12px] text-zinc-500">
                  Click a field, then press the combination you want.
                </p>
              </div>
            </div>
            <Row
              label="Quick Access"
              hint="Search your vault and copy a value."
              control={
                <div className="w-44">
                  <ShortcutRecorder
                    value={settings.quickAccessShortcut}
                    onChange={(v) => persist({ ...settings, quickAccessShortcut: v })}
                  />
                </div>
              }
            />
            <Row
              label="Quick Save"
              hint="Store a new key or add a value to an existing one."
              control={
                <div className="w-44">
                  <ShortcutRecorder
                    value={settings.quickSaveShortcut}
                    onChange={(v) => persist({ ...settings, quickSaveShortcut: v })}
                  />
                </div>
              }
            />
          </div>

          {/* Startup & clipboard ----------------------------------------- */}
          <div className="card">
            <div className="card-head">
              <h2 className="text-[13.5px] font-semibold text-zinc-100">Startup &amp; clipboard</h2>
            </div>
            <Row
              label="Start with Windows"
              hint="Keeps your shortcuts working after a restart, quietly from the tray."
              control={
                <Toggle
                  checked={settings.autostart}
                  onChange={(v) => persist({ ...settings, autostart: v })}
                />
              }
            />
            <Row
              label="Clear clipboard after copying"
              hint="Wipes the copied secret, as long as you haven't copied something else."
              control={
                <div className="flex items-center gap-2.5">
                  {settings.clipboardAutoClear && (
                    <div className="seg">
                      {[10, 30, 60, 120].map((s) => (
                        <button
                          key={s}
                          onClick={() => persist({ ...settings, clipboardClearSeconds: s })}
                          className={`seg-item ${
                            settings.clipboardClearSeconds === s ? "seg-item-active" : ""
                          }`}
                        >
                          {s < 60 ? `${s}s` : `${s / 60}m`}
                        </button>
                      ))}
                    </div>
                  )}
                  <Toggle
                    checked={settings.clipboardAutoClear}
                    onChange={(v) => persist({ ...settings, clipboardAutoClear: v })}
                  />
                </div>
              }
            />
          </div>

          <ChangePinCard />
          <BackupCard />
        </div>
      </div>
    </section>
  );
}

function Row({
  label,
  hint,
  control,
}: {
  label: string;
  hint?: string;
  control: React.ReactNode;
}) {
  return (
    <div className="card-row">
      <div className="min-w-0">
        <div className="text-[13px] text-zinc-200">{label}</div>
        {hint && <div className="mt-0.5 text-[12px] text-zinc-500">{hint}</div>}
      </div>
      <div className="shrink-0">{control}</div>
    </div>
  );
}

function Toggle({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <button
      role="switch"
      aria-checked={checked}
      onClick={() => onChange(!checked)}
      className={`relative h-[20px] w-9 shrink-0 rounded-full transition-colors ${
        checked ? "bg-accent-600" : "bg-base-600"
      }`}
    >
      <span
        className={`absolute top-[3px] h-3.5 w-3.5 rounded-full bg-white transition-all ${
          checked ? "left-[19px]" : "left-[3px]"
        }`}
      />
    </button>
  );
}

function ChangePinCard() {
  const [oldPin, setOldPin] = useState("");
  const [newPin, setNewPin] = useState("");
  const [confirmPin, setConfirmPin] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const toast = useToast();

  async function submit() {
    setError(null);
    if (newPin.length < 4) return setError("New PIN must be at least 4 digits");
    if (newPin !== confirmPin) return setError("New PINs don't match");

    setBusy(true);
    try {
      await api.changePin(oldPin, newPin);
      setOldPin("");
      setNewPin("");
      setConfirmPin("");
      toast.show("PIN updated", "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="card">
      <div className="card-head">
        <div>
          <h2 className="text-[13.5px] font-semibold text-zinc-100">Change PIN</h2>
          <p className="mt-0.5 text-[12px] text-zinc-500">
            Re-encrypts your vault key. Your secrets stay exactly as they are.
          </p>
        </div>
      </div>
      <div className="flex flex-col gap-3 px-5 py-4">
        <div className="grid grid-cols-3 gap-3">
          <PinField label="Current" value={oldPin} onChange={setOldPin} />
          <PinField label="New" value={newPin} onChange={setNewPin} />
          <PinField label="Confirm" value={confirmPin} onChange={setConfirmPin} />
        </div>
        {error && <p className="text-[12px] text-danger-500">{error}</p>}
        <div className="flex justify-end">
          <button
            onClick={submit}
            disabled={!oldPin || !newPin || !confirmPin || busy}
            className="btn-primary"
          >
            {busy ? "Updating…" : "Update PIN"}
          </button>
        </div>
      </div>
    </div>
  );
}

function PinField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <label className="flex flex-col gap-1.5">
      <span className="field-label">{label}</span>
      <input
        type="password"
        inputMode="numeric"
        maxLength={4}
        value={value}
        onChange={(e) => onChange(e.target.value.replace(/\D/g, ""))}
        className="input text-center tracking-[0.3em]"
      />
    </label>
  );
}

function BackupCard() {
  const [path, setPath] = useState("hush-backup.json");
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const toast = useToast();

  async function run(kind: "export" | "import") {
    setBusy(true);
    setMessage(null);
    try {
      if (kind === "export") {
        await api.exportVault(path, pin);
        toast.show("Backup exported", "success");
      } else {
        const count = await api.importVault(path, pin);
        toast.show(`Imported ${count} key${count === 1 ? "" : "s"}`, "success");
      }
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="card">
      <div className="card-head">
        <div>
          <h2 className="text-[13.5px] font-semibold text-zinc-100">Encrypted backup</h2>
          <p className="mt-0.5 text-[12px] text-zinc-500">
            A self-contained file, protected by a PIN of its own.
          </p>
        </div>
      </div>
      <div className="flex flex-col gap-3 px-5 py-4">
        <div className="flex gap-2.5">
          <input
            value={path}
            onChange={(e) => setPath(e.target.value)}
            placeholder="C:\Users\you\Desktop\hush-backup.json"
            className="input flex-1 font-mono !text-[12px]"
          />
          <input
            type="password"
            value={pin}
            onChange={(e) => setPin(e.target.value)}
            placeholder="Backup PIN"
            className="input w-36"
          />
        </div>
        {message && <p className="text-[12px] text-danger-500">{message}</p>}
        <div className="flex justify-end gap-2">
          <button onClick={() => run("import")} disabled={busy || !path || !pin} className="btn-ghost">
            Import
          </button>
          <button onClick={() => run("export")} disabled={busy || !path || !pin} className="btn-ghost">
            Export
          </button>
        </div>
      </div>
    </div>
  );
}
