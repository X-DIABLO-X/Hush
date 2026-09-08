import { useCallback, useEffect, useRef, useState } from "react";

interface PinPadProps {
  /** Exact PIN length. When set, the pad submits as soon as the last digit is typed. */
  length?: number | null;
  /** Used only when `length` is unknown (e.g. choosing a new PIN). */
  minLength?: number;
  maxLength?: number;
  title?: string;
  subtitle?: string;
  error?: string | null;
  compact?: boolean;
  /** Resolve false to reject the attempt — the dots shake and clear themselves. */
  onSubmit: (pin: string) => Promise<boolean>;
}

/**
 * Keyboard-only PIN entry: type digits, backspace to correct. A known-length PIN submits
 * itself on the final digit; an unknown-length one waits for Enter.
 */
export function PinPad({
  length,
  minLength = 4,
  maxLength = 4,
  title = "Enter your PIN",
  subtitle,
  error,
  compact,
  onSubmit,
}: PinPadProps) {
  const fixed = typeof length === "number" && length >= minLength;
  const slots = fixed ? (length as number) : maxLength;

  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [shake, setShake] = useState(false);
  const submitting = useRef(false);

  const submit = useCallback(
    async (candidate: string) => {
      if (submitting.current) return;
      if (candidate.length < minLength) return;
      if (fixed && candidate.length !== length) return;

      submitting.current = true;
      setBusy(true);
      try {
        const accepted = await onSubmit(candidate);
        if (!accepted) {
          setPin("");
          setShake(true);
          setTimeout(() => setShake(false), 400);
        }
      } finally {
        setBusy(false);
        submitting.current = false;
      }
    },
    [fixed, length, minLength, onSubmit]
  );

  useEffect(() => {
    if (fixed && pin.length === length) submit(pin);
  }, [pin, fixed, length, submit]);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey || e.altKey || e.metaKey) return;

      if (e.key >= "0" && e.key <= "9") {
        e.preventDefault();
        if (submitting.current) return;
        setPin((c) => (c.length >= slots ? c : c + e.key));
      } else if (e.key === "Backspace") {
        e.preventDefault();
        setPin((c) => c.slice(0, -1));
      } else if (e.key === "Enter" && !fixed) {
        e.preventDefault();
        setPin((c) => {
          submit(c);
          return c;
        });
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [slots, submit, fixed]);

  return (
    <div className={`flex flex-col items-center ${compact ? "gap-3" : "gap-5"}`}>
      <div className="text-center">
        <h2 className="text-[15px] font-semibold text-zinc-100">{title}</h2>
        {subtitle && <p className="mt-1 text-[13px] text-zinc-500">{subtitle}</p>}
      </div>

      <div className={`flex gap-3 ${shake ? "animate-shake" : ""}`}>
        {Array.from({ length: slots }).map((_, i) => {
          const filled = i < pin.length;
          return (
            <span
              key={i}
              className={`h-2.5 w-2.5 rounded-full transition-all duration-150 ${
                filled
                  ? busy
                    ? "scale-110 bg-zinc-500"
                    : "scale-110 bg-accent-400"
                  : error
                  ? "bg-danger-500/40"
                  : "bg-base-600"
              }`}
            />
          );
        })}
      </div>

      <p
        className={`h-4 text-[12px] font-medium ${
          error ? "text-danger-500" : "text-zinc-600"
        }`}
      >
        {error ?? (fixed ? "" : pin.length >= minLength ? "Press Enter to continue" : "")}
      </p>
    </div>
  );
}
