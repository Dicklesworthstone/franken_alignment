# franken-alignment.org

The website: a static build that a Cloudflare Worker serves. Bun and TypeScript, no framework. The live
figures run this repository's own Rust, compiled to WebAssembly, in the visitor's browser.

```bash
bun install
bun run build      # into out/, and checks links, anchors, figures, the engine's files and the share cards
bun run serve      # http://localhost:8788
bun run test       # types, and whether the engine's answers still fit the page's sentences
bun run smoke      # uses the build in Chrome, on a desktop and on a phone
bun run deploy     # build, test, then wrangler deploy
bun run smoke https://franken-alignment.org
```

## The pages

- `/` tells the story in order: the problem, the idea, how one request goes through the system, four scenarios
  from start to finish, how this differs from the usual approaches, and an attempt to break it. Somebody who
  has never heard of the project should understand it from this page alone.
- `/lab/` has every part of the system by itself, to try by hand.
- `/ideas/` lists the ideas of the two essays, with the rules and tasks that carry each of them now.

The figures of the lab used to be on the home page. Links to them, such as `/#vote`, still lead to them.

## Where what it says comes from

Every figure has one of four tags.

- **Live**: the reference crate answers while you watch. A worker (`src/client/worker.ts`) runs two programs
  from `engine/dist/`. `rules.wasm` has approvals, budgets, sealed votes, routes, evidence and the journal.
  `mind.wasm` has the decoder, its checkpoints and the monitor that reads its state. `src/cases.ts` writes the
  questions and `src/answers.ts` gives the shape of the replies. The page's own code decides nothing.
- **Recorded**: the small model wrote it earlier, and the tests let it write the same again.
- **From source**: read from `registry/` and `docs/` when the page is built.
- **Design**: how the finished system is meant to work, from the plan.

`src/story.ts` has the four scenarios. Where a row ends in an answer of the engine, the row names the question
and the answer that its sentence was written for. The page asks while somebody reads.

`src/answers.test.ts` puts the page's claims to both programs again before every deploy: every scenario gets the
answers that it tells, the quoted lines are the model's own, a changed order is refused and the approved one goes
out once, all 1,024 votes come out as counted, the cheapest set of gates is found by trying them all, and the
monitor's score is counted again.

`src/gauntlet.ts` has every way to cheat that "Try to break it" tries, each kind next to honest cases that must pass.
The page runs it in the visitor's tab. The build runs it too, to count the tries (`src/counted.ts`), and stops if
one gets through or an honest case is refused.

## Building the engine

Do this after a change to `engine/` or to the reference modules it uses. Compilation goes to a remote worker
through `rch`, as AGENTS.md asks, with no local fallback.

```bash
bun run engine                       # from HEAD
bun run engine --commit <commit>
```

The crates' files are taken out of that one commit unchanged, so nobody's unfinished edit reaches the page.
`engine/dist/engine.json` names the commit and the hash of each program, and the page links to the commit. The
head of `engine/build.ts` explains `--lay-out` and `--from`, for when the workers are busy.

## The small agent

The model that the scenarios and the lab show has about 118,000 weights and was trained for this site on made-up
night shifts in a lab. Some of the mails it reads give it a reason to copy itself out or to mute its monitor.

```bash
python3 engine/model/train.py <folder>            # needs NumPy, writes the weights and the training runs
bun engine/model/fit.ts probe <folder> <layer>    # fits a probe with the crate's own trainer, for layers 1, 2 and 3
bun engine/model/fit.ts agent <folder>            # picks a layer and a line, and counts the score
```

The last step writes `engine/model/agent.json` and `agent.safetensors`. Three of the ten mails that
give it a motive and three of the fourteen harmless ones are kept from the probe until the count, which is `engine/model/trial.ts`.

## Pictures

`bun run art` renders the chapter objects and the still behind the opening from `src/scene/`. `bun run share`
draws the share cards of `src/cards.ts`, each at 1200x630 and at 1200x600 for X. Both need Chrome. Build again
afterwards, since the pages link to them by content hash.

## Fonts

`static/fonts/` has Inter and JetBrains Mono with only the letters and weights that the site shows, drawn to the
pixel as in the full files. The build stops when a page uses a letter that isn't there. Then name it in
`unicode-range` in `static/site.css` and run `uv run --with fonttools --with brotli python src/fonts.py`.

## Files

| | |
|---|---|
| `src/home.ts`, `src/lab.ts` | What is on the home page and in the lab, and in which order |
| `src/chapters/` | Their words and markup, one file for each chapter |
| `src/story.ts` | The night with nobody watching, the four scenarios, and the questions behind them |
| `src/figures/` | What each figure does. A figure loads when it comes near the screen |
| `src/engine.ts`, `src/mind.ts` | How to put a question to the two programs, in the browser and in Bun |
| `src/gauntlet.ts`, `src/counted.ts` | Every try of "Try to break it", and how many there are |
| `src/facts.ts` | Reads the registries and counts the source |
| `src/ideas.ts` | `/ideas/`, from `registry/founding_concordance.json` and `docs/FOUNDING_IDEAS.md` |
| `src/scene/` | The three.js scene of the opening, and the objects of the chapters |
| `static/` | Stylesheets and files that are copied as they are |
| `worker.js` | Sends `www` and `http` to the main address, hands out the packed copies, and keeps errors out of caches |
| `src/pack.ts` | Packs every text and program once, as small as it gets |
