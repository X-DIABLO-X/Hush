import { useCallback, useEffect, useState } from "react";
import { api } from "@shared/api";
import type { ConnectionInfo, McpServerInfo } from "@shared/types";
import { Icon } from "@shared/ui/Icon";
import { useToast } from "@shared/ui/Toast";

/** How often the page re-reads pending/approved pairings from SQLite. */
const POLL_MS = 3000;

export function AgentsPage({ onClose }: { onClose: () => void }) {
  const [server, setServer] = useState<McpServerInfo | null>(null);
  const [pending, setPending] = useState<ConnectionInfo[]>([]);
  const [approved, setApproved] = useState<ConnectionInfo[]>([]);
  const toast = useToast();

  const refresh = useCallback(async () => {
    try {
      const [p, a] = await Promise.all([
        api.listPendingConnections(),
        api.listApprovedConnections(),
      ]);
      setPending(p);
      setApproved(a);
    } catch {
      // A locked vault or a mid-write moment — the next tick picks it up.
    }
  }, []);

  useEffect(() => {
    api.getMcpServerInfo().then(setServer).catch(() => setServer(null));
  }, []);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, POLL_MS);
    return () => clearInterval(timer);
  }, [refresh]);

  async function act(
    run: () => Promise<void>,
    message: string,
    tone: "success" | "error" = "success"
  ) {
    try {
      await run();
      await refresh();
      toast.show(message, tone);
    } catch (e) {
      toast.show(String(e), "error");
    }
  }

  const addCommand = server
    ? `claude mcp add --transport http hush ${server.url}`
    : "";

  return (
    <section className="flex-1 overflow-y-auto bg-base-950">
      <div className="mx-auto max-w-3xl px-8 py-7">
        <div className="mb-6 flex items-start justify-between gap-4">
          <div>
            <h1 className="text-[20px] font-semibold text-zinc-100">Agents</h1>
            <p className="mt-1 text-[12.5px] text-zinc-500">
              Let AI coding agents on this machine read and write secrets in one project —
              after you approve them here, once.
            </p>
          </div>
          <button onClick={onClose} className="btn-ghost">
            Back to vault
          </button>
        </div>

        <div className="flex flex-col gap-4">
          {/* Endpoint ---------------------------------------------------- */}
          <div className="card">
            <div className="card-head">
              <div>
                <h2 className="text-[13.5px] font-semibold text-zinc-100">MCP endpoint</h2>
                <p className="mt-0.5 text-[12px] text-zinc-500">
                  Loopback only — nothing outside this computer can reach it.
                </p>
              </div>
              <span className="flex items-center gap-1.5 text-[11px] text-zinc-500">
                <span
                  className={`h-1.5 w-1.5 rounded-full ${
                    server?.running ? "bg-success-500" : "bg-base-600"
                  }`}
                />
                {server?.running ? "Running" : "Not running"}
              </span>
            </div>

            <div className="flex flex-col gap-3 px-5 py-4">
              <CopyField
                label="Server URL"
                value={server?.url ?? "…"}
                onCopied={() => toast.show("URL copied", "success")}
              />
              <CopyField
                label="Add it to Claude Code"
                value={addCommand || "…"}
                onCopied={() => toast.show("Command copied", "success")}
              />
              <p className="text-[12px] leading-relaxed text-zinc-500">
                The agent then calls <span className="chip font-mono">list_projects</span> and{" "}
                <span className="chip font-mono">request_access</span>; its request shows up
                below for you to approve. Nothing is served until you do, and never while Hush
                is locked.
              </p>
            </div>
          </div>

          {/* Pending ----------------------------------------------------- */}
          <div className="card">
            <div className="card-head">
              <div>
                <h2 className="text-[13.5px] font-semibold text-zinc-100">Pending requests</h2>
                <p className="mt-0.5 text-[12px] text-zinc-500">
                  Approve only agents you started yourself.
                </p>
              </div>
              {pending.length > 0 && (
                <span className="flex items-center gap-1.5 text-[11px] text-warn-500">
                  <span className="h-1.5 w-1.5 rounded-full bg-warn-500" />
                  {pending.length} waiting
                </span>
              )}
            </div>

            {pending.length === 0 ? (
              <EmptyRow text="No pending requests." />
            ) : (
              pending.map((c) => (
                <div key={c.id} className="card-row">
                  <ConnectionIdentity connection={c} when={c.createdAt} whenLabel="asked" />
                  <div className="flex shrink-0 items-center gap-2">
                    <button
                      onClick={() =>
                        act(
                          () => api.denyConnection(c.id),
                          `Denied ${c.clientName ?? "the request"}`
                        )
                      }
                      className="btn-ghost"
                    >
                      Deny
                    </button>
                    <button
                      onClick={() =>
                        act(
                          () => api.approveConnection(c.id),
                          `${c.clientName ?? "Agent"} can now use ${c.projectName}`
                        )
                      }
                      className="btn-primary"
                    >
                      Approve
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          {/* Approved ---------------------------------------------------- */}
          <div className="card">
            <div className="card-head">
              <div>
                <h2 className="text-[13.5px] font-semibold text-zinc-100">
                  Approved connections
                </h2>
                <p className="mt-0.5 text-[12px] text-zinc-500">
                  Revoking invalidates the agent's token immediately.
                </p>
              </div>
            </div>

            {approved.length === 0 ? (
              <EmptyRow text="No approved connections yet." />
            ) : (
              approved.map((c) => (
                <div key={c.id} className="card-row">
                  <ConnectionIdentity
                    connection={c}
                    when={c.approvedAt ?? c.createdAt}
                    whenLabel="approved"
                  />
                  <RevokeButton
                    onRevoke={() =>
                      act(
                        () => api.revokeConnection(c.id),
                        `Revoked ${c.clientName ?? "connection"}`
                      )
                    }
                  />
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </section>
  );
}

function ConnectionIdentity({
  connection,
  when,
  whenLabel,
}: {
  connection: ConnectionInfo;
  when: string;
  whenLabel: string;
}) {
  return (
    <div className="min-w-0">
      <div className="truncate text-[13px] text-zinc-200">
        {connection.clientName ?? "Unnamed client"}
      </div>
      <div className="mt-0.5 flex items-center gap-1.5 text-[12px] text-zinc-500">
        <Icon name="layers" className="h-3.5 w-3.5 shrink-0" />
        <span className="truncate">
          {connection.accessibleProjects?.length
            ? connection.accessibleProjects.join(", ")
            : connection.projectName}
        </span>
        <span className="text-zinc-700">·</span>
        <span className="shrink-0">
          {whenLabel} {relativeTime(when)}
        </span>
      </div>
      {connection.accessibleProjects?.length > 1 && (
        <div className="mt-0.5 text-[11px] text-zinc-600">
          Approved for {connection.projectName}; the rest are projects this agent created.
        </div>
      )}
    </div>
  );
}

function RevokeButton({ onRevoke }: { onRevoke: () => void }) {
  const [confirm, setConfirm] = useState(false);

  if (!confirm) {
    return (
      <button onClick={() => setConfirm(true)} className="btn-danger shrink-0">
        Revoke
      </button>
    );
  }
  return (
    <div className="flex shrink-0 items-center gap-1">
      <button
        onClick={() => {
          setConfirm(false);
          onRevoke();
        }}
        className="btn-danger"
      >
        Revoke access
      </button>
      <button onClick={() => setConfirm(false)} className="btn-quiet">
        Cancel
      </button>
    </div>
  );
}

function CopyField({
  label,
  value,
  onCopied,
}: {
  label: string;
  value: string;
  onCopied: () => void;
}) {
  return (
    <label className="flex flex-col gap-1.5">
      <span className="field-label">{label}</span>
      <div className="flex gap-2">
        <input readOnly value={value} className="input flex-1 font-mono !text-[12px]" />
        <button
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(value);
              onCopied();
            } catch {
              /* clipboard unavailable — the field is selectable as a fallback */
            }
          }}
          className="btn-ghost shrink-0"
        >
          <Icon name="copy" className="h-3.5 w-3.5" />
          Copy
        </button>
      </div>
    </label>
  );
}

function EmptyRow({ text }: { text: string }) {
  return (
    <div className="border-t border-base-700 px-5 py-4 text-[12.5px] text-zinc-600">{text}</div>
  );
}

function relativeTime(iso: string): string {
  const then = new Date(iso).getTime();
  if (Number.isNaN(then)) return "recently";
  const seconds = Math.max(0, Math.round((Date.now() - then) / 1000));
  if (seconds < 45) return "just now";
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.round(hours / 24)}d ago`;
}
