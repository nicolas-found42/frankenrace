function createRenderer(ctx, state, track, fx, audio) {
  function drawTrackWorld() {
    Weekend.drawGround(ctx);
    ctx.lineWidth = 4.2;
    ctx.lineCap = "round";
    const skids = fx.skids;
    for (let i = 0; i < skids.length; i++) {
      const s = skids[i];
      if (!s || s.alpha <= 0.01) continue;
      ctx.strokeStyle = "rgba(10,11,14," + s.alpha.toFixed(3) + ")";
      ctx.beginPath();
      ctx.moveTo(s.x1, s.y1);
      ctx.lineTo(s.x2, s.y2);
      ctx.stroke();
    }
  }

  function drawCar(car) {
    ctx.save();
    ctx.translate(car.x, car.y);
    ctx.rotate(car.angle);
    Weekend.suspensionPose(ctx, car);
    Weekend.carSprite(ctx, car);
    Weekend.paintRoof(ctx, car);
    ctx.restore();
    if (!Weekend.labels) return;
    ctx.save();
    ctx.font = "700 10px system-ui, sans-serif";
    ctx.textAlign = "center";
    const label = car.isPlayer
      ? "P" + car.rank + " YOU"
      : "P" + car.rank + " " + car.name;
    ctx.fillStyle = "rgba(12,15,22,0.72)";
    rrect(ctx, car.x - 26, car.y - 35, 52, 15, 4);
    ctx.fill();
    ctx.fillStyle = car.isPlayer ? "#ffffff" : car.color;
    ctx.fillText(label, car.x, car.y - 24);
    ctx.restore();
  }

  function drawStartFinishGantry() {
    const sfPt = track.pts[0];
    const sfAng = Math.atan2(track.tan[0][1], track.tan[0][0]);
    Weekend.gantry(
      ctx,
      sfPt[0],
      sfPt[1],
      sfAng,
      state.raceState === "COUNTDOWN" ? Weekend.redCount : 0,
      state.goBannerTimer > 0,
    );
  }

  function drawParticles() {
    const particles = fx.particles;
    for (let i = 0; i < particles.length; i++) {
      const p = particles[i];
      ctx.save();
      ctx.globalAlpha = clamp(p.life / p.maxLife, 0, 1);
      ctx.fillStyle = p.color;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.size, 0, TAU);
      ctx.fill();
      ctx.restore();
    }
  }

  function drawPanel(x, y, w, h, radius, borderAlpha) {
    ctx.fillStyle = "rgba(13, 17, 26, 0.84)";
    ctx.strokeStyle = "rgba(255, 255, 255, " + borderAlpha + ")";
    ctx.lineWidth = 1.5;
    rrect(ctx, x, y, w, h, radius);
    ctx.fill();
    ctx.stroke();
  }

  function drawPositionCard(playerCar) {
    ctx.save();
    drawPanel(18, 18, 210, 86, 12, "0.14");
    const rankColors = ["#ffd166", "#e2e8f0", "#f4a261", "#94a3b8"];
    ctx.fillStyle = "#94a3b8";
    ctx.font = "700 11px system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.fillText("POSITION", 32, 38);
    ctx.fillText("LAP", 142, 38);
    ctx.fillStyle = rankColors[playerCar.rank - 1] || "#fff";
    ctx.font = "900 32px system-ui, sans-serif";
    ctx.fillText(ordinal(playerCar.rank), 32, 72);
    ctx.fillStyle = "#64748b";
    ctx.font = "700 16px system-ui, sans-serif";
    ctx.fillText("/ " + state.cars.length, 92, 72);
    ctx.fillStyle = "#f8fafc";
    ctx.font = "900 30px system-ui, sans-serif";
    ctx.fillText(
      clamp(playerCar.lap, 1, state.totalLaps) + "/" + state.totalLaps,
      142,
      72,
    );
    const clearedSectors = playerCar.finished
      ? NUM_CP
      : (playerCar.nextCp === 0 ? NUM_CP : playerCar.nextCp) - 1;
    for (let s = 0; s < NUM_CP; s++) {
      ctx.fillStyle = s < clearedSectors ? "#00d4ff" : "rgba(255,255,255,0.14)";
      rrect(ctx, 32 + s * 29, 86, 24, 6, 3);
      ctx.fill();
    }
    ctx.restore();
  }

  function drawTimerCard(playerCar) {
    ctx.save();
    const trW = 228;
    const trX = state.vw - trW - 18;
    drawPanel(trX, 18, trW, 92, 12, "0.14");
    const curLapSec =
      state.raceState === "COUNTDOWN"
        ? 0
        : playerCar.finished
          ? playerCar.lastLapTime
          : state.raceTime - playerCar.lapStartTime;
    ctx.textAlign = "left";
    ctx.font = "700 11px system-ui, sans-serif";
    ctx.fillStyle = "#94a3b8";
    ctx.fillText("CURRENT LAP", trX + 16, 40);
    ctx.fillText("BEST LAP", trX + 16, 66);
    ctx.fillText("AUDIO [M]", trX + 16, 92);
    ctx.textAlign = "right";
    ctx.font = "800 16px monospace";
    ctx.fillStyle = "#f8fafc";
    ctx.fillText(formatTime(curLapSec), trX + trW - 16, 41);
    ctx.fillStyle = isFinite(playerCar.bestLap) ? "#38ef7d" : "#64748b";
    ctx.fillText(formatTime(playerCar.bestLap), trX + trW - 16, 67);
    ctx.font = "700 11px system-ui, sans-serif";
    ctx.fillStyle = audio.muted ? "#ff2a54" : "#00d4ff";
    ctx.fillText(audio.muted ? "MUTED" : "SYNTH ON", trX + trW - 16, 92);
    ctx.restore();
  }

  function drawMinimap() {
    ctx.save();
    const mapW = 184;
    const mapH = 136;
    const mapX = 18;
    const mapY = state.vh - mapH - 18;
    drawPanel(mapX, mapY, mapW, mapH, 12, "0.15");
    const b = track.bounds;
    const mScale = Math.min(
      (mapW - 40) / (b.maxX - b.minX || 1),
      (mapH - 40) / (b.maxY - b.minY || 1),
    );
    const mOffX = mapX + mapW * 0.5 - (b.minX + b.maxX) * 0.5 * mScale;
    const mOffY = mapY + mapH * 0.5 - (b.minY + b.maxY) * 0.5 * mScale;
    Weekend.mapPath(
      ctx,
      mOffX,
      mOffY,
      mScale,
      state.countdownTimer,
      state.raceState,
    );
    ctx.strokeStyle = "rgba(148,163,184,0.45)";
    ctx.lineWidth = 7;
    ctx.stroke();
    ctx.strokeStyle = "#1e293b";
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(
      track.pts[0][0] * mScale + mOffX - 2,
      track.pts[0][1] * mScale + mOffY - 6,
      4,
      12,
    );
    const cars = state.cars;
    for (let pass = 0; pass < 2; pass++) {
      for (let i = 0; i < cars.length; i++) {
        const c = cars[i];
        if ((pass === 0 && c.isPlayer) || (pass === 1 && !c.isPlayer)) continue;
        ctx.beginPath();
        ctx.arc(
          c.x * mScale + mOffX,
          c.y * mScale + mOffY,
          c.isPlayer ? 5.2 : 4.0,
          0,
          TAU,
        );
        ctx.fillStyle = c.color;
        ctx.fill();
        if (c.isPlayer) {
          ctx.lineWidth = 1.8;
          ctx.strokeStyle = "#ffffff";
          ctx.stroke();
        }
      }
    }
    ctx.restore();
  }

  function drawSpeedometer(playerCar) {
    ctx.save();
    const spW = 176;
    const spH = 136;
    const spX = state.vw - spW - 18;
    const spY = state.vh - spH - 18;
    drawPanel(spX, spY, spW, spH, 12, "0.15");
    const gCx = spX + spW * 0.5;
    const gCy = spY + 82;
    const startA = Math.PI * 0.8;
    const endA = Math.PI * 2.2;
    const kmh = Math.round((playerCar.speed / MAX_SPEED) * 240);
    const fracSpd = clamp(kmh / 245, 0, 1);
    ctx.beginPath();
    ctx.arc(gCx, gCy, 50, startA, endA);
    ctx.strokeStyle = "rgba(255,255,255,0.12)";
    ctx.lineWidth = 9;
    ctx.lineCap = "round";
    ctx.stroke();
    if (fracSpd > 0.005) {
      ctx.beginPath();
      ctx.arc(gCx, gCy, 50, startA, startA + (endA - startA) * fracSpd);
      ctx.strokeStyle =
        fracSpd > 0.82 ? "#ff2a54" : fracSpd > 0.5 ? "#ffb703" : "#00d4ff";
      ctx.lineWidth = 9;
      ctx.lineCap = "round";
      ctx.stroke();
    }
    ctx.textAlign = "center";
    ctx.fillStyle = "#f8fafc";
    ctx.font = "900 30px system-ui, sans-serif";
    ctx.fillText("" + kmh, gCx, gCy + 4);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "700 10px system-ui, sans-serif";
    ctx.fillText("KM / H", gCx, gCy + 20);
    if (playerCar.driftLevel > 0.35 && !playerCar.onGrass) {
      ctx.fillStyle = "#ffb703";
      ctx.font = "800 11px system-ui, sans-serif";
      ctx.fillText(">> DRIFT <<", gCx, spY + 22);
    } else if (playerCar.onGrass && playerCar.speed > 40) {
      ctx.fillStyle = "#38ef7d";
      ctx.font = "800 11px system-ui, sans-serif";
      ctx.fillText("OFF-TRACK DRAG", gCx, spY + 22);
    }
    ctx.restore();
  }

  function drawControlsLegend() {
    if (state.vw <= 620) return;
    const legW = Math.min(470, state.vw - 420);
    if (legW <= 270) return;
    ctx.save();
    ctx.globalAlpha =
      state.raceState === "COUNTDOWN"
        ? 0.95
        : clamp(0.38 + (state.legendFadeTimer / 9.0) * 0.55, 0.38, 0.92);
    const legX = (state.vw - legW) * 0.5;
    const legY = state.vh - 50;
    ctx.fillStyle = "rgba(13, 17, 26, 0.82)";
    ctx.strokeStyle = "rgba(255, 255, 255, 0.14)";
    ctx.lineWidth = 1;
    rrect(ctx, legX, legY, legW, 32, 8);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "600 11.5px system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.fillText(
      "WASD / ARROWS: Drive   |   SPACE: Drift   |   R / ENTER: Restart   |   M: Mute",
      state.vw * 0.5,
      legY + 20,
    );
    ctx.restore();
  }

  function drawCountdownOverlay() {
    if (
      !Weekend.started ||
      (state.raceState !== "COUNTDOWN" && state.goBannerTimer <= 0)
    ) {
      return;
    }
    ctx.save();
    const cw = 250;
    const cx = (state.vw - cw) * 0.5;
    const cy = 24;
    ctx.globalAlpha =
      state.raceState === "COUNTDOWN"
        ? 1.0
        : clamp(state.goBannerTimer * 1.3, 0, 1);
    ctx.fillStyle = "rgba(12, 15, 23, 0.92)";
    ctx.strokeStyle = "rgba(255, 255, 255, 0.2)";
    ctx.lineWidth = 2;
    rrect(ctx, cx, cy, cw, 104, 14);
    ctx.fill();
    ctx.stroke();
    const litRed = Weekend.redCount;
    const isGo = state.raceState !== "COUNTDOWN";
    for (let i = 0; i < 3; i++) {
      ctx.beginPath();
      ctx.arc(cx + 65 + i * 60, cy + 36, 17, 0, TAU);
      ctx.fillStyle = isGo ? "#38ef7d" : i < litRed ? "#ff2a54" : "#252a38";
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = "rgba(255,255,255,0.25)";
      ctx.stroke();
    }
    ctx.textAlign = "center";
    ctx.font = "900 28px system-ui, sans-serif";
    ctx.fillStyle = isGo ? "#38ef7d" : "#f8fafc";
    ctx.fillText(
      isGo ? "GO!" : "" + clamp(Math.ceil(state.countdownTimer), 1, 3),
      state.vw * 0.5,
      cy + 90,
    );
    ctx.restore();
  }

  function drawAlerts() {
    if (state.raceState !== "RACING") return;
    if (state.bannerTimer > 0) {
      ctx.save();
      ctx.globalAlpha = clamp(state.bannerTimer, 0, 1);
      ctx.textAlign = "center";
      ctx.font = "900 32px system-ui, sans-serif";
      ctx.fillStyle = "#ffd166";
      ctx.fillText(state.bannerText, state.vw * 0.5, 82);
      ctx.font = "700 15px monospace";
      ctx.fillStyle = "#f8fafc";
      ctx.fillText(state.bannerSub, state.vw * 0.5, 105);
      ctx.restore();
    }
    if (state.wrongWayTimer > 0.25) {
      ctx.save();
      ctx.globalAlpha = 0.65 + 0.35 * Math.sin(performance.now() * 0.015);
      ctx.fillStyle = "rgba(220, 20, 60, 0.9)";
      rrect(ctx, state.vw * 0.5 - 105, 128, 210, 42, 8);
      ctx.fill();
      ctx.textAlign = "center";
      ctx.font = "900 20px system-ui, sans-serif";
      ctx.fillStyle = "#ffffff";
      ctx.fillText("! WRONG WAY !", state.vw * 0.5, 156);
      ctx.restore();
    }
  }

  function drawHUD() {
    const playerCar = state.playerCar;
    if (!playerCar) return;
    drawPositionCard(playerCar);
    drawTimerCard(playerCar);
    drawMinimap();
    drawSpeedometer(playerCar);
    drawControlsLegend();
    drawCountdownOverlay();
    drawAlerts();
  }

  function render() {
    if (Weekend.replayOpen) {
      Weekend.telemetry(state.cars, state.playerCar, state.raceState, state.raceTime);
      return;
    }
    ctx.fillStyle = "#111";
    ctx.fillRect(0, 0, state.vw, state.vh);
    ctx.save();
    const shakeX = state.camShake > 0 ? (Math.random() - 0.5) * state.camShake : 0;
    const shakeY = state.camShake > 0 ? (Math.random() - 0.5) * state.camShake : 0;
    Weekend.camera(
      ctx,
      state.vw,
      state.vh,
      state.camX,
      state.camY,
      state.camZoom,
      state.playerCar,
      shakeX,
      shakeY,
    );
    drawTrackWorld();
    Weekend.laneDraw(ctx);
    drawParticles();
    const cars = state.cars;
    for (let i = 0; i < cars.length; i++) {
      drawCar(cars[i]);
      Weekend.pitCrew(ctx, cars[i], state.raceTime);
    }
    drawStartFinishGantry();
    ctx.restore();
    Weekend.rainDraw(ctx, state.vw, state.vh, state.raceTime, state.playerCar);
    if (Weekend.showHUD) drawHUD();
    Weekend.telemetry(cars, state.playerCar, state.raceState, state.raceTime);
  }

  return { render: render };
}
