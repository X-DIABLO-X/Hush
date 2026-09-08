import { useEffect, useState } from "react";
import { api } from "@shared/api";
import { PinPad } from "@shared/ui/PinPad";
import { Brand } from "./Brand";

export function Unlock({ onUnlocked }: { onUnlocked: () => void }) {
  const [error, setError] = useState<string | null>(null);
  const [pinLength, setPinLength] = useState<number | null>(null);

  useEffect(() => {
    api.pinLength().then((n) => setPinLength(n > 0 ? n : null));
  }, []);

  async function handleSubmit(pin: string) {
    setError(null);
    try {
      const result = await api.unlockVault(pin);
      if (result.ok) {
        onUnlocked();
        return true;
      }
      if (result.lockedForSeconds) {
        setError(`Too many attempts — wait ${result.lockedForSeconds}s`);
      } else if (result.attemptsRemaining != null) {
        setError(`Wrong PIN — ${result.attemptsRemaining} attempts left`);
      } else {
        setError("Wrong PIN");
      }
      return false;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  return (
    <div className="flex h-screen w-screen flex-col items-center justify-center gap-9 bg-base-950">
      <Brand />
      <PinPad
        title="Vault locked"
        subtitle="Enter your PIN to continue"
        length={pinLength}
        error={error}
        onSubmit={handleSubmit}
      />
    </div>
  );
}
