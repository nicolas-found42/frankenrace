let booted = false;

function boot() {
  if (booted) return;
  booted = true;

  const docEl = document.documentElement;
  const canvas = document.createElement("canvas");
  canvas.id = "race-surface";
  document.body.appendChild(canvas);
  const ctx = canvas.getContext("2d");

  const state = {
    vw: 1280,
    vh: 720,
    dpr: 1,
    totalLaps: 3,
    cars: [],
    playerCar: null,
    raceState: "COUNTDOWN",
    countdownTimer: COUNTDOWN_SECONDS,
    lastCountdownStage: 4,
    goBannerTimer: 0,
    raceTime: 0,
    finishedCount: 0,
    bannerText: "",
    bannerSub: "",
    bannerTimer: 0,
    wrongWayTimer: 0,
    legendFadeTimer: 9.0,
    camX: 0,
    camY: 0,
    camZoom: 1.0,
    camShake: 0,
  };

  function resize() {
    state.vw = Weekend.width();
    state.vh = window.innerHeight || docEl.clientHeight || 720;
    if (state.vh < 80) state.vh = 720;
    if (state.vw < 80) state.vw = 1280;
    state.dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.style.width = state.vw + "px";
    canvas.style.height = state.vh + "px";
    canvas.width = Math.round(state.vw * state.dpr);
    canvas.height = Math.round(state.vh * state.dpr);
    ctx.setTransform(state.dpr, 0, 0, state.dpr, 0, 0);
  }
  window.addEventListener("resize", resize);
  resize();

  const audio = createAudio(function () {
    return state.playerCar.finishRank;
  });
  const track = createTrack();
  const fx = createEffects();
  let sim = null;
  const input = createInput(audio, function () {
    sim.resetRace();
  });
  sim = createSimulation(track, audio, fx, input, state);
  const renderer = createRenderer(ctx, state, track, fx, audio);

  Weekend.connect(sim.resetRace, audio);
  sim.resetRace();

  let lastTime = performance.now();
  function frame(now) {
    const rawDt = (now - lastTime) / 1000;
    lastTime = now;
    const dt = clamp(rawDt > 0 ? rawDt : 0.016, 0.001, 0.05);
    sim.update(dt);
    renderer.render();
    requestAnimationFrame(frame);
  }
  renderer.render();
  requestAnimationFrame(frame);
}

if (document.readyState !== "loading") {
  boot();
} else {
  document.addEventListener("DOMContentLoaded", boot);
  window.addEventListener("load", boot);
}
