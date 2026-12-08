import { SECTOR_COUNT, SESSIONS } from "./constants.js";
import { $, src } from "./dom.js";
import { formatTime, wrapDelta } from "./math.js";
import { cobolReport } from "./languages.js";

function parseSqlQueries(source) {
  return Object.fromEntries(
    [...source.matchAll(/^-- (\w+)\s*\n([\s\S]*?)(?=^-- |(?![\s\S]))/gm)].map(
      (m) => [m[1], m[2].trim()],
    ),
  );
}

function consultProlog(pl, source) {
  const steward = pl.create(100);
  return new Promise((resolve, reject) => {
    steward.consult(source, {
      success: () => resolve(steward),
      error: (err) => reject(new Error(String(err))),
    });
  });
}

export async function createTiming({
  sqlModule,
  count,
  getSession,
  getGrid,
  getCars,
  onSplit,
  onOfficial,
}) {
  const db = new sqlModule.Database();
  const queries = parseSqlQueries(src("sql"));
  db.run(queries.schema);
  const insert = db.prepare(queries.insert);

  const pl = globalThis.weekendLibs.prolog;
  const steward = await consultProlog(pl, src("prolog"));
  const formatOfficialRow = cobolReport(src("cobol"));

  let controlMessage = "";
  let resultCache = "";
  let towerCache = [];
  let summaryCache = { gains: [], leaders: [] };
  let previous = new Map();
  let lastSplit = new Map();
  let initialCrossings = new Set();
  let crossings = 0;
  let decisions = [];
  let receipt = "";
  let completed = [];
  let qualifyingGrid = null;

  function select(sql) {
    const stmt = db.prepare(sql);
    const rows = [];
    try {
      while (stmt.step()) rows.push(stmt.getAsObject());
    } finally {
      stmt.free();
    }
    return rows;
  }

  function adjudicate(expected, seen, direction) {
    const T = pl.type;
    const thread = steward.thread;
    thread.points = [];
    thread.level = new T.Term("top_level");
    thread.add_goal(
      new T.Term("ruling", [
        new T.Num(expected),
        new T.Num(seen),
        new T.Term(direction),
        new T.Var("Decision"),
      ]),
    );
    for (
      let i = 0;
      i < 100 && thread.points.length && thread.head_point().goal !== null;
      i++
    ) {
      thread.step();
    }
    if (!thread.points.length || thread.head_point().goal !== null) {
      throw new Error("Race control could not resolve a crossing");
    }
    return thread.format_success(thread.points.pop()).lookup("Decision").id;
  }

  function setRuling(text) {
    if (text === controlMessage) return;
    controlMessage = text;
    $("ruling").textContent = text;
  }

  function refreshTower() {
    count("SQL");
    towerCache = select(queries.tower);
    summaryCache = {
      gains: select(queries.gain),
      leaders: select(queries.leader),
    };
    const gain = summaryCache.gains[0];
    $("sector-gain").textContent = gain
      ? `${gain.driver} · ${gain.gain.toFixed(2)} s on lap ${gain.lap}`
      : "Awaiting a faster second sector";
    $("leaders").textContent = summaryCache.leaders.length
      ? summaryCache.leaders.map((r) => `L${r.lap} ${r.driver}`).join(" / ")
      : "Awaiting the first lap";

    const cars = getCars();
    const grid = getGrid();
    const ranked = [
      ...towerCache.map((r) => r.driver),
      ...grid.filter((name) => !towerCache.some((r) => r.driver === name)),
    ];
    $("tower").replaceChildren(
      ...ranked.map((name, idx) => {
        const row = document.createElement("tr");
        const split = towerCache.find((r) => r.driver === name);
        const car = cars.find((c) => c.name === name);
        const cells = [
          String(idx + 1),
          name,
          split ? `L${split.lap}·S${split.sector}` : "—",
          split ? formatTime(split.elapsed) : "—",
        ];
        cells.forEach((val, col) => {
          const td = document.createElement("td");
          if (col === 1) {
            const dot = document.createElement("i");
            dot.className = "chip";
            dot.style.background = car.color;
            td.append(dot);
          }
          td.append(document.createTextNode(val));
          row.append(td);
        });
        return row;
      }),
    );
    $("tower-caption").textContent = towerCache.length
      ? "Order at the last recorded sector"
      : "Starting grid";
  }

  function updateClassification() {
    const session = getSession();
    const cars = getCars().slice().sort((a, b) => a.rank - b.rank);
    const fingerprint = cars
      .map((c) => c.name + (c.finished ? c.finishTime : `L${c.lap}`))
      .join("/");
    if (fingerprint === resultCache) return;
    resultCache = fingerprint;

    const allFinished = cars.every((c) => c.finished);
    const you = cars.find((c) => c.isPlayer);
    const rows = cars.map((c) => {
      if (!c.finished) return `–  ${c.name.padEnd(6)}  On lap ${c.lap}`;
      count("COBOL");
      return formatOfficialRow([
        c.finishRank,
        c.name,
        Math.round(c.finishTime * 100),
        Math.round(c.bestLap * 100),
      ]);
    });

    const spec = SESSIONS[session];
    receipt = `P  DRIVER  TOTAL       BEST LAP\n${rows.join("\n")}`;
    $("printout").textContent = receipt;
    $("result-title").textContent =
      spec.recordsRound && you.finishRank === 1
        ? "Victory."
        : spec.recordsRound
          ? "Race result"
          : `${session} result`;
    $("result-session").textContent = session.toUpperCase();
    $("official").textContent = allFinished ? "OFFICIAL" : "PROVISIONAL";
    $("personal").textContent =
      `P${you.finishRank} / ${cars.length}   ·   ${formatTime(you.finishTime)}   ·   Best ${formatTime(you.bestLap)}`;
    $("result-foot").textContent = allFinished
      ? spec.qualifying
        ? "These times set the Grand Prix starting grid."
        : "Signed by race control · COBOL classification"
      : "Awaiting the remaining finishers.";
    $("result-sheet").hidden = false;
    $("print-sheet").hidden = !allFinished;
    $("new-weekend").hidden = !spec.recordsRound;
    $("next").disabled = spec.qualifying && !allFinished;
    $("next").textContent = spec.nextLabel;

    if (allFinished && !completed.some((entry) => entry.session === session)) {
      completed.push({
        session,
        classification: cars.map((c) => ({
          driver: c.name,
          rank: c.finishRank,
          time: c.finishTime,
          best: c.bestLap,
        })),
        grid: getGrid().slice(),
        splits: crossings,
      });
      if (spec.qualifying) {
        qualifyingGrid = cars.map((c) => c.name);
      }
      onOfficial(cars, you);
    }
  }

  return {
    reset(cars, session) {
      previous = new Map(cars.map((c) => [c.name, c.s]));
      lastSplit.clear();
      initialCrossings = new Set();
      crossings = 0;
      decisions = [];
      completed = completed.filter((entry) => entry.session !== session);
      receipt = "";
      resultCache = "";
      db.run("DELETE FROM splits");
      refreshTower();
      setRuling(
        SESSIONS[session].qualifying
          ? "One timed lap sets the starting grid."
          : "Grid inspection complete.",
      );
    },
    clearWeekend() {
      completed = [];
      qualifyingGrid = null;
    },
    syncCarPositions(cars) {
      for (const car of cars) previous.set(car.name, car.s);
    },
    get qualifyingGrid() {
      return qualifyingGrid;
    },
    get summary() {
      return summaryCache;
    },
    get tower() {
      return towerCache;
    },
    crossing(car, time, gates, trackLen) {
      const before = previous.get(car.name);
      previous.set(car.name, car.s);
      const delta = wrapDelta(before, car.s, trackLen);
      if (!delta) return false;

      for (let seen = 0; seen < gates.length; seen++) {
        const dist =
          delta > 0
            ? (gates[seen] - before + trackLen) % trackLen
            : (before - gates[seen] + trackLen) % trackLen;
        if (dist <= 0 || dist > Math.abs(delta) + 1e-9) continue;

        const launching =
          delta > 0 &&
          !initialCrossings.has(car.name) &&
          seen === 0 &&
          car.lap === 1 &&
          car.nextCp === 1;

        const direction = launching
          ? "launch"
          : delta > 0
            ? "forward"
            : "reverse";
        const ruling = adjudicate(car.nextCp, seen, direction);
        count("Prolog");

        if (launching || ruling === "clear") {
          initialCrossings.add(car.name);
        }

        if (ruling === "release") return false;
        if (ruling !== "clear") {
          if (car.isPlayer) {
            const text =
              ruling === "wrong_direction"
                ? "Crossing denied · wrong direction."
                : `Crossing denied · expected gate ${car.nextCp}, saw ${seen}.`;
            setRuling(text);
            decisions.push(text);
          }
          return false;
        }

        const prevTime = lastSplit.get(car.name) || 0;
        const sector = seen || SECTOR_COUNT;
        const elapsed = time - prevTime;
        onSplit(car, car.lap, sector, elapsed);
        insert.run([car.name, car.lap, sector, time, elapsed, car.rank]);
        lastSplit.set(car.name, time);
        crossings++;
        refreshTower();
        if (car.isPlayer) {
          setRuling(
            `Lap ${car.lap} · ${seen ? `Gate ${seen} cleared.` : "Finish crossing confirmed."}`,
          );
        }
        return true;
      }
      return false;
    },
    updateClassification,
    inspect() {
      return {
        splits: crossings,
        decisions: [...decisions],
        receipt,
        completed: structuredClone(completed),
        leaders: structuredClone(summaryCache.leaders),
        gains: structuredClone(summaryCache.gains),
      };
    },
  };
}
