import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@shared/api";
import { VAULT_CHANGED_EVENT } from "@shared/types";
import type { VaultStatus } from "@shared/types";
import { Setup } from "./components/Setup";
import { Unlock } from "./components/Unlock";
import { Shell } from "./components/Shell";

export default function App() {
  const [status, setStatus] = useState<VaultStatus | "loading">("loading");
  const lastPing = useRef(0);

  const refreshStatus = useCallback(() => {
    api.vaultStatus().then(setStatus);
  }, []);

  useEffect(() => {
    refreshStatus();
  }, [refreshStatus]);

  // The vault can change under us — an MCP agent writing secrets, the Quick Save popup, or
  // the idle timer locking us out. Re-check on every such signal so the window is never
  // showing a state the backend has already left behind.
  useEffect(() => {
    const unlisten = listen(VAULT_CHANGED_EVENT, () => refreshStatus());
    return () => {
      unlisten.then((f) => f());
    };
  }, [refreshStatus]);

  // Any interaction in the dashboard counts as activity for the idle-lock timer.
  useEffect(() => {
    const ping = () => {
      const now = Date.now();
      if (now - lastPing.current > 10_000) {
        lastPing.current = now;
        api.notifyActivity().catch(() => {});
      }
    };
    window.addEventListener("keydown", ping);
    window.addEventListener("mousedown", ping);
    return () => {
      window.removeEventListener("keydown", ping);
      window.removeEventListener("mousedown", ping);
    };
  }, []);

  if (status === "loading") {
    return <div className="h-screen w-screen bg-base-950" />;
  }

  if (status === "uninitialized") {
    return <Setup onDone={refreshStatus} />;
  }

  if (status === "locked") {
    return <Unlock onUnlocked={refreshStatus} />;
  }

  return <Shell onLocked={refreshStatus} />;
}
