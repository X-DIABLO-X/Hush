import { useEffect, useRef } from "react";
import { api } from "./api";

/**
 * Keeps the popup window exactly as tall as its content, so a two-result search doesn't leave
 * a half-empty panel. Attach the returned ref to the outermost auto-height element.
 */
export function useAutoHeight(label: string) {
  const ref = useRef<HTMLDivElement>(null);
  const lastSent = useRef(-1);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;

    const apply = () => {
      const height = Math.ceil(el.getBoundingClientRect().height);
      if (height <= 0 || height === lastSent.current) return;
      lastSent.current = height;
      api.setWindowHeight(label, height).catch(() => {});
    };

    apply();
    const observer = new ResizeObserver(apply);
    observer.observe(el);
    return () => observer.disconnect();
  }, [label]);

  return ref;
}
