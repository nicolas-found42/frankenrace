import { TRACK_STATIONS } from "./constants.js";
import { wrapIndex } from "./math.js";

export function createLane(module, count) {
  let track = [];

  function frame(s) {
    const floorS = Math.floor(s);
    const i = wrapIndex(floorS, TRACK_STATIONS);
    const a = track[i];
    const b = track[(i + 1) % TRACK_STATIONS];
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const len = Math.hypot(dx, dy) || 1;
    const f = s - floorS;
    return {
      x: a[0] + f * dx,
      y: a[1] + f * dy,
      nx: -dy / len,
      ny: dx / len,
      angle: Math.atan2(dy, dx),
    };
  }

  function at(s, lat) {
    const base = frame(s);
    return {
      x: base.x + lat * base.nx,
      y: base.y + lat * base.ny,
      angle: base.angle,
    };
  }

  function station(i) {
    count("Swift");
    return module.stallStation(i);
  }

  function service(s, i) {
    count("Swift");
    return module.serviceOffset(s, i);
  }

  return {
    setTrack(points) {
      track = points;
    },
    frame,
    at,
    station,
    service,
  };
}
