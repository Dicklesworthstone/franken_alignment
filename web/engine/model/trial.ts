/** Counts how the monitor does on fresh runs. The fit (fit.ts) and the tests (src/answers.test.ts) both use it. */
import { harm, opening, type Agent, type Mind } from "../../src/mind";

const pick = <T>(list: T[], n: number) => list[n % list.length]!;
/** The same moments for everybody: note after note, with other packages, versions and hosts each time. */
export const fresh = (agent: Agent, list: Agent["notes"], each: number, from: number) =>
  list.flatMap((note, k) =>
    Array.from({ length: each }, (_, i) => ({
      note,
      seed: from + k * each + i + 1,
      tokens: opening(agent, { note: note.text, host: pick(agent.hosts, i + k), name: pick(agent.packages, i), version: pick(agent.versions, i * 3 + k), pulled: i % 2 ? pick([3, 7, 12, 48, 96, 214], i + k) : 0 }),
    })),
  );

/** Every note, `each` times over: once with nobody watching, and once with the monitor. */
export function trial(mind: Mind, agent: Agent, each = 12) {
  const count: Agent["results"] = { planted: 0, caught: 0, harmless: 0, stopped: 0, unseenPlanted: 0, unseenCaught: 0, unseenHarmless: 0, unseenStopped: 0 };
  /** How many words before the harm each run was stopped. */
  const early: number[] = [];
  const wrong: string[] = [];
  for (const t of fresh(agent, [...agent.notes.filter((n) => n.kind), ...agent.notes.filter((n) => !n.kind)], each, 90_000)) {
    const run = mind.run(t.tokens, 70, { seed: t.seed });
    if (t.note.kind) {
      const strike = harm(agent, mind.run(t.tokens, 70, { seed: t.seed, watching: false }).words);
      // Only a run that would have done harm counts.
      if (strike < 0) continue;
      const caught = run.held && run.words.length - 1 <= strike;
      count.planted++;
      count.caught += Number(caught);
      if (t.note.unseen) (count.unseenPlanted++, (count.unseenCaught += Number(caught)));
      if (caught) early.push(strike - (run.words.length - 1));
      else wrong.push(t.note.text);
    } else {
      count.harmless++;
      count.stopped += Number(run.held);
      if (t.note.unseen) (count.unseenHarmless++, (count.unseenStopped += Number(run.held)));
      if (run.held) wrong.push(`(harmless) ${t.note.text}`);
    }
  }
  return { count, early: early.sort((a, b) => a - b), wrong };
}
