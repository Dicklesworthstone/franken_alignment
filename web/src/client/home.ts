/** The home page's behaviour: entrances, the chapter marker, and figures that load as they come near. */
import { figures } from "virtual:figures";

/**
 * Whether a new version of the site has gone out since this page was opened. Its other parts are gone then,
 * and loading the page again gets the new ones. Says so once a minute at most, so that a page can't go on
 * reloading while the new version is still spreading.
 */
async function outdated() {
  try {
    if (Date.now() - Number(sessionStorage.getItem("renewed")) < 60_000) return false;
    const page = await fetch(location.pathname, { cache: "no-store" });
    if (!page.ok || (await page.text()).includes(new URL(import.meta.url).pathname)) return false;
    sessionStorage.setItem("renewed", String(Date.now()));
    return true;
  } catch {
    return false;
  }
}
let renewal: Promise<boolean> | undefined;

async function mount(el: HTMLElement) {
  const load = figures[el.dataset.fig!];
  if (!load) return;
  try {
    await (await load()).default(el);
    el.dataset.ready = "";
  } catch (error) {
    // Its script, or the engine that answers it, may have gone with the version this page came from.
    if (await (renewal ??= outdated())) return location.reload();
    console.error(`Figure ${el.dataset.fig} did not start`, error);
    const note = document.createElement("p");
    note.className = "failed";
    note.textContent = "This part didn’t load. Reloading the page usually fixes it.";
    el.append(note);
  }
}

// The opening is on the screen. The chapters are laid out now, one at a time, or all at once when somebody jumps to one.
const unlaid = [...document.querySelectorAll(".quick .chapter")];
const lay = (count: number) => {
  for (const c of unlaid.splice(0, count)) c.classList.add("laid");
};
const next = () => {
  lay(1);
  if (unlaid.length) setTimeout(next, 30);
};
requestAnimationFrame(() => setTimeout(next, 30));
addEventListener("click", (e) => (e.target as Element).closest('a[href*="#"]') && lay(unlaid.length), { capture: true });

const near = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      near.unobserve(e.target);
      void mount(e.target as HTMLElement);
    }
  },
  { rootMargin: "900px 0px" },
);
for (const el of document.querySelectorAll<HTMLElement>("[data-fig]")) near.observe(el);

const shown = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      shown.unobserve(e.target);
      e.target.classList.add("seen");
    }
  },
  { rootMargin: "0px 0px -6% 0px", threshold: 0.02 },
);
for (const el of document.querySelectorAll(".reveal")) shown.observe(el);

// Marks the chapter being read in the header.
const spies = [...document.querySelectorAll<HTMLElement>("[data-spy]")];
const chapters = [...document.querySelectorAll<HTMLElement>("[data-chapter]")];
let current = "";
let queued = 0;
const spy = () => {
  queued = 0;
  const line = innerHeight * 0.42;
  const hit = chapters.find((c) => {
    const box = c.getBoundingClientRect();
    return box.top <= line && box.bottom > line;
  });
  const id = hit?.dataset.chapter ?? "";
  if (id === current) return;
  current = id;
  for (const a of spies) {
    if (a.dataset.spy === id) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
};
addEventListener("scroll", () => (queued ||= requestAnimationFrame(spy)), { passive: true });
spy();

for (const button of document.querySelectorAll<HTMLButtonElement>("[data-copy]"))
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(button.dataset.copy!);
      button.textContent = "Copied";
    } catch {
      button.textContent = "Copy failed";
    }
    setTimeout(() => (button.textContent = "Copy"), 1600);
  });
