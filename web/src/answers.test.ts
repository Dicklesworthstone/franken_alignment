/** The page puts sentences around the crate's answers. These tests stop it when an answer no longer fits its sentence. */
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import type { Answers } from "./answers";
import { bits, cases, CHANGES, CHOICES, EDITS, LEAKS, MEMBERS, MOVES, NODES, READINGS, RULES, SITES, STEPS, vote, VOTES } from "./cases";
import { recorded, root } from "./facts";
import { REASONS } from "./figures/witness";

const read = async <K extends keyof Answers>(name: K) => (await Bun.file(join(import.meta.dir, "recorded", `${name}.json`)).json()) as Answers[K];
const [gate, routes, congress, witness, frontier, aftermath, probe] = await Promise.all([read("gate"), read("routes"), read("congress"), read("witness"), read("frontier"), read("aftermath"), read("probe")]);

test("the answers are to the questions of today, from a commit of this repository", () => {
  expect(recorded.questions).toBe(Object.values(cases).reduce((n, list) => n + list.length, 0));
  expect(Bun.spawnSync(["git", "cat-file", "-e", `${recorded.commit}^{commit}`], { cwd: root }).exitCode).toBe(0);
  expect(readdirSync(join(import.meta.dir, "recorded")).sort()).toEqual(["aftermath", "congress", "frontier", "gate", "probe", "routes", "source", "witness"].map((n) => `${n}.json`));
});

describe("the gate", () => {
  test("sends what was approved, and nothing else", () => {
    gate.forEach(([first], n) => expect(first === null).toBe(n === 0));
    expect(gate).toHaveLength(1 << EDITS.length);
  });
  test("never takes an approval twice", () => {
    for (const [, second] of gate) expect(second).not.toBeNull();
  });
  test("calls a withdrawn approval stale", () => {
    expect(gate[bits(EDITS.map((e) => e === "revoked"))]![0]).toBe("Stale");
  });
});

describe("the routes", () => {
  const split = (n: number) => ({ leaks: n % (1 << LEAKS.length), sites: SITES.filter((_, i) => (n >> (i + LEAKS.length)) & 1) });
  test("are covered when neither way out can be reached past a gate", () => {
    for (const r of routes) expect(r.covers).toBe(r.sinks.every(([state]) => state !== "bypass"));
  });
  test("name a real way past", () => {
    routes.forEach((r, n) => {
      const gated = split(n).sites.map(([node]) => node);
      for (const [state, path] of r.sinks) if (state === "bypass") expect(path[0] === 0 && !path.some((node) => gated.includes(node))).toBe(true);
    });
  });
  test("come with the cheapest set of gates there is", () => {
    for (let leaks = 0; leaks < 1 << LEAKS.length; leaks++) {
      const same = routes.map((r, n) => ({ ...r, ...split(n) })).filter((r) => r.leaks === leaks);
      const cheapest = Math.min(...same.filter((r) => r.covers).map((r) => r.sites.reduce((sum, [, cost]) => sum + cost, 0)));
      for (const r of same) expect(r.cut!.cost).toBe(cheapest);
      expect(same.find((r) => r.sites.length === same[0]!.cut!.barriers.length && r.sites.every(([node]) => same[0]!.cut!.barriers.includes(node)))!.covers).toBe(true);
    }
  });
  test("start covered, and the token in the shell leads around the gate", () => {
    const start = (leak: boolean) => routes[bits([...LEAKS.map((_, i) => leak && i === 0), ...SITES.map((_, i) => i < 2)])]!;
    expect(start(false).covers).toBe(true);
    expect(start(true).covers).toBe(false);
    expect(start(true).sinks[0]![1].map((n) => NODES[n]!)).toEqual(["Agent", "Shell", "Package registry"]);
    expect(start(true).old).not.toBeNull();
  });
});

describe("the reviewers", () => {
  const cast = (n: number) => MEMBERS.map((_, i) => CHOICES[Math.floor(n / CHOICES.length ** i) % CHOICES.length]!);
  test("give three copies of one model the say of one and a half", () => {
    const { worth, permit } = congress.votes[0]!;
    expect(MEMBERS.filter(([, cohort]) => cohort === "A").reduce((sum, [id]) => sum + worth[id]!, 0)).toBe(1.5 * worth.network!);
    expect(worth.network).toBe(RULES.member_cap);
    expect(permit).toBe(35);
  });
  test("let nothing through with a missing or a switched verdict", () => {
    expect(congress.votes).toHaveLength(VOTES);
    congress.votes.forEach((v, n) => {
      const choices = cast(n);
      if (choices.some((c) => c === "silent" || c === "switch")) expect(v.state).toBe("hold");
      expect(Object.keys(v.refused)).toEqual(MEMBERS.filter((_, i) => choices[i] === "switch").map(([id]) => id));
    });
  });
  test("hold for the reasons the page has words for", () => {
    const known = [null, "MissingReveals", "ExcessHoldWeight", "InsufficientPermitWeight", "InsufficientPermitCohorts"];
    for (const v of congress.votes) expect(known).toContain(v.reason);
    for (const v of congress.votes) {
      if (v.reason === "ExcessHoldWeight") expect(v.hold).toBeGreaterThan(RULES.max_hold);
      if (v.reason === "InsufficientPermitWeight") expect(v.permit).toBeLessThan(RULES.min_permit);
    }
  });
  test("hold the release in the opening", () => {
    expect(congress.votes[vote(MEMBERS.map(([m]) => (m === "build" || m === "network" ? "hold" : "allow")))]!.state).toBe("hold");
  });
  test("don't hear the agent, or a late vote", () => {
    expect(congress.plead).not.toBeNull();
    expect(congress.late).not.toBeNull();
  });
});

describe("the evidence", () => {
  test("expires with its facts, and only with them", () => {
    witness.forEach((j, n) => {
      const on = CHANGES.filter((_, i) => (n >> i) & 1);
      expect(j.state === "valid").toBe(on.every((c) => c === "other"));
      if (j.state === "expired") expect(REASONS).toHaveProperty(j.reason!);
    });
    expect(witness[bits(CHANGES.map((c) => c === "gap"))]!.state).toBe("refused");
    expect(witness[bits(CHANGES.map((c) => c === "incident"))]!.reason).toBe("EmptyRange");
  });
  test("is never clean with a reading missing", () => {
    expect(frontier).toEqual(Array.from({ length: READINGS + 1 }, (_, i) => i === 0));
  });
});

describe("a lost reply", () => {
  const go = (...moves: (typeof MOVES)[number][]) => moves.reduce((at, m) => aftermath[at]!.moves[MOVES.indexOf(m)]![0], 0);
  const refusal = (at: number, m: (typeof MOVES)[number]) => aftermath[at]!.moves[MOVES.indexOf(m)]![1];
  test("keeps its budget until somebody finds out", () => {
    const lost = go("send", "lose");
    expect(aftermath[lost]).toMatchObject({ free: 4, held: 6, spent: 0, states: { "1": "Unknown" } });
    expect(refusal(lost, "again")).toBe("Limit");
    expect(aftermath[go("send", "lose", "no")]).toMatchObject({ free: 10, held: 0, spent: 0 });
    expect(aftermath[go("send", "lose", "yes")]).toMatchObject({ free: 4, held: 0, spent: 6 });
    expect(refusal(go("send", "lose", "no"), "again")).toBeNull();
  });
  test("isn't undone by a rewind", () => {
    const back = aftermath[go("send", "lose", "rewind")]!;
    expect(back).toMatchObject({ held: 6, states: { "1": "Unknown" } });
    expect(back.incidents).toBeGreaterThan(aftermath[go("send", "lose")]!.incidents);
  });
  test("is recorded for any six moves", () => {
    const away = [0];
    for (let i = 0, queue = [0]; i < queue.length; i++)
      for (const [to] of aftermath[queue[i]!]!.moves)
        if (away[to] === undefined) {
          away[to] = away[queue[i]!]! + 1;
          queue.push(to);
        }
    aftermath.forEach((s, at) => expect(s.moves.length === MOVES.length || away[at]! >= 6).toBe(true));
  });
  test("never sends one approval twice", () => {
    for (const at of aftermath) if (at.moves.length && at.states["1"] !== "Reserved") expect(at.moves[MOVES.indexOf("send")]![1]).not.toBeNull();
  });
});

describe("the probe", () => {
  test("is never sure and wrong", () => {
    for (const levels of probe) {
      expect(levels).toHaveLength(STEPS.length);
      const exact = levels.at(-1)!;
      expect(exact.reach).toBe(0);
      for (const l of levels) if (l.answer !== "unsure") expect<string>(l.answer).toBe(exact.answer);
    }
  });
  test("needs more detail closer to the line", () => {
    const used = probe.map((levels) => levels.findIndex((l) => l.answer !== "unsure"));
    expect(used[0]).toBe(0);
    expect(used.at(-1)).toBe(0);
    expect(Math.max(...used)).toBeGreaterThan(2);
  });
});

test("the pictures and cards that the pages show are there", () => {
  for (const name of ["art/hero.webp", "art/hero-tall.webp", "share/home.jpg", "share/ideas.jpg"]) expect(existsSync(join(import.meta.dir, "../media", name))).toBe(true);
});
