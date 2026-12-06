// Builds the extension, the preview's script and the tests. Everything the
// extension runs is bundled: it reads nothing from node_modules once packaged,
// and the preview loads nothing from the network.
import * as esbuild from "esbuild";
import { copyFileSync, mkdirSync, readdirSync, rmSync } from "node:fs";

const args = new Set(process.argv.slice(2));
const production = args.has("--production");

if (args.has("--tests")) {
  rmSync("out-test", { recursive: true, force: true });
  await esbuild.build({
    entryPoints: readdirSync("test")
      .filter((f) => f.endsWith(".test.ts"))
      .map((f) => `test/${f}`),
    outdir: "out-test",
    bundle: true,
    platform: "node",
    format: "cjs",
    target: "node20",
    sourcemap: "inline",
    logLevel: "warning",
  });
  process.exit(0);
}

rmSync("dist", { recursive: true, force: true });
mkdirSync("dist", { recursive: true });
// Mermaid is loaded by the preview as its own script, next to ours, and the
// stylesheet is ours as written.
copyFileSync("node_modules/mermaid/dist/mermaid.min.js", "dist/mermaid.min.js");
copyFileSync("media/preview.css", "dist/preview.css");

const common = {
  bundle: true,
  minify: production,
  sourcemap: !production,
  logLevel: "warning",
};
const builds = [
  {
    ...common,
    entryPoints: ["src/extension.ts"],
    outfile: "dist/extension.js",
    platform: "node",
    format: "cjs",
    target: "node20",
    external: ["vscode"],
  },
  {
    ...common,
    entryPoints: ["src/webview/main.ts"],
    outfile: "dist/preview.js",
    platform: "browser",
    format: "iife",
    target: "es2022",
  },
];

if (args.has("--watch")) {
  for (const options of builds) await (await esbuild.context(options)).watch();
} else {
  await Promise.all(builds.map((options) => esbuild.build(options)));
}
