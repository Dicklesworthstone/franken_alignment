/** The map of routes from the agent to the outside, and the gates on it. Routes can be drawn, and traffic changed. */
import type { Routes } from "../answers";
import { LEAKS, NODES, ROUTES, routes, SITES, type Edge } from "../cases";
import { $, $$, listed, seg, tell } from "./lib";
import { latest, rules } from "./live";

const OUTSIDE = [7, 8];
/** The gates that stand there to begin with. */
const USUAL = [5, 6];
const small = (node: number) => NODES[node]!.toLowerCase();
const key = ([a, b]: Edge) => `${a}-${b}`;
const TRAFFIC = [1, 2, 3, 5, 8, 12, 20, 40, 80, 150];

export default function map(root: HTMLElement) {
  const leaks = $$(root, "[data-leak]");
  const sites = $$(root, "[data-site]");
  const maps = $$<SVGSVGElement>(root, ".map");
  const cheapest = $<HTMLButtonElement>(root, "[data-cheapest]");
  const reset = $<HTMLButtonElement>(root, "[data-reset]");
  // It opens on a leak, because a map without one has nothing to show.
  let extra: Edge[] = [LEAKS[0]!];
  let gated = USUAL;
  let traffic = SITES.map(([, t]) => t);
  let mode = "gate";
  /** Where a route being drawn starts. */
  let from = -1;
  let plan: number[] | undefined;

  const show = latest(
    () => rules<Routes>(routes(extra, gated, traffic)),
    (now) => {
      const past = now.sinks.filter((s) => s.state === "bypass");
      const loose = new Set(past.flatMap(({ path }) => path.slice(1).map((to, i) => `${path[i]}-${to}`)));
      for (const svg of maps) {
        for (const way of $$<SVGElement>(svg, "[data-way]")) way.classList.toggle("loose", loose.has(way.dataset.way!));
        for (const place of $$<SVGElement>(svg, "[data-place]")) place.classList.toggle("reached", past.some((s) => s.sink === Number(place.dataset.place)));
      }
      const cut = now.cut as { barriers?: number[]; cost?: number };
      plan = cut.barriers;
      cheapest.disabled = !plan || (plan.length === gated.length && plan.every((b) => gated.includes(b)));
      const cost = SITES.reduce((sum, [node], i) => sum + (gated.includes(node) ? traffic[i]! : 0), 0);
      const n = { open: past.length, cost, best: cut.cost ?? "none" };
      for (const [name, value] of Object.entries(n)) $(root, `[data-n="${name}"]`).textContent = String(value);
      $(root, "[data-open]").textContent = past.length === 1 ? "way out open" : "ways out open";
      if (past.length)
        tell(root, {
          kind: "bad",
          word: "Way out",
          code: past[0]!.path.map(small).join(" → "),
          text: plan ? `The agent reaches ${listed(past.map((s) => `the ${small(s.sink)}`))} without passing a gate.` : "This route misses every place where a gate can stand. No set of gates closes it, and the answer says so.",
        });
      else tell(root, { kind: "ok", word: "Covered", text: `Every route passes a gate, at ${cost} reviews a day. ${cost > (cut.cost ?? cost) ? `The same cover is possible for ${cut.cost}.` : "Nothing cheaper covers them all."}` });
    },
  );

  const spot = (svg: SVGSVGElement, node: number) => {
    const place = $<SVGGElement>(svg, `[data-place="${node}"]`);
    return [Number(place.dataset.x), Number(place.dataset.y)] as const;
  };
  /** A route somebody drew, bent a little so that it doesn't hide behind a straight one. */
  function own(svg: SVGSVGElement, [a, b]: Edge) {
    const [[x, y], [u, v]] = [spot(svg, a), spot(svg, b)];
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("class", "way own open");
    path.dataset.way = `${a}-${b}`;
    path.setAttribute("d", `M${x} ${y}Q${(x + u) / 2 - (v - y) * 0.16} ${(y + v) / 2 + (u - x) * 0.16} ${u} ${v}`);
    return path;
  }
  function draw() {
    const has = (e: Edge) => extra.some((x) => key(x) === key(e));
    leaks.forEach((b, i) => b.setAttribute("aria-pressed", String(has(LEAKS[i]!))));
    sites.forEach((b, i) => {
      b.setAttribute("aria-pressed", String(gated.includes(SITES[i]![0])));
      $(root, `[data-traffic="${i}"]`).textContent = String(traffic[i]);
    });
    const drawn = extra.filter((e) => !LEAKS.some((l) => key(l) === key(e)));
    for (const svg of maps) {
      $<SVGGElement>(svg, "[data-own]").replaceChildren(...drawn.map((e) => own(svg, e)));
      for (const way of $$<SVGElement>(svg, ".way.leak")) way.classList.toggle("open", extra.some((e) => key(e) === way.dataset.way));
      for (const place of $$<SVGElement>(svg, "[data-place]")) {
        const node = Number(place.dataset.place);
        place.classList.toggle("gated", gated.includes(node));
        place.classList.toggle("start", node === from);
      }
    }
    root.dataset.mode = mode;
    return show();
  }
  const flip = (edge: Edge) => {
    const at = extra.findIndex((e) => key(e) === key(edge));
    extra = at < 0 ? [...extra, edge] : extra.filter((_, i) => i !== at);
  };
  const gate = (node: number) => {
    gated = gated.includes(node) ? gated.filter((g) => g !== node) : [...gated, node].sort((a, b) => a - b);
  };
  function touch(node: number) {
    if (mode === "gate") {
      if (!SITES.some(([site]) => site === node)) return;
      gate(node);
    } else if (from < 0) {
      // Nothing out there sends anything on.
      if (OUTSIDE.includes(node)) return;
      from = node;
    } else {
      const edge: Edge = [from, node];
      if (node !== from && node !== 0 && !ROUTES.some((e) => key(e) === key(edge))) flip(edge);
      from = -1;
    }
    draw();
  }

  const on = (list: HTMLElement[], act: (i: number) => void) =>
    list.forEach((b, i) =>
      b.addEventListener("click", () => {
        act(i);
        draw();
      }),
    );
  on(leaks, (i) => flip(LEAKS[i]!));
  on(sites, (i) => gate(SITES[i]![0]));
  for (const [selector, step] of [
    ["[data-less]", -1],
    ["[data-more]", 1],
  ] as const)
    on($$(root, selector), (i) => {
      const at = Math.max(0, Math.min(TRAFFIC.length - 1, TRAFFIC.indexOf(traffic[i]!) + step));
      traffic = traffic.map((t, k) => (k === i ? TRAFFIC[at]! : t));
    });
  on([cheapest], () => {
    if (plan) gated = [...plan];
  });
  on([reset], () => {
    extra = [];
    gated = USUAL;
    traffic = SITES.map(([, t]) => t);
    from = -1;
  });
  for (const place of $$<SVGElement>(root, "[data-place]")) place.addEventListener("click", () => touch(Number(place.dataset.place)));
  seg(root, "mode", (v) => {
    mode = v;
    from = -1;
    draw();
  });
  return draw();
}
