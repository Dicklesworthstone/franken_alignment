/** Runs the engine beside the page, so that a long question never holds up the scrolling. */
import { Program } from "../engine";
import type { Asker } from "../gauntlet";
import { Mind, type Agent } from "../mind";

export interface Files {
  rules: string;
  mind: string;
  agent: string;
  weights: string;
}
export type Order =
  | { to: "rules"; questions: object[] }
  | { to: "run"; asks: Parameters<Mind["run"]>[] }
  | { to: "save"; asks: Parameters<Mind["save"]>[] }
  /** All tries of one kind (gauntlet.ts). Every round is a letter of its own, on the way to an empty answer. */
  | { to: "lane"; lane: string };
type Letter = { files: Files } | { id: number; order: Order };

let files: Files;
let rules: Promise<Program> | undefined;
let mind: Promise<Mind> | undefined;
let agent: Promise<Agent> | undefined;
async function get(url: string) {
  const r = await fetch(url);
  if (!r.ok) throw Error(`${url} answered ${r.status}`);
  return r;
}
const know = () => (agent ??= get(files.agent).then((r) => r.json() as Promise<Agent>));
const wake = async () => {
  const [program, { config, probes }, weights] = await Promise.all([Program.load(get(files.mind)), know(), get(files.weights).then((r) => r.arrayBuffer())]);
  return new Mind(program, config, new Uint8Array(weights), probes);
};
const byRules = async <T>(questions: object[]) => (await (rules ??= Program.load(get(files.rules)))).all<T>(questions);
const byMind = async <T>(use: (m: Mind) => T) => use(await (mind ??= wake()));
/** Between two rounds, whoever else has a question gets a turn. */
const turn = () => new Promise<void>((done) => setTimeout(done));
const asker: Asker = {
  rules: async <T>(questions: object[]) => (await turn(), byRules<T>(questions)),
  runs: async (asks) => (await turn(), byMind((m) => asks.map((a) => m.run(...a)))),
};
async function answer(order: Order, id: number): Promise<unknown[]> {
  switch (order.to) {
    case "rules":
      return byRules(order.questions);
    case "run":
      return byMind((m) => order.asks.map((a) => m.run(...a)));
    case "save":
      return byMind((m) => order.asks.map((a) => m.save(...a)));
    case "lane": {
      const { lanes } = await import("../gauntlet");
      const lane = lanes.find((l) => l.id === order.lane);
      if (lane) for await (const round of lane.rounds(asker, await know())) postMessage({ id, round });
      return [];
    }
  }
}
onmessage = async ({ data }: MessageEvent<Letter>) => {
  if ("files" in data) {
    files = data.files;
    return;
  }
  try {
    postMessage({ id: data.id, replies: await answer(data.order, data.id) });
  } catch (error) {
    // What did not load is asked for again next time.
    rules = mind = agent = undefined;
    postMessage({ id: data.id, why: error instanceof Error ? error.message : String(error) });
  }
};
