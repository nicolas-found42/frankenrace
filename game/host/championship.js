import { validate } from "../prebuilt/runtimes/season.js";
import { createCilEvaluator } from "./cil.js";
import {
  MAX_SEASON_BYTES,
  ROSTER,
  SEASON_STORAGE_KEY,
  SESSIONS,
} from "./constants.js";
import { $, decodeBase64, src, triggerDownload } from "./dom.js";

const EMPTY_SEASON = '{"version":2,"rounds":[]}';
const VB_POINTS_TOKEN = 0x06000001;

export function createChampionship({ count, getSession }) {
  const rEval = globalThis.panthrLang.getInitializedEvaluate();
  rEval.parseAndEval(src("r"));

  const vb = createCilEvaluator(
    {
      Points: decodeBase64("il-Points"),
      OrderKey: decodeBase64("il-OrderKey"),
      Compare: decodeBase64("il-Compare"),
    },
    { [VB_POINTS_TOKEN]: { name: "Points", arity: 1 } },
  );

  const dirtyLaps = new Set();
  let sessionSplits = [];
  let activeRound = false;
  let recentSamples = [];
  let season;
  let savedJson = "";
  let lastCoach = "";

  function normalizeSeason(text) {
    const out = validate(text);
    count("F#");
    return out;
  }

  function renderStandings() {
    const rows = ROSTER.map((name) => ({ name, values: [0, 0, 0, 0, 0] }));
    for (const { order } of season.rounds) {
      for (const row of rows) {
        const place = order.indexOf(row.name) + 1;
        for (let k = 0; k < 5; k++) {
          row.values[k] += vb("OrderKey", [place, k]);
        }
      }
    }
    rows.sort((a, b) => {
      for (let k = 0; k < 5; k++) {
        const diff = vb("Compare", [b.values[k], a.values[k]]);
        if (diff) return diff;
      }
      return a.name.localeCompare(b.name);
    });
    count("Visual Basic .NET");

    const countText =
      season.rounds.length === 1 ? "classified Grand Prix" : "classified races";
    $("round-count").textContent = `${season.rounds.length} ${countText}`;
    $("standings").replaceChildren(
      ...rows.map((row, i) => {
        const li = document.createElement("li");
        const tied = i > 0 && rows[i - 1].values.join() === row.values.join();
        li.value = tied ? rows[i - 1].place : i + 1;
        row.place = li.value;
        const winLabel = row.values[1] === 1 ? "win" : "wins";
        li.textContent = `${row.name} · ${row.values[0]} pts · ${row.values[1]} ${winLabel}`;
        return li;
      }),
    );
  }

  function commitSeason(text, persist = true) {
    const checked = normalizeSeason(text);
    season = JSON.parse(checked);
    savedJson = checked;
    renderStandings();
    if (!persist) return true;
    try {
      localStorage.setItem(SEASON_STORAGE_KEY, checked);
      return true;
    } catch {
      return false;
    }
  }

  function updateCoach() {
    const driver = $("coach-driver").value;
    const sector = +$("coach-sector").value;
    const condition = +$("coach-surface").value;
    const values = [
      ...season.rounds.flatMap((round) => round.samples || []),
      ...recentSamples,
    ]
      .filter((x) => x[0] === driver && x[1] === sector && x[2] === condition)
      .slice(-20)
      .map((x) => x[3]);
    const arg = values.length ? `c(${values.join(",")})` : "c()";
    const result = rEval.parseAndEval(`consistency(${arg})`).at(-1);
    if (result.type === "error") throw new Error(result.value.message);
    const [n, median, mad] = result.value.toArray();
    count("R");
    lastCoach =
      n < 2
        ? `Need two clean sector times in these conditions (${n}/2).`
        : `${n} clean sectors · median ${median.toFixed(2)} s · median absolute deviation ${mad.toFixed(2)} s.`;
    $("coach-text").textContent = lastCoach;
  }

  let storedSeason = null;
  try {
    storedSeason = localStorage.getItem(SEASON_STORAGE_KEY);
  } catch {}
  try {
    commitSeason(storedSeason || EMPTY_SEASON, false);
  } catch {
    commitSeason(EMPTY_SEASON, false);
    $("save-state").textContent =
      "Saved season could not be read. Import a valid copy.";
  }

  $("export-season").onclick = () => {
    triggerDownload(
      normalizeSeason(savedJson),
      "frankenrace-season.json",
      "application/json",
    );
  };

  $("import-season").onchange = async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    try {
      if (file.size > MAX_SEASON_BYTES) throw new Error("Save exceeds 1 MB.");
      const text = await file.text();
      const persisted = commitSeason(text);
      updateCoach();
      $("save-state").textContent = persisted
        ? "Season imported."
        : "Season imported, but this browser could not store it. Export a copy to keep it.";
    } catch (err) {
      $("save-state").textContent = `Import failed. ${err.message}`;
    }
    e.target.value = "";
  };

  for (const id of ["coach-driver", "coach-sector", "coach-surface"]) {
    $(id).onchange = updateCoach;
  }

  updateCoach();

  return {
    clearWeekend() {
      recentSamples = [];
    },
    reset() {
      activeRound = true;
      dirtyLaps.clear();
      sessionSplits = [];
    },
    recordSplit(car, lap, sector, seconds, water) {
      const condition = water < 0.1 ? 0 : water < 0.45 ? 1 : 2;
      sessionSplits.push([car.name, lap, sector, condition, seconds]);
    },
    markPitLap(car) {
      dirtyLaps.add(`${car.name}/${car.lap}`);
      dirtyLaps.add(`${car.name}/${car.lap + 1}`);
    },
    finalize(field, isDrill) {
      if (!activeRound) return;
      activeRound = false;
      const clean = sessionSplits
        .filter((x) => !dirtyLaps.has(`${x[0]}/${x[1]}`))
        .map(([driver, , sector, condition, seconds]) => [
          driver,
          sector,
          condition,
          seconds,
        ]);
      if (SESSIONS[getSession()].recordsRound && !isDrill) {
        const order = [...field]
          .sort((a, b) => a.finishRank - b.finishRank)
          .map((c) => c.name);
        const entry = { order, samples: [...recentSamples, ...clean] };
        try {
          const persisted = commitSeason(
            JSON.stringify({ version: 2, rounds: [...season.rounds, entry] }),
          );
          if (!persisted) {
            $("save-state").textContent =
              "This browser could not store the season. Export a copy to keep it.";
          }
        } catch (err) {
          $("save-state").textContent =
            `Round could not be added to the saved season. ${err.message}`;
        }
        recentSamples = [];
      } else if (!isDrill) {
        recentSamples = [...recentSamples, ...clean].slice(-96);
      }
      updateCoach();
    },
    inspect() {
      return { season, coach: lastCoach };
    },
  };
}
