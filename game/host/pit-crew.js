const SUITS = {
  YOU: "#9a3029",
  NOVA: "#788348",
  VOLT: "#ae9357",
  APEX: "#497a89",
};

function drawOval(ctx, x, y, rx, ry, angle, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.ellipse(x, y, rx, ry, angle, 0, Math.PI * 2);
  ctx.fill();
}

function drawTyre(ctx, x, y) {
  drawOval(ctx, x + 0.4, y + 0.5, 3.4, 3.4, 0, "rgba(21,25,25,.3)");
  drawOval(ctx, x, y, 3.2, 3.2, 0, "#292e30");
  drawOval(ctx, x - 0.2, y - 0.2, 1.93, 1.93, 0, "#555c5b");
  drawOval(ctx, x, y, 0.86, 0.86, 0, "#252c2d");
}

export function drawPitCrew(ctx, car, time, lane) {
  if (car.stallIndex == null) return;
  const s = lane.station(car.stallIndex);
  const p = lane.at(s, lane.service(s, car.stallIndex));
  const age = Math.max(0, time - car.phaseSince);
  const near = Math.max(0, 1 - Math.abs(car.s - s) / 2.3);
  const engaged =
    car.pitPhase === 3
      ? 1
      : car.pitPhase === 2 || car.pitPhase === 4
        ? near
        : 0;

  ctx.save();
  ctx.translate(p.x, p.y);
  ctx.rotate(p.angle);

  ctx.fillStyle = "#737a78";
  ctx.fillRect(-18, 23, 7.8, 4.1);
  ctx.fillStyle = "#414b4d";
  ctx.fillRect(-18, 24.5, 7.8, 2.2);
  ctx.fillStyle = "#b0b4aa";
  ctx.fillRect(-17.7, 23, 7.2, 0.55);
  drawTyre(ctx, -23, 24);
  ctx.strokeStyle = "#535957";
  ctx.lineWidth = 0.5;
  ctx.beginPath();
  ctx.moveTo(-15, 26);
  ctx.bezierCurveTo(-8, 19, -19, 19, -10, 17);
  ctx.stroke();

  if (engaged > 0.005) {
    const pulse = car.pitPhase === 3 ? Math.sin(age * 8) : 0;
    for (const side of [-1, 1]) {
      for (const axle of [-13, 13]) {
        const x = axle + (side < 0 ? -3.8 : 2.5) * (1 - engaged);
        const y = side * (15 + (1 - engaged) * 6);
        drawOval(ctx, x - 0.7, y - 1.15, 3.1, 2.4, 0.3, "rgba(28,31,30,.33)");
        drawOval(ctx, x - 0.9, y + side * 0.85, 2.25, 1.8, side * 0.3, "#323b3d");
        drawOval(ctx, x + 0.25, y, 2.5, 1.9, side * 0.4, SUITS[car.name]);
        drawOval(ctx, x + 0.25 + pulse * 0.25, y - side * 1.2, 1.28, 1.19, 0, "#b8beb6");
        drawOval(ctx, x + 0.4, y - side * 1.62, 1.03, 0.61, 0, "#485556");
        drawOval(ctx, x + 0.3 + pulse * 0.3, y - side * 3, 0.65, 1.45, side * 0.4, "#343b3c");
      }
    }
    if (car.pitPhase === 3) {
      drawTyre(ctx, -12, 20.5);
      drawTyre(ctx, 12, -20.3);
    }
  }

  ctx.restore();
}
