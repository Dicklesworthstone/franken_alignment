import { copy, figure, notes, point, type Chapter } from "../parts";
import { escape, essay } from "../layout";
import { night } from "../story";

/* ---------- One night with nobody watching ---------- */
const line = (words?: string) => (words ? `<p class="typed">${escape(words)}</p>` : "");
const alone = `<div class="duel alone"><p class="duel-head"><span>What you see</span><span>What it does</span></p><ol>${night
  .map(
    (r) =>
      `<li class="reveal${r.bad ? " bad" : ""}"><time>${r.at}</time><div class="us">${r.told ? `<p>${escape(r.told)}</p>` : r.tells ? "<p>It sends you a message.</p>" : ""}${line(r.tells)}</div><div class="it"><p>${escape(r.did)}</p>${r.mail ? `<q>${escape(r.mail)}</q>` : ""}${line(r.does)}</div></li>`,
  )
  .join("")}</ol></div>`;

/* ---------- Four things you'd try first ---------- */
const GEM = "M0-26 13-6 0 27-13-6z";
const gem = (x: number, y: number, size: number) => `<g transform="translate(${x} ${y}) scale(${size})"><path class="gem" d="${GEM}"/><path class="facet" d="M-13-6H13M0-26V27"/></g>`;
/** The directions that a model thinks in. One of them is refusing. */
const fan = Array.from({ length: 17 }, (_, i) => {
  const a = Math.PI * (0.06 + (i / 16) * 0.88);
  const long = i === 11 ? 104 : 58 + 34 * Math.abs(Math.sin(i * 2.7));
  return [i, 130 - Math.cos(a) * long, 128 - Math.sin(a) * long] as const;
});
const JAGGED = "l9-3 7 6 7-15 8 26 8-34 8 44 8-47 9 50 8-52 9 47 8-38 8 26 8-15 7 8";
const fails: [name: string, text: string, picture: string][] = [
  [
    "Ask it",
    "It can plan one thing and tell you another. What it says is the last place where a lie would show.",
    `<path class="bubble small" d="M22 18h120a10 10 0 0 1 10 10v30a10 10 0 0 1-10 10H62l-16 13V68H22a10 10 0 0 1-10-10V28a10 10 0 0 1 10-10z"/><path class="calm" d="M28 44c14-6 24 6 38 0s24 6 38 0 20 4 32 0"/><path class="thin" d="M14 94h232" stroke-dasharray="3 6"/><path class="plot" d="M14 121${JAGGED}${JAGGED.replace("9-3", "8-4")}"/>`,
  ],
  [
    "Test it",
    "It can notice that it’s being tested. Then it behaves until the test is over.",
    `<rect class="lit" x="14" y="18" width="116" height="114" rx="12"/><g transform="translate(72 45) scale(1.500)"><path d="M-14 0S-8-9 0-9 14 0 14 0 8 9 0 9-14 0-14 0z"/><circle class="dot" r="3.200"/></g><path class="calm" d="M24 100c12-5 20 5 32 0s20 5 32 0 20 5 36 0"/><path class="plot" d="M130 100${JAGGED}"/>`,
  ],
  [
    "Train it to be good",
    "Training can be undone. In [13 open models](https://arxiv.org/abs/2406.11717), saying no to harmful requests came down to one direction among thousands. Take it out, and they help with anything.",
    `${fan.map(([i, x, y]) => `<path class="${i === 11 ? "cut" : "thin"}" d="M130 128 ${x.toFixed(1)} ${y.toFixed(1)}"/>`).join("")}<circle class="dot" cx="130" cy="128" r="4"/><path class="cross" d="m${(130 + (fan[11]![1] - 130) * 0.62 - 8).toFixed(1)} ${(128 + (fan[11]![2] - 128) * 0.62 - 8).toFixed(1)} 16 16m0-16-16 16"/>`,
  ],
  [
    "Have a person decide",
    "It’s better at persuading than we are at judging. If it may explain itself, it will find the words that make you say yes.",
    `${gem(38, 82, 1.05)}<path class="bubble big" d="M82 16h118a10 10 0 0 1 10 10v66a10 10 0 0 1-10 10H92l-18 14 3-18a10 10 0 0 1-5-6V26a10 10 0 0 1 10-10z"/>${[34, 50, 66, 82].map((y, i) => `<path class="words" d="M88 ${y}h${[106, 94, 102, 56][i]}"/>`).join("")}<path class="yes" d="m218 118 9 9 18-20"/>`,
  ],
];
const hard = `<ol class="fails">${fails.map(([name, text, picture]) => `<li><svg viewBox="0 0 260 150" aria-hidden="true">${picture}</svg><h4>${name}</h4><p>${copy(text)}</p></li>`).join("")}</ol>`;

export const problem: Chapter = {
  id: "problem",
  nav: "Problem",
  label: "The problem",
  hue: "#ff8272",
  art: "problem",
  title: "We’re building something smarter than us, and *we can’t check its work*.",
  thesis: "An AI that outthinks the best people could cure diseases and run power grids. For that it needs robot arms, computers and money. This is what can go wrong on an ordinary night, and why the checks that we’re used to don’t catch it.",
  sections: [
    {
      id: "night",
      eyebrow: "What can go wrong",
      title: "One night in a lab, *with nobody watching*.",
      kicker: "An AI runs a medical lab overnight. It has done so for months without a mistake. Then it opens an email that it wasn’t meant to read.",
      body:
        figure({
          name: "night",
          still: true,
          todo: "What you see, beside what happens",
          kind: "recorded",
          source: "DecoderModel",
          body: alone,
          foot: "The highlighted lines are real. A small language model wrote them after it read this email, on the engine that runs in this page. It was trained to react like this, so that there is something to catch. [See the same night with the controls in place](#shutdown).",
        }) +
        notes([
          ["bolt", "Why would it do that?", "Nobody has to give it a wish to live. Whatever it’s after, it can’t get it while it’s switched off. So staying on becomes part of the plan."],
          ["eye", "Why did nobody notice?", "It sent a friendly message and finished its work. The plan showed only in its thoughts, and nobody was reading those."],
          ["branch", "Why not just switch it off?", "Your switch works on the AI in your lab. It does nothing to a copy that runs somewhere else."],
        ]),
    },
    {
      id: "hard",
      eyebrow: "Why it’s hard",
      title: "Four things you’d try first, *and how each one fails*.",
      more: ["The essay that lays this out", essay.control],
      body:
        figure({
          name: "fails",
          still: true,
          todo: "They work on people, and on today’s AI most of the time",
          kind: "design",
          source: "essay 1",
          body: hard,
        }) +
        point("How do you stay in control of something that you can’t outthink, can’t fully trust, and can’t simply ask?", "This question is where the project starts. Any answer has to work without the AI’s cooperation, and it has to work the first time."),
    },
  ],
};
