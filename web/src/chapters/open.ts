import { agent, areas, engine, invariants, lines, outside, tests, threats } from "../facts";
import { icon, type Icon } from "../icons";
import { escape, file, repo } from "../layout";
import { copy, figure, type Chapter } from "../parts";

const n = (v: number) => v.toLocaleString("en-US");
const short = (v: number) => (v >= 1e6 ? `${(v / 1e6).toFixed(2)}M` : `${Math.round(v / 1000)}k`);
/** One square for every two thousand lines. */
const SQUARE = 2000;
const quilt = `<div class="quilt" role="img" aria-label="${areas.map((a) => `${a.name}: ${n(a.lines)} lines`).join(". ")}">${areas.map((a) => `<i style="--k:${a.hue}"></i>`.repeat(Math.max(1, Math.round(a.lines / SQUARE)))).join("")}</div><ul class="quilt-key">${areas.map((a) => `<li style="--k:${a.hue}"><i></i><b>${short(a.lines)}</b><span>${a.name}</span></li>`).join("")}</ul>`;

const readers: [glyph: Icon, who: string, text: string][] = [
  ["terminal", "You run coding agents", "Let them publish, deploy and migrate without holding a single credential."],
  ["receipt", "You answer for the risk", "See which routes are covered, and why each action was allowed, for as long as you keep the file."],
  ["wave", "You study alignment", "Start from a hostile model, with the real code, the probes and the attacks in one repository."],
];
const who = `<ul class="readers reveal">${readers.map(([g, h, t]) => `<li>${icon(g)}<h4>${escape(h)}</h4><p>${escape(t)}</p></li>`).join("")}</ul>`;

const commands: [note: string, command: string][] = [
  ["Get it", `git clone ${repo}`],
  ["", "cd franken_alignment"],
  ["The compiler it is tested with", "rustup toolchain install nightly-2026-09-08"],
  ["Run the reference tests", "cargo +nightly-2026-09-08 test --locked -p fa-reference"],
  ["Run every check", "cargo +nightly-2026-09-08 run --locked -p xtask -- check"],
];
const shell = `<div class="shell reveal"><div class="shell-head"><b>Or run it yourself</b><button type="button" class="btn sm" data-copy="${escape(commands.map(([, c]) => c).join("\n"))}">Copy</button></div><pre>${commands.map(([note, c]) => `${note ? `<i># ${escape(note)}</i>\n` : ""}<b>$</b> ${escape(c)}`).join("\n")}</pre></div>`;

const faq: [q: string, a: string][] = [
  ["Is the engine on this page the real one?", `Yes. It is the project’s reference crate at commit [${engine.commit.slice(0, 8)}](${repo}/tree/${engine.commit}), ${n(engine.lines)} lines of it, compiled to WebAssembly. Nothing you type leaves your browser.`],
  ["Does it need the model’s weights?", "No. The gate works on tool calls, so any hosted model will do. With a model you run yourself, reading its state adds a second kind of evidence."],
  ["What can I run today?", `Every live figure here, as a Rust library, and a worked release that goes from an agent’s proposal through separate reviewers and a human yes to a journal. [The status file](${file("IMPLEMENTATION_STATUS.md")}) lists every run.`],
  ["What if the reviewers are fooled?", "Exact rules come first and can’t be outvoted. A fooled reviewer can’t open the gate alone, and no single model has the weight to carry a vote."],
  ["What is new here?", `The combination. Two essays put control outside the model and made its state something you can save. This project builds both as one system, with [${n(invariants.length)} rules](${file("registry/invariants.json")}) that each have a check.`],
  ["What is the license?", `MIT with a rider that grants no rights to OpenAI or Anthropic. Read [the full text](${file("LICENSE")}).`],
  ["How big is that model in the demo?", `${n(agent.weights)} weights. It was trained for this page on made-up release logs, so that it fits in a tab. The decoder and the monitor around it are the project’s own.`],
  ["How can I help?", `Break it. Send a route, a race or a wording that gets past a rule as [an issue](${repo}/issues), and it becomes a test.`],
];
const questions = `<div class="faq reveal">${faq.map(([q, a]) => `<details><summary>${escape(q)}</summary><p>${copy(a)}</p></details>`).join("")}</div>`;

export const open: Chapter = {
  id: "open",
  nav: "Open",
  label: "Out in the open",
  hue: "#8fd0ff",
  title: "A million lines, *and nothing to take on trust*.",
  thesis: "All of it is safe Rust with no outside crates, so no hijacked package can get in that way. The essays, the plan, the threat model and every rule are public.",
  facts: [
    [short(lines), "lines of Rust"],
    [n(tests), "tests written"],
    [String(outside), "outside crates"],
    [String(invariants.length), "rules that may never break"],
    [String(threats), "attacks in the threat model"],
  ],
  sections: [
    {
      id: "source",
      eyebrow: "The source",
      title: "Where *the million lines* went.",
      more: ["Browse it", repo],
      body: figure({ name: "quilt", still: true, todo: `One square for every ${n(SQUARE)} lines of Rust`, kind: "registry", source: "git grep, at HEAD", body: quilt }) + shell,
    },
    { id: "who", eyebrow: "Who it is for", title: "What *you* would do with it.", body: who },
    { id: "questions", eyebrow: "Questions", title: "Questions, *answered*.", body: questions },
  ],
};
