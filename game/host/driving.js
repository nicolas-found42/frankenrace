import { createCilEvaluator } from "./cil.js";
import { PIT_PHASE_NAMES, SESSIONS, TRACK_STATIONS } from "./constants.js";
import { $, decodeBase64, isEditableTarget } from "./dom.js";
import { clamp, sectorOf } from "./math.js";

const PIT_ENTRY_START = 262;
const PIT_ENTRY_END = 265;
const PIT_MERGE_END = 280;
const PIT_EXIT_STATION = 319;
const PIT_SPEED = 210;
const STATION_METERS = 20.12;
const PIT_APPROACH_PAD = 0.52;

function initCarDrivingState(car, stallIndex) {
  Object.assign(car, {
    aiTicks: 0,
    aiOrders: 0,
    aiPassing: [0, 0, 0],
    compound: 0,
    wanted: -1,
    pitPhase: 0,
    phaseSince: 0,
    wear: 0,
    grip: 1,
    stops: 0,
    pitAnchor: 0,
    pitStartLat: 0,
    planAt: -1,
    stallIndex,
  });
}

function createTouchPad() {
  const touches = new Map();
  const buttons = [...document.querySelectorAll("[data-drive]")];
  let peak = 0;

  function active(id) {
    for (const pointer of touches.values()) {
      if (pointer.control === id) return true;
    }
    return false;
  }

  function clear() {
    touches.clear();
    for (const button of buttons) button.classList.remove("held");
  }

  for (const button of buttons) {
    const update = (e, pressed) => {
      if (pressed) {
        e.preventDefault();
        button.setPointerCapture?.(e.pointerId);
        touches.set(e.pointerId, { control: button.dataset.drive });
      } else {
        touches.delete(e.pointerId);
      }
      button.classList.toggle("held", active(button.dataset.drive));
      peak = Math.max(peak, touches.size);
    };
    button.onpointerdown = (e) => update(e, true);
    button.onpointerup =
      button.onpointercancel =
      button.onlostpointercapture =
        (e) => update(e, false);
  }
  window.addEventListener("blur", clear);

  return {
    active,
    clear,
    reset() {
      peak = 0;
      clear();
    },
    get peak() {
      return peak;
    },
  };
}

function createSessionState() {
  return {
    cars: [],
    points: [],
    lastWeather: -1,
    lastRadio: -1,
    lastFrame: -1,
    dirtyFrame: false,
    ended: false,
    active: false,
    frames: 0,
    input: 0,
    steer: 0,
    minGrip: 1,
    lastOrder: "",
    lastLap: {},
    finishedMarked: new Set(),
    lastScene: null,
    log: [],
  };
}

export function createDriving({
  count,
  tires,
  go,
  lane,
  weather,
  recordRole,
  getSession,
  getProfile,
  getStarted,
  isOverlayOpen,
  onLaunchCars,
  onPitEntry,
  onSampleCar,
  onRaceFinished,
}) {
  const jvm = globalThis.raceJVM;
  const crew = globalThis.Opal.RaceEngineer;
  const cil = createCilEvaluator({ advance: decodeBase64("pit-cil") });
  const advancePit = (...args) => cil("advance", args);
  const touch = createTouchPad();

  let run = createSessionState();
  let autoDrive = $("shared-driver").checked;

  function mark(time, text) {
    run.dirtyFrame = true;
    const ms = Math.round(time * 1000);
    go.mark(ms, text);
    count("Go");
    run.log.push([ms, text]);
  }

  function canRequestPit() {
    const player = run.cars.find((c) => c.isPlayer);
    return Boolean(
      !autoDrive &&
        getStarted() &&
        !run.ended &&
        player &&
        !player.finished &&
        player.pitPhase < 2,
    );
  }

  function syncPitCallState() {
    $("pit-call").disabled = !canRequestPit();
  }

  $("shared-driver").onchange = (e) => {
    autoDrive = e.target.checked;
    touch.clear();
    syncPitCallState();
    e.target.blur();
  };

  function requestPit(compound) {
    if (!canRequestPit()) return;
    const player = run.cars.find((c) => c.isPlayer);
    player.wanted = compound;
    $("pit-call").textContent = `Box requested · ${compound ? "wets" : "slicks"}`;
    $("pit-call").blur();
  }

  $("pit-call").onclick = () => requestPit(+$("tire-choice").value);
  window.addEventListener("keydown", (e) => {
    if (
      e.code !== "KeyP" ||
      e.repeat ||
      e.ctrlKey ||
      e.metaKey ||
      e.altKey ||
      isOverlayOpen() ||
      isEditableTarget(e.target)
    ) {
      return;
    }
    requestPit(+$("tire-choice").value);
  });

  function driveCar(car, time, localWater, sec) {
    const spec = SESSIONS[getSession()];
    const sample = (car.s + jvm.lookAhead(car.speed)) % run.points.length;
    const target = lane.frame(sample);

    let gap = run.points.length;
    let offset = 0;
    for (const other of run.cars) {
      if (other === car || other.pitPhase >= 2 || other.finished) continue;
      const ahead = (other.s - car.s + run.points.length) % run.points.length;
      if (ahead > 0 && ahead < gap) {
        gap = ahead;
        offset = other.lat;
      }
    }

    const mayPit =
      !car.finished &&
      spec.allowPit &&
      car.pitPhase === 0 &&
      time - car.planAt > 0.65;
    const profile = getProfile();
    const command = jvm.drive(
      target.x - car.x,
      target.y - car.y,
      target.nx,
      target.ny,
      car.angle,
      car.speed,
      car.lat,
      gap,
      offset,
      profile[Math.floor((car.s + 3) % run.points.length)],
      car.grip,
      weather.sectorCap(sec),
      time,
      localWater,
      weather.forecastMean(),
      clamp(spec.laps + 1 - car.lap - car.s / TRACK_STATIONS, 0, spec.laps),
      car.wear,
      car.compound,
      Number(mayPit),
      Number(car.finished),
    );

    const pedal = (((command >>> 10) & 2047) - 1000) / 1000;
    car.steer = ((command & 1023) - 500) / 500;
    car.throttle = Math.max(0, pedal);
    car.brake = Math.max(0, -pedal);
    car.handbrake = !!(command & (1 << 21));

    const order = (command >>> 22) & 3;
    if (mayPit) {
      car.wanted = order - 1;
      car.planAt = time;
    }
    if (!car.finished) {
      car.aiTicks++;
      car.aiPassing[(command >>> 24) & 3]++;
      if (order) car.aiOrders++;
    }
    recordRole("Java", [car.name, command]);
    count("Java");
  }

  function placeCarOnPitLane(car, station) {
    const lateralAt = (t) => {
      const q = clamp(
        (t - car.pitAnchor) / Math.max(0.1, PIT_MERGE_END - car.pitAnchor),
        0,
        1,
      );
      return (
        lane.service(t, car.stallIndex) +
        car.pitStartLat * (1 - q * q * (3 - 2 * q))
      );
    };
    const lateral = lateralAt(station);
    const p = lane.at(station, lateral);
    const q = lane.at(station + 0.04, lateralAt(station + 0.04));
    Object.assign(car, {
      x: p.x,
      y: p.y,
      angle: Math.atan2(q.y - p.y, q.x - p.x),
      s: station,
      segIdx: Math.floor(station),
      lat: lateral,
    });
  }

  function pitTravelTimes(car, boxStation) {
    const travelIn =
      ((boxStation - car.pitAnchor) * STATION_METERS) / PIT_SPEED +
      PIT_APPROACH_PAD;
    const travelOut =
      ((PIT_EXIT_STATION - boxStation) * STATION_METERS) / PIT_SPEED +
      PIT_APPROACH_PAD;
    return { travelIn, travelOut };
  }

  function stepPitStop(car, time, dt) {
    const prevPhase = car.pitPhase;
    const ms = Math.round((time - car.phaseSince) * 1000);
    const atEntry =
      car.s >= PIT_ENTRY_START &&
      car.s < PIT_ENTRY_END &&
      car.lap >= 1 &&
      car.speed > 12;

    let boxStation = 0;
    let travelIn = 1;
    let travelOut = 1;
    let crewClock = ms;
    if (prevPhase >= 2) {
      boxStation = lane.station(car.stallIndex);
      ({ travelIn, travelOut } = pitTravelTimes(car, boxStation));
      if (prevPhase === 2) crewClock = Math.round((ms * 0.5) / travelIn);
      else if (prevPhase === 4) crewClock = Math.round((ms * 0.6) / travelOut);
    }

    const nextPhase = advancePit(
      prevPhase,
      Number(!car.finished && car.wanted >= 0),
      Number(atEntry),
      crewClock,
    );
    count("C#");

    if (nextPhase !== prevPhase) {
      car.pitPhase = nextPhase;
      car.phaseSince = time;
      if (nextPhase === 2) {
        onPitEntry(car);
        car.pitAnchor = car.s;
        car.pitStartLat = car.lat - lane.service(car.s, car.stallIndex);
        car.angVel = 0;
        boxStation = lane.station(car.stallIndex);
        ({ travelIn, travelOut } = pitTravelTimes(car, boxStation));
      } else if (nextPhase === 4) {
        car.compound = car.wanted;
        car.wanted = -1;
        car.wear = 0;
        car.stops++;
      } else if (nextPhase === 0) {
        placeCarOnPitLane(car, PIT_EXIT_STATION);
        car.speed = PIT_SPEED;
        car.vx = PIT_SPEED * Math.cos(car.angle);
        car.vy = PIT_SPEED * Math.sin(car.angle);
        car.angVel = 0;
        if (car.isPlayer) $("pit-call").textContent = "Call pit stop";
      }
      if (car.isPlayer) syncPitCallState();
      const phaseNotes = [
        "Rejoined",
        "Pit request",
        "Pit entry",
        "Crew servicing",
        car.compound ? "Wets fitted" : "Slicks fitted",
      ];
      mark(time, `${car.name} · ${phaseNotes[nextPhase]}`);
      recordRole("C#", [
        car.name,
        PIT_PHASE_NAMES[prevPhase],
        PIT_PHASE_NAMES[nextPhase],
      ]);
    }

    if (car.pitPhase < 2) return false;
    const elapsed = time - car.phaseSince;
    const q = clamp(
      elapsed / (car.pitPhase === 4 ? travelOut : travelIn),
      0,
      1,
    );
    let station = boxStation;
    if (car.pitPhase === 2) {
      station =
        car.pitAnchor + (boxStation - car.pitAnchor) * (q + q * q - q * q * q);
    } else if (car.pitPhase === 4) {
      station =
        boxStation + (PIT_EXIT_STATION - boxStation) * (2 * q * q - q * q * q);
    }
    const prevX = car.x;
    const prevY = car.y;
    placeCarOnPitLane(car, station);
    car.vx = (car.x - prevX) / dt;
    car.vy = (car.y - prevY) / dt;
    car.speed = car.pitPhase === 3 ? 0 : Math.hypot(car.vx, car.vy);
    car.brakingVisual = car.pitPhase === 3;
    car.handbrake = false;
    return true;
  }

  function recordFrame(time, isFinal) {
    const raw = run.cars.flatMap((c) => [
      c.x,
      c.y,
      c.angle,
      (c.rank << 4) | (c.pitPhase > 1 ? 2 : 0) | c.compound,
    ]);
    run.frames = go.record(
      Math.round(time * 1000),
      Math.round(100 * weather.peakCurrentWater()),
      weather.flagMask(),
      raw,
      isFinal,
    );
    count("Go");
    run.lastFrame = time;
    run.lastScene = raw;
    run.dirtyFrame = false;
  }

  return {
    get autoDrive() {
      return autoDrive;
    },
    get complete() {
      return run.ended;
    },
    get active() {
      return run.active && !run.ended;
    },
    syncPitCallState,
    reset(field, track) {
      run = createSessionState();
      run.cars = field;
      run.points = track;
      run.cars.forEach((car, i) => initCarDrivingState(car, i));
      touch.reset();
      go.reset();
      $("pit-call").textContent = "Call pit stop";
      syncPitCallState();
      $("touch-controls").hidden = true;
      $("radio-msg").textContent = "Pit wall ready.";
      $("tire-status").textContent = "Slicks · fresh";
      $("tire-choice").value = "1";
      weather.reset(run.cars, mark);
      recordFrame(0, false);
    },
    tick(time) {
      if (run.ended) return;
      if (!run.active) {
        onLaunchCars(run.cars);
        run.active = true;
        mark(0, "Lights out");
        $("touch-controls").hidden = false;
        syncPitCallState();
      }
      if (time - run.lastWeather >= 0.16) {
        weather.sample(time, run.cars, mark);
        run.lastWeather = time;
      }
    },
    gridGas(key) {
      const pedal = jvm.pedals(Number(touch.active("gas")), Number(key));
      count("Kotlin");
      return !!(pedal & 1);
    },
    controls(car, left, right, throttle, brake, drift, dt) {
      const touchMask =
        Number(touch.active("gas")) |
        (Number(touch.active("brake")) << 1) |
        (Number(touch.active("drift")) << 2);
      const keyMask =
        Number(throttle) | (Number(brake) << 1) | (Number(drift) << 2);
      run.steer = jvm.axis(
        Number(left || touch.active("left")),
        Number(right || touch.active("right")),
        run.steer,
        dt,
      );
      run.input = jvm.pedals(touchMask, keyMask);
      count("Kotlin");
      car.steer = run.steer;
      car.throttle = run.input & 1;
      car.brake = (run.input >> 1) & 1;
      car.handbrake = !!(run.input & 4);
      recordRole("Kotlin", [run.steer, run.input]);
    },
    vehicle(car, time, dt) {
      const sec = sectorOf(car.s);
      const localWater = weather.waterAt(sec);
      car.wear = tires.wearStep(
        car.wear,
        car.speed,
        car.steer,
        localWater,
        car.compound,
        dt,
      );
      car.grip = tires.tireGrip(localWater, car.wear, car.compound);
      count("C++");
      run.minGrip = Math.min(run.minGrip, car.grip);
      if (car.isPlayer) recordRole("C++", car.grip);

      if ((!car.isPlayer || autoDrive || car.finished) && car.pitPhase < 2) {
        driveCar(car, time, localWater, sec);
      }
      return stepPitStop(car, time, dt);
    },
    cap(car) {
      return weather.sectorCap(sectorOf(car.s));
    },
    telemetry(field, player, time, summary, tower) {
      if (!run.active || run.ended) return;
      for (const car of field) onSampleCar(car);

      const sec = sectorOf(player.s);
      if (time - run.lastRadio > 0.3) {
        const own = tower.find((t) => t.driver === player.name);
        const ahead = tower.find(
          (t) =>
            t.lap === own?.lap &&
            t.sector === own?.sector &&
            t.elapsed < own.elapsed,
        );
        const delta = ahead && own ? own.elapsed - ahead.elapsed : 0;
        const gain =
          summary.gains[0]?.driver === player.name ? summary.gains[0].gain : 0;
        const radio = crew.$call(
          weather.forecastAt(sec),
          gain,
          player.pitPhase,
          player.compound,
          player.lap,
          delta,
        );
        $("radio-msg").textContent = radio;
        count("Ruby");
        recordRole("Ruby", radio);
        $("tire-status").textContent =
          `${player.compound ? "Wets" : "Slicks"} · ${Math.round(player.grip * 100)}% grip`;
        $("weather-now").textContent = weather.labelAt(sec);
        syncPitCallState();
        run.lastRadio = time;
      }

      const leader = field.find((c) => c.rank === 1)?.name;
      if (run.lastOrder && leader !== run.lastOrder) {
        mark(time, `${leader} takes the lead`);
      }
      run.lastOrder = leader;

      const spec = SESSIONS[getSession()];
      for (const car of field) {
        if (car.finished) {
          if (!run.finishedMarked.has(car.name)) {
            run.finishedMarked.add(car.name);
            mark(time, `${car.name} · Finish`);
          }
          continue;
        }
        if (
          run.lastLap[car.name] !== car.lap &&
          car.lap > 1 &&
          spec.recordsRound
        ) {
          mark(time, `${car.name} · Lap ${car.lap}`);
        }
        run.lastLap[car.name] = car.lap;
      }

      const allDone = field.every((c) => c.finished);
      if (allDone || run.dirtyFrame || time - run.lastFrame >= 0.098) {
        recordFrame(time, allDone || run.dirtyFrame);
      }
      if (player.finished) $("touch-controls").hidden = true;
      if (allDone) {
        run.ended = true;
        syncPitCallState();
        if (spec.recordsRound) {
          onRaceFinished(run.points, run.cars, Math.round(time * 1000));
        }
      }
    },
    inspect(lastRoles, replay) {
      return {
        ...weather.inspect(),
        ai: Object.fromEntries(
          run.cars.map((c) => [
            c.name,
            {
              entry: "Strategy.drive",
              ticks: c.aiTicks,
              pitOrders: c.aiOrders,
              passing: c.aiPassing.slice(),
            },
          ]),
        ),
        minGrip: run.minGrip,
        lastRoles: { ...lastRoles },
        frames: run.frames,
        events: run.log.slice(),
        lastScene: run.lastScene?.slice(),
        peakTouches: touch.peak,
        replay,
      };
    },
  };
}
