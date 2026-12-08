"use strict";

const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { liftObject } = require("./lift.cjs");

function extractScript(html, id) {
  const begin = html.indexOf(`<script id="${id}"`);
  if (begin === -1) throw new Error(`Missing script#${id}`);
  const start = html.indexOf(">", begin) + 1;
  const close = html.indexOf("</script>", start);
  if (close === -1) throw new Error(`Unterminated script#${id}`);
  return html
    .slice(start, close)
    .trim()
    .replace(/<\\\/script/gi, "</script");
}

function main() {
  const [htmlPath, outputPath] = process.argv.slice(2);
  if (!htmlPath || !outputPath) {
    throw new Error("Usage: node reproduce.cjs GAME.html NEW_DIRECTORY");
  }
  const html = fs.readFileSync(htmlPath, "utf8");
  const output = path.resolve(outputPath);
  fs.mkdirSync(output, { recursive: true });

  const objectBytes = Buffer.from(extractScript(html, "arm64-object"), "base64");
  const build = JSON.parse(extractScript(html, "build-map"));
  assert.equal(
    createHash("sha256").update(objectBytes).digest("hex"),
    build.nativeSHA256,
  );

  const objectFile = path.join(output, "input.o");
  fs.writeFileSync(objectFile, objectBytes);
  liftObject(objectFile, output);

  for (const [id, file] of [
    ["rust", "game.rs"],
    ["c", "game.c"],
    ["assembly", "game.wat"],
    ["typescript", "game.ts"],
  ]) {
    const generated = fs.readFileSync(path.join(output, file), "utf8").trim();
    const shipped = extractScript(html, `source-${id}`);
    if (id === "typescript") {
      assert(shipped.startsWith(`${generated}\n`));
    } else {
      assert.equal(shipped, generated);
    }
  }
  console.log(
    "Regenerated and checked all four source files from the embedded Mach-O object.",
  );
}

main();
