"use client";

import { useEffect, useRef, useState, useSyncExternalStore, type PointerEvent } from "react";

const query = "(prefers-reduced-motion: reduce)";

function subscribe(cb: () => void) {
  const m = window.matchMedia(query);
  m.addEventListener("change", cb);
  return () => m.removeEventListener("change", cb);
}

/** True when the visitor asked for less motion. Server render assumes motion is fine. */
export function useReducedMotion(): boolean {
  return useSyncExternalStore(subscribe, () => window.matchMedia(query).matches, () => false);
}

/** A number that ticks to its target. First render ticks up from 0. Returns the target at once under reduced motion. */
export function useCountUp(target: number, ms = 700): number {
  const reduced = useReducedMotion();
  const [v, setV] = useState(target);
  const from = useRef(0);
  useEffect(() => {
    if (reduced) return;
    const a = from.current;
    const t0 = performance.now();
    let raf = 0;
    const step = (now: number) => {
      const t = Math.min(1, (now - t0) / ms);
      const cur = Math.round(a + (target - a) * (1 - (1 - t) ** 3));
      from.current = cur;
      setV(cur);
      if (t < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [target, ms, reduced]);
  return reduced ? target : v;
}

/** Pointer handlers: write the pointer position as CSS variables on the element (spotlight, foil), and tilt it by `tilt` degrees. */
export function pointerMove(e: PointerEvent<HTMLElement>, tilt = 0) {
  if (e.pointerType === "touch" || window.matchMedia(query).matches) return;
  const el = e.currentTarget;
  const b = el.getBoundingClientRect();
  const x = (e.clientX - b.left) / b.width;
  const y = (e.clientY - b.top) / b.height;
  el.style.setProperty("--mx", `${Math.round(x * 100)}%`);
  el.style.setProperty("--my", `${Math.round(y * 100)}%`);
  el.style.setProperty("--fo", "1");
  if (tilt) {
    el.style.setProperty("--ry", `${((x - 0.5) * tilt * 2).toFixed(1)}deg`);
    el.style.setProperty("--rx", `${((0.5 - y) * tilt * 2).toFixed(1)}deg`);
  }
}

export function pointerLeave(e: PointerEvent<HTMLElement>) {
  for (const k of ["--mx", "--my", "--rx", "--ry", "--fo"]) e.currentTarget.style.removeProperty(k);
}
