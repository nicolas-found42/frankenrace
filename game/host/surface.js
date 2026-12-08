import { SECTOR_COUNT, WORLD_BOUNDS } from "./constants.js";
import { decodeImage } from "./dom.js";

const VERTEX_SHADER =
  "attribute vec2 pos;varying vec2 uv;void main(){uv=vec2(pos.x*.5+.5,.5-pos.y*.5);gl_Position=vec4(pos,0.,1.);}";

const LIGHT_LEVEL = { day: 0, dusk: 0.55, night: 1 };

export async function createWetSurface(fragmentSource, count) {
  const canvas = document.createElement("canvas");
  canvas.width = 1400;
  canvas.height = 1134;
  const gl = canvas.getContext("webgl", {
    alpha: true,
    antialias: false,
    premultipliedAlpha: false,
    preserveDrawingBuffer: true,
  });
  if (!gl) {
    return { reset() {}, draw() {}, available: false, maxLevel: 0 };
  }

  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX_SHADER],
    [gl.FRAGMENT_SHADER, fragmentSource],
  ]) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      throw new Error(gl.getShaderInfoLog(shader));
    }
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    throw new Error(gl.getProgramInfoLog(program));
  }
  gl.useProgram(program);

  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(
    gl.ARRAY_BUFFER,
    new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
    gl.STATIC_DRAW,
  );
  const pos = gl.getAttribLocation(program, "pos");
  gl.enableVertexAttribArray(pos);
  gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);

  const mask = await decodeImage("surface-map", "image/png");
  const tex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, mask);

  const sectorA = gl.getUniformLocation(program, "sectorA");
  const sectorB = gl.getUniformLocation(program, "sectorB");
  const lighting = gl.getUniformLocation(program, "lighting");
  let cacheKey = "";
  let peak = 0;

  return {
    available: true,
    get maxLevel() {
      return peak;
    },
    reset() {
      cacheKey = "";
      peak = 0;
    },
    draw(ctx, wet, light = "day") {
      if (!wet || wet.length !== SECTOR_COUNT) return;
      const levels = wet.map((w) => Math.round(w * 20));
      const key = `${light}:${levels.join(",")}`;
      if (key !== cacheKey) {
        cacheKey = key;
        gl.uniform3fv(sectorA, levels.slice(0, 3).map((n) => n / 20));
        gl.uniform3fv(sectorB, levels.slice(3, 6).map((n) => n / 20));
        gl.uniform1f(lighting, LIGHT_LEVEL[light] ?? 0);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        count("GLSL ES");
        peak = Math.max(peak, ...levels);
      }
      if (levels.some(Boolean)) {
        ctx.drawImage(canvas, ...WORLD_BOUNDS);
      }
    },
  };
}
