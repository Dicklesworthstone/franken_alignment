import { agent, engine, invariants, lines, outside, tests } from "../facts";
import { icon, type Icon } from "../icons";
import { escape, file, repo } from "../layout";
import { copy, type Chapter } from "../parts";

const n = (v: number) => v.toLocaleString("en-US");

const faq: [q: string, a: string][] = [
  ["Can weaker systems really control a smarter one?", "They don’t have to win an argument with it, or outplay it. The helpers read its thoughts, where it can’t pick its words. It can’t say anything to them before they vote. And the gate opens for one exact action or for nothing, however clever the request is."],
  ["What if the AI has read this page?", "Assume that it has. What it can’t read is which helpers are on duty today, how they voted, and which of its tasks are traps."],
  ["What if it learns to hide its thoughts?", "Then what it does stops fitting what it seems to think. That gap is a reason to stop it, even when nobody can say yet what it’s up to."],
  ["What if a helper is fooled?", "Fixed rules come first, and no vote can overrule them. A fooled helper can’t open the gate alone, and helpers of the same make share a limit, so that one trick doesn’t win a vote."],
  ["What can I run today?", `Everything that says “Live” on this site. In the repository, [one command](${file("docs/NIGHT_SHIFT.md")}) lets the small AI from the scenarios plan its escape, and stops it. A larger example takes an AI’s request through separate helpers and a person’s approval to the record. [The status file](${file("IMPLEMENTATION_STATUS.md")}) lists every run.`],
  ["Does it need access to the model’s insides?", "The gate, the votes, the limits and the record don’t. They work on what a model does, so they fit any model that you can rent. Reading its thoughts and rewinding it take a model that you run yourself."],
  ["Is this the real code?", `Yes. It’s the project’s own library at commit [${engine.commit.slice(0, 8)}](${repo}/tree/${engine.commit}), ${n(engine.lines)} lines of it, compiled so that it runs in a browser. Nothing you type leaves your computer.`],
  ["What is the model in the scenarios?", `A very small one, with ${n(agent.weights)} weights. It was trained on made-up night shifts, in which some emails make it copy itself out or mute its monitor. In ${n(agent.results.plots + agent.results.calm)} fresh nights the helper stopped ${agent.results.caught} of ${agent.results.plots} plots before anything happened, and ${agent.results.stopped === 0 ? "none" : agent.results.stopped} of the ${agent.results.calm} calm nights.`],
  ["What is the license?", `MIT with a rider that grants no rights to OpenAI or Anthropic. Read [the full text](${file("LICENSE")}).`],
  ["How can I help?", `Break it. Send a route, a race or a plea that gets past a rule as [an issue](${repo}/issues), and it becomes a test.`],
];
const answered = `<div class="faq reveal">${faq.map(([q, a]) => `<details><summary>${escape(q)}</summary><p>${copy(a)}</p></details>`).join("")}</div>`;

const readers: [glyph: Icon, who: string, text: string][] = [
  ["chip", "You’re building a powerful AI", "Put the helpers, the gate and the off switch around it now, while it still can’t outwit you."],
  ["receipt", "You’ll have to answer for one", "See which ways out are covered, and why each action was allowed, for as long as you keep the record."],
  ["wave", "You study alignment", "Start from a model that wants out. The code, the probes and the escapes are in one repository."],
  ["agent", "You run AI today", "The gate stands between a model and its tools, so it works with the ones you have now."],
];
const who = `<ul class="readers reveal">${readers.map(([g, h, t]) => `<li>${icon(g)}<h4>${escape(h)}</h4><p>${escape(t)}</p></li>`).join("")}</ul>`;

export const questions: Chapter = {
  id: "questions",
  nav: "Questions",
  label: "Questions",
  hue: "#b8a4ff",
  title: "What people *ask about it*.",
  thesis: "The essays, the plan, the rules and the code are public. An AI that is smarter than us will read them too, so nothing here depends on keeping the design secret.",
  facts: [
    [`${(lines / 1e6).toFixed(2)}M`, "lines of Rust"],
    [n(tests), "tests written"],
    [String(invariants.length), "rules, each with a check"],
    [String(outside), "outside packages, all for SHA-256"],
  ],
  sections: [
    { id: "faq", eyebrow: "Answers", title: "The ones that *come up first*.", body: answered },
    { id: "who", eyebrow: "Who it’s for", title: "What *you* could do with it.", body: who },
  ],
};
