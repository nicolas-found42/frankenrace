import { SECTOR_COUNT, TRACK_STATIONS } from "./constants.js";

export function clamp(value, lo, hi) {
  return Math.max(lo, Math.min(hi, value));
}

export function wrapIndex(index, period) {
  return ((index % period) + period) % period;
}

export function wrapDelta(from, to, period) {
  let d = to - from;
  if (d > period / 2) d -= period;
  if (d < -period / 2) d += period;
  return d;
}

export function sectorOf(station) {
  return clamp(
    Math.floor((station * SECTOR_COUNT) / TRACK_STATIONS),
    0,
    SECTOR_COUNT - 1,
  );
}

export function formatTime(seconds) {
  if (!(seconds >= 0) || !Number.isFinite(seconds)) return "--:--.--";
  const cs = Math.round(seconds * 100);
  const mins = Math.floor(cs / 6000);
  const secs = String(Math.floor(cs / 100) % 60).padStart(2, "0");
  const hundredths = String(cs % 100).padStart(2, "0");
  return `${mins}:${secs}.${hundredths}`;
}
