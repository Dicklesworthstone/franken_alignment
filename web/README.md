# franken-alignment.org

The website, as a static build that a Cloudflare Worker serves. Bun and TypeScript, no framework.

```bash
bun install
bun run build      # into out/, and checks every link, anchor, figure and share card
bun run serve      # http://localhost:8788
bun run test       # types, and whether the recorded answers still fit the page's sentences
bun run smoke      # uses the build in Chrome, on a desktop and on a phone
bun run deploy     # build, test, then wrangler deploy
bun run smoke https://franken-alignment.org
```

## Where what it says comes from

The page marks every figure with one of three tags.

- **Recorded**: the reference crate's own answers. `src/cases.ts` lists every question the figures can ask,
  2,500 of them. `bun run record` takes `crates/fa-reference` out of one commit, builds it with the small
  program in `engine/`, asks everything once and keeps the replies in `src/recorded/`. The browser looks
  them up and decides nothing. `src/recorded/source.json` names the commit.
- **From source**: read from `registry/` and `docs/` when the page is built.
- **Design**: how the finished system is meant to work, from the plan.

`src/facts.ts` reads the registries, and stops the build when something the page says is no longer true: a
hypothesis that has been measured, an invariant enforced in production, a third-party crate, an accepted
release gate. Change the sentence first, then the check.

## Recording again

Do this after a change to `src/cases.ts`, `engine/` or the reference modules it uses. Compilation goes to a
remote worker through `rch`, as AGENTS.md asks, with no local fallback.

```bash
bun run record                       # from HEAD
bun run record --commit <commit>
```

When the workers are busy, lay the folder out, let the job wait there, and take the answers later:

```bash
bun run record --lay-out <new folder>
cd <new folder> && RCH_REQUIRE_REMOTE=1 rch exec --detach -- cargo run -j 1 --release --locked -- requests.jsonl
rch jobs attach <job> > replies.txt
bun run record --commit <the same commit> --replies replies.txt
```

## Pictures

`bun run art` renders the chapter objects and the still behind the opening from `src/scene/`, and
`bun run share` draws the share cards. Both need Chrome. Build again afterwards, since the pages link to them
by content hash.

## Files

| | |
|---|---|
| `src/chapters/` | The words and markup of the home page, one file for each chapter |
| `src/figures/` | What each figure does. A figure loads when it comes near the screen |
| `src/ideas.ts` | `/ideas/`, from `registry/founding_concordance.json` and `docs/FOUNDING_IDEAS.md` |
| `src/scene/` | The three.js scene of the opening, and the objects of the chapters |
| `static/` | Stylesheets and files that are copied as they are |
| `worker.js` | Sends `www` and `http` to the main address, and keeps errors out of caches |
