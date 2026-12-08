import { Interpreter } from "mathjslab";
import { src } from "./dom.js";
import { clamp } from "./math.js";

export function createSuspension({ count }) {
  const matlab = Interpreter.Create({});
  matlab.Evaluate(matlab.Parse(src("matlab")));

  function evalMatlabScalar(expression) {
    const value = matlab.Evaluate(matlab.Parse(expression)).list[0];
    const real = value.re.toNumber();
    if (value.im.toNumber() !== 0 || !Number.isFinite(real)) {
      throw new Error("Suspension produced a non-real displacement.");
    }
    return real;
  }

  const kerbs = new Set();
  const kerbResponses = new Map();
  const rollResponses = new Map();
  let maxBounce = 0;
  let maxRoll = 0;

  return {
    setKerbs(segments) {
      kerbs.clear();
      for (const seg of segments) kerbs.add(`${seg.idx}/${seg.side}`);
    },
    suspensionPose(ctx, car) {
      const r = car.bodyRoll || 0;
      const h = car.heave || 0;
      ctx.translate(0, h + r * 0.7);
      ctx.scale(1, 1 - Math.abs(r) * 0.035);
      ctx.rotate(h * 0.012);
    },
    reset() {
      maxBounce = 0;
      maxRoll = 0;
    },
    stepSuspension(car, time) {
      const lateral = clamp(
        Math.round((car.speed * car.angVel) / 30) * 30,
        -2400,
        2400,
      );
      if (!rollResponses.has(lateral)) {
        rollResponses.set(lateral, evalMatlabScalar(`roll(${lateral})`));
        count("MATLAB");
      }
      car.bodyRoll =
        (car.bodyRoll || 0) +
        0.14 * (rollResponses.get(lateral) - (car.bodyRoll || 0));
      maxRoll = Math.max(maxRoll, Math.abs(car.bodyRoll));

      const onKerb =
        kerbs.has(`${Math.floor(car.s)}/${Math.sign(car.lat)}`) &&
        Math.abs(Math.abs(car.lat) - 83) < 17;
      const contact = onKerb && car.pitPhase < 2 && car.speed > 30;
      if (contact && (!car.onKerbLast || time - (car.impactAt ?? -10) > 0.18)) {
        car.impactAt = time;
        car.impactGain = clamp(car.speed / 135, 0.35, 3.8) * Math.sign(car.lat);
      }
      car.onKerbLast = contact;
      const age = time - (car.impactAt ?? -10);
      if (age < 0 || age > 0.65) {
        car.heave = 0;
        return;
      }
      const frame = Math.round(age * 60);
      const gain = Math.round(car.impactGain * 4) / 4;
      const key = `${frame}/${gain}`;
      if (!kerbResponses.has(key)) {
        kerbResponses.set(key, evalMatlabScalar(`kerb(${frame / 60},${gain})`));
        count("MATLAB");
      }
      car.heave = kerbResponses.get(key);
      maxBounce = Math.max(maxBounce, Math.abs(car.heave));
    },
    inspect() {
      return { maxBounce, maxRoll };
    },
  };
}
