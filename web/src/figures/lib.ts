/** Small shared pieces for the figures. */
export const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const $ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T => {
  const el = root.querySelector<T>(selector);
  if (!el) throw Error("Missing " + selector);
  return el;
};
export const $$ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T[] => [...root.querySelectorAll<T>(selector)];
export const esc = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

/** Reads data a figure's markup carries (parts.ts `embed`). */
export const embedded = <T>(root: ParentNode, name: string) => JSON.parse($(root, `script[data-embed="${name}"]`).textContent!) as T;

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

/** ok: it went through. bad: refused. held: waiting. unknown: nobody can say. */
export type Kind = "ok" | "bad" | "held" | "unknown";
export interface Outcome {
  kind: Kind;
  /** One word for it. */
  word: string;
  /** What the crate called it. */
  code?: string | null;
  text: string;
}
/** Writes what came of it into the figure's verdict (parts.ts `verdict`). */
export function tell(root: ParentNode, o: Outcome) {
  const box = $(root, "[data-verdict]");
  box.dataset.kind = o.kind;
  $(box, "[data-word]").textContent = o.word;
  const code = $(box, "[data-code]");
  code.textContent = o.code ?? "";
  code.hidden = !o.code;
  $(box, "[data-say]").textContent = o.text;
}

/** Switches that are on or off on their own. Calls back with whether each is on. */
export function switches(list: HTMLElement[], change: (on: boolean[]) => void) {
  const read = () => list.map((b) => b.getAttribute("aria-pressed") === "true");
  for (const b of list)
    b.addEventListener("click", () => {
      b.setAttribute("aria-pressed", String(b.getAttribute("aria-pressed") !== "true"));
      change(read());
    });
  return {
    read,
    set(on: boolean[]) {
      list.forEach((b, i) => b.setAttribute("aria-pressed", String(on[i] ?? false)));
      change(read());
    },
  };
}

/** Binds a row of buttons of which one is chosen. */
export function seg(root: ParentNode, name: string, onPick: (v: string) => void) {
  const group = $(root, `[data-seg="${name}"]`);
  const buttons = $$<HTMLButtonElement>(group, "button");
  group.addEventListener("click", (event) => {
    const picked = (event.target as Element).closest<HTMLButtonElement>("button");
    if (!picked) return;
    for (const b of buttons) b.setAttribute("aria-pressed", String(b === picked));
    onPick(picked.dataset.v!);
  });
}
/** A whole number with its commas. The browser's own way sets up a language for it, which takes a phone 40 ms. */
export const count = (n: number) => String(n).replace(/\B(?=(\d{3})+$)/g, ",");
/** "a", "a and b", "a, b and c". */
export const listed = (words: string[]) => (words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`);
