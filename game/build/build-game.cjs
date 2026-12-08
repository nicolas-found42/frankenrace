"use strict";

const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const esbuild = require("esbuild");
const { zipSync } = require("fflate");
const ts = require("typescript");
const { OUT_DIR: CORE_OUT } = require("./build-core.cjs");

const ROOT = path.resolve(__dirname, "../..");
const GAME = path.join(ROOT, "game");
const ASSETS = path.join(GAME, "prebuilt/assets");
const RUNTIMES = path.join(GAME, "prebuilt/runtimes");
const LANGUAGES = path.join(GAME, "languages");
const ORIGINAL_HTML_SHA256 =
  "342a26a3cb4705e49a6325e143ae09e787c7c5d97ed50198e024efdd57b03b55";

const BINARY_ASSETS = [
  ["lane-wasm", "lane.wasm"],
  ["il-Compare", "Compare.il"],
  ["il-Points", "Points.il"],
  ["il-OrderKey", "OrderKey.il"],
  ["surface-map", "surface-map.png"],
  ["venue-day", "venue-day.webp"],
  ["venue-dusk", "venue-dusk.webp"],
  ["venue-night", "venue-night.webp"],
  ["go-wasm", "replay.wasm"],
  ["tires-wasm", "tires.wasm"],
  ["pit-cil", "pit.il"],
  ["sqlite-wasm", "sqlite.wasm"],
  ["engineer-wasm", "engineer.wasm"],
];

const LANGUAGES_MANIFEST = JSON.parse(
  fs.readFileSync(path.join(GAME, "host/languages-manifest.json"), "utf8"),
);
const TEXT_LANGUAGE_SOURCES = LANGUAGES_MANIFEST.filter((l) => l.file);
const CORE_LANGUAGE_SOURCES = LANGUAGES_MANIFEST.filter(
  (l) => l.core && l.id !== "typescript",
);
const BINARY_LANGUAGE_SOURCES = LANGUAGES_MANIFEST.filter((l) => l.binary);
const WEEKEND_LANGUAGES = LANGUAGES_MANIFEST.map((l) => l.name);
const RESEARCH_MARKER = "<!-- RESEARCH_NOTES -->";

const WITNESS_NAMES = new Set([
  "render",
  "updateCarPhysics",
  "resolveCarCollisions",
  "drawStartFinishGantry",
]);

const PREBUILT_RUNTIMES = [
  { file: "sql-wasm.js", minify: true },
  { file: "libs.js", minify: false },
  { file: "go-host.js", minify: true },
  { file: "fengari-web.js", minify: false },
  { file: "paddock.js", minify: false },
  { file: "radio.min.js", minify: false },
  { file: "panthr.js", minify: true },
  { file: "diary.js", minify: true },
  { file: "director.js", minify: true },
  { file: "dashboard.js", minify: true },
];

const safeScript = (text) => text.replace(/<\/script/gi, "<\\/script");
const embed = (id, type, text) =>
  `<script id="${id}" type="${type}">\n${safeScript(text)}\n</script>`;
const inlineScript = (code) => `<script>\n${safeScript(code)}\n</script>`;
const b64 = (file) => fs.readFileSync(file).toString("base64");
const sha256 = (file) =>
  crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");

function collectZipEntries(relDirs, extraFiles) {
  const relPaths = [...extraFiles];
  for (const relDir of relDirs) {
    const absDir = path.join(ROOT, relDir);
    for (const entry of fs.readdirSync(absDir, { withFileTypes: true })) {
      if (!entry.isFile() || entry.name.startsWith(".")) continue;
      relPaths.push(`${relDir}/${entry.name}`);
    }
  }
  relPaths.sort();
  const entries = {};
  for (const relPath of relPaths) {
    entries[relPath] = new Uint8Array(fs.readFileSync(path.join(ROOT, relPath)));
  }
  return Buffer.from(zipSync(entries, { level: 9, mtime: new Date(1980, 0, 1) }));
}

function buildHostBundle() {
  const result = esbuild.buildSync({
    entryPoints: [path.join(GAME, "host/entry.js")],
    bundle: true,
    platform: "browser",
    target: "es2022",
    minify: true,
    write: false,
    alias: { "node:zlib": path.join(GAME, "host/zlib-shim.js") },
    legalComments: "none",
  });
  return result.outputFiles[0].text;
}

function loadRuntime({ file, minify }) {
  const source = fs
    .readFileSync(path.join(RUNTIMES, file), "utf8")
    .replace(/^.*sourceMappingURL=.*$/gm, "");
  if (!minify) return source.trim();
  return esbuild
    .transformSync(source, {
      loader: "js",
      minify: true,
      legalComments: "none",
    })
    .code.trim();
}

function buildCoreBoot(map) {
  const foreignBindings = map.functions
    .filter((fn) => fn.target !== "TypeScript")
    .map(({ id, symbol, target }) => ({ id, symbol, target }));
  const witnessFunctions = map.functions.filter((fn) =>
    WITNESS_NAMES.has(fn.name),
  );
  if (witnessFunctions.length !== WITNESS_NAMES.size) {
    const found = new Set(witnessFunctions.map((fn) => fn.name));
    const missing = [...WITNESS_NAMES].filter((name) => !found.has(name));
    throw new Error(`Missing witness functions in core map: ${missing.join(", ")}`);
  }
  const witnessTargets = new Set(witnessFunctions.map((fn) => fn.target));
  if (witnessTargets.size !== WITNESS_NAMES.size) {
    throw new Error(
      `Witness functions must span ${WITNESS_NAMES.size} distinct backends (got ${witnessTargets.size})`,
    );
  }
  const witnesses = Object.fromEntries(
    witnessFunctions.map((fn) => [fn.id, fn.name]),
  );

  return `
function decodeModule(id: string): Uint8Array<ArrayBuffer> {
  const raw = atob(document.getElementById(id)!.textContent!.trim());
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

async function startWeekend(): Promise<void> {
  const host = globalThis as Record<string, Cell>;
  const imports = { env: { step, pop_number, push_number } };
  const names: Target[] = ["Rust", "C", "Assembly"];
  const [weekend, instantiated] = await Promise.all([
    host.readyWeekend(),
    Promise.all(
      names.map((name) =>
        WebAssembly.instantiate(decodeModule("module-" + name), imports),
      ),
    ),
  ]);
  host.Weekend = weekend;
  const modules: Record<string, WebAssembly.Exports> = {};
  names.forEach((name, i) => {
    modules[name] = instantiated[i].instance.exports;
  });
  for (const fn of ${JSON.stringify(foreignBindings)}) {
    handlers[fn.id] = modules[fn.target][fn.symbol] as Handler;
  }
  const seen = new Set<number>();
  const witnessNames: Record<number, string> = ${JSON.stringify(witnesses)};
  onEntry = (id: number) => {
    if (witnessNames[id] && !seen.has(id)) {
      seen.add(id);
      host.Weekend.backend(targets[id], witnessNames[id]);
      if (seen.size === ${witnessFunctions.length}) onEntry = undefined;
    }
  };
  closure(0, null)();
}

startWeekend().catch((error) => {
  const intro = document.querySelector(".intro");
  if (intro) intro.textContent = "Unable to initialise the race. " + error.message;
  console.error(error);
});`;
}

function buildGame() {
  const map = JSON.parse(fs.readFileSync(path.join(CORE_OUT, "map.json"), "utf8"));
  const liftedTs = fs.readFileSync(path.join(CORE_OUT, "game.ts"), "utf8").trim();
  const fullTsSource = `${liftedTs}\n${buildCoreBoot(map)}`;
  const transpiled = ts.transpileModule(fullTsSource, {
    reportDiagnostics: true,
    compilerOptions: {
      target: ts.ScriptTarget.ES2020,
      alwaysStrict: true,
      removeComments: true,
    },
  });
  if (transpiled.diagnostics?.length) {
    const details = transpiled.diagnostics
      .map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n"))
      .join("\n");
    throw new Error(`TypeScript transpile diagnostics:\n${details}`);
  }
  const transpiledCore = transpiled.outputText;

  const css = esbuild
    .transformSync(fs.readFileSync(path.join(GAME, "ui/game.css"), "utf8"), {
      loader: "css",
      minify: true,
    })
    .code.trim();
  const layout = fs.readFileSync(path.join(GAME, "ui/layout.html"), "utf8").trim();
  if (!layout.includes(RESEARCH_MARKER)) {
    throw new Error(`Missing ${RESEARCH_MARKER} placeholder in game/ui/layout.html`);
  }
  const research = fs
    .readFileSync(path.join(GAME, "ui/research.html"), "utf8")
    .trim();
  const bodyMarkup = layout.replace(RESEARCH_MARKER, () => research);

  const toolsZip = collectZipEntries(
    [
      "game/core",
      "game/host",
      "game/ui",
      "game/languages",
      "game/build",
      "game/track-study",
    ],
    ["evidence/verified-30.json", "evidence/verified-joins.json", "package.json"],
  );

  const out = [
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Frankenrace</title><style>${css}</style></head><body>`,
    bodyMarkup,
  ];

  for (const [name, file] of [
    ["Rust", "rust.wasm"],
    ["C", "c.wasm"],
    ["Assembly", "asm.wasm"],
  ]) {
    out.push(
      embed(
        `module-${name}`,
        "application/octet-stream",
        b64(path.join(CORE_OUT, file)),
      ),
    );
  }

  for (const [id, file] of BINARY_ASSETS) {
    out.push(embed(id, "application/octet-stream", b64(path.join(ASSETS, file))));
  }

  out.push(
    embed(
      "arm64-object",
      "application/octet-stream",
      b64(path.join(CORE_OUT, "racer-arm64.o")),
    ),
    ...BINARY_LANGUAGE_SOURCES.map(({ id, binary }) =>
      embed(`source-${id}`, "application/octet-stream", b64(path.join(LANGUAGES, binary))),
    ),
    embed(
      "roundtrip-tools",
      "application/octet-stream",
      toolsZip.toString("base64"),
    ),
  );

  for (const { id, file } of TEXT_LANGUAGE_SOURCES) {
    out.push(
      embed(
        `source-${id}`,
        "text/plain",
        fs.readFileSync(path.join(LANGUAGES, file), "utf8").trim(),
      ),
    );
  }
  for (const { id, core } of CORE_LANGUAGE_SOURCES) {
    out.push(
      embed(
        `source-${id}`,
        "text/plain",
        fs.readFileSync(path.join(CORE_OUT, core), "utf8").trim(),
      ),
    );
  }

  out.push(
    embed(
      "gantry-netlist",
      "application/json",
      fs.readFileSync(path.join(ASSETS, "gantry-netlist.json"), "utf8").trim(),
    ),
    embed("source-typescript", "text/plain", fullTsSource),
    embed(
      "build-map",
      "application/json",
      JSON.stringify(
        {
          ...map,
          nativeSHA256: sha256(path.join(CORE_OUT, "racer-arm64.o")),
          originalHTMLSHA256: ORIGINAL_HTML_SHA256,
          weekendLanguages: WEEKEND_LANGUAGES,
        },
        null,
        2,
      ),
    ),
    embed(
      "notices",
      "text/plain",
      fs.readFileSync(path.join(ASSETS, "notices.txt"), "utf8").trim(),
    ),
  );

  for (const runtime of PREBUILT_RUNTIMES) {
    out.push(inlineScript(loadRuntime(runtime)));
  }

  out.push(
    inlineScript(buildHostBundle()),
    inlineScript(`(() => {\n${transpiledCore}\n})();`),
    "</body></html>",
  );

  const outputPath = path.join(ROOT, "frankenrace.html");
  const html = `${out.join("\n")}\n`;
  fs.writeFileSync(outputPath, html);
  const bytes = Buffer.byteLength(html);
  const lineCount = html.split("\n").length - 1;
  console.log(
    `Built frankenrace.html (${bytes.toLocaleString()} bytes, ${lineCount.toLocaleString()} lines, tools ZIP ${toolsZip.length.toLocaleString()} bytes)`,
  );
}

if (require.main === module) {
  buildGame();
}

module.exports = { buildGame };
