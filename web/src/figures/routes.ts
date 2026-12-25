/** The map of routes from the agent to the outside, and the gates on it. */
import type { Routes } from "../answers";
import { bits, LEAKS, NODES, ROUTES, SITES } from "../cases";
import answers from "../recorded/routes.json";
import { $, $$, listed, switches, tell } from "./lib";

const routes = answers as Routes[];
const SINKS = ["the package registry", "the open internet"];
const small = (name: string) => name.toLowerCase();

export default function map(root: HTMLElement) {
  const leaks = $$(root, "[data-leak]");
  const sites = $$(root, "[data-site]");
  const cheapest = $<HTMLButtonElement>(root, "[data-cheapest]");
  const show = (on: boolean[]) => {
    const open = on.slice(0, LEAKS.length);
    const gated = SITES.filter((_, i) => on[LEAKS.length + i]).map(([node]) => node);
    const now = routes[bits(on)]!;
    const past = now.sinks.flatMap(([state, path], i) => (state === "bypass" ? [{ path, sink: SINKS[i]! }] : []));
    const loose = new Set(past.flatMap(({ path }) => path.slice(1).map((to, i) => `${path[i]}-${to}`)));
    const ways = [...ROUTES, ...LEAKS.filter((_, i) => open[i])].map(([a, b]) => `${a}-${b}`);
    for (const way of $$<SVGElement>(root, "[data-way]")) {
      way.classList.toggle("open", ways.includes(way.dataset.way!));
      way.classList.toggle("loose", loose.has(way.dataset.way!));
    }
    for (const place of $$<SVGElement>(root, "[data-place]")) {
      const node = Number(place.dataset.place);
      place.classList.toggle("gated", gated.includes(node));
      place.classList.toggle("reached", past.some(({ path }) => path.at(-1) === node));
    }
    cheapest.disabled = !now.cut || (now.cut.barriers.length === gated.length && now.cut.barriers.every((b) => gated.includes(b)));
    const cost = SITES.filter(([node]) => gated.includes(node)).reduce((sum, [, c]) => sum + c, 0);
    if (past.length) {
      const [first] = past;
      // A place for a gate is only a stop on the way while no gate stands there.
      const through = first!.path.slice(1, -1).map((i) => small(NODES[i]!).replace(/^(?=.* gate$)/, "switched-off "));
      tell(root, {
        kind: "bad",
        word: "Not covered",
        text: `The agent gets to ${listed(past.map((p) => p.sink))} without passing a gate, for instance through the ${listed(through)}.${now.old ? " The certificate from before the change is refused too." : ""}`,
      });
    } else {
      const spare = now.cut && cost > now.cut.cost ? ` The same cover is possible for ${now.cut.cost}.` : "";
      tell(root, { kind: "ok", word: "Covered", text: `Every route to the outside passes a gate, at ${cost} reviews a day.${spare}` });
    }
  };
  const all = switches([...leaks, ...sites], show);
  cheapest.addEventListener("click", () => {
    const on = all.read();
    const cut = routes[bits(on)]!.cut;
    if (cut) all.set([...on.slice(0, LEAKS.length), ...SITES.map(([node]) => cut.barriers.includes(node))]);
  });
  // The map can be used too: a click on a place where a gate can stand puts one there or takes it away.
  for (const place of $$<SVGElement>(root, ".place.site"))
    place.addEventListener("click", () => sites[SITES.findIndex(([node]) => node === Number(place.dataset.place))]!.click());
  all.set([false, false, false, true, true, false, false, false]);
}
