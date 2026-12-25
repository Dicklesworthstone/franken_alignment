/** Small shared pieces for the figures: controls, a frame loop that sleeps off screen, and the palette. */
export const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const $ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T => {
  const el = root.querySelector<T>(selector);
  if (!el) throw Error("Missing " + selector);
  return el;
};
export const $$ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T[] => [
  ...root.querySelectorAll<T>(selector),
];
export const fmt = (v: number) => v.toLocaleString("en-US");
export const sleep = (ms: number) => new Promise((r) => setTimeout(r, reduced ? 0 : ms));
export const esc = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

/** Reads data a figure's markup carries (parts.ts `embed`). */
export function embedded<T>(root: ParentNode, name: string): T {
  return JSON.parse($(root, `script[data-embed="${name}"]`).textContent!) as T;
}

/** Runs only the newest call: an answer that arrives after a later question is dropped. */
export function latest() {
  let turn = 0;
  return async <T>(work: Promise<T>, then: (value: T) => void) => {
    const mine = ++turn;
    const value = await work;
    if (mine === turn) then(value);
  };
}

/** Calls back when `el` comes on screen or leaves it, or the page is hidden. */
export function onShow(el: Element, change: (shown: boolean) => void) {
  let inside = false;
  let last = false;
  const tell = () => {
    const now = inside && !document.hidden;
    if (now !== last) change((last = now));
  };
  new IntersectionObserver(([e]) => {
    inside = e!.isIntersecting;
    tell();
  }).observe(el);
  document.addEventListener("visibilitychange", tell);
}

/** Keeps a canvas at its displayed size, and calls back after every change. */
export function fit(canvas: HTMLCanvasElement, onSize: (ratio: number) => void) {
  const apply = () => {
    const ratio = Math.min(2, devicePixelRatio || 1);
    canvas.width = Math.round(canvas.clientWidth * ratio);
    canvas.height = Math.round(canvas.clientHeight * ratio);
    onSize(ratio);
  };
  new ResizeObserver(apply).observe(canvas);
  apply();
}

/** Binds a range control: keeps its fill and its readout in step with its value. */
export function range(root: ParentNode, name: string, shown: (v: number) => string, onInput: (v: number) => void) {
  const label = $(root, `[data-range="${name}"]`);
  const input = $<HTMLInputElement>(label, "input");
  const paint = () => {
    const lo = Number(input.min);
    const v = Number(input.value);
    input.style.setProperty("--p", `${((v - lo) / (Number(input.max) - lo)) * 100}%`);
    $(label, "output").textContent = shown(v);
    input.setAttribute("aria-valuetext", shown(v));
  };
  input.addEventListener("input", () => {
    paint();
    onInput(Number(input.value));
  });
  paint();
  return Number(input.value);
}

/** Binds a row of buttons of which one is chosen. */
export function seg(root: ParentNode, name: string, onPick: (v: string) => void) {
  const group = $(root, `[data-seg="${name}"]`);
  const buttons = $$<HTMLButtonElement>(group, "button");
  const state = {
    value: buttons.find((b) => b.getAttribute("aria-pressed") === "true")!.dataset.v!,
    set(v: string) {
      state.value = v;
      for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.v === v));
    },
  };
  group.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLButtonElement>("button");
    if (!button) return;
    state.set(button.dataset.v!);
    onPick(state.value);
  });
  return state;
}
