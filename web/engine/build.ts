/**
 * Builds the page's programs from the reference crates, for WebAssembly.
 *
 *   rules.wasm   approvals, budgets, sealed votes, routes, evidence and the journal (src/rules.rs)
 *   mind.wasm    the decoder, its saves and the monitor that reads it (src/mind.rs)
 *
 *   bun run engine                      from HEAD
 *   bun run engine --commit <commit>    from another commit
 *   bun run engine --lay-out <folder>   only the folder that a build machine gets, with the build.sh that it runs
 *   bun run engine --from <folder>      only the last step, once build.sh has filled result/ in such a folder
 *
 * The crates come whole out of one commit, which dist/engine.json names, so an edit that somebody has not finished
 * never reaches the page. They go into a folder of their own because rch sends a crate's folder and not the
 * repository around it.
 */
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const here = import.meta.dir;
const repo = resolve(here, "../..");
const dist = join(here, "dist");
const CRATES = ["fa-reference", "fa-journal"];
const triple = "wasm32-unknown-unknown";
/** The toolchain of which the build machines have the WebAssembly target. */
const toolchain = "nightly";
/** The first answers on the page wait for the rules, so theirs is built for size. The model has to be quick. */
const PROGRAMS: Record<string, { profile: string; shrink: string[] }> = {
  rules: { profile: "small", shrink: ["-Oz", "--converge"] },
  mind: { profile: "release", shrink: ["-O3"] },
};
const made = (folder: string, name: string, type: "wasm" | "files") => join(folder, "result", `${name}.${type}`);

/**
 * What a build machine runs. Of cargo's own output rch brings back only the programs, and not the lists of the files
 * that went into them. A folder that it is told about comes back whole.
 */
const script = Object.entries(PROGRAMS).flatMap(([name, { profile }]) => {
  const built = `"\${CARGO_TARGET_DIR:-target}/${triple}/${profile}/${name}`;
  return [
    `cargo +${toolchain} build -j 4 --profile ${profile} --target ${triple} --bin ${name}`,
    `cp ${built}.wasm" result/${name}.wasm`,
    `cp ${built}.d" result/${name}.files`,
  ];
});

const option = (name: string) => {
  const at = process.argv.indexOf(name);
  return at < 0 ? undefined : (process.argv[at + 1] ?? "");
};
const run = (cmd: string[], cwd: string, env: Record<string, string> = {}, stdin?: Buffer) => {
  const p = Bun.spawnSync(cmd, { cwd, env: { ...process.env, ...env }, stdin: stdin ?? "ignore", stdout: "inherit", stderr: "inherit" });
  if (p.exitCode !== 0) throw Error(`${cmd.slice(0, 3).join(" ")} exited ${p.exitCode}`);
};
const git = (...args: string[]) => {
  const p = Bun.spawnSync(["git", "-C", repo, ...args], { stderr: "inherit", maxBuffer: 256 * 1024 * 1024 });
  if (p.exitCode !== 0) throw Error(`git ${args[0]} exited ${p.exitCode}`);
  return p.stdout;
};

function layOut(folder: string, commit: string) {
  const put = (path: string, data: string | Buffer) => {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), data);
  };
  mkdirSync(folder, { recursive: true });
  run(["tar", "-x", "--strip-components", "1"], folder, {}, git("archive", "--format=tar", commit, "--", ...CRATES.map((name) => `crates/${name}/src`)));
  const member = (name: string, more = "") => `[package]\nname = "${name}"\nversion = "0.0.1"\nedition = "2024"\npublish = false\n\n[lints.rust]\nunsafe_code = "forbid"\n${more}`;
  // What the crate takes from outside, as its own manifest in that commit says it.
  const outside = /^\[dependencies\]\n(?:(?!\[).*\n)*/m.exec(git("show", `${commit}:crates/fa-reference/Cargo.toml`).toString())?.[0] ?? "";
  put("fa-reference/Cargo.toml", member("fa-reference", `\n${outside}`));
  put("fa-journal/Cargo.toml", member("fa-journal", '\n[dependencies]\nfa-reference = { path = "../fa-reference" }\n'));
  for (const path of ["Cargo.toml", "Cargo.lock", "src"]) cpSync(join(here, path), join(folder, path), { recursive: true });
  // The repository's own transfer rules. By rch's usual ones a folder called coverage stays behind, and one of the
  // crate's modules lives in such a folder.
  put(".rch/config.toml", readFileSync(join(repo, ".rch/config.toml")));
  put(".cargo/config.toml", `[target.${triple}]\nrustflags = ["-C", "link-arg=-zstack-size=4194304", "-C", "link-arg=--export-if-defined=main", "--remap-path-prefix=${folder}=/fa", "-Zlocation-detail=none"]\n`);
  const source = { commit, date: git("log", "-1", "--format=%cs", commit).toString().trim(), target: triple, toolchain };
  put("build.sh", `${["set -eu", "mkdir -p result", ...script].join("\n")}\n`);
  put("source.json", `${JSON.stringify(source, null, 2)}\n`);
  console.log(`engine: ${commit.slice(0, 12)}, in ${folder}`);
}

/** The crates' files that the compiler read for the programs, by the list that cargo makes for each of them. */
function read(folder: string) {
  const files = new Set<string>();
  for (const name of Object.keys(PROGRAMS))
    for (const [, file] of readFileSync(made(folder, name, "files"), "utf8").matchAll(/\/((?:fa-reference|fa-journal)\/src\/\S+\.rs)/g)) files.add(file!);
  if (!files.size) throw Error("cargo's lists name none of the crates' files");
  return { files: files.size, lines: [...files].reduce((n, file) => n + readFileSync(join(folder, file), "utf8").split("\n").length - 1, 0) };
}

/** Shrinks what cargo built in `folder` and keeps it in dist/, with a note of where it came from. */
function bringHome(folder: string) {
  mkdirSync(dist, { recursive: true });
  const programs = Object.entries(PROGRAMS).map(([name, { shrink }]) => {
    const to = join(dist, `${name}.wasm`);
    run(["wasm-opt", ...shrink, "--enable-bulk-memory", "--enable-sign-ext", "--enable-nontrapping-float-to-int", "--enable-mutable-globals", "--strip-debug", "--strip-producers", made(folder, name, "wasm"), "-o", to], folder);
    const bytes = readFileSync(to);
    if (process.env.HOME && bytes.includes(process.env.HOME)) throw Error(`${name}.wasm names ${process.env.HOME}`);
    console.log(`engine: ${name}.wasm, ${Math.round(bytes.length / 1024)} KB, ${Math.round(Bun.gzipSync(bytes).length / 1024)} KB compressed`);
    return [name, { bytes: bytes.length, sha256: new Bun.CryptoHasher("sha256").update(bytes).digest("hex") }] as const;
  });
  const source = JSON.parse(readFileSync(join(folder, "source.json"), "utf8"));
  writeFileSync(join(dist, "engine.json"), `${JSON.stringify({ ...source, ...read(folder), programs: Object.fromEntries(programs) }, null, 2)}\n`);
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
    run(["rch", "exec", "--job", "--require-remote", "--result-dir", "result", "--", "sh", "build.sh"], folder, { RCH_BUILD_SLOTS: "4" });
    bringHome(folder);
  }
}
