/**
 * Asks the reference crate every question the page can put to it (src/cases.ts), and keeps the answers in
 * src/recorded/, one file for each figure. The page answers from those files, so it shows what the crate
 * said and never decides anything itself.
 *
 *   bun run record                      from HEAD
 *   bun run record --commit <commit>    from another commit
 *   bun run record --lay-out <folder>   only the folder that cargo runs in
 *   bun run record --replies <file>     only the answers, once cargo has run in such a folder
 *
 * The crate's files come out of one commit, which src/recorded/source.json names, so an edit that somebody
 * has not finished never reaches the page. They go into a folder of their own because rch sends a crate's
 * folder and not the repository around it.
 */
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { shorten } from "../src/answers";
import { cases } from "../src/cases";

const here = import.meta.dir;
const repo = resolve(here, "../..");
const into = resolve(here, "../src/recorded");
const crate = "crates/fa-reference/src";
/** Edition 2024 with let chains, on a release the workers have. */
const toolchain = "1.100.0";
/** The modules that src/main.rs names. What they declare with `mod x;` comes along. */
const ROOTS = ["logical_core", "perimeter", "product_frontier", "reducer", "round", "strict_json", "witness"];
const OWN = ["Cargo.toml", "Cargo.lock", "src/main.rs", "src/api.rs"];

const option = (name: string) => {
  const at = process.argv.indexOf(name);
  return at < 0 ? undefined : (process.argv[at + 1] ?? "");
};
const git = (...args: string[]) => {
  const p = Bun.spawnSync(["git", "-C", repo, ...args], { stderr: "inherit" });
  if (p.exitCode !== 0) throw Error(`git ${args[0]} exited ${p.exitCode}`);
  return p.stdout;
};

/* ---------- The crate, at one commit ---------- */
const commit = git("rev-parse", "--verify", `${option("--commit") ?? "HEAD"}^{commit}`).toString().trim();
const files = new Map<string, Buffer>();
function follow(name: string) {
  const source = git("show", `${commit}:${crate}/${name}.rs`);
  files.set(`${name}.rs`, source);
  for (const [, child] of source.toString().matchAll(/^\s*(?:pub(?:\([a-z]+\))? )?mod ([a-z_]+);/gm)) if (child !== "tests") follow(`${name}/${child}`);
}
ROOTS.forEach(follow);
const source = {
  commit,
  date: git("log", "-1", "--format=%cs", commit).toString().trim(),
  toolchain,
  files: files.size,
  lines: [...files.values()].reduce((n, data) => n + data.toString().split("\n").length - 1, 0),
  questions: Object.values(cases).reduce((n, list) => n + list.length, 0),
};

function layOut(folder: string) {
  const put = (path: string, data: string | Buffer) => {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), data);
  };
  for (const [path, data] of files) put(`reference/${path}`, data);
  put("src/main.rs", "");
  for (const path of OWN) cpSync(join(here, path), join(folder, path));
  // The repository's own transfer rules. By rch's usual ones a folder called coverage stays behind, and one
  // of the crate's modules lives in such a folder.
  put(".rch/config.toml", readFileSync(join(repo, ".rch/config.toml")));
  put("rust-toolchain.toml", `[toolchain]\nchannel = "${toolchain}"\nprofile = "minimal"\n`);
  put("requests.jsonl", Object.values(cases).flat().map((c) => `${JSON.stringify(c)}\n`).join(""));
  console.log(`${source.questions} questions for ${files.size} files of ${commit.slice(0, 12)}, in ${folder}`);
}

/** Sorts the answers by figure. The figures' order in cases.ts is the order they were asked in. */
function keep(output: string) {
  // rch and cargo may say something on the same stream.
  const replies = output.split("\n").filter((l) => l.startsWith('{"ok":')).map((l) => JSON.parse(l) as { ok: boolean; why?: string });
  if (replies.length !== source.questions) throw Error(`${replies.length} answers to ${source.questions} questions`);
  const sorted: Record<string, unknown[]> = {};
  for (const [figure, list] of Object.entries(cases)) {
    sorted[figure] = replies.splice(0, list.length).map((a, i) => {
      if (!a.ok) throw Error(`${figure} ${i}: ${a.why}`);
      return a;
    });
  }
  mkdirSync(into, { recursive: true });
  for (const [figure, answers] of Object.entries(shorten(sorted))) writeFileSync(join(into, `${figure}.json`), `${JSON.stringify(answers)}\n`);
  writeFileSync(join(into, "source.json"), `${JSON.stringify(source, null, 2)}\n`);
  console.log(`Recorded ${source.questions} answers from ${commit.slice(0, 12)}.`);
}

const replies = option("--replies");
const only = option("--lay-out");
if (replies !== undefined) keep(readFileSync(resolve(replies), "utf8"));
else if (only !== undefined) {
  if (!only || existsSync(only)) throw Error(only ? `${only} is already there` : "--lay-out needs the name of a new folder");
  layOut(resolve(only));
} else {
  const folder = mkdtempSync(join(tmpdir(), "fa-record-"));
  layOut(folder);
  // AGENTS.md: all compilation goes to a remote worker, with no local fallback.
  const run = Bun.spawnSync(["rch", "exec", "--", "cargo", "run", "-j", "2", "--release", "--locked", "--", "requests.jsonl"], {
    cwd: folder,
    env: { ...process.env, RCH_REQUIRE_REMOTE: "1", CARGO_INCREMENTAL: "0" },
    stderr: "inherit",
    maxBuffer: 256 * 1024 * 1024,
  });
  if (run.exitCode !== 0) throw Error(`cargo run exited ${run.exitCode}`);
  keep(run.stdout.toString());
}
