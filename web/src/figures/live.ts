/** Asks the engine, which runs in a worker (client/worker.ts). The figures share one. */
import { worker as address, files } from "virtual:engine";
import type { Order } from "../client/worker";
import type { Agent, Mind, Run } from "../mind";
import type { Round } from "../rounds";

let worker: Worker | undefined;
let last = 0;
const waiting = new Map<number, [done: (replies: never[]) => void, failed: (error: Error) => void, during?: (round: Round) => void]>();

function send<T>(order: Order, during?: (round: Round) => void): Promise<T[]> {
  if (!worker) {
    worker = new Worker(address, { type: "module" });
    worker.onmessage = ({ data }: MessageEvent<{ id: number; round?: Round; replies?: never[]; why?: string }>) => {
      const asked = waiting.get(data.id);
      // Whoever asked has been told already that the engine stopped.
      if (!asked) return;
      const [done, failed, during] = asked;
      if (data.round) return during?.(data.round);
      waiting.delete(data.id);
      if (data.replies) done(data.replies);
      else failed(Error(data.why));
    };
    // The script itself did not load. Nobody who is waiting will hear anything else.
    worker.onerror = (e) => {
      for (const [, failed] of waiting.values()) failed(Error(e.message || "The engine did not start"));
      waiting.clear();
      worker = undefined;
    };
    worker.postMessage({ files });
  }
  const id = ++last;
  const reply = new Promise<T[]>((done, failed) => waiting.set(id, [done as never, failed, during]));
  worker.postMessage({ id, order });
  return reply;
}

/** One question to the rules (engine/src/api.rs). */
export const rules = async <T>(question: object) => (await send<T>({ to: "rules", questions: [question] }))[0]!;
export const allRules = <T>(questions: object[]) => send<T>({ to: "rules", questions });
/** The small agent writes on from the words it is given. */
export const run = async (...ask: Parameters<Mind["run"]>) => (await send<Run>({ to: "run", asks: [ask] }))[0]!;
export const allRuns = (asks: Parameters<Mind["run"]>[]) => send<Run>({ to: "run", asks });
/** Tries every way out of one kind (gauntlet.ts), and reports each round. */
export const allOf = (lane: string, report: (round: Round) => void) => send<never>({ to: "lane", lane }, report);
export const save = async (...ask: Parameters<Mind["save"]>) => (await send<ReturnType<Mind["save"]>>({ to: "save", asks: [ask] }))[0]!;

let words: Promise<Agent> | undefined;
/** The agent's words and what it was trained on. */
export const agent = () => (words ??= fetch(files.agent).then((r) => (r.ok ? r.json() : Promise.reject(Error(`The agent answered ${r.status}`)))));

/** Asks again whenever the question changes, and shows only the newest answer. */
export function latest<A extends unknown[], T>(ask: (...a: A) => Promise<T>, show: (reply: T, ...a: A) => unknown) {
  let turn = 0;
  return async (...a: A) => {
    const mine = ++turn;
    const reply = await ask(...a);
    if (mine === turn) await show(reply, ...a);
  };
}
