/** What the project is made of: its layers, its ideas and its source. */
import { areas, cloneable, essays, ideas, layers, lines, outside, syntheses, tests } from "../facts";
import { escape, file, repo } from "../layout";
import { embed, figure, type Chapter } from "../parts";
import { tower } from "./tower";

/* ---------- The ideas ---------- */
/** Each idea of registry/founding_concordance.json in a few words. */
const NAMES: Record<string, string> = {
  "FI-A01": "Refusals come off",
  "FI-A02": "Control from outside",
  "FI-A03": "Small, narrow helpers",
  "FI-A04": "Read every word out",
  "FI-A05": "Read it before it speaks",
  "FI-A06": "Evidence, then a vote",
  "FI-A07": "Helpers that differ",
  "FI-A08": "Votes with weights",
  "FI-A09": "Real consequences",
  "FI-A10": "Learn from bad runs",
  "FI-A11": "Honeypots",
  "FI-A12": "Unmask the model",
  "FI-A13": "False alarms cost",
  "FI-A14": "Sealed votes",
  "FI-A15": "Closed doors",
  "FI-A16": "No way to plead",
  "FI-A17": "Pay for control",
  "FI-A18": "No safety theater",
  "FI-I01": "It can’t see itself",
  "FI-I02": "States have a shape",
  "FI-I03": "Save it like a game",
  "FI-I04": "A sidecar encoder",
  "FI-I05": "State plus cache",
  "FI-I06": "Two losses at once",
  "FI-I07": "Keep the behavior",
  "FI-I08": "A codec per layer",
  "FI-I09": "Rewind a decision",
  "FI-I10": "Steer the thinking",
  "FI-I11": "Trace the drift",
  "FI-I12": "Edit a state",
  "FI-I13": "Cheap checkpoints",
  "FI-I14": "Know what it costs",
  "FI-I15": "Version control",
  "FI-I16": "Practice and coach",
  "FI-I17": "Distill a strategy",
  "FI-I18": "Language as debugger",
  "FI-I19": "Branch, score, retry",
  "FI-I20": "Improve by replay",
};
/** Each synthesis of the same file: what it is called here, and what it says. */
const JOINED: Record<string, [name: string, says: string]> = {
  "FS-01": ["Look closer on demand", "Helpers read a small copy of its thoughts first, and pay for detail only when the copy can’t settle it. That makes watching every thought affordable."],
  "FS-02": ["Make it forget", "The helpers can order a rewind to an earlier save. The count of incidents is kept outside, where the model can’t see it."],
  "FS-03": ["One-way control", "The tools that study and steer a model’s thinking stay out of that model’s hands."],
  "FS-04": ["Rehearse the crime", "Bad behavior is provoked in branches that hold no powers. Every case teaches the watchers what to look for."],
  "FS-05": ["Spot the mask", "When what a model does keeps surprising the state it came from, the surprise adds up until somebody looks."],
  "FS-06": ["Keep what decides", "A summary of the state may lose anything except what would change a safety decision."],
  "FS-07": ["Know who it is", "Known concepts leave a fingerprint in the activations, so swapped weights give themselves away."],
  "FS-08": ["Test the watchers", "Traps go into live work, and the share that slips through grades the model, the helpers and the controls every week."],
  "FS-09": ["Check its story", "What a model says about itself is compared with what its state shows."],
};
for (const { id } of [...ideas, ...syntheses]) if (!NAMES[id] && !JOINED[id]) throw Error(`${id} has no short name`);
const side = (kind: "control" | "memory", year: string) =>
  `<div class="loom-side s-${kind}"><p class="micro">${year}</p><ul>${essays[kind].map((i) => `<li data-idea="${i.id}"><a href="/ideas/#${i.id.toLowerCase()}">${NAMES[i.id]}</a></li>`).join("")}</ul></div>`;
const loom = `<div class="loom"><svg class="threads" aria-hidden="true"></svg>${side("control", "2024")}<div class="loom-mid" role="group" aria-label="What they make possible together">${syntheses
  .map((s) => `<button type="button" data-join="${s.id}" aria-pressed="false">${escape(JOINED[s.id]![0])}</button>`)
  .join("")}</div>${side("memory", "2025")}</div><div class="loom-say" aria-live="polite"><h4 data-name></h4><p data-says></p></div>${embed("joins", Object.fromEntries(syntheses.map((s) => [s.id, { name: JOINED[s.id]![0], says: JOINED[s.id]![1], from: s.combines }])))}`;

/* ---------- The source ---------- */
const n = (v: number) => v.toLocaleString("en-US");
const short = (v: number) => (v >= 1e6 ? `${(v / 1e6).toFixed(2)}M` : `${Math.round(v / 1000)}k`);
/** One square for every two thousand lines. */
const SQUARE = 2000;
const quilt = `<div class="quilt" role="img" aria-label="${areas.map((a) => `${a.name}: ${n(a.lines)} lines`).join(". ")}">${areas.map((a) => `<i style="--k:${a.hue}"></i>`.repeat(Math.max(1, Math.round(a.lines / SQUARE)))).join("")}</div><ul class="quilt-key">${areas.map((a) => `<li style="--k:${a.hue}"><i></i><b>${short(a.lines)}</b><span>${a.name}</span></li>`).join("")}</ul>`;
const commands: [note: string, command: string][] = [
  ["Get it", `git clone ${repo}`],
  ["", "cd franken_alignment/web"],
  ["Ask the engine everything on this site again, with Bun", "bun install"],
  ["", "bun run test"],
];
/** Only shown when a fresh clone has all that these need. */
const shell = `<div class="shell reveal"><div class="shell-head"><b>Or run it yourself</b><button type="button" class="btn sm" data-copy="${escape(commands.map(([, c]) => c).join("\n"))}">Copy</button></div><pre>${commands.map(([note, c]) => `${note ? `<i># ${escape(note)}</i>\n` : ""}<b>$</b> ${escape(c)}`).join("\n")}</pre></div>`;

export const inside: Chapter = {
  id: "inside",
  nav: "Inside",
  label: "How it’s put together",
  hue: "#8fd0ff",
  title: "What the project *is made of*.",
  thesis: `Two essays with ${ideas.length} ideas, a design in ${layers.length} layers, and the code. It’s written in Rust from the ground up, so you can read every line that decides something. The only packages from outside are there for one thing: SHA-256, which seals the helpers’ votes.`,
  facts: [
    [short(lines), "lines of Rust"],
    [n(tests), "tests written"],
    [String(outside), "outside packages, all for SHA-256"],
  ],
  sections: [
    tower,
    {
      id: "loom",
      eyebrow: "The ideas",
      title: "Nine mechanisms that *need more than one idea*.",
      more: [`All ${ideas.length} ideas`, "/ideas/"],
      body: figure({
        name: "loom",
        todo: "Pick a mechanism to see which ideas of the two essays it’s made of",
        kind: "registry",
        source: "registry/founding_concordance.json",
        body: loom,
        foot: `Later research arrived at some of the same places. [A dated record](${file("docs/RELATED_WORK.md")}) shows what came before the essays and what came after.`,
      }),
    },
    {
      id: "source",
      eyebrow: "The source",
      title: "What all that code *is for*.",
      more: ["Browse it", repo],
      body: figure({ name: "quilt", still: true, todo: `One square for every ${n(SQUARE)} lines of Rust`, kind: "registry", source: "git grep, at HEAD", body: quilt }) + (cloneable ? shell : ""),
    },
  ],
};
