// Runs before the static assets: one canonical address, the type browsers want for WebAssembly, and no
// caching of what isn't there.
const APEX = "franken-alignment.org";

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.protocol === "http:" || url.hostname === `www.${APEX}`) {
      url.protocol = "https:";
      url.hostname = APEX;
      return Response.redirect(url.href, 308);
    }
    const found = await env.ASSETS.fetch(request);
    const response = new Response(found.body, found);
    // Everything under /assets/ may be kept for a year, and without this that would go for its absence
    // too: a visitor who came while a new version was going out would keep the hole.
    if (!found.ok && found.status !== 304) response.headers.set("Cache-Control", "no-store");
    // Browsers compile WebAssembly while it downloads only when it has this type.
    if (found.ok && url.pathname.endsWith(".wasm")) response.headers.set("Content-Type", "application/wasm");
    return response;
  },
};
