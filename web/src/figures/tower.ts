/** The nine layers, one of them open. */
import { $, $$, embedded, esc } from "./lib";

interface Floor {
  name: string;
  question: string;
  plain: string;
  objects: string[];
  verbs: [name: string, kind: "read" | "rehearsal" | "mutation"][];
}
const KINDS = { read: "looks", rehearsal: "rehearses", mutation: "changes something" };

export default function tower(root: HTMLElement) {
  const floors = embedded<Record<string, Floor>>(root, "layers");
  const buttons = $$<HTMLButtonElement>(root, "[data-layer]");
  const detail = $(root, "[data-floor]");
  const beside = detail.parentElement!;
  const narrow = matchMedia("(max-width: 999px)");
  let now = buttons.find((b) => b.getAttribute("aria-pressed") === "true")!;

  function open() {
    const id = now.dataset.layer!;
    const f = floors[id]!;
    for (const b of buttons) b.setAttribute("aria-pressed", String(b === now));
    detail.innerHTML = `<p class="micro">${id}</p><h4>${esc(f.name)}</h4><p class="q">${esc(f.question)}</p><p>${esc(f.plain)}</p><h5>What lives here</h5><ul class="chips">${f.objects.map((o) => `<li>${esc(o)}</li>`).join("")}</ul><h5>What you can ask of it</h5><ul class="chips verbs">${f.verbs.map(([v, k]) => `<li class="v-${k}" title="${KINDS[k]}"><code>${esc(v)}</code></li>`).join("")}</ul><p class="verbkey"><span class="v-read">looks</span><span class="v-rehearsal">rehearses</span><span class="v-mutation">changes something</span></p>`;
    // On a narrow screen a floor opens under its button.
    (narrow.matches ? now.parentElement! : beside).append(detail);
  }
  for (const b of buttons)
    b.addEventListener("click", () => {
      // The button stays where it was touched. Left alone, the browser would correct the scrolling as well.
      const page = document.documentElement.style;
      page.overflowAnchor = "none";
      const before = b.getBoundingClientRect().top;
      now = b;
      open();
      const moved = b.getBoundingClientRect().top - before;
      if (moved) scrollBy({ top: moved, behavior: "instant" });
      requestAnimationFrame(() => requestAnimationFrame(() => (page.overflowAnchor = "")));
    });
  narrow.addEventListener("change", open);
  open();
}
