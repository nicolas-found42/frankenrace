import { rain, wetness } from "../prebuilt/runtimes/weather.js";
import {
  CLEAR_SPEED_CAP,
  SECTOR_COUNT,
  SESSIONS,
  YELLOW_SPEED_CAP,
} from "./constants.js";
import { $, src } from "./dom.js";
import { sectorOf } from "./math.js";

function createLuaMarshal(source) {
  const { lua, lauxlib, to_luastring } = globalThis.fengari;
  const state = lauxlib.luaL_newstate();
  if (
    lauxlib.luaL_loadstring(state, to_luastring(source)) !== lua.LUA_OK ||
    lua.lua_pcall(state, 0, 1, 0) !== lua.LUA_OK
  ) {
    throw new Error("Unable to load race marshal");
  }
  return function evaluate(water, blocked, previous) {
    lua.lua_pushvalue(state, 1);
    lua.lua_pushnumber(state, water);
    lua.lua_pushboolean(state, blocked);
    lua.lua_pushinteger(state, previous);
    if (lua.lua_pcall(state, 3, 1, 0) !== lua.LUA_OK) {
      throw new Error("Marshal ruling failed");
    }
    const verdict = lua.lua_tointeger(state, -1);
    lua.lua_pop(state, 1);
    return verdict;
  };
}

export function createWeather({ count, getSession, getDrill, recordRole }) {
  const marshal = createLuaMarshal(src("lua"));

  let water = Array(SECTOR_COUNT).fill(0);
  let forecast = water.slice();
  let showers = water.slice();
  let flags = water.slice();
  let maxWater = 0;
  let seenRain = false;
  let weatherMode = $("track-weather").value;
  let observedTime = 0;
  let latestCars = [];
  let latestOnEvent = () => {};

  function labelAt(sector) {
    const kind =
      showers[sector] > 0.08
        ? "Rain"
        : water[sector] > 0.12
          ? "Damp"
          : "Dry";
    return `${kind} · S${sector + 1}`;
  }

  function syncWeatherLabel() {
    const player = latestCars.find((c) => c.isPlayer);
    if (observedTime > 0 && player) {
      $("weather-now").textContent = labelAt(sectorOf(player.s));
      return;
    }
    $("weather-now").textContent =
      Math.max(...showers) > 0.08
        ? "Rain"
        : Math.max(...water) > 0.12
          ? "Damp"
          : "Dry";
  }

  function sample(time, cars = latestCars, onEvent = latestOnEvent) {
    observedTime = time;
    latestCars = cars;
    latestOnEvent = onEvent;

    const activeDrill = getDrill();
    if (activeDrill) {
      water = Array(SECTOR_COUNT).fill(activeDrill.water);
      forecast = water.slice();
      showers = water.slice();
    } else if (weatherMode !== "session") {
      const fixed = weatherMode === "rain" ? 17 : 0;
      const model = weatherMode === "rain" ? 2 : 0;
      water = Array.from({ length: SECTOR_COUNT }, (_, i) =>
        wetness(fixed, i, model),
      );
      forecast = water.slice();
      showers = Array.from({ length: SECTOR_COUNT }, (_, i) =>
        rain(fixed, i, model),
      );
      count("Python");
    } else {
      const sessionCode = SESSIONS[getSession()].code;
      water = Array.from({ length: SECTOR_COUNT }, (_, i) =>
        wetness(time, i, sessionCode),
      );
      forecast = Array.from({ length: SECTOR_COUNT }, (_, i) =>
        wetness(time + 6, i, sessionCode),
      );
      showers = Array.from({ length: SECTOR_COUNT }, (_, i) =>
        rain(time, i, sessionCode),
      );
      count("Python");
    }

    maxWater = Math.max(maxWater, ...water);
    recordRole("Python", water.slice());

    const prevFlags = flags;
    flags = water.map((w, i) => {
      const blocked = cars.some(
        (c) =>
          !c.finished &&
          c.pitPhase < 2 &&
          c.speed < 25 &&
          Math.abs(c.lat) > 63 &&
          sectorOf(c.s) === i &&
          time > 5,
      );
      const verdict = marshal(w, blocked, prevFlags[i] || 0);
      count("Lua");
      return verdict;
    });
    recordRole("Lua", flags.slice());

    if (time > 0) {
      for (let i = 0; i < SECTOR_COUNT; i++) {
        if (flags[i] !== prevFlags[i]) {
          onEvent(
            time,
            `S${i + 1}${flags[i] ? " · Yellow flag" : " · Green flag"}`,
          );
        }
      }
      if (!seenRain && Math.max(...showers) > 0.04) {
        seenRain = true;
        onEvent(time, "Rain reaches the circuit");
      }
    }

    const strip = $("weather-strip");
    [...strip.children].forEach((node, i) => {
      const pct = Math.round(100 * water[i]);
      node.style.setProperty("--water", `${pct}%`);
      node.classList.toggle("yellow", !!flags[i]);
      node.title = `Sector ${i + 1} · ${pct}% water${flags[i] ? " · yellow flag" : ""}`;
      node.setAttribute("aria-label", node.title);
    });
    syncWeatherLabel();
  }

  $("track-weather").onchange = (e) => {
    weatherMode = e.target.value;
    sample(observedTime);
  };

  return {
    reset(cars, onEvent) {
      water = Array(SECTOR_COUNT).fill(0);
      forecast = water.slice();
      showers = water.slice();
      flags = water.slice();
      maxWater = 0;
      seenRain = false;
      sample(0, cars, onEvent);
    },
    sample,
    waterAt(sector) {
      return water[sector] || 0;
    },
    waterLevels() {
      return water;
    },
    forecastAt(sector) {
      return forecast[sector] || 0;
    },
    forecastMean() {
      return forecast.reduce((sum, v) => sum + v, 0) / SECTOR_COUNT;
    },
    flagMask() {
      return flags.reduce((acc, flag, i) => acc | ((flag ? 1 : 0) << i), 0);
    },
    peakCurrentWater() {
      return Math.max(...water);
    },
    sectorCap(sector) {
      return flags[sector] ? YELLOW_SPEED_CAP : CLEAR_SPEED_CAP;
    },
    labelAt,
    drawRain(ctx, w, h, time, car, view, active) {
      if (!active && weatherMode !== "rain") return;
      const amount = showers[sectorOf(car.s)] || 0;
      if (amount < 0.012) return;
      ctx.save();
      ctx.fillStyle = `rgba(78,114,143,${0.11 * amount})`;
      ctx.fillRect(0, 0, w, h);
      ctx.lineWidth = 0.72;
      ctx.strokeStyle = `rgba(217,239,252,${0.09 + 0.17 * amount})`;
      ctx.beginPath();
      const drops = Math.ceil((view === "wide" ? 36 : 82) * amount);
      for (let i = 0; i < drops; i++) {
        const x = ((i * 197 + time * 122) % (w + 14)) - 14;
        const y = ((i * 79 + time * (455 + (i % 5) * 22)) % (h + 18)) - 18;
        ctx.moveTo(x, y);
        ctx.lineTo(x - 2.3, y + 8);
      }
      ctx.stroke();
      ctx.restore();
    },
    inspect() {
      return {
        water: water.slice(),
        flags: flags.slice(),
        forecast: forecast.slice(),
        showers: showers.slice(),
        maxWater,
      };
    },
  };
}
