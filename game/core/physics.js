const CAR_DEFS = [
  { name: "APEX", color: "#00d4ff", stripe: "#09203f", isPlayer: false },
  { name: "VOLT", color: "#ffb703", stripe: "#221a00", isPlayer: false },
  { name: "NOVA", color: "#38ef7d", stripe: "#0b2e18", isPlayer: false },
  { name: "YOU", color: "#ff2a54", stripe: "#ffffff", isPlayer: true },
];

function createSimulation(track, audio, fx, input, state) {
  function createCar(def, gridIndex) {
    const gridS = TRACK_N - 4.2 - gridIndex * 2.4;
    const gridLane = gridIndex % 2 === 0 ? -26 : 26;
    const spawn = track.sampleTrackAtS(gridS, gridLane);
    const info = track.queryTrack(spawn.x, spawn.y, Math.floor(gridS));
    return {
      name: def.name,
      color: def.color,
      stripe: def.stripe,
      isPlayer: def.isPlayer,
      x: spawn.x,
      y: spawn.y,
      angle: spawn.angle,
      vx: 0,
      vy: 0,
      angVel: 0,
      wheelAngle: 0,
      speed: 0,
      vFwd: 0,
      vLat: 0,
      throttle: 0,
      brake: 0,
      steer: 0,
      handbrake: false,
      brakingVisual: false,
      onGrass: false,
      grip: 1,
      pitPhase: 0,
      driftLevel: 0,
      driftCharge: 0,
      boostTimer: 0,
      prevRLx: 0,
      prevRLy: 0,
      prevRRx: 0,
      prevRRy: 0,
      hasPrevSkid: false,
      segIdx: info.segIdx,
      s: info.s,
      lat: info.lat,
      lap: 1,
      nextCp: 1,
      lapStartTime: 0,
      bestLap: Infinity,
      lastLapTime: 0,
      progress: -gridIndex * 0.01,
      rank: gridIndex + 1,
      finished: false,
      finishTime: 0,
      finishRank: 0,
    };
  }

  function resetRace() {
    state.cars = [];
    state.totalLaps = Weekend.laps();
    const lineup = Weekend.grid(CAR_DEFS);
    for (let i = 0; i < lineup.length; i++) {
      const c = createCar(lineup[i], i);
      state.cars.push(c);
      if (c.isPlayer) state.playerCar = c;
    }
    fx.clear();
    state.raceState = "COUNTDOWN";
    state.countdownTimer = COUNTDOWN_SECONDS;
    state.lastCountdownStage = 4;
    state.goBannerTimer = 0;
    state.raceTime = 0;
    state.finishedCount = 0;
    state.bannerText = "";
    state.bannerSub = "";
    state.bannerTimer = 0;
    state.wrongWayTimer = 0;
    state.legendFadeTimer = 9.0;
    state.camX = state.playerCar.x;
    state.camY = state.playerCar.y;
    state.camZoom = 1.0;
    state.camShake = 0;
    updateRankings();
    Weekend.reset(state.cars);
  }

  function stepCarDynamics(car, dt) {
    car.wheelAngle = lerp(
      car.wheelAngle,
      car.steer * 0.46,
      clamp(dt * 15, 0, 1),
    );
    const fxv = Math.cos(car.angle);
    const fyv = Math.sin(car.angle);
    const rx = -fyv;
    const ry = fxv;
    let vFwd = car.vx * fxv + car.vy * fyv;
    let vLat = car.vx * rx + car.vy * ry;

    const preTrack = track.queryTrack(car.x, car.y, car.segIdx);
    car.segIdx = preTrack.segIdx;
    car.s = preTrack.s;
    car.lat = preTrack.lat;
    car.onGrass = Math.abs(preTrack.lat) > ROAD_HALF_W + 6;

    if (car.boostTimer > 0) car.boostTimer -= dt;
    const maxFwd = Math.min(
      Weekend.cap(car),
      (MAX_SPEED + (car.boostTimer > 0 ? 48 : 0)) * car.grip,
    );
    const accelRate = 735 * car.grip;
    const brakeRate = 940 * car.grip;
    const maxRev = -215;

    car.brakingVisual = false;
    if (car.throttle > 0) {
      const headroom = clamp(1 - (vFwd / maxFwd) * 0.82, 0.14, 1.0);
      vFwd += car.throttle * accelRate * headroom * dt;
    }
    if (car.brake > 0) {
      car.brakingVisual = true;
      if (vFwd > 18) {
        vFwd -= car.brake * brakeRate * dt;
      } else {
        vFwd -= car.brake * 430 * dt;
        if (vFwd < maxRev) vFwd = maxRev;
      }
    }
    if (car.handbrake) {
      car.brakingVisual = true;
      vFwd *= Math.exp(-0.85 * dt);
    }

    const totalSpd = Math.hypot(vFwd, vLat);
    const lowSpdRamp = clamp(totalSpd / 85, 0, 1);
    const highSpdTaper = 1 - 0.26 * clamp(totalSpd / 640, 0, 1);
    const revDir = vFwd >= -12 ? 1 : -1;
    const driftTurnBoost = car.handbrake ? 1.3 : 1.0;
    const targetAngVel =
      car.steer * revDir * 3.35 * lowSpdRamp * highSpdTaper * driftTurnBoost;
    car.angVel = lerp(
      car.angVel,
      targetAngVel,
      clamp(dt * (car.handbrake ? 11 : 15), 0, 1),
    );
    car.angle = normAngle(car.angle + car.angVel * dt);

    const nfx = Math.cos(car.angle);
    const nfy = Math.sin(car.angle);
    const nrx = -nfy;
    const nry = nfx;
    if (car.handbrake && Math.abs(car.steer) > 0.1 && vFwd > 130) {
      vLat -= car.steer * 210 * dt;
    }
    let fwdDrag = car.throttle > 0 ? 0.34 : 1.15;
    if (car.onGrass) fwdDrag += 2.65;
    let latGrip = 8.8;
    if (car.handbrake) {
      latGrip = 2.05;
    } else if (car.onGrass) {
      latGrip = 4.1;
    } else if (Math.abs(vLat) > 135) {
      latGrip = 5.4;
    }
    vFwd *= Math.exp(-fwdDrag * dt);
    vLat *= Math.exp(-latGrip * car.grip * dt);
    vFwd = clamp(vFwd, maxRev, maxFwd + 55);

    const absLat = Math.abs(vLat);
    const slipRatio = totalSpd > 60 ? clamp(absLat / 210, 0, 1) : 0;
    car.driftLevel = lerp(
      car.driftLevel,
      car.handbrake && totalSpd > 140 ? Math.max(slipRatio, 0.65) : slipRatio,
      clamp(dt * 12, 0, 1),
    );
    if (!car.onGrass && car.driftLevel > 0.45 && vFwd > 180) {
      car.driftCharge = Math.min(1.2, car.driftCharge + dt);
    } else {
      if (
        car.driftCharge > 0.42 &&
        !car.handbrake &&
        car.throttle > 0 &&
        !car.onGrass
      ) {
        car.boostTimer = 0.38;
        for (let p = 0; p < 6; p++) {
          fx.spawnParticle(
            car.x - nfx * 24,
            car.y - nfy * 24,
            -nfx * (120 + Math.random() * 90) + (Math.random() - 0.5) * 45,
            -nfy * (120 + Math.random() * 90) + (Math.random() - 0.5) * 45,
            4 + Math.random() * 3,
            0.24,
            p % 2 === 0 ? "#ff9f1c" : "#38bdf8",
          );
        }
      }
      car.driftCharge = 0;
    }

    car.vFwd = vFwd;
    car.vLat = vLat;
    car.vx = nfx * vFwd + nrx * vLat;
    car.vy = nfy * vFwd + nry * vLat;
    car.speed = Math.hypot(car.vx, car.vy);
    car.x += car.vx * dt;
    car.y += car.vy * dt;
    return { nfx: nfx, nfy: nfy, nrx: nrx, nry: nry, absLat: absLat };
  }

  function emitTireEffects(car, basis) {
    const rearX = car.x - basis.nfx * 15;
    const rearY = car.y - basis.nfy * 15;
    const rLx = rearX - basis.nrx * 9.5;
    const rLy = rearY - basis.nry * 9.5;
    const rRx = rearX + basis.nrx * 9.5;
    const rRy = rearY + basis.nry * 9.5;
    const leavingSkids =
      !car.onGrass && (basis.absLat > 78 || (car.handbrake && car.speed > 115));
    if (leavingSkids && car.hasPrevSkid) {
      const skAlpha = clamp(0.18 + car.driftLevel * 0.38, 0.16, 0.52);
      fx.addSkid(car.prevRLx, car.prevRLy, rLx, rLy, skAlpha);
      fx.addSkid(car.prevRRx, car.prevRRy, rRx, rRy, skAlpha);
      if (Math.random() < 0.75) {
        fx.spawnParticle(
          rearX + (Math.random() - 0.5) * 14,
          rearY + (Math.random() - 0.5) * 14,
          -car.vx * 0.15 + (Math.random() - 0.5) * 38,
          -car.vy * 0.15 + (Math.random() - 0.5) * 38,
          5 + Math.random() * 6,
          0.45,
          "rgba(225,232,240,0.42)",
        );
      }
    }
    car.prevRLx = rLx;
    car.prevRLy = rLy;
    car.prevRRx = rRx;
    car.prevRRy = rRy;
    car.hasPrevSkid = leavingSkids;

    if (car.onGrass && car.speed > 65 && Math.random() < 0.85) {
      const turfColor = Math.random() < 0.55 ? "#3a7d44" : "#7f5539";
      fx.spawnParticle(
        rearX + (Math.random() - 0.5) * 18,
        rearY + (Math.random() - 0.5) * 18,
        -car.vx * 0.25 + (Math.random() - 0.5) * 70,
        -car.vy * 0.25 + (Math.random() - 0.5) * 70,
        3.5 + Math.random() * 3.5,
        0.38,
        turfColor,
      );
    }
  }

  function resolveBarrierCollision(car, basis) {
    const tk = track.queryTrack(car.x, car.y, car.segIdx);
    car.segIdx = tk.segIdx;
    car.s = tk.s;
    car.lat = tk.lat;
    const ext =
      Math.abs(basis.nfx * tk.nx + basis.nfy * tk.ny) * (CAR_LEN * 0.46) +
      Math.abs(basis.nrx * tk.nx + basis.nry * tk.ny) * (CAR_WID * 0.48);
    const maxAllowedLat = Weekend.barrier(tk.s, tk.lat) - ext;
    if (Math.abs(tk.lat) <= maxAllowedLat) return tk;

    const sign = tk.lat >= 0 ? 1 : -1;
    const pen = Math.abs(tk.lat) - maxAllowedLat;
    car.x -= tk.nx * sign * (pen + 0.5);
    car.y -= tk.ny * sign * (pen + 0.5);
    car.lat = sign * maxAllowedLat;
    const vn = (car.vx * tk.nx + car.vy * tk.ny) * sign;
    if (vn <= 0) return tk;

    const vt = car.vx * tk.tx + car.vy * tk.ty;
    const bounceVn = -Math.max(vn * 0.48, 38) * sign;
    const scrapedVt = vt * 0.84;
    car.vx = tk.tx * scrapedVt + tk.nx * bounceVn;
    car.vy = tk.ty * scrapedVt + tk.ny * bounceVn;
    car.speed = Math.hypot(car.vx, car.vy);
    const diff = normAngle(Math.atan2(tk.ty, tk.tx) - car.angle);
    if (Math.abs(diff) < Math.PI * 0.65) {
      car.angle = normAngle(car.angle + diff * 0.24);
    }
    const impactNorm = clamp(vn / 320, 0, 1);
    if (impactNorm <= 0.1) return tk;

    const hitX = car.x + tk.nx * sign * ext;
    const hitY = car.y + tk.ny * sign * ext;
    for (let sp = 0; sp < 7; sp++) {
      fx.spawnParticle(
        hitX,
        hitY,
        -tk.nx * sign * (60 + Math.random() * 140) + (Math.random() - 0.5) * 140,
        -tk.ny * sign * (60 + Math.random() * 140) + (Math.random() - 0.5) * 140,
        2.5 + Math.random() * 2,
        0.26,
        sp % 2 === 0 ? "#ffd166" : "#ff6b35",
      );
    }
    if (car.isPlayer) {
      state.camShake = Math.max(state.camShake, impactNorm * 9.5);
      audio.playCrash(impactNorm);
    }
    return tk;
  }

  function advanceCheckpoints(car, dt, basis, tk) {
    if (car.finished) return;
    if (Weekend.crossing(car, state.raceTime, CP_INDICES, TRACK_N)) {
      if (car.nextCp > 0) {
        car.nextCp = (car.nextCp + 1) % NUM_CP;
      } else {
        const lapDur = state.raceTime - car.lapStartTime;
        car.lastLapTime = lapDur;
        if (lapDur < car.bestLap) car.bestLap = lapDur;
        car.lapStartTime = state.raceTime;
        if (car.lap >= state.totalLaps) {
          car.finished = true;
          car.finishTime = state.raceTime;
          state.finishedCount++;
          car.finishRank = state.finishedCount;
          if (car.isPlayer) {
            state.raceState = "FINISHED";
            audio.playLapChime(true);
          }
        } else {
          car.lap++;
          car.nextCp = 1;
          if (car.isPlayer) {
            audio.playLapChime(false);
            state.bannerText =
              car.lap === state.totalLaps
                ? "FINAL LAP!"
                : "LAP " + car.lap + " / " + state.totalLaps;
            state.bannerSub = "SPLIT  " + formatTime(lapDur);
            state.bannerTimer = 2.3;
          }
        }
      }
    }
    if (!car.isPlayer) return;
    const headingDot = basis.nfx * tk.tx + basis.nfy * tk.ty;
    if (headingDot < -0.45 && car.speed > 75) {
      state.wrongWayTimer = Math.min(1.0, state.wrongWayTimer + dt * 3);
    } else {
      state.wrongWayTimer = Math.max(0.0, state.wrongWayTimer - dt * 4);
    }
  }

  function updateCarPhysics(car, dt, locked) {
    if (locked) {
      car.vx = 0;
      car.vy = 0;
      car.speed = 0;
      car.wheelAngle = lerp(
        car.wheelAngle,
        car.steer * 0.48,
        clamp(dt * 14, 0, 1),
      );
      return;
    }
    if (Weekend.vehicle(car, state.raceTime, dt)) {
      if (
        !car.finished &&
        car.nextCp > 0 &&
        Weekend.crossing(car, state.raceTime, CP_INDICES, TRACK_N)
      ) {
        car.nextCp = (car.nextCp + 1) % NUM_CP;
      }
      return;
    }
    if (car.isPlayer && !Weekend.autoDrive && !car.finished) {
      Weekend.controls(
        car,
        input.isLeft(),
        input.isRight(),
        input.isThrottle(),
        input.isBrake(),
        input.isHandbrake(),
        dt,
      );
      if (car.throttle || car.brake || car.steer || car.handbrake) {
        if (state.legendFadeTimer > 2.5) state.legendFadeTimer = 2.5;
      }
    }
    const basis = stepCarDynamics(car, dt);
    emitTireEffects(car, basis);
    const tk = resolveBarrierCollision(car, basis);
    advanceCheckpoints(car, dt, basis, tk);
  }

  function resolveCarCollisions() {
    const cars = state.cars;
    for (let i = 0; i < cars.length; i++) {
      for (let j = i + 1; j < cars.length; j++) {
        const a = cars[i];
        const b = cars[j];
        if (a.pitPhase > 1 || b.pitPhase > 1) continue;
        if (Math.hypot(b.x - a.x, b.y - a.y) > 52) continue;
        const afx = Math.cos(a.angle);
        const afy = Math.sin(a.angle);
        const bfx = Math.cos(b.angle);
        const bfy = Math.sin(b.angle);
        const aPts = [
          [a.x + afx * 11, a.y + afy * 11],
          [a.x - afx * 11, a.y - afy * 11],
        ];
        const bPts = [
          [b.x + bfx * 11, b.y + bfy * 11],
          [b.x - bfx * 11, b.y - bfy * 11],
        ];
        let minD = 1e9;
        let bestNx = 1;
        let bestNy = 0;
        let hitX = (a.x + b.x) * 0.5;
        let hitY = (a.y + b.y) * 0.5;
        for (let p = 0; p < 2; p++) {
          for (let q = 0; q < 2; q++) {
            const sx = bPts[q][0] - aPts[p][0];
            const sy = bPts[q][1] - aPts[p][1];
            const d = Math.hypot(sx, sy);
            if (d < minD) {
              minD = d;
              if (d > 0.001) {
                bestNx = sx / d;
                bestNy = sy / d;
              }
              hitX = (aPts[p][0] + bPts[q][0]) * 0.5;
              hitY = (aPts[p][1] + bPts[q][1]) * 0.5;
            }
          }
        }
        const minSep = 23.5;
        if (minD >= minSep) continue;
        const overlap = (minSep - minD) * 0.52;
        a.x -= bestNx * overlap;
        a.y -= bestNy * overlap;
        b.x += bestNx * overlap;
        b.y += bestNy * overlap;
        const relVn = (b.vx - a.vx) * bestNx + (b.vy - a.vy) * bestNy;
        if (relVn >= 0) continue;
        const imp = -1.45 * relVn * 0.5;
        a.vx -= bestNx * imp;
        a.vy -= bestNy * imp;
        b.vx += bestNx * imp;
        b.vy += bestNy * imp;
        a.speed = Math.hypot(a.vx, a.vy);
        b.speed = Math.hypot(b.vx, b.vy);
        const strength = clamp(-relVn / 280, 0, 1);
        if (strength > 0.12) {
          for (let sp = 0; sp < 6; sp++) {
            fx.spawnParticle(
              hitX,
              hitY,
              (Math.random() - 0.5) * 190,
              (Math.random() - 0.5) * 190,
              2.5 + Math.random() * 2,
              0.24,
              "#ffd166",
            );
          }
          if (a.isPlayer || b.isPlayer) {
            state.camShake = Math.max(state.camShake, strength * 7.5);
            audio.playCrash(strength * 0.9);
          }
        }
      }
    }
  }

  function updateRankings() {
    const cars = state.cars;
    for (let i = 0; i < cars.length; i++) {
      const c = cars[i];
      if (c.finished) {
        c.progress = 10000 - c.finishRank;
      } else {
        const cleared =
          (c.lap - 1) * NUM_CP + ((c.nextCp === 0 ? NUM_CP : c.nextCp) - 1);
        const prevCpIdx = CP_INDICES[(c.nextCp + NUM_CP - 1) % NUM_CP];
        const nextCpIdx = CP_INDICES[c.nextCp];
        const span = (nextCpIdx - prevCpIdx + TRACK_N) % TRACK_N || 53;
        let d = (c.s - prevCpIdx + TRACK_N) % TRACK_N;
        if (d > TRACK_N * 0.65) d -= TRACK_N;
        c.progress = cleared + clamp(d / span, -0.49, 0.999);
      }
    }
    const sorted = cars.slice().sort(function (a, b) {
      return b.progress - a.progress;
    });
    for (let r = 0; r < sorted.length; r++) {
      sorted[r].rank = r + 1;
    }
  }

  function update(dt) {
    if (Weekend.complete) {
      audio.silenceEngine();
      return;
    }
    if (state.legendFadeTimer > 0) {
      state.legendFadeTimer = Math.max(0, state.legendFadeTimer - dt);
    }
    if (state.bannerTimer > 0) {
      state.bannerTimer = Math.max(0, state.bannerTimer - dt);
    }
    if (state.goBannerTimer > 0) {
      state.goBannerTimer = Math.max(0, state.goBannerTimer - dt);
    }
    if (state.camShake > 0) {
      state.camShake = Math.max(0, state.camShake - dt * 28);
    }
    const cars = state.cars;
    if (state.raceState === "COUNTDOWN") {
      if (!Weekend.started) return;
      state.countdownTimer -= dt;
      Weekend.clock(dt);
      const stage = Math.ceil(state.countdownTimer);
      if (stage < state.lastCountdownStage && stage >= 1 && stage <= 3) {
        state.lastCountdownStage = stage;
        audio.playCountdownBeep(false);
      }
      if (Weekend.green) {
        state.raceState = "RACING";
        state.goBannerTimer = 1.05;
        audio.playCountdownBeep(true);
      }
      for (let i = 0; i < cars.length; i++) {
        if (cars[i].isPlayer && !Weekend.autoDrive) {
          cars[i].steer = (input.isRight() ? 1 : 0) - (input.isLeft() ? 1 : 0);
        }
        updateCarPhysics(cars[i], dt, true);
      }
      const parkedGas = Weekend.gridGas(input.isThrottle());
      audio.updateEngine(parkedGas ? 0.25 : 0.04, parkedGas, 0);
    } else {
      state.raceTime += dt;
      Weekend.wetTick(state.raceTime);
      for (let i = 0; i < cars.length; i++) {
        updateCarPhysics(cars[i], dt, false);
      }
      resolveCarCollisions();
      updateRankings();
      if (state.playerCar) {
        const playerCar = state.playerCar;
        const spdNorm = clamp(playerCar.speed / MAX_SPEED, 0, 1);
        const slipSound =
          !playerCar.onGrass && playerCar.driftLevel > 0.28
            ? (playerCar.driftLevel - 0.28) / 0.72
            : 0;
        audio.updateEngine(
          spdNorm,
          playerCar.throttle > 0 && !playerCar.finished,
          slipSound,
        );
      }
    }
    fx.step(dt);
    if (state.playerCar) {
      const playerCar = state.playerCar;
      const camFollow = clamp(dt * 8.5, 0, 1);
      state.camX = lerp(state.camX, playerCar.x + playerCar.vx * 0.17, camFollow);
      state.camY = lerp(state.camY, playerCar.y + playerCar.vy * 0.17, camFollow);
      const baseScale = clamp(Math.min(state.vw, state.vh) / 860, 0.72, 1.18);
      const speedZoom =
        baseScale * (1.0 - clamp(playerCar.speed / 650, 0, 1) * 0.11);
      state.camZoom = lerp(state.camZoom, speedZoom, clamp(dt * 4.5, 0, 1));
    }
  }

  return {
    resetRace: resetRace,
    update: update,
  };
}
