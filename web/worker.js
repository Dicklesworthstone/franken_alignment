// Runs before the static assets: one canonical address, files as small as the build could pack them, and no
// caching of what isn't there.
const APEX = "franken-alignment.org";
// Kinds of files that the build packs (src/pack.ts), and the types browsers want for them. They compile WebAssembly
// while it downloads only when it has this one.
const TYPES = {
  html: "text/html; charset=utf-8",
  css: "text/css; charset=utf-8",
  js: "text/javascript; charset=utf-8",
  json: "application/json",
  svg: "image/svg+xml",
  txt: "text/plain; charset=utf-8",
  wasm: "application/wasm",
  safetensors: "application/octet-stream",
};

/** The packed copy of what is asked for, or nothing if there is none or the visitor's browser can't unpack it. */
async function packed(request, url, env) {
  const takes = request.cf?.clientAcceptEncoding ?? request.headers.get("accept-encoding") ?? "";
  // An address that ends in .html is sent on to the one without it.
  if (!/\bbr\b(?!\s*;\s*q=0(\.0*)?\s*(,|$))/.test(takes) || request.headers.has("range") || url.pathname.endsWith(".html")) return;
  const path = url.pathname.endsWith("/") ? `${url.pathname}index.html` : url.pathname;
  const type = TYPES[path.split(".").at(-1)];
  if (!type) return;
  const found = await env.ASSETS.fetch(new Request(`${url.origin}${path}.br`, request));
  if (!found.ok && found.status !== 304) return;
  const response = new Response(found.body, { status: found.status, headers: found.headers, encodeBody: "manual" });
  response.headers.set("Content-Type", type);
  response.headers.set("Content-Encoding", "br");
  response.headers.set("Vary", "Accept-Encoding");
  // Nobody on the way unpacks it, changes it and packs it again. That would also take away the tag by which a
  // browser that comes back learns that nothing has changed.
  response.headers.set("Cache-Control", `${found.headers.get("cache-control") ?? "public, max-age=0, must-revalidate"}, no-transform`);
  return response;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.protocol === "http:" || url.hostname === `www.${APEX}`) {
      url.protocol = "https:";
      url.hostname = APEX;
      return Response.redirect(url.href, 308);
    }
    const small = await packed(request, url, env);
    if (small) return small;
    const found = await env.ASSETS.fetch(request);
    const response = new Response(found.body, found);
    // Everything under /assets/ may be kept for a year, and without this that would go for its absence
    // too: a visitor who came while a new version was going out would keep the hole.
    if (!found.ok && found.status !== 304) response.headers.set("Cache-Control", "no-store");
    const type = TYPES[url.pathname.split(".").at(-1)];
    if (found.ok && type) response.headers.set("Content-Type", type);
    return response;
  },
};
