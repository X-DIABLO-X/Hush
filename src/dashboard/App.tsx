import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@shared/api";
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
