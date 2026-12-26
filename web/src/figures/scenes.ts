/** The scenarios, one at a time. A row that the engine decides is asked about when somebody can see it. */
import { asks, type Ask, type Engine } from "../story";
import { $, $$ } from "./lib";
import { agent as wake, rules, run, save } from "./live";

const engine: Engine = { rules, run, save };

export default async function scenes(root: HTMLElement) {
  const tabs = $$<HTMLButtonElement>(root, "[data-scene]");
  const panels = $$(root, ".scene");
  const start = $(root, ".tabs");
  function show(id: string) {
    for (const t of tabs) t.setAttribute("aria-pressed", String(t.dataset.scene === id));
    for (const p of panels) p.classList.toggle("on", p.id === id);
  }
  /** The address names the scenario that is shown, so it can be passed on, and a link to another one always changes it. */
  function pick(id: string) {
    show(id);
    history.replaceState(null, "", `#${id}`);
  }
  for (const t of tabs) t.addEventListener("click", () => pick(t.dataset.scene!));
  // The button at the end of a scenario leads to the start of the next one.
  for (const b of $$<HTMLButtonElement>(root, "[data-next]"))
    b.addEventListener("click", () => {
      pick(b.dataset.next!);
      $(root, `[data-scene="${b.dataset.next}"]`).focus({ preventScroll: true });
      start.scrollIntoView({ block: "start" });
    });
  function linked(jump: boolean) {
    if (!panels.some((p) => `#${p.id}` === location.hash)) return;
    show(location.hash.slice(1));
    if (jump) start.scrollIntoView({ block: "start", behavior: "instant" });
  }
  addEventListener("hashchange", () => linked(true));
  // Somebody who loads the page again, or comes back to it, is put where they were by the browser.
  linked((performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined)?.type === "navigate");

  const agent = await wake();
  async function ask(reply: HTMLElement) {
    const began = performance.now();
    const code = await asks[reply.dataset.ask as Ask](engine, agent);
    const took = performance.now() - began;
    // The words around it were written for this answer. With another one, only the answer is shown.
    const usual = code === reply.dataset.code;
    $(reply, "code").textContent = code;
    if (!usual) $(reply, "b").textContent = "It says";
    $(reply, "small").textContent = `answered just now, in ${took < 10 ? took.toFixed(1) : Math.round(took)} ms`;
    reply.dataset.done = String(usual);
  }
  const near = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      near.unobserve(e.target);
      // Without an answer the row still says what the answer is, and doesn't claim that it was asked for just now.
      ask(e.target as HTMLElement).catch((error) => console.error("The engine did not answer", error));
    }
  });
  for (const r of $$(root, "[data-ask]")) near.observe(r);
}
