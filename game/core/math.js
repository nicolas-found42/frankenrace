const TAU = Math.PI * 2;
const TRACK_N = 320;
const ROAD_HALF_W = 88;
const NUM_CP = 6;
const CP_INDICES = [0, 53, 107, 160, 213, 267];
const CAR_LEN = 46;
const CAR_WID = 24;
const MAX_SPEED = 635;
const COUNTDOWN_SECONDS = 3.25;

function clamp(v, lo, hi) {
  return v < lo ? lo : v > hi ? hi : v;
}

function lerp(a, b, t) {
  return a + (b - a) * t;
}

function normAngle(a) {
  while (a > Math.PI) a -= TAU;
  while (a < -Math.PI) a += TAU;
  return a;
}

function pad2(n) {
  return n < 10 ? "0" + n : "" + n;
}

function formatTime(sec) {
  if (!(sec >= 0) || !isFinite(sec)) return "--:--.--";
  const hundredths = Math.round(sec * 100);
  const mins = Math.floor(hundredths / 6000);
  const s = Math.floor(hundredths / 100) % 60;
  const cs = hundredths % 100;
  return pad2(mins) + ":" + pad2(s) + "." + pad2(cs);
}

function rrect(c, x, y, w, h, r) {
  const rr = Math.min(r, w * 0.5, h * 0.5);
  c.beginPath();
  c.moveTo(x + rr, y);
  c.arcTo(x + w, y, x + w, y + h, rr);
  c.arcTo(x + w, y + h, x, y + h, rr);
  c.arcTo(x, y + h, x, y, rr);
  c.arcTo(x, y, x + w, y, rr);
  c.closePath();
}

function ordinal(n) {
  if (n === 1) return "1st";
  if (n === 2) return "2nd";
  if (n === 3) return "3rd";
  return n + "th";
}
