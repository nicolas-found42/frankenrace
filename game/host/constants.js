import manifest from "./languages-manifest.json";

const MAX_CAR_SPEED = 635;
const MAX_KMH = 240;

export const TRACK_STATIONS = 320;
export const SECTOR_COUNT = 6;
export const RAIL_WIDTH = 294;
export const WIDE_LAYOUT_MIN = 1000;
export const COUNTDOWN_SECONDS = 3.25;
export const KMH_PER_UNIT = MAX_KMH / MAX_CAR_SPEED;
export const YELLOW_SPEED_CAP = 430;
export const CLEAR_SPEED_CAP = 999;
export const WORLD_BOUNDS = [-2080, -1730, 4200, 3400];
export const ROSTER = ["YOU", "NOVA", "APEX", "VOLT"];
export const SEASON_STORAGE_KEY = "frankenrace-season-v2";
export const MAX_SEASON_BYTES = 1048576;
export const PIT_PHASE_NAMES = ["Track", "Requested", "Lane", "Service", "Exit"];
export const LANGUAGE_ROLES = manifest;

export const SESSIONS = {
  Practice: {
    code: 0,
    laps: 1,
    allowPit: false,
    qualifying: false,
    recordsRound: false,
    next: "Qualifying",
    nextLabel: "Begin qualifying →",
    clearOnNext: false,
  },
  Qualifying: {
    code: 1,
    laps: 1,
    allowPit: false,
    qualifying: true,
    recordsRound: false,
    next: "Grand Prix",
    nextLabel: "Start Grand Prix →",
    clearOnNext: false,
  },
  "Grand Prix": {
    code: 2,
    laps: 3,
    allowPit: true,
    qualifying: false,
    recordsRound: true,
    next: "Grand Prix",
    nextLabel: "Race again →",
    clearOnNext: true,
  },
};
