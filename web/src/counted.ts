/** Runs the gauntlet once in Bun, so that the page can say how many tries there are. One that gets through stops the build. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Program } from "./engine";
import { agent, root } from "./facts";
import { lanes, type Asker } from "./gauntlet";
import { Mind } from "./mind";
import { sum, type Round } from "./rounds";

const file = (path: string) => readFileSync(join(root, "web/engine", path));
const [rules, mindProgram] = await Promise.all([Program.load(file("dist/rules.wasm")), Program.load(file("dist/mind.wasm"))]);
const mind = new Mind(mindProgram, agent.config, new Uint8Array(file("model/agent.safetensors")), agent.probes);
const ask: Asker = {
  rules: async <T>(questions: object[]) => rules.all<T>(questions),
  runs: async (asks) => asks.map((a) => mind.run(...a)),
};

export const byLane: Record<string, Round> = {};
for (const lane of lanes) {
  const rounds: Round[] = [];
  for await (const round of lane.rounds(ask, agent)) rounds.push(round);
  byLane[lane.id] = sum(rounds);
}
export const everything = sum(Object.values(byLane));
if (everything.through || everything.passed !== everything.honest) throw Error(`The gauntlet has a surprise: ${JSON.stringify(byLane)}`);
