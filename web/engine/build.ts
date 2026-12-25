/**
 * Builds the page's two programs from the reference crates' own files, for WebAssembly.
 *
 *   rules.wasm   approvals, budgets, sealed votes, routes, evidence and the journal (src/rules.rs)
 *   mind.wasm    the decoder, its saves and the monitor that reads it (src/mind.rs)
 *
 *   bun run engine                      from HEAD
 *   bun run engine --commit <commit>    from another commit
 *   bun run engine --lay-out <folder>   only the folder that cargo builds in
 *   bun run engine --from <folder>      only the last step, once cargo has built in such a folder
 *
 * The crates' files come out of one commit, which dist/engine.json names, so an edit that somebody has not finished
 * never reaches the page. They go into a folder of their own because rch sends a crate's folder and not the
 * repository around it.
 */
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const here = import.meta.dir;
const repo = resolve(here, "../..");
const dist = join(here, "dist");
const crate = "crates/fa-reference/src";
const journal = "crates/fa-journal/src";
const triple = "wasm32-unknown-unknown";
/** The toolchain of which the build machines have the WebAssembly target. */
const toolchain = "nightly";
/** The modules that crate/lib.rs names. What they declare with `mod x;` comes along. */
const ROOTS = ["logical_core", "perimeter", "product_frontier", "reducer", "round", "strict_json", "witness"];
const PROGRAMS = ["rules", "mind"];

const option = (name: string) => {
  const at = process.argv.indexOf(name);
  return at < 0 ? undefined : (process.argv[at + 1] ?? "");
};
const run = (cmd: string[], cwd: string, env: Record<string, string> = {}) => {
  const p = Bun.spawnSync(cmd, { cwd, env: { ...process.env, ...env }, stdout: "inherit", stderr: "inherit" });
  if (p.exitCode !== 0) throw Error(`${cmd.slice(0, 3).join(" ")} exited ${p.exitCode}`);
};
const git = (...args: string[]) => {
  const p = Bun.spawnSync(["git", "-C", repo, ...args], { stderr: "inherit", maxBuffer: 256 * 1024 * 1024 });
  if (p.exitCode !== 0) throw Error(`git ${args[0]} exited ${p.exitCode}`);
  return p.stdout;
};

function layOut(folder: string, commit: string) {
  const files = new Map<string, Buffer>();
  const take = (from: string, to: string) => {
    const data = git("show", `${commit}:${from}`);
    files.set(to, data);
    return data.toString();
  };
  const follow = (name: string) => {
    const source = take(`${crate}/${name}.rs`, `fa-reference/reference/${name}.rs`);
    for (const [, child] of source.matchAll(/^\s*(?:pub(?:\([a-z]+\))? )?mod ([a-z_]+);/gm)) if (child !== "tests") follow(`${name}/${child}`);
  };
  ROOTS.forEach(follow);
  // The decoder and its monitor lie in one folder, which refers to nothing above it but the crate's root.
  const inside = `${crate}/action/consequence/activation`;
  for (const path of git("ls-tree", "-r", "--name-only", commit, "--", inside, `${inside}.rs`, journal).toString().split("\n").filter(Boolean))
    take(path, path.startsWith(journal) ? `fa-journal/src/${path.slice(journal.length + 1)}` : `fa-reference/reference/${path.slice(crate.length + 1)}`);

  const put = (path: string, data: string | Buffer) => {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), data);
  };
  for (const [path, data] of files) put(path, data);
  const member = (name: string, more = "") => `[package]\nname = "${name}"\nversion = "0.0.1"\nedition = "2024"\npublish = false\n\n[lints.rust]\nunsafe_code = "forbid"\n${more}`;
  put("fa-reference/Cargo.toml", member("fa-reference"));
  put("fa-journal/Cargo.toml", member("fa-journal", '\n[dependencies]\nfa-reference = { path = "../fa-reference" }\n'));
  cpSync(join(here, "crate/lib.rs"), join(folder, "fa-reference/src/lib.rs"));
  for (const path of ["Cargo.toml", "Cargo.lock", "src"]) cpSync(join(here, path), join(folder, path), { recursive: true });
  // The repository's own transfer rules. By rch's usual ones a folder called coverage stays behind, and one of the
  // crate's modules lives in such a folder.
  put(".rch/config.toml", readFileSync(join(repo, ".rch/config.toml")));
  put(".cargo/config.toml", `[target.${triple}]\nrustflags = ["-C", "link-arg=-zstack-size=4194304", "-C", "link-arg=--export-if-defined=main", "--remap-path-prefix=${folder}=/fa"]\n`);
  const source = {
    commit,
    date: git("log", "-1", "--format=%cs", commit).toString().trim(),
    target: triple,
    toolchain,
    files: files.size,
    lines: [...files.values()].reduce((n, data) => n + data.toString().split("\n").length - 1, 0),
  };
  put("source.json", `${JSON.stringify(source, null, 2)}\n`);
  console.log(`engine: ${source.files} files (${source.lines} lines) of ${commit.slice(0, 12)}, in ${folder}`);
}

/** Shrinks what cargo built in `folder` and keeps it in dist/, with a note of where it came from. */
function bringHome(folder: string) {
  mkdirSync(dist, { recursive: true });
  const programs = PROGRAMS.map((name) => {
    const to = join(dist, `${name}.wasm`);
    run(["wasm-opt", "-O3", "--enable-bulk-memory", "--enable-sign-ext", "--enable-nontrapping-float-to-int", "--enable-mutable-globals", "--strip-debug", "--strip-producers", join(folder, "target", triple, `release/${name}.wasm`), "-o", to], folder);
    const bytes = readFileSync(to);
    if (process.env.HOME && bytes.includes(process.env.HOME)) throw Error(`${name}.wasm names ${process.env.HOME}`);
    console.log(`engine: ${name}.wasm, ${Math.round(bytes.length / 1024)} KB, ${Math.round(Bun.gzipSync(bytes).length / 1024)} KB compressed`);
    return [name, { bytes: bytes.length, sha256: new Bun.CryptoHasher("sha256").update(bytes).digest("hex") }] as const;
  });
  writeFileSync(join(dist, "engine.json"), `${JSON.stringify({ ...JSON.parse(readFileSync(join(folder, "source.json"), "utf8")), programs: Object.fromEntries(programs) }, null, 2)}\n`);
}

const from = option("--from");
const only = option("--lay-out");
if (from !== undefined) bringHome(resolve(from));
else {
  const commit = git("rev-parse", "--verify", `${option("--commit") ?? "HEAD"}^{commit}`).toString().trim();
  if (only !== undefined && (!only || existsSync(only))) throw Error(only ? `${only} is already there` : "--lay-out needs the name of a new folder");
  const folder = only ? resolve(only) : mkdtempSync(join(tmpdir(), "fa-engine-"));
  layOut(folder, commit);
  if (only === undefined) {
    // AGENTS.md: all compilation goes to a remote worker, with no local fallback.
    run(["rch", "exec", "--", "cargo", `+${toolchain}`, "build", "--release", "--target", triple], folder, { RCH_REQUIRE_REMOTE: "1", CARGO_INCREMENTAL: "0" });
    bringHome(folder);
  }
}
