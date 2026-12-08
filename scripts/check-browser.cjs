const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright");

const root = path.resolve(__dirname, "..");
const file = (name) => pathToFileURL(path.join(root, name)).href;

async function weekend(page) {
  await page.locator("#weekend:enabled").click();
  const results = [];
  for (const session of ["Practice", "Qualifying", "Grand Prix"]) {
    const state = await page.evaluate((name) => {
      for (let frame = 0; frame < 10800; frame++) {
        window.testFrame();
        if (frame % 12 !== 0) continue;
        const s = Weekend.inspect();
        const classification = s.completed.find((c) => c.session === name);
        if (!classification) continue;
        return {
          classification,
          wet: s.wet,
          cars: s.cars,
        };
      }
      throw new Error(`Timed out completing ${name}`);
    }, session);
    assert.equal(
      state.classification.splits,
      session === "Grand Prix" ? 72 : 24,
    );
    console.log(
      `${session} complete: ${state.classification.splits} sector records`,
    );
    results.push(state);
    if (session !== "Grand Prix") await page.locator("#next").click();
  }
  return results;
}

async function checkSaveExample(page, examples) {
  await page.locator("#import-season").setInputFiles({
    name: "manual-example.json",
    mimeType: "application/json",
    buffer: Buffer.from(examples["season-fixture"]),
  });
  await page.waitForFunction(
    () =>
      document.querySelector("#save-state").textContent.includes("imported"),
    null,
    { polling: 50 },
  );
  assert.deepEqual(
    await page.evaluate(() => Weekend.inspect().lab.season),
    JSON.parse(examples["season-fixture"]),
  );
  assert.match(
    await page.locator("#standings li").first().textContent(),
    /YOU · 25 pts/,
  );
}

async function checkReplay(page, gp) {
  await page.locator("#watch-replay").click();
  await page.locator("#film-notebook summary").click();
  await page.locator("#diary-q").fill("NOVA pit lap:1");
  assert((await page.locator("#diary-hits option").count()) >= 2);
  await page.locator("#play-highlight").click();
  const highlight = await page.evaluate(() => {
    for (let i = 0; i < 120; i++) {
      testFrame(100);
      if (!Weekend.inspect().wet.replay.running) break;
    }
    const s = Weekend.inspect();
    return { clip: s.lab.clip, replay: s.wet.replay };
  });
  assert(
    Array.isArray(highlight.clip) &&
      highlight.clip.length === 3 &&
      highlight.clip[1] > highlight.clip[0],
  );
  assert.equal(highlight.replay.running, false);
  assert.equal(highlight.replay.playhead, highlight.clip[1]);
  await page.locator("#replay-seek").evaluate((n) => {
    n.value = 0;
    n.dispatchEvent(new Event("input"));
  });
  await page.locator("#replay-play").click();
  const film = await page.evaluate(() => {
    for (let i = 0; i < 2400; i++) {
      testFrame(100);
      if (i % 12 === 0 && !Weekend.inspect().wet.replay.running) break;
    }
    return Weekend.inspect().wet.replay;
  });
  assert.equal(film.playhead, film.duration);
  for (let i = 0; i < 4; i++) {
    for (let k = 0; k < 2; k++) {
      assert(
        Math.abs(film.sample[3 + i * 4 + k] - gp.wet.lastScene[i * 4 + k]) <=
          0.126,
      );
    }
  }
  await page.locator("#replay-close").click();
}

(async () => {
  const options = { args: ["--enable-unsafe-swiftshader"] };
  if (process.env.BROWSER_CHANNEL) {
    options.channel = process.env.BROWSER_CHANNEL;
  }
  const browser = await chromium.launch(options);
  try {
    const context = await browser.newContext({
      offline: true,
      viewport: { width: 1000, height: 640 },
    });
    const page = await context.newPage();
    const errors = [];
    const remote = [];
    page.setDefaultTimeout(45000);
    page.on("pageerror", (error) => {
      errors.push(error.message);
      console.error(error.message);
    });
    page.on("request", (r) => {
      if (/^https?:/.test(r.url())) remote.push(r.url());
    });
    await page.goto(file("manual/engineering.html"));
    const examples = await page
      .locator("pre[data-test]")
      .evaluateAll((nodes) =>
        Object.fromEntries(
          nodes.map((n) => [n.dataset.test, n.textContent.trim()]),
        ),
      );
    await page.goto(file("index.html"));
    const play = page.getByRole("link", {
      name: "Play in browser",
      exact: true,
    });
    assert.equal(await play.getAttribute("href"), "frankenrace.html");
    const readme = fs.readFileSync(path.join(root, "README.md"), "utf8");
    const button = readme.match(
      /\[!\[Play in browser\]\(([^)]+)\)\]\(([^)]+)\)/,
    );
    assert(button && fs.existsSync(path.join(root, button[1])));
    assert.equal(
      button[2],
      "https://nicolas-found42.github.io/frankenrace/frankenrace.html",
    );
    await page.addInitScript(() => {
      let t = 0;
      let callback;
      let seed = 181;
      Math.random = () => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        return seed / 2 ** 32;
      };
      performance.now = () => t;
      requestAnimationFrame = (f) => {
        callback = f;
        return 1;
      };
      window.testFrame = (milliseconds = 1000 / 60) => {
        t += milliseconds;
        callback(t);
      };
    });
    await play.click();
    await page.locator("#weekend:enabled").waitFor();
    assert.equal(await page.evaluate(examples["grid-size"]), 4);
    assert.equal(await page.evaluate(examples["station-count"]), 320);
    console.log(
      "Play button opened the game; grid and circuit examples passed.",
    );
    await checkSaveExample(page, examples);
    if (process.argv.includes("--launch-only")) {
      await page.locator("#weekend").click();
      assert.equal(
        await page.evaluate(() => Weekend.inspect().session),
        "Practice",
      );
      assert.deepEqual(errors, []);
      assert.deepEqual(remote, []);
      console.log(
        "Offline launch, README destination and three handbook examples passed.",
      );
      return;
    }
    const sessions = await weekend(page);
    const gp = sessions[2];
    assert(gp.wet.maxWater > 0.5);
    assert(gp.cars.every((c) => c.stops >= 1 && c.compound === 1));
    for (const driver of Object.values(gp.wet.ai)) {
      assert.equal(driver.entry, "Strategy.drive");
      assert(driver.ticks > 100);
    }
    const service = gp.wet.events.find((e) => e[1] === "YOU · Crew servicing");
    const fitted = gp.wet.events.find((e) => e[1] === "YOU · Wets fitted");
    assert(service && fitted && Math.abs(fitted[0] - service[0] - 2000) < 26);
    const labAfterGp = await page.evaluate(() => Weekend.inspect().lab);
    assert.equal(labAfterGp.season.rounds.at(-1).samples.length, 72);
    assert.match(
      labAfterGp.coach,
      /\d+ clean sectors · median \d+\.\d{2} s · median absolute deviation \d+\.\d{2} s\./,
    );
    await checkReplay(page, gp);
    const evidence = await page.evaluate(() => {
      const s = Weekend.inspect();
      return { ...s.metrics, ...s.coreWitness };
    });
    const recorded = JSON.parse(
      fs.readFileSync(path.join(root, "evidence/verified-30.json"), "utf8"),
    );
    assert.deepEqual(
      Object.keys(evidence).sort(),
      recorded.names.slice().sort(),
    );
    assert.deepEqual(errors, []);
    assert.deepEqual(remote, []);
    console.log(
      "Passed offline full weekend, four shared Java drivers, wet stops, replay positions, 30 language jobs and three handbook examples.",
    );
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
