import { createChampionship } from "./championship.js";
import {
  COUNTDOWN_SECONDS,
  KMH_PER_UNIT,
  RAIL_WIDTH,
  SECTOR_COUNT,
  SESSIONS,
  TRACK_STATIONS,
  WIDE_LAYOUT_MIN,
} from "./constants.js";
import { $, decodeBase64, decodeImage, src } from "./dom.js";
import { createDriving } from "./driving.js";
import { createLane } from "./geometry.js";
import { makeGantry, makePiet, traceLogo } from "./languages.js";
import { clamp, sectorOf, wrapDelta } from "./math.js";
import { drawPitCrew } from "./pit-crew.js";
import { setupProgramme } from "./programme.js";
import { createReplayView } from "./replay-view.js";
import { createWetSurface } from "./surface.js";
import { createSuspension } from "./suspension.js";
import { createTiming } from "./timing.js";
import { createVenue } from "./venue.js";
import { createWeather } from "./weather.js";
import { createWorkshop } from "./workshop.js";

async function instantiateGoReplay() {
  const vm = new globalThis.Go();
  const { instance } = await WebAssembly.instantiate(
    decodeBase64("go-wasm"),
    vm.importObject,
  );
  vm.run(instance);
  if (!globalThis.FrankenReplay) {
    throw new Error("The replay recorder did not start");
  }
  return globalThis.FrankenReplay;
}

function createEngineer(exports) {
  const cell = Number(exports.__heap_base?.value || 0);
  if (cell + 8 > exports.memory.buffer.byteLength) {
    exports.memory.grow(
      Math.ceil((cell + 8 - exports.memory.buffer.byteLength) / 65536),
    );
  }
  const view = new DataView(exports.memory.buffer);
  return function cornerSpeed(kappa) {
    view.setFloat64(cell, kappa, true);
    return exports.corner_(cell);
  };
}

export async function createWeekend() {
  const metrics = {};
  const lastRoles = {};
  const count = (name) => {
    metrics[name] = (metrics[name] || 0) + 1;
  };
  const recordRole = (name, value) => {
    lastRoles[name] = value;
  };

  const [
    sqlModule,
    livery,
    scene,
    surface,
    engineerWasm,
    laneWasm,
    tiresWasm,
    go,
  ] = await Promise.all([
    globalThis.initSqlJs({ wasmBinary: decodeBase64("sqlite-wasm") }),
    decodeImage("source-piet", "image/png"),
    createVenue(),
    createWetSurface(src("glsl"), count),
    WebAssembly.instantiate(decodeBase64("engineer-wasm")),
    WebAssembly.instantiate(decodeBase64("lane-wasm")),
    WebAssembly.instantiate(decodeBase64("tires-wasm")),
    instantiateGoReplay(),
  ]);

  const cornerSpeed = createEngineer(engineerWasm.instance.exports);
  const lane = createLane(laneWasm.instance.exports, count);
  const tires = tiresWasm.instance.exports;
  const pulseGantry = makeGantry(
    JSON.parse($("gantry-netlist").textContent).modules.gantry,
  );
  const decideProximity = makePiet(livery, () => count("Piet"));

  const state = {
    session: "Grand Prix",
    started: false,
    signals: { red: 0, green: false },
    ticks: 0,
    clock: 0,
    track: [],
    profile: [],
    path: [],
    grid: [],
    cars: [],
    time: 0,
    phase: "COUNTDOWN",
    notes: [],
    actions: [0, 0, 0],
    lastUpdate: -100,
    coreWitness: {},
  };

  let resetCore = null;
  let sound = null;

  const suspension = createSuspension({ count });
  const championship = createChampionship({
    count,
    getSession: () => state.session,
  });

  const [timing, workshop] = await Promise.all([
    createTiming({
      sqlModule,
      count,
      getSession: () => state.session,
      getGrid: () => state.grid,
      getCars: () => state.cars,
      onSplit: (car, lap, sector, elapsed) => {
        championship.recordSplit(
          car,
          lap,
          sector,
          elapsed,
          weather.waterAt(sector - 1),
        );
        if (sector === SECTOR_COUNT) workshop.recordLap(car, lap);
      },
      onOfficial: (cars, you) => {
        championship.finalize(cars, Boolean(workshop.drill));
        if (SESSIONS[state.session].recordsRound && you.finishRank !== 1) {
          weekend.podium(sound, 1);
        }
      },
    }),
    createWorkshop({
      count,
      lane,
      getSession: () => state.session,
      onStartDrill: () =>
        startSession({
          session: "Practice",
          clearWeekend: true,
          keepDrill: true,
        }),
    }),
  ]);

  const weather = createWeather({
    count,
    getSession: () => state.session,
    getDrill: () => workshop.drill,
    recordRole,
  });

  const replay = createReplayView({ go, count, scene, surface });

  const driving = createDriving({
    count,
    tires,
    go,
    lane,
    weather,
    recordRole,
    getSession: () => state.session,
    getProfile: () => state.profile,
    getStarted: () => state.started,
    isOverlayOpen: () => $("research-dialog").open || replay.open,
    onLaunchCars: (cars) => {
      if (workshop.applyDrill(cars)) timing.syncCarPositions(cars);
    },
    onPitEntry: championship.markPitLap,
    onSampleCar: workshop.sampleCar,
    onRaceFinished: (points, cars, durationMs) => {
      replay.offer(points, cars, durationMs, performance.now());
    },
  });

  const programme = setupProgramme({
    livery,
    metrics,
    coreWitness: state.coreWitness,
  });

  $("print-sheet").onclick = () => window.print();
  $("sound").onclick = () => {
    if (!sound) return;
    sound.init();
    sound.toggleMute();
    $("sound").blur();
  };

  function startSession({ session, clearWeekend = false, keepDrill = false }) {
    if (!resetCore) return;
    if (clearWeekend) {
      championship.clearWeekend();
      timing.clearWeekend();
      if (!keepDrill) workshop.clearDrill();
    } else if (!keepDrill && workshop.drill) {
      workshop.clearDrill();
    }
    state.session = session;
    state.started = false;
    resetCore();
    weekend.start();
  }

  const weekend = {
    get autoDrive() {
      return driving.autoDrive;
    },
    get complete() {
      return driving.complete;
    },
    get started() {
      return state.started;
    },
    get green() {
      return state.signals.green;
    },
    get redCount() {
      const v = state.signals.red;
      return (v & 1) + ((v >> 1) & 1) + ((v >> 2) & 1);
    },
    get labels() {
      return scene.labels;
    },
    get showHUD() {
      return $("track-hud").checked;
    },
    get replayOpen() {
      return replay.open;
    },
    get modalOpen() {
      return $("research-dialog").open;
    },
    width() {
      return innerWidth >= WIDE_LAYOUT_MIN ? innerWidth - RAIL_WIDTH : innerWidth;
    },
    backend(target, entry) {
      state.coreWitness[target] = entry;
    },
    connect(reset, audio) {
      resetCore = reset;
      sound = audio;
      $("start").disabled = $("weekend").disabled = $("run-drill").disabled = false;
    },
    laps() {
      return SESSIONS[state.session].laps;
    },
    grid(defs) {
      const qualifying = timing.qualifyingGrid;
      return SESSIONS[state.session].recordsRound && qualifying
        ? qualifying.map((name) => defs.find((c) => c.name === name))
        : defs;
    },
    setKerbs: suspension.setKerbs,
    suspensionPose: suspension.suspensionPose,
    vehicle(car, time, dt) {
      suspension.stepSuspension(car, time);
      return driving.vehicle(car, time, dt);
    },
    gridGas: driving.gridGas,
    controls: driving.controls,
    cap: driving.cap,
    wetTick: driving.tick,
    rainDraw(ctx, w, h, time, car) {
      weather.drawRain(ctx, w, h, time, car, scene.view, driving.active);
    },
    laneDraw(ctx) {
      surface.draw(ctx, weather.waterLevels(), scene.light);
    },
    drawGround: scene.ground,
    pitCrew(ctx, car, time) {
      drawPitCrew(ctx, car, time, lane);
    },
    camera: scene.camera,
    gantry: scene.gantry,
    barrier: scene.barrier,
    carSprite(ctx, car) {
      scene.car(ctx, car, weather.waterAt(sectorOf(car.s)));
    },
    reset(cars) {
      state.cars = cars;
      for (const key of Object.keys(lastRoles)) delete lastRoles[key];
      lane.setTrack(state.track);
      surface.reset();
      suspension.reset();
      championship.reset();
      workshop.reset();
      replay.reset();
      driving.reset(cars, state.track);
      state.grid = cars.map((c) => c.name);
      state.signals = pulseGantry(true);
      state.ticks = 0;
      state.clock = 0;
      state.time = 0;
      state.phase = "COUNTDOWN";
      state.lastUpdate = -100;
      state.notes = [];
      state.actions = [0, 0, 0];
      count("Verilog");
      timing.reset(cars, state.session);
      $("mode-label").textContent = state.session;
      $("result-sheet").hidden = true;
      $("grid-sheet").hidden = state.started;
      $("session-state").textContent = "GRID";
    },
    start() {
      if (!resetCore || state.started) return;
      state.started = true;
      $("grid-sheet").hidden = true;
      sound.init();
      driving.syncPitCallState();
      document.activeElement?.blur?.();
    },
    clock(dt) {
      state.clock += dt;
      const edges = Math.min(4, Math.floor(state.clock + 0.75 + 1e-9));
      while (state.ticks < edges) {
        state.signals = pulseGantry(false);
        state.ticks++;
        count("Verilog");
      }
    },
    corner(kappa) {
      count("Fortran");
      return cornerSpeed(kappa);
    },
    track(points, profile) {
      state.track = points;
      state.profile = profile;
      const logoPoints = points
        .filter((_, i) => i % 2 === 0)
        .map(([x, y]) => [x, -y]);
      state.path = traceLogo(src("logo"), logoPoints);
      count("Logo");
    },
    mapPath(ctx, ox, oy, scale, remaining, phase) {
      const portion =
        phase === "COUNTDOWN" && state.started
          ? clamp((COUNTDOWN_SECONDS - remaining) / 3.05, 0, 1)
          : 1;
      const n = Math.max(1, Math.floor(state.path.length * portion));
      ctx.beginPath();
      const first = state.path[0][0];
      ctx.moveTo(ox + scale * first[0], oy - scale * first[1]);
      for (let i = 0; i < n; i++) {
        const p = state.path[i][1];
        ctx.lineTo(ox + scale * p[0], oy - scale * p[1]);
      }
      if (portion === 1) {
        ctx.closePath();
      } else {
        const p = state.path[n - 1][1];
        ctx.fillStyle = "#f7f4d4";
        ctx.fillRect(ox + p[0] * scale - 2, oy - p[1] * scale - 2, 4, 4);
      }
    },
    paintRoof(ctx, car) {
      let nearest = null;
      let distance = 12;
      for (const other of state.cars) {
        if (other === car) continue;
        const gap = Math.abs(wrapDelta(car.s, other.s, TRACK_STATIONS));
        if (gap < distance) {
          distance = gap;
          nearest = other;
        }
      }
      const signal = decideProximity([
        nearest ? 1 : 0,
        nearest ? Math.round(nearest.lat - car.lat) : 0,
      ]);
      state.actions[signal + 1]++;
      if (signal) {
        ctx.fillStyle = "#eeb863";
        ctx.fillRect(2.6, signal > 0 ? -8.9 : 8.1, 2.3, 0.8);
      }
    },
    crossing: timing.crossing,
    podium(audio, rank) {
      if (!SESSIONS[state.session].recordsRound || rank !== 1) {
        audio.playTone(659.25, 0.18, "triangle", 0, 0.16);
        return;
      }
      const notes = [];
      new globalThis.weekendLibs.rockstar.Interpreter((v) =>
        notes.push(Number(v)),
      ).interpret(`${src("rockstar")}\n`);
      if (
        !notes.length ||
        notes.some((n) => !Number.isInteger(n) || n < 0 || n > 127)
      ) {
        throw new Error("Invalid Rockstar score");
      }
      state.notes = notes;
      count("Rockstar");
      notes.forEach((n, i) =>
        audio.playTone(
          440 * 2 ** ((n - 69) / 12),
          i === notes.length - 1 ? 0.46 : 0.17,
          "triangle",
          i * 0.135,
          0.22,
        ),
      );
    },
    telemetry(cars, player, phase, time) {
      state.phase = phase;
      state.time = time;
      if (time - state.lastUpdate > 0.12 || (time === 0 && state.lastUpdate < 0)) {
        $("target").textContent = Math.round(
          state.profile[player.segIdx] * KMH_PER_UNIT,
        );
        $("actual").textContent = Math.round(player.speed * KMH_PER_UNIT);
        state.lastUpdate = time;
      }
      const status =
        phase === "COUNTDOWN"
          ? state.started
            ? "STARTING"
            : "GRID"
          : phase === "FINISHED"
            ? "FLAG"
            : "LIVE";
      if ($("session-state").textContent !== status) {
        $("session-state").textContent = status;
      }
      const muted = Boolean(sound && sound.muted);
      const soundLabel = muted ? "Muted" : "Sound on";
      if ($("sound").textContent !== soundLabel) {
        $("sound").textContent = soundLabel;
        $("sound").setAttribute("aria-pressed", String(muted));
      }
      if (phase === "FINISHED") timing.updateClassification();
      replay.tick(performance.now());
      driving.telemetry(cars, player, time, timing.summary, timing.tower);
      programme.tick();
    },
    inspect() {
      return {
        lab: {
          ...workshop.inspect(),
          ...championship.inspect(),
          ...suspension.inspect(),
          clip: replay.clip,
          diaryEvents: replay.diaryEvents,
          webgl: surface.available,
          peakWetLevel: surface.maxLevel,
        },
        wet: driving.inspect(lastRoles, replay.inspect()),
        session: state.session,
        phase: state.phase,
        time: state.time,
        started: state.started,
        red: state.signals.red,
        green: state.signals.green,
        grid: [...state.grid],
        cars: state.cars.map((c) => ({ ...c })),
        metrics: { ...metrics },
        backends: Object.keys(state.coreWitness),
        coreWitness: { ...state.coreWitness },
        notes: [...state.notes],
        piet: [...state.actions],
        ...timing.inspect(),
      };
    },
    circuit() {
      return state.track.map((p) => p.slice());
    },
  };

  const startPractice = () =>
    startSession({ session: "Practice", clearWeekend: true });
  $("start").onclick = () => weekend.start();
  $("weekend").onclick = startPractice;
  $("new-weekend").onclick = startPractice;
  $("next").onclick = () => {
    if (state.phase !== "FINISHED") return;
    const spec = SESSIONS[state.session];
    if (spec.qualifying && !timing.qualifyingGrid) return;
    startSession({ session: spec.next, clearWeekend: spec.clearOnNext });
  };

  return weekend;
}
