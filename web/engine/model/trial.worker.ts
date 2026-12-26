/** One share of the trial, on a thread of its own. The tests start several at once, because the whole takes over a minute. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Program } from "../../src/engine";
import { agent, root } from "../../src/facts";
import { Mind } from "../../src/mind";
import { trial } from "./trial";

const file = (path: string) => readFileSync(join(root, "web/engine", path));
onmessage = async ({ data: [part, parts] }: MessageEvent<[number, number]>) => {
  const mind = new Mind(await Program.load(file("dist/mind.wasm")), agent.config, new Uint8Array(file("model/agent.safetensors")), agent.probes);
  postMessage(trial(mind, agent, 12, part, parts));
};
