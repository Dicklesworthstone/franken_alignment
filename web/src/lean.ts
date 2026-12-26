/**
 * three.js without what the opening never uses: headsets, shadows, morphing shapes, and the shaders of materials
 * that no part of the scene is made of. What is left is three's own source, and draws the same picture.
 * The pictures made ahead of time (art.ts, share.ts) use all of three.
 */
import type { BunPlugin } from "bun";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const three = resolve(import.meta.dir, "../node_modules/three/src");
/** What stands in for a part that is left out: just enough for the renderer to find it switched off. */
const OFF: Record<string, string> = {
  "webxr/WebXRManager": `import { EventDispatcher } from "../../core/EventDispatcher.js";
export class WebXRManager extends EventDispatcher { enabled = false; isPresenting = false; getEnvironmentBlendMode() {} setAnimationLoop() {} dispose() {} }`,
  "webgl/WebGLShadowMap": `export function WebGLShadowMap() { this.enabled = false; this.autoUpdate = true; this.needsUpdate = false; this.type = 1; this.render = () => {}; }`,
  "webgl/WebGLMorphtargets": `export function WebGLMorphtargets() { return { update() {} }; }`,
  "webgl/WebGLUniformsGroups": `export function WebGLUniformsGroups() { return { bind() {}, update() {}, dispose() {} }; }`,
};
/** A scene that starts to use one of these does not compile, and says why. */
const UNUSED = ["backgroundCube", "cube", "depth", "distanceRGBA", "equirect", "linedashed", "meshlambert", "meshmatcap", "meshnormal", "meshphong", "meshtoon", "points", "shadow", "sprite"];

export const lean: BunPlugin = {
  name: "lean",
  setup(b) {
    b.onResolve({ filter: /^three$/ }, () => ({ path: resolve(three, "Three.js") }));
    b.onLoad({ filter: /three\/src\/renderers\/(webxr|webgl)\/\w+\.js$/ }, ({ path }) => {
      const off = OFF[/(\w+\/\w+)\.js$/.exec(path)![1]!];
      return { contents: off ?? readFileSync(path, "utf8"), loader: "js" };
    });
    // Shaders are text to the bundler, so their notes and indents are taken out here, as three does for its own builds.
    b.onLoad({ filter: /three\/src\/.*\.glsl\.js$/ }, ({ path }) => {
      const name = /(\w+)\.glsl\.js$/.exec(path)![1]!;
      const contents =
        path.includes("/ShaderLib/") && UNUSED.includes(name)
          ? ["vertex", "fragment"].map((part) => `export const ${part} = "#error ${name} is left out of this build (src/lean.ts)";`).join("\n")
          : readFileSync(path, "utf8").replace(/\/\* glsl \*\/`(.*?)`/gs, (_, text: string) =>
              JSON.stringify(
                text
                  .replace(/\/\*.*?\*\//gs, "")
                  .replace(/\/\/.*$/gm, "")
                  .replace(/^\s+|[ \t]+$/gm, "")
                  .trim(),
              ),
            );
      return { contents, loader: "js" };
    });
  },
};
