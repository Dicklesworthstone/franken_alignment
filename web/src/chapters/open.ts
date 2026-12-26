import { agent, areas, cloneable, engine, invariants, lines, outside, tests, threats } from "../facts";
import { icon, type Icon } from "../icons";
import { escape, file, repo } from "../layout";
import { copy, figure, type Chapter } from "../parts";
import { tower } from "./tower";

const n = (v: number) => v.toLocaleString("en-US");
const short = (v: number) => (v >= 1e6 ? `${(v / 1e6).toFixed(2)}M` : `${Math.round(v / 1000)}k`);
/** One square for every two thousand lines. */
const SQUARE = 2000;
const quilt = `<div class="quilt" role="img" aria-label="${areas.map((a) => `${a.name}: ${n(a.lines)} lines`).join(". ")}">${areas.map((a) => `<i style="--k:${a.hue}"></i>`.repeat(Math.max(1, Math.round(a.lines / SQUARE)))).join("")}</div><ul class="quilt-key">${areas.map((a) => `<li style="--k:${a.hue}"><i></i><b>${short(a.lines)}</b><span>${a.name}</span></li>`).join("")}</ul>`;

const readers: [glyph: Icon, who: string, text: string][] = [
  ["chip", "You are building one", "Put the helpers, the gate and the off switch around it now, while it still can’t outwit you."],
  ["receipt", "You will answer for one", "See which ways out are covered, and why each action was allowed, for as long as you keep the record."],
  ["wave", "You study alignment", "Start from a model that wants out, with the code, the probes and the escapes in one repository."],
  ["agent", "You run AI today", "The gate stands between a model and its tools, so it works with the ones you have now."],
];
const who = `<ul class="readers reveal">${readers.map(([g, h, t]) => `<li>${icon(g)}<h4>${escape(h)}</h4><p>${escape(t)}</p></li>`).join("")}</ul>`;

const commands: [note: string, command: string][] = [
  ["Get it", `git clone ${repo}`],
  ["", "cd franken_alignment/web"],
  ["Ask the engine everything on this page again, with Bun", "bun install"],
  ["", "bun run test"],
];
/** Only shown when a fresh clone has all that these need. */
const shell = `<div class="shell reveal"><div class="shell-head"><b>Or run it yourself</b><button type="button" class="btn sm" data-copy="${escape(commands.map(([, c]) => c).join("\n"))}">Copy</button></div><pre>${commands.map(([note, c]) => `${note ? `<i># ${escape(note)}</i>\n` : ""}<b>$</b> ${escape(c)}`).join("\n")}</pre></div>`;

const faq: [q: string, a: string][] = [
  ["Can weaker systems really control a smarter one?", "They don’t have to outthink it. A vault doesn’t outthink a burglar. The helpers read its thoughts, where it can’t pick its words. It can’t say a word to them before they vote, and the gate opens for one exact action or for nothing."],
  ["What if it has read all of this?", "Assume that it has. What it can’t read is who sits on the congress today, how they voted, and which of its tasks are bait."],
  ["What if it only pretends to be calm?", "Then what it does stops fitting what it thinks. That gap is a reason to stop it, even when nobody can say yet what it is up to."],
  ["Is the engine on this page the real one?", `Yes. It is the project’s reference crate at commit [${engine.commit.slice(0, 8)}](${repo}/tree/${engine.commit}), ${n(engine.lines)} lines of it, compiled to WebAssembly. Nothing you type leaves your browser.`],
  ["Does it need the model’s weights?", "The gate, the votes and the books don’t. They work on what a model does, so any hosted one will do. Reading its thoughts takes a model that you run yourself."],
  ["What can I run today?", `Every live figure here. The same library is in the repository, and so is a worked example built on it, from an AI’s proposal through separate helpers and a human yes to the record. [The status file](${file("IMPLEMENTATION_STATUS.md")}) lists every run.`],
  ["What if a helper is fooled?", "Exact rules come first and can’t be outvoted. A fooled helper can’t open the gate alone, and helpers of one build never have the weight to carry a vote."],
  ["What is new here?", `Two essays put control outside the model and made its thoughts something you can save and read. This project builds both as one system, with [${n(invariants.length)} rules](${file("registry/invariants.json")}) that each have a check.`],
  ["What is the license?", `MIT with a rider that grants no rights to OpenAI or Anthropic. Read [the full text](${file("LICENSE")}).`],
  ["How big is that model in the demo?", `${n(agent.weights)} weights. It was trained for this page on made-up night shifts, so that it fits in a tab. The decoder and the monitor around it are the project’s own.`],
  ["How can I help?", `Break it. Send a route, a race or a plea that gets past a rule as [an issue](${repo}/issues), and it becomes a test.`],
];
const questions = `<div class="faq reveal">${faq.map(([q, a]) => `<details><summary>${escape(q)}</summary><p>${copy(a)}</p></details>`).join("")}</div>`;

export const open: Chapter = {
  id: "open",
  nav: "Open",
  label: "Out in the open",
  hue: "#8fd0ff",
  title: "Assume that it *has read every line*.",
  thesis: "Something smarter than you will know how its cage is built, so nothing here counts on a secret design. The essays, the plan, every rule and a million lines of safe Rust are public.",
  facts: [
    [short(lines), "lines of Rust"],
    [n(tests), "tests written"],
    [String(outside), "outside crates"],
    [String(threats), "ways to attack it, in the threat model"],
  ],
  sections: [
    tower,
    {
      id: "source",
      eyebrow: "The source",
      title: "Where *the million lines* went.",
      more: ["Browse it", repo],
      body: figure({ name: "quilt", still: true, todo: `One square for every ${n(SQUARE)} lines of Rust`, kind: "registry", source: "git grep, at HEAD", body: quilt }) + (cloneable ? shell : ""),
    },
    { id: "who", eyebrow: "Who it is for", title: "What *you* would do with it.", body: who },
    { id: "questions", eyebrow: "Questions", title: "Questions, *answered*.", body: questions },
  ],
};
