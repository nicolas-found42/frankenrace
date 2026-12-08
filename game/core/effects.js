const MAX_SKIDS = 950;
const MAX_PARTICLES = 360;

function createEffects() {
  const skids = [];
  const particles = [];
  let skidHead = 0;

  function addSkid(x1, y1, x2, y2, alpha) {
    const item = { x1: x1, y1: y1, x2: x2, y2: y2, alpha: alpha, age: 0 };
    if (skids.length < MAX_SKIDS) {
      skids.push(item);
    } else {
      skids[skidHead] = item;
      skidHead = (skidHead + 1) % MAX_SKIDS;
    }
  }

  function spawnParticle(x, y, vx, vy, size, life, color) {
    if (particles.length >= MAX_PARTICLES) return;
    particles.push({
      x: x,
      y: y,
      vx: vx,
      vy: vy,
      size: size,
      life: life,
      maxLife: life,
      color: color,
    });
  }

  function step(dt) {
    for (let i = 0; i < skids.length; i++) {
      const s = skids[i];
      if (s && s.alpha > 0) {
        s.age += dt;
        if (s.age > 5.0) {
          s.alpha = Math.max(0, s.alpha - dt * 0.11);
        }
      }
    }
    for (let i = particles.length - 1; i >= 0; i--) {
      const p = particles[i];
      p.life -= dt;
      if (p.life <= 0) {
        particles.splice(i, 1);
      } else {
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.vx *= Math.exp(-3.5 * dt);
        p.vy *= Math.exp(-3.5 * dt);
        p.size += dt * 7;
      }
    }
  }

  function clear() {
    skids.length = 0;
    skidHead = 0;
    particles.length = 0;
  }

  return {
    skids: skids,
    particles: particles,
    addSkid: addSkid,
    spawnParticle: spawnParticle,
    step: step,
    clear: clear,
  };
}
