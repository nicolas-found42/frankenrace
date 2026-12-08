import barriers from "./barriers.json";
import { TRACK_STATIONS, WORLD_BOUNDS } from "./constants.js";
import { $, decodeImage } from "./dom.js";
import { wrapIndex } from "./math.js";

const CAR_PAINT = {
  YOU: ["#9c1721", "#dd3631", "#ffbc99"],
  NOVA: ["#425724", "#8ea936", "#d0d995"],
  APEX: ["#17536d", "#328ca4", "#c5e4e7"],
  VOLT: ["#aa6d10", "#eebd40", "#ffe199"],
};

const CAR_NUMBERS = { YOU: 7, NOVA: 3, APEX: 6, VOLT: 9 };

function makeCarSprite(name, night) {
  const canvas = document.createElement("canvas");
  canvas.width = 280;
  canvas.height = 160;
  const ctx = canvas.getContext("2d");
  ctx.scale(5, 5);
  ctx.translate(28, 16);
  const [dark, mid, light] = CAR_PAINT[name];

  function drawPath(d, fill, stroke, width = 0.25) {
    const path = new Path2D(d);
    ctx.fillStyle = fill;
    ctx.fill(path);
    if (stroke) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = width;
      ctx.stroke(path);
    }
  }

  function gradient(stops) {
    const g = ctx.createLinearGradient(1, -10, -3, 12);
    for (const [offset, color] of stops) g.addColorStop(offset, color);
    return g;
  }

  const outline =
    "M-21,-8 Q-20,-11 -15,-11 L-9,-11 Q-5,-9.4 3,-9.6 L10,-10.8 Q17,-11.1 21,-8.9 Q24,-6.5 24,-2 L24,3 Q23.7,8.9 19.5,10 Q15,11 9,10.6 L2,9.5 Q-5,9.2 -10,11 L-17,11 Q-22,10.6 -22,7 L-22,-5Z";

  ctx.save();
  ctx.translate(1.4, 1.7);
  drawPath(outline, "rgba(16,18,19,.55)");
  ctx.restore();

  drawPath(
    outline,
    gradient([
      [0, light],
      [0.1, mid],
      [0.23, dark],
      [0.31, mid],
      [0.47, light],
      [0.68, mid],
      [0.87, dark],
      [1, "#22272a"],
    ]),
    "#23292a",
    0.5,
  );
  drawPath(
    "M-17,-6 L-12,-7 -8,-6.8 -4,-5.2 -4,5.3 -9,6.7 -15,6Z",
    gradient([
      [0, "#78929b"],
      [0.45, "#1b2c32"],
      [1, "#101b20"],
    ]),
    "#a3aba5",
  );
  drawPath(
    "M-8,-7 Q-3,-9 2,-8.7 L8,-7.6 Q11,-4.1 11,0 Q11,4.2 8,7.2 L2,8.1 Q-5,8.2 -8,6.5Z",
    "#0d1b20",
    light,
    0.38,
  );
  drawPath(
    "M0.7,-7.7 L6.3,-7 Q9.4,-4.7 10,0 Q9.7,4.2 7,6.8 L1.6,7.1 Q4.6,.2 .7,-7.7Z",
    gradient([
      [0, "#6b8489"],
      [0.37, "#35464d"],
      [0.65, "#1c2b34"],
      [1, "#82999d"],
    ]),
    "#16232b",
  );
  drawPath(
    "M-8,-5.9 Q-3.3,-7.6 1,-6.3 Q4,.5 1,6 L-7.4,5.6 Q-5.7,0 -8,-5.9Z",
    gradient([
      [0, light],
      [0.47, mid],
      [1, dark],
    ]),
    "#3b4240",
  );
  drawPath(
    "M11,-6.2 L17.7,-6.7 21,-4.8 21.8,3.5 17,5.9 11.4,5.5 Q13.8,0 11,-6.2Z",
    gradient([
      [0, dark],
      [0.31, mid],
      [0.58, light],
      [1, mid],
    ]),
    "#545a55",
    0.24,
  );

  for (const sign of [-1, 1]) {
    ctx.save();
    ctx.scale(1, sign);
    drawPath("M15,-8.4 Q20.1,-9.2 22.1,-6.4 L21.2,-5.4 16,-6.8Z", "#dedfcd", "#353e3f", 0.3);
    drawPath("M12,-6.9 L15,-6.3 13.4,-5.2 11,-5.6Z", "#30363b");
    drawPath("M4,-8.4 L5.1,-11.4 4.7,-12.4 2.6,-12.2 2.5,-10.9 3.4,-10.8 2.8,-8.4Z", mid, "#22292b", 0.3);
    drawPath("M-20.7,-9.0 L-17.4,-9.3 -17.7,-7.8 -20.7,-7.1Z", "#a41e22");
    drawPath("M-17,-9.8 L-10,-10.5 -9.5,-9.7 -16,-8.8Z", "#45474a");
    ctx.restore();
  }

  drawPath("M-22,-10.8 L-19.7,-10.8 -19.6,10.8 -22,10.8Z", "#293237", "#909894", 0.27);
  ctx.fillStyle = "#e9e8da";
  ctx.fillRect(-5.9, -2.9, 6, 5.7);
  ctx.fillStyle = "#232a2d";
  ctx.font = "bold 4.4px sans-serif";
  ctx.textAlign = "center";
  ctx.fillText(CAR_NUMBERS[name], -3, 0.95);

  if (night) {
    ctx.globalCompositeOperation = "source-atop";
    ctx.fillStyle = "rgba(8,17,33,.39)";
    ctx.fillRect(-28, -16, 56, 32);
  }
  return canvas;
}

function makeHeadlampSprite() {
  const canvas = document.createElement("canvas");
  canvas.width = 256;
  canvas.height = 120;
  const ctx = canvas.getContext("2d");
  const img = ctx.createImageData(canvas.width, canvas.height);
  for (let y = 0; y < canvas.height; y++) {
    for (let x = 0; x < canvas.width; x++) {
      const d = x / 255;
      const blur = 2.6 + 24 * d;
      const dy = y - 60;
      const power =
        (1 - Math.exp(-x / 3.6)) *
        Math.exp(-d * 3.3) *
        Math.exp((-0.5 * dy * dy) / (blur * blur)) *
        (1 - d * d);
      const k = (y * canvas.width + x) * 4;
      img.data[k] = 245;
      img.data[k + 1] = 244;
      img.data[k + 2] = 219;
      img.data[k + 3] = Math.round(power * 186);
    }
  }
  ctx.putImageData(img, 0, 0);
  return canvas;
}

export async function createVenue() {
  const [day, dusk, night] = await Promise.all(
    ["venue-day", "venue-dusk", "venue-night"].map((id) =>
      decodeImage(id, "image/webp"),
    ),
  );
  const plates = { day, dusk, night };
  const beam = makeHeadlampSprite();
  const sprites = Object.fromEntries(
    Object.keys(CAR_PAINT).map((name) => [
      name,
      [makeCarSprite(name, false), makeCarSprite(name, true)],
    ]),
  );

  let view = $("track-camera").value;
  let light = $("track-light").value;
  let labels = $("track-labels").checked;
  let followAngle = null;

  $("track-camera").onchange = (e) => {
    view = e.target.value;
    followAngle = null;
  };
  $("track-light").onchange = (e) => {
    light = e.target.value;
  };
  $("track-labels").onchange = (e) => {
    labels = e.target.checked;
  };

  function ground(ctx) {
    ctx.drawImage(plates[light], ...WORLD_BOUNDS);
  }

  function camera(ctx, w, h, x, y, zoom, player, shakeX, shakeY) {
    let rot = 0;
    let yScale = 1;
    if (view === "wide") {
      x = -98;
      y = -90;
      zoom = Math.min(w / 2910, h / 2050);
    } else if (view === "stand") {
      x = -426;
      y = 805;
      zoom = Math.min(w / 1000, h / 615);
      rot = -0.19;
      yScale = 0.68;
    } else if (view === "entry" || view === "exit") {
      const isEntry = view === "entry";
      x = isEntry ? -838 : -132;
      y = isEntry ? 664 : 736;
      zoom = Math.min(w / 440, h / 375);
      rot = isEntry ? 0.23 : -0.22;
      yScale = 0.88;
    } else if (view === "pursuit") {
      x = player.x;
      y = player.y;
      zoom = Math.min(w / 440, h / 320);
      const target = -player.angle - Math.PI / 2;
      if (followAngle === null) followAngle = target;
      followAngle +=
        Math.atan2(Math.sin(target - followAngle), Math.cos(target - followAngle)) *
        0.13;
      rot = followAngle;
      yScale = 0.83;
    } else if (view === "service") {
      x = player.x;
      y = player.y;
      zoom = Math.min(w / 211, h / 165);
      rot = -0.26;
      yScale = 0.84;
    }
    ctx.translate(w * 0.5 + shakeX, h * 0.5 + shakeY);
    ctx.scale(zoom, zoom * yScale);
    ctx.rotate(rot);
    ctx.translate(-x, -y);
  }

  function car(ctx, c, wetness = 0) {
    if (light !== "day") {
      ctx.save();
      ctx.globalAlpha =
        (light === "night" ? 0.65 : 0.26) * (c.pitPhase === 3 ? 0.55 : 1);
      for (const side of [-1, 1]) {
        ctx.save();
        ctx.translate(21, side * 7);
        ctx.rotate(side * 0.055);
        ctx.drawImage(beam, 0, -34, 137, 68);
        ctx.restore();
      }
      ctx.restore();
    }
    if (wetness > 0.14 && c.speed > 90) {
      const size = Math.min(78, c.speed * 0.16) * wetness;
      const spray = ctx.createRadialGradient(
        -27,
        0,
        1,
        -30 - size * 0.38,
        0,
        size * 0.8 + 10,
      );
      spray.addColorStop(0, `rgba(210,217,216,${0.11 * wetness})`);
      spray.addColorStop(1, "rgba(197,208,212,0)");
      ctx.fillStyle = spray;
      ctx.beginPath();
      ctx.moveTo(-18, -8);
      ctx.lineTo(-31 - size, -7 - size * 0.3);
      ctx.lineTo(-31 - size, 7 + size * 0.3);
      ctx.lineTo(-18, 8);
      ctx.closePath();
      ctx.fill();
    }
    ctx.drawImage(sprites[c.name][Number(light === "night")], -28, -16, 56, 32);
    if (c.brakingVisual || light !== "day") {
      ctx.fillStyle = c.brakingVisual ? "#ff5442" : "#b33525";
      for (const y of [-7.3, 7.3]) ctx.fillRect(-21, y - 1.1, 1.5, 2.2);
    }
  }

  function gantry(ctx, x, y, angle, red, green) {
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.fillStyle = "rgba(28,32,32,.25)";
    ctx.fillRect(5, -91, 5, 189);
    ctx.strokeStyle = "#707776";
    ctx.lineWidth = 1.4;
    ctx.strokeRect(-2.4, -92, 4.8, 184);
    ctx.beginPath();
    for (let i = -91; i < 91; i += 6) {
      ctx.moveTo(-2.4, i);
      ctx.lineTo(2.4, i + 6);
    }
    ctx.stroke();
    ctx.fillStyle = "#272d2d";
    ctx.fillRect(-5, -12, 10, 24);
    for (let i = 0; i < 3; i++) {
      ctx.fillStyle = green ? "#7ab888" : i < red ? "#ff3f32" : "#4c4c45";
      ctx.beginPath();
      ctx.arc(0.3, -7 + i * 7, 1.65, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  function barrier(station, lat) {
    if (lat > 0 && (station >= 257 || station <= 13)) {
      return station >= 280.3 && station <= 307.8 ? 105 : 259;
    }
    const floorS = Math.floor(station);
    const i = wrapIndex(floorS, TRACK_STATIONS);
    const side = barriers[Number(lat > 0)];
    const u = station - floorS;
    return side[i] * (1 - u) + side[(i + 1) % TRACK_STATIONS] * u;
  }

  return {
    ground,
    camera,
    car,
    gantry,
    barrier,
    get labels() {
      return labels;
    },
    get light() {
      return light;
    },
    get view() {
      return view;
    },
  };
}
