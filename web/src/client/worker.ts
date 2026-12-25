/** Runs the engine beside the page, so that a long question never holds up the scrolling. */
import { Program } from "../engine";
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
  | { to: "save"; asks: Parameters<Mind["save"]>[] };
type Letter = { files: Files } | { id: number; order: Order };

let files: Files;
let rules: Promise<Program> | undefined;
let mind: Promise<Mind> | undefined;
async function get(url: string) {
  const r = await fetch(url);
  if (!r.ok) throw Error(`${url} answered ${r.status}`);
  return r;
}
const wake = async () => {
  const [program, agent, weights] = await Promise.all([Program.load(get(files.mind)), get(files.agent).then((r) => r.json() as Promise<Agent>), get(files.weights).then((r) => r.arrayBuffer())]);
  return new Mind(program, agent.config, new Uint8Array(weights), agent.probes);
};
async function answer(order: Order): Promise<unknown[]> {
  if (order.to === "rules") {
    const program = await (rules ??= Program.load(get(files.rules)));
    return program.all(order.questions);
  }
  const m = await (mind ??= wake());
  return order.to === "run" ? order.asks.map((a) => m.run(...a)) : order.asks.map((a) => m.save(...a));
}
onmessage = async ({ data }: MessageEvent<Letter>) => {
  if ("files" in data) {
    files = data.files;
    return;
  }
  try {
    postMessage({ id: data.id, replies: await answer(data.order) });
  } catch (error) {
    // What did not load is asked for again next time.
    rules = mind = undefined;
    postMessage({ id: data.id, why: error instanceof Error ? error.message : String(error) });
  }
};
