/**
 * What the page says about the repository, read from the repository when the page is built. A registry
 * that changes shape, or a claim that a registry no longer supports, stops the build.
 */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Agent } from "./mind";

export const root = resolve(import.meta.dir, "../..");
const text = (path: string) => readFileSync(join(root, path), "utf8");
const json = <T>(path: string) => JSON.parse(text(path)) as T;
const must = (ok: unknown, why: string) => {
  if (!ok) throw Error(`${why} Update the page's claim.`);
};

/* ---------- The founding ideas ---------- */
interface Refs {
  invariants: string[];
  hypotheses?: string[];
  packets: string[];
}
export interface Idea extends Refs {
  id: string;
  source: "F-ALIGN" | "F-INTROSPECT";
  /** Where the essay says it. */
  locator: string;
  idea: string;
  /** What the plan adds so that the idea survives an adversary who has read it. */
  adds: string;
}
export interface Synthesis extends Refs {
  id: string;
  combines: string[];
  synthesis: string;
}
const concordance = json<{ founding_ideas: Omit<Idea, "adds">[]; syntheses: Synthesis[] }>("registry/founding_concordance.json");
/** The "Strengthening" column of docs/FOUNDING_IDEAS.md, by idea. */
const strengthening = new Map(
  text("docs/FOUNDING_IDEAS.md")
    .split("\n")
    .filter((l) => /^\| FI-[AI]\d\d \|/.test(l))
    .map((l) => l.split(/(?<!\\)\|/).map((c) => c.trim()))
    .map((c) => [c[1]!, c[4]!] as const),
);
export const ideas: Idea[] = concordance.founding_ideas.map((i) => {
  const adds = strengthening.get(i.id);
  if (!adds) throw Error(`docs/FOUNDING_IDEAS.md says nothing about ${i.id}`);
  return { ...i, adds };
});
export const syntheses = concordance.syntheses;
export const essays = { control: ideas.filter((i) => i.source === "F-ALIGN"), memory: ideas.filter((i) => i.source === "F-INTROSPECT") };
must(essays.control.length === 18 && essays.memory.length === 20 && syntheses.length === 9, "The founding ideas changed.");

/* ---------- What is claimed, and how far each claim has got ---------- */
export const invariants = json<{ invariants: { id: string; title: string; statement: string; production_status: string; reference_checks: string[] }[] }>("registry/invariants.json").invariants;
must(invariants.every((i) => i.reference_checks.length), "An invariant lost its reference check.");
must(invariants.every((i) => i.production_status === "planned"), "An invariant is enforced in production now.");

export const hypotheses = json<{ claims: { id: string; class: string; statement: string; status: string }[] }>("registry/claims.json").claims.filter((c) => c.class === "hypothesis");
must(hypotheses.every((h) => h.status === "unmeasured"), "A hypothesis has been measured.");

export interface Packet {
  id: string;
  title: string;
  status: string;
}
export const packets = json<{ packets: Packet[] }>("registry/roadmap.json").packets;
const readiness = json<{ production_release_enabled: boolean; accepted_gate_receipts: unknown[] }>("registry/release_readiness.json");
must(!readiness.production_release_enabled && !readiness.accepted_gate_receipts.length, "A release gate has been accepted.");

/** The last complete run of the quality gate that has a receipt. */
export const gateRun = (() => {
  const path = "artifacts/execution/2026-09-08-range-witness-receipt.json";
  const found = /"?passed"?\D{0,4}(\d{3,})|(\d{3,}) passed/.exec(text(path));
  if (!found) throw Error(`${path} no longer names its passed tests`);
  return { date: "8 September 2026", passed: Number(found[1] ?? found[2]) };
})();

/* ---------- The tower ---------- */
export interface Layer {
  id: string;
  name: string;
  question: string;
  objects: string[];
  verbs: string[];
}
export const layers = json<{ layers: Layer[] }>("registry/system_map.json").layers;
const vocabulary = json<{ verbs: { verb: string; class: "read" | "rehearsal" | "mutation" }[]; knowledge_variants: string[] }>("registry/vocabulary.json");
export const verbs = vocabulary.verbs;
export const knowledge = vocabulary.knowledge_variants;
must(layers.length === 9, "The tower changed.");
must(knowledge.join() === "Known,Pending,Unknown,Withheld,Stale,Absent", "The kinds of knowledge changed.");

/* ---------- The source ---------- */
/** Packages in Cargo.lock that come from somewhere else. A workspace member has no `source`. */
export const outside = [...text("Cargo.lock").matchAll(/^source = /gm)].length;
must(outside === 0, "Cargo.lock names a third-party crate.");
must(/unsafe_code = "forbid"/.test(text("Cargo.toml")), "The workspace no longer forbids unsafe.");
const git = (...args: string[]) => {
  const p = Bun.spawnSync(["git", ...args], { cwd: root, stderr: "inherit" });
  // git grep exits 1 when nothing matches, which would make every count below zero.
  if (p.exitCode !== 0) throw Error(`git ${args[0]} exited ${p.exitCode}`);
  return p.stdout.toString();
};
/** The project's Rust, without the little that this website adds. */
const RUST = [":/*.rs", ":!/web"];
/** Test functions in the committed Rust sources. It counts what is written, not what has passed. */
export const tests = git("grep", "-hE", "^\\s*#\\[test\\]", "HEAD", "--", ...RUST).trimEnd().split("\n").length;
/** Lines of Rust by what they are for. The first pattern that fits a path takes it. */
const AREAS: [name: string, hue: string, pattern: RegExp][] = [
  ["Reading its thoughts", "#7fb0ff", /\/src\/action\/consequence\/activation/],
  ["The helpers", "#b8a4ff", /\/src\/action\/consequence\/(oversight|congress)/],
  ["The gate", "#ffc861", /\/src\/action/],
  ["Evidence, votes and routes", "#72e6c0", /^crates\/fa-reference\/src/],
  ["The worked example", "#ff8272", /\/examples\/supervise_publication/],
  ["Other examples", "#ffa57c", /\/examples\//],
  ["Public tests", "#5fd6ea", /\/tests\//],
  ["Journal and tools", "#a9b8ff", /./],
];
export const areas = AREAS.map(([name, hue]) => ({ name, hue, lines: 0 }));
for (const row of git("grep", "-c", "", "HEAD", "--", ...RUST).trimEnd().split("\n")) {
  const [, path, n] = /^HEAD:(.+):(\d+)$/.exec(row)!;
  areas[AREAS.findIndex(([, , pattern]) => pattern.test(path!))]!.lines += Number(n);
}
export const lines = areas.reduce((sum, a) => sum + a.lines, 0);
export const revision = git("log", "-1", "--format=%h %cs").trim().split(" ") as [commit: string, date: string];
export const threats = text("docs/THREAT_MODEL.md").split("\n").filter((l) => l.startsWith("|")).length - 2;

/** Whether a fresh clone has the engine's programs, which the commands on the page need. */
export const cloneable = git("ls-tree", "--name-only", "origin/main", "web/engine/dist/rules.wasm").trim() !== "";
/** The engine the figures ask: which commit of the crate it is, and how much of it (engine/build.ts). */
export const engine = json<{ commit: string; date: string; files: number; lines: number }>("web/engine/dist/engine.json");
/** The small model in the figures, and how its monitor did on fresh nights (engine/model/fit.ts). */
export const agent = json<Agent>("web/engine/model/agent.json");
must(agent.results.plots > 0 && agent.results.caught === agent.results.plots && agent.results.stopped === 0, "The monitor missed a plot or stopped a calm night.");
