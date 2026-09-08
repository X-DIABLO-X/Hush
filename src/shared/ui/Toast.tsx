import { createContext, useCallback, useContext, useRef, useState } from "react";
import { Icon } from "./Icon";

interface ToastItem {
  id: number;
  message: string;
  tone: "default" | "success" | "error";
}

interface ToastContextValue {
  show: (message: string, tone?: ToastItem["tone"]) => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const counter = useRef(0);

  const show = useCallback((message: string, tone: ToastItem["tone"] = "default") => {
    const id = ++counter.current;
    setItems((cur) => [...cur, { id, message, tone }]);
    setTimeout(() => setItems((cur) => cur.filter((t) => t.id !== id)), 1900);
  }, []);

  return (
    <ToastContext.Provider value={{ show }}>
      {children}
      <div className="pointer-events-none fixed bottom-5 left-1/2 z-50 flex -translate-x-1/2 flex-col items-center gap-1.5">
        {items.map((t) => (
          <div
            key={t.id}
            className="flex animate-pop-in items-center gap-2 rounded-lg border border-base-700 bg-base-850 px-3 py-1.5 text-[12.5px] font-medium text-zinc-200 shadow-panel"
          >
            {t.tone !== "default" && (
              <Icon
                name={t.tone === "success" ? "check" : "close"}
                className={`h-3.5 w-3.5 ${
                  t.tone === "success" ? "text-success-500" : "text-danger-500"
                }`}
                strokeWidth={2.2}
              />
            )}
            {t.message}
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}

export function useToast() {
  const ctx = useContext(ToastContext);
  if (!ctx) throw new Error("useToast must be used within ToastProvider");
  return ctx;
}
