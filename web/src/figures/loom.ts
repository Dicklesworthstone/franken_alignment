/** The ideas of both essays, and the threads that run from them to what they make possible together. */
import { $, $$, embedded, onShow, reduced } from "./lib";

interface Join {
  name: string;
  says: string;
  from: string[];
}
export default function loom(root: HTMLElement) {
  const joins = embedded<Record<string, Join>>(root, "joins");
  const box = $(root, ".loom");
  const threads = $<SVGSVGElement>(root, ".threads");
  const buttons = $$<HTMLButtonElement>(root, "[data-join]");
  const ideas = $$(root, "[data-idea]");
  let now = "FS-02";
  let turn = 0;
  let touched = false;

  /** A thread from the inner edge of an idea to the near edge of a mechanism. */
  function weave() {
    const frame = box.getBoundingClientRect();
    threads.setAttribute("viewBox", `0 0 ${frame.width} ${frame.height}`);
    threads.innerHTML = buttons
      .flatMap((b) => {
        const to = b.getBoundingClientRect();
        return joins[b.dataset.join!]!.from.map((id) => {
          const from = ideas.find((i) => i.dataset.idea === id)!.getBoundingClientRect();
          const left = from.left < to.left;
          const [x, u] = left ? [from.right - frame.left, to.left - frame.left] : [from.left - frame.left, to.right - frame.left];
          const [y, v] = [from.top + from.height / 2 - frame.top, to.top + to.height / 2 - frame.top];
          const bend = (u - x) * 0.55;
          return `<path class="${left ? "a" : "b"}" data-for="${b.dataset.join}" d="M${x} ${y}C${x + bend} ${y} ${u - bend} ${v} ${u} ${v}"/>`;
        });
      })
      .join("");
    light();
  }
  function light() {
    const { name, says, from } = joins[now]!;
    for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.join === now));
    for (const i of ideas) i.classList.toggle("lit", from.includes(i.dataset.idea!));
    for (const t of $$<SVGPathElement>(threads, "path")) t.classList.toggle("lit", t.dataset.for === now);
    $(root, "[data-name]").textContent = name;
    $(root, "[data-says]").textContent = says;
  }
  for (const b of buttons)
    b.addEventListener("click", () => {
      touched = true;
      clearInterval(turn);
      now = b.dataset.join!;
      light();
    });
  // Until somebody picks one, they take turns.
  onShow(root, (on) => {
    clearInterval(turn);
    if (on && !touched && !reduced)
      turn = window.setInterval(() => {
        now = buttons[(buttons.findIndex((b) => b.dataset.join === now) + 1) % buttons.length]!.dataset.join!;
        light();
      }, 4200);
  });
  new ResizeObserver(weave).observe(box);
  weave();
}
