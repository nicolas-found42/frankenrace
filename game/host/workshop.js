import { Bash } from "just-bash/browser";
import { KMH_PER_UNIT, TRACK_STATIONS } from "./constants.js";
import { $, src } from "./dom.js";
import { clamp } from "./math.js";

export async function createWorkshop({
  count,
  lane,
  getSession,
  onStartDrill,
}) {
  const shell = new Bash();
  async function loadPreset(weather) {
    const out = await shell.exec(src("bash"), { env: { SURFACE: weather } });
    if (out.exitCode !== 0) {
      throw new Error(`Practice script failed: ${out.stderr}`);
    }
    const [station, speed, lateral, tire, water] = out.stdout.trim().split(/\s+/);
    count("Bash");
    return {
      station: +station,
      speed: +speed,
      lateral: +lateral,
      tire,
      water: +water / 100,
    };
  }

  const [dryDrill, wetDrill] = await Promise.all([
    loadPreset("dry"),
    loadPreset("wet"),
  ]);
  const drills = { dry: dryDrill, wet: wetDrill };

  const previousBin = new Map();
  const lapBuffers = new Map();
  const laps = [];
  let drill = null;
  let pendingDrillLaunch = false;

  $("run-drill").onclick = () => {
    drill = drills[$("drill-weather").value];
    onStartDrill();
  };

  document.addEventListener("dart-plot", () => count("Dart"));

  function publishLaps() {
    document.dispatchEvent(
      new CustomEvent("lap-data", { detail: JSON.stringify(laps) }),
    );
  }

  return {
    get drill() {
      return drill;
    },
    clearDrill() {
      drill = null;
      $("drill-state").textContent = "";
    },
    reset() {
      pendingDrillLaunch = !!drill;
      previousBin.clear();
      lapBuffers.clear();
      const tireLabel = drill?.tire === "wet" ? "wets" : "slicks";
      $("drill-state").textContent = drill
        ? `Turn drill · ${drill.water ? "wet" : "dry"} · ${tireLabel}`
        : "";
    },
    applyDrill(cars) {
      if (!pendingDrillLaunch || !drill) return false;
      pendingDrillLaunch = false;
      [...cars]
        .sort((a, b) => Number(b.isPlayer) - Number(a.isPlayer))
        .forEach((car, i) => {
          const s = drill.station - 2.4 * i;
          const lat = i === 0 ? drill.lateral : i % 2 ? 18 : -18;
          const pose = lane.at(s, lat);
          Object.assign(car, {
            x: pose.x,
            y: pose.y,
            angle: pose.angle,
            segIdx: Math.floor(s),
            s,
            lat,
            speed: drill.speed,
            vx: Math.cos(pose.angle) * drill.speed,
            vy: Math.sin(pose.angle) * drill.speed,
            compound: Number(drill.tire === "wet"),
          });
        });
      return true;
    },
    sampleCar(car) {
      if (car.finished || (car.s > 300 && !previousBin.has(car.name))) return;
      const bin = clamp(Math.floor((car.s / TRACK_STATIONS) * 100), 0, 99);
      const lapKey = `${car.name}/${car.lap}`;
      const binKey = `${lapKey}/${bin}`;
      if (previousBin.get(car.name) === binKey) return;
      previousBin.set(car.name, binKey);

      let buf = lapBuffers.get(lapKey);
      if (!buf) {
        buf = [];
        lapBuffers.set(lapKey, buf);
      }
      if (!buf.length || bin > buf.at(-1)[0]) {
        buf.push([
          bin,
          Math.round(car.speed * KMH_PER_UNIT),
          Math.round(100 * car.throttle),
          Math.round(100 * car.brake),
        ]);
      }
    },
    recordLap(car, lap) {
      const key = `${car.name}/${lap}`;
      const samples = lapBuffers.get(key);
      if (samples?.length > 1) {
        laps.push({
          label: `${drill ? "Drill" : getSession()} · ${car.name} L${lap}`,
          samples,
        });
        if (laps.length > 64) laps.shift();
        lapBuffers.delete(key);
        publishLaps();
      }
    },
    inspect() {
      return { laps: laps.length, drills, drill };
    },
  };
}
