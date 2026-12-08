const CTRL_PTS = [
  [80, 640],
  [560, 640],
  [980, 480],
  [1160, 100],
  [960, -240],
  [920, -580],
  [660, -850],
  [180, -880],
  [-140, -620],
  [-430, -480],
  [-820, -560],
  [-1120, -260],
  [-1120, 220],
  [-860, 560],
  [-460, 640],
];

function catmullRom(p0, p1, p2, p3, t) {
  const t2 = t * t;
  const t3 = t2 * t;
  const x =
    0.5 *
    (2 * p1[0] +
      (-p0[0] + p2[0]) * t +
      (2 * p0[0] - 5 * p1[0] + 4 * p2[0] - p3[0]) * t2 +
      (-p0[0] + 3 * p1[0] - 3 * p2[0] + p3[0]) * t3);
  const y =
    0.5 *
    (2 * p1[1] +
      (-p0[1] + p2[1]) * t +
      (2 * p0[1] - 5 * p1[1] + 4 * p2[1] - p3[1]) * t2 +
      (-p0[1] + 3 * p1[1] - 3 * p2[1] + p3[1]) * t3);
  return [x, y];
}

function createTrack() {
  const trackPts = [];
  const trackTan = [];
  const trackNorm = [];
  const trackCurv = [];
  const aiTargetSpeed = [];
  const curbSegments = [];
  let trackTotalLen = 0;
  let segLen = 20;
  const bounds = { minX: 1e9, maxX: -1e9, minY: 1e9, maxY: -1e9 };

  function buildTrack() {
    const raw = [];
    const nc = CTRL_PTS.length;
    const sub = 40;
    for (let i = 0; i < nc; i++) {
      const p0 = CTRL_PTS[(i - 1 + nc) % nc];
      const p1 = CTRL_PTS[i];
      const p2 = CTRL_PTS[(i + 1) % nc];
      const p3 = CTRL_PTS[(i + 2) % nc];
      for (let s = 0; s < sub; s++) {
        raw.push(catmullRom(p0, p1, p2, p3, s / sub));
      }
    }
    const cum = [0];
    for (let i = 0; i < raw.length; i++) {
      const a = raw[i];
      const b = raw[(i + 1) % raw.length];
      cum.push(cum[i] + Math.hypot(b[0] - a[0], b[1] - a[1]));
    }
    trackTotalLen = cum[raw.length];
    segLen = trackTotalLen / TRACK_N;
    let j = 0;
    for (let k = 0; k < TRACK_N; k++) {
      const target = (k / TRACK_N) * trackTotalLen;
      while (j < raw.length - 1 && cum[j + 1] < target) j++;
      const sl = cum[j + 1] - cum[j];
      const t = sl > 0 ? (target - cum[j]) / sl : 0;
      const a = raw[j];
      const b = raw[(j + 1) % raw.length];
      trackPts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    for (let i = 0; i < TRACK_N; i++) {
      const prev = trackPts[(i - 1 + TRACK_N) % TRACK_N];
      const next = trackPts[(i + 1) % TRACK_N];
      const dx = next[0] - prev[0];
      const dy = next[1] - prev[1];
      const len = Math.hypot(dx, dy) || 1;
      const tx = dx / len;
      const ty = dy / len;
      trackTan.push([tx, ty]);
      trackNorm.push([-ty, tx]);
    }
    for (let i = 0; i < TRACK_N; i++) {
      const tPrev = trackTan[(i - 2 + TRACK_N) % TRACK_N];
      const tNext = trackTan[(i + 2) % TRACK_N];
      const a1 = Math.atan2(tPrev[1], tPrev[0]);
      const a2 = Math.atan2(tNext[1], tNext[0]);
      const da = normAngle(a2 - a1);
      trackCurv.push(da / (4 * segLen));
    }
    for (let i = 0; i < TRACK_N; i++) {
      let maxAbsC = 0;
      for (let k = -2; k <= 6; k++) {
        const c = Math.abs(trackCurv[(i + k + TRACK_N) % TRACK_N]);
        if (c > maxAbsC) maxAbsC = c;
      }
      aiTargetSpeed.push(Weekend.corner(maxAbsC));
    }
    for (let pass = 0; pass < 2; pass++) {
      for (let i = TRACK_N - 1; i >= 0; i--) {
        const nextIdx = (i + 1) % TRACK_N;
        const allowed = Math.sqrt(
          aiTargetSpeed[nextIdx] * aiTargetSpeed[nextIdx] + 2 * 520 * segLen,
        );
        if (allowed < aiTargetSpeed[i]) aiTargetSpeed[i] = allowed;
      }
    }
  }

  function buildScenery() {
    for (let i = 0; i < TRACK_N; i++) {
      const p = trackPts[i];
      if (p[0] < bounds.minX) bounds.minX = p[0];
      if (p[0] > bounds.maxX) bounds.maxX = p[0];
      if (p[1] < bounds.minY) bounds.minY = p[1];
      if (p[1] > bounds.maxY) bounds.maxY = p[1];
      const c = trackCurv[i];
      if (Math.abs(c) > 0.0017) {
        curbSegments.push({ idx: i, side: c > 0 ? 1 : -1 });
      }
      const cBehind = trackCurv[(i - 5 + TRACK_N) % TRACK_N];
      if (Math.abs(cBehind) > 0.0023) {
        curbSegments.push({ idx: i, side: cBehind > 0 ? -1 : 1 });
      }
    }
  }

  function findClosest(x, y, start, count, state) {
    for (let step = 0; step < count; step++) {
      const i = (start + step + TRACK_N) % TRACK_N;
      const a = trackPts[i];
      const b = trackPts[(i + 1) % TRACK_N];
      const abx = b[0] - a[0];
      const aby = b[1] - a[1];
      const ab2 = abx * abx + aby * aby || 1;
      const t = clamp(((x - a[0]) * abx + (y - a[1]) * aby) / ab2, 0, 1);
      const cx = a[0] + abx * t;
      const cy = a[1] + aby * t;
      const d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
      if (d2 < state.d2) {
        state.d2 = d2;
        state.i = i;
        state.t = t;
      }
    }
  }

  function queryTrack(x, y, hintIdx) {
    const best = { i: 0, t: 0, d2: 1e18 };
    if (hintIdx !== undefined && hintIdx >= 0) {
      findClosest(x, y, hintIdx - 24, 49, best);
    }
    if (best.d2 > 240 * 240) {
      findClosest(x, y, 0, TRACK_N, best);
    }
    const bestI = best.i;
    const bestT = best.t;
    const iNext = (bestI + 1) % TRACK_N;
    const a = trackPts[bestI];
    const b = trackPts[iNext];
    const cx = a[0] + (b[0] - a[0]) * bestT;
    const cy = a[1] + (b[1] - a[1]) * bestT;
    let nx = lerp(trackNorm[bestI][0], trackNorm[iNext][0], bestT);
    let ny = lerp(trackNorm[bestI][1], trackNorm[iNext][1], bestT);
    const nLen = Math.hypot(nx, ny) || 1;
    nx /= nLen;
    ny /= nLen;
    const tx = ny;
    const ty = -nx;
    const lat = (x - cx) * nx + (y - cy) * ny;
    let s = bestI + bestT;
    if (s >= TRACK_N) s -= TRACK_N;
    return {
      segIdx: bestI,
      s: s,
      cx: cx,
      cy: cy,
      tx: tx,
      ty: ty,
      nx: nx,
      ny: ny,
      lat: lat,
    };
  }

  function sampleTrackAtS(s, laneOffset) {
    let ws = s % TRACK_N;
    if (ws < 0) ws += TRACK_N;
    const i = Math.floor(ws) % TRACK_N;
    const t = ws - Math.floor(ws);
    const i2 = (i + 1) % TRACK_N;
    const cx = lerp(trackPts[i][0], trackPts[i2][0], t);
    const cy = lerp(trackPts[i][1], trackPts[i2][1], t);
    let nx = lerp(trackNorm[i][0], trackNorm[i2][0], t);
    let ny = lerp(trackNorm[i][1], trackNorm[i2][1], t);
    const nl = Math.hypot(nx, ny) || 1;
    nx /= nl;
    ny /= nl;
    return {
      x: cx + nx * (laneOffset || 0),
      y: cy + ny * (laneOffset || 0),
      angle: Math.atan2(-nx, ny),
    };
  }

  buildTrack();
  Weekend.track(trackPts, aiTargetSpeed);
  buildScenery();
  Weekend.setKerbs(curbSegments);

  return {
    pts: trackPts,
    tan: trackTan,
    bounds: bounds,
    queryTrack: queryTrack,
    sampleTrackAtS: sampleTrackAtS,
  };
}
