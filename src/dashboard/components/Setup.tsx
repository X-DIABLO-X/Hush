import { useState } from "react";
import { api } from "@shared/api";
import { PinPad } from "@shared/ui/PinPad";
import { Brand } from "./Brand";

export function Setup({ onDone }: { onDone: () => void }) {
  const [firstPin, setFirstPin] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function handleFirst(pin: string) {
    setError(null);
    setFirstPin(pin);
    return true;
  }

  async function handleConfirm(pin: string) {
    if (pin !== firstPin) {
      setError("Those PINs didn't match — start again");
      setFirstPin(null);
      return false;
    }
    try {
      await api.initVault(pin);
      onDone();
      return true;
    } catch (e) {
      setError(String(e));
      setFirstPin(null);
      return false;
    }
  }

  return (
    <div className="flex h-screen w-screen flex-col items-center justify-center gap-9 bg-base-950">
      <Brand />

      {firstPin === null ? (
        <PinPad
          key="choose"
          title="Choose a PIN"
          subtitle="4 digits. You'll use this to unlock Hush."
          error={error}
          onSubmit={handleFirst}
        />
      ) : (
        <PinPad
          key="confirm"
          title="Confirm your PIN"
          subtitle="Enter the same digits once more"
          length={firstPin.length}
          onSubmit={handleConfirm}
        />
      )}

      <p className="max-w-xs text-center text-[11px] leading-relaxed text-zinc-600">
        Your PIN never leaves this device. It derives the key that encrypts every secret in
        your vault — there is no recovery if you forget it.
      </p>
    </div>
  );
}
