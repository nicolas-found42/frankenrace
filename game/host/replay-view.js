import { ROSTER, SECTOR_COUNT } from "./constants.js";
import { $ } from "./dom.js";
import { clamp } from "./math.js";

function computeFit(track, width, height) {
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const [x, y] of track) {
    if (x < minX) minX = x;
    if (x > maxX) maxX = x;
    if (y < minY) minY = y;
    if (y > maxY) maxY = y;
  }
  const scale = Math.min(
    (width - 75) / (maxX - minX),
    (height - 72) / (maxY - minY),
  );
  return {
    scale,
    originX: -((minX + maxX) / 2) * scale + width / 2,
    originY: -((minY + maxY) / 2) * scale + height / 2,
  };
}

function indexReplayEvents(events) {
  const lapByDriver = Object.fromEntries(ROSTER.map((name) => [name, 1]));
  return events.map(([ms, text]) => {
    const driver = ROSTER.find((name) => text.startsWith(`${name} `));
    const match = text.match(/ · Lap (\d+)/);
    if (driver && match) lapByDriver[driver] = +match[1];
    return { ms, text, lap: driver ? lapByDriver[driver] : 0 };
  });
}

export function createReplayView({ go, count, scene, surface }) {
  const overlay = $("replay-sheet");
  const seek = $("replay-seek");
  const canvas = $("replay-film");
  const ctx = canvas.getContext("2d");

  let fit = { scale: 1, originX: 0, originY: 0 };
  let cars = [];
  let duration = 0;
  let playhead = 0;
  let clipEnd = null;
  let running = false;
  let lastWallTime = 0;
  let events = [];
  let indexedEvents = [];
  let clip = null;
  let lastDraw = null;

  const stamp = (ms) => `${(ms / 1000).toFixed(1)} s`;

  function draw() {
    const frame = go.seek(Math.round(playhead));
    if (!frame) return;
    count("Go");
    lastDraw = frame;
    seek.value = playhead;
    $("replay-time").textContent = `${stamp(playhead)} / ${stamp(duration)}`;
    $("replay-play").textContent = running ? "Pause" : "Play";

    ctx.fillStyle = "#172e27";
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    ctx.save();
    ctx.translate(fit.originX, fit.originY);
    ctx.scale(fit.scale, fit.scale);
    scene.ground(ctx);
    surface.draw(ctx, Array(SECTOR_COUNT).fill(frame[1] / 100), scene.light);
    cars.forEach((c, i) => {
      const k = 3 + i * 4;
      ctx.save();
      ctx.translate(frame[k], frame[k + 1]);
      ctx.rotate(frame[k + 2]);
      scene.car(ctx, c, 0);
      ctx.restore();
    });
    ctx.restore();

    const latest = events.filter((e) => e[0] <= playhead).at(-1);
    $("replay-caption").textContent =
      `${latest ? latest[1] : "Lights out"} · Track water ${frame[1]}%`;
    $("replay-order").textContent = cars
      .map((c, i) => ({ name: c.name, state: frame[6 + i * 4] }))
      .sort((a, b) => (a.state >> 4) - (b.state >> 4))
      .map((c) => `${c.name}${c.state & 1 ? " W" : " S"}`)
      .join("  /  ");
  }

  function updateDiary() {
    const query = $("diary-q").value.trim().slice(0, 100);
    const hits = indexedEvents.filter((ev) =>
      globalThis.diaryMatches(query, ev.text, ev.lap),
    );
    if (indexedEvents.length) count("Perl");
    $("diary-hits").replaceChildren(
      ...hits.map(
        (ev) => new Option(`${(ev.ms / 1000).toFixed(1)} s · ${ev.text}`, ev.ms),
      ),
    );
    $("jump-diary").disabled = !hits.length;
    if (!hits.length) {
      $("diary-hits").add(new Option("No matching events", ""));
    }
  }

  function seekTo(ms) {
    clipEnd = null;
    running = false;
    playhead = ms;
    draw();
  }

  function close() {
    overlay.hidden = true;
    running = false;
    $("result-sheet").hidden = false;
    $("watch-replay").focus();
  }

  $("replay-close").onclick = close;
  $("watch-replay").onclick = () => {
    const selector = $("replay-event");
    selector.replaceChildren(new Option("Jump to race event", "0"));
    for (const [ms, note] of events) {
      selector.add(new Option(`${stamp(ms)} · ${note}`, ms));
    }
    $("result-sheet").hidden = true;
    overlay.hidden = false;
    clipEnd = null;
    playhead = 0;
    seek.max = duration;
    running = true;
    draw();
    $("replay-play").focus();
  };
  $("replay-play").onclick = () => {
    if (playhead >= duration) playhead = 0;
    clipEnd = null;
    running = !running;
    draw();
  };
  seek.oninput = () => seekTo(+seek.value);
  $("replay-event").onchange = (e) => seekTo(+e.target.value);
  $("diary-q").oninput = updateDiary;
  $("jump-diary").onclick = () => {
    if (indexedEvents.length) seekTo(+$("diary-hits").value);
  };
  $("play-highlight").onclick = () => {
    if (!clip) return;
    clipEnd = clip[1];
    playhead = clip[0];
    running = true;
    draw();
  };

  return {
    get open() {
      return !overlay.hidden;
    },
    get clip() {
      return clip;
    },
    get diaryEvents() {
      return indexedEvents.length;
    },
    reset() {
      clipEnd = null;
      running = false;
      events = [];
      indexedEvents = [];
      clip = null;
      overlay.hidden = true;
      $("watch-replay").hidden = true;
      $("clip-note").textContent = "";
      $("diary-q").value = "";
      updateDiary();
      lastDraw = null;
    },
    offer(points, field, end, now) {
      if (!$("watch-replay").hidden) return;
      fit = computeFit(points, canvas.width, canvas.height);
      cars = field.map((c) => ({ name: c.name, color: c.color }));
      duration = end;
      lastWallTime = now;
      events = go.events();
      count("Go");
      indexedEvents = indexReplayEvents(events);
      clip = Array.from(
        globalThis.pickHighlight(
          events.map((e) => e[0]),
          events.map((e) => e[1]),
          end,
        ),
      );
      count("Scala");
      const label = events[clip[2]]?.[1] || "Opening lap";
      const seconds = ((clip[1] - clip[0]) / 1000).toFixed(1);
      $("clip-note").textContent = `${label} · ${seconds} s`;
      updateDiary();
      $("watch-replay").hidden = false;
    },
    tick(now) {
      const dt = clamp(now - lastWallTime, 0, 100);
      lastWallTime = now;
      if (overlay.hidden) return;
      $("result-sheet").hidden = true;
      if (!running) return;
      const limit = clipEnd ?? duration;
      playhead = Math.min(limit, playhead + dt);
      if (playhead >= limit) {
        running = false;
        clipEnd = null;
      }
      draw();
    },
    inspect() {
      return {
        open: !overlay.hidden,
        running,
        playhead,
        duration,
        sample: lastDraw?.slice() || null,
      };
    },
  };
}
