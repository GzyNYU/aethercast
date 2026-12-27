import React, { useEffect, useRef } from 'react';
import type { AtmosphericLevel, SpatialWeatherGrid } from '../../lib/types';

interface WindFieldCanvasProps {
  spatialGrid: SpatialWeatherGrid | null;
  fallbackSpeedMs: number;
  fallbackDirDeg: number;
  level: AtmosphericLevel;
  enabled: boolean;
}

const VERT_SRC = `
attribute vec2 a_pos;
attribute float a_speed;
attribute float a_tail;
varying float v_speed;
varying float v_tail;
void main() {
  vec2 clip = vec2(a_pos.x * 2.0 - 1.0, 1.0 - a_pos.y * 2.0);
  gl_Position = vec4(clip, 0.0, 1.0);
  v_speed = a_speed;
  v_tail = a_tail;
}
`;

const FRAG_SRC = `
precision mediump float;
varying float v_speed;
varying float v_tail;
uniform float u_upper;
void main() {
  float t = clamp(v_speed / (u_upper > 0.5 ? 36.0 : 18.0), 0.0, 1.0);
  vec3 slowCol = u_upper > 0.5 ? vec3(0.45, 0.72, 1.0) : vec3(0.22, 0.78, 0.98);
  vec3 midCol  = u_upper > 0.5 ? vec3(0.75, 0.52, 0.98) : vec3(0.20, 0.90, 0.75);
  vec3 fastCol = vec3(0.98, 0.72, 0.24);
  vec3 col = t < 0.5 ? mix(slowCol, midCol, t * 2.0) : mix(midCol, fastCol, (t - 0.5) * 2.0);
  gl_FragColor = vec4(col, v_tail * 0.78);
}
`;

function compileShader(gl: WebGLRenderingContext, type: number, src: string): WebGLShader | null {
  const s = gl.createShader(type);
  if (!s) return null;
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
    gl.deleteShader(s);
    return null;
  }
  return s;
}

/**
 * High-performance WebGL GPU velocity-colored wind streamline overlay
 * with seamless automatic fallback to Canvas2D.
 */
export const WindFieldCanvas: React.FC<WindFieldCanvasProps> = ({
  spatialGrid,
  fallbackSpeedMs,
  fallbackDirDeg,
  level,
  enabled,
}) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !enabled) return;

    const fbSpd = Math.max(1.2, Math.min(45, fallbackSpeedMs || 3.5));
    const fbRad = ((fallbackDirDeg + 180) * Math.PI) / 180;
    const fbVx = Math.sin(fbRad) * fbSpd;
    const fbVy = -Math.cos(fbRad) * fbSpd;
    const isUpper = level !== 'surface';

    const sampleUV = (nx: number, ny: number): [number, number, number] => {
      if (!spatialGrid || spatialGrid.points.length !== spatialGrid.rows * spatialGrid.cols) {
        return [fbVx, fbVy, fbSpd];
      }
      const { rows, cols, points } = spatialGrid;
      const fx = Math.max(0, Math.min(1, nx)) * (cols - 1);
      const fy = (1 - Math.max(0, Math.min(1, ny))) * (rows - 1);
      const c0 = Math.floor(fx);
      const c1 = Math.min(cols - 1, c0 + 1);
      const r0 = Math.floor(fy);
      const r1 = Math.min(rows - 1, r0 + 1);
      const tx = fx - c0;
      const ty = fy - r0;
      const vec = (r: number, c: number): [number, number] => {
        const pt = points[r * cols + c];
        const rad = ((pt.wind_dir_deg + 180) * Math.PI) / 180;
        const spd = Math.max(0.8, pt.wind_speed_ms);
        return [Math.sin(rad) * spd, -Math.cos(rad) * spd];
      };
      const [u00, v00] = vec(r0, c0);
      const [u10, v10] = vec(r0, c1);
      const [u01, v01] = vec(r1, c0);
      const [u11, v11] = vec(r1, c1);
      const u = (u00 * (1 - tx) + u10 * tx) * (1 - ty) + (u01 * (1 - tx) + u11 * tx) * ty;
      const v = (v00 * (1 - tx) + v10 * tx) * (1 - ty) + (v01 * (1 - tx) + v11 * tx) * ty;
      return [u, v, Math.hypot(u, v)];
    };

    const count = isUpper ? 260 : 190;
    const particles = Array.from({ length: count }, () => ({
      x: Math.random(),
      y: Math.random(),
      age: Math.random() * 80,
      life: 48 + Math.random() * 55,
    }));

    const syncSize = () => {
      const rect = canvas.getBoundingClientRect();
      canvas.width = Math.max(1, Math.floor(rect.width));
      canvas.height = Math.max(1, Math.floor(rect.height));
    };
    syncSize();
    const ro = new ResizeObserver(syncSize);
    ro.observe(canvas);

    let rafId = 0;

    // Try WebGL GPU shader first
    const gl = canvas.getContext('webgl', { alpha: true, premultipliedAlpha: false });
    if (gl) {
      const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
      const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
      const prog = gl.createProgram();
      if (vs && fs && prog) {
        gl.attachShader(prog, vs);
        gl.attachShader(prog, fs);
        gl.linkProgram(prog);
        if (gl.getProgramParameter(prog, gl.LINK_STATUS)) {
          gl.useProgram(prog);
          gl.enable(gl.BLEND);
          gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
          const buf = gl.createBuffer();
          gl.bindBuffer(gl.ARRAY_BUFFER, buf);
          const stride = 4 * 4;
          const aPos = gl.getAttribLocation(prog, 'a_pos');
          const aSpeed = gl.getAttribLocation(prog, 'a_speed');
          const aTail = gl.getAttribLocation(prog, 'a_tail');
          const uUpper = gl.getUniformLocation(prog, 'u_upper');
          gl.uniform1f(uUpper, isUpper ? 1.0 : 0.0);
          gl.enableVertexAttribArray(aPos);
          gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, stride, 0);
          gl.enableVertexAttribArray(aSpeed);
          gl.vertexAttribPointer(aSpeed, 1, gl.FLOAT, false, stride, 8);
          gl.enableVertexAttribArray(aTail);
          gl.vertexAttribPointer(aTail, 1, gl.FLOAT, false, stride, 12);

          const verts = new Float32Array(count * 2 * 4);
          const stepScale = isUpper ? 0.00024 : 0.00038;
          const tailFactor = isUpper ? 8.5 : 7.0;

          const drawGL = () => {
            gl.viewport(0, 0, canvas.width, canvas.height);
            gl.clearColor(0, 0, 0, 0);
            gl.clear(gl.COLOR_BUFFER_BIT);
            let o = 0;
            for (const p of particles) {
              const [u, v, spd] = sampleUV(p.x, p.y);
              const dx = u * stepScale;
              const dy = v * stepScale;
              const fade = Math.sin((p.age / p.life) * Math.PI);
              verts[o++] = p.x - dx * tailFactor;
              verts[o++] = p.y - dy * tailFactor;
              verts[o++] = spd;
              verts[o++] = 0.05 * fade;
              verts[o++] = p.x;
              verts[o++] = p.y;
              verts[o++] = spd;
              verts[o++] = Math.max(0.15, fade);
              p.x += dx;
              p.y += dy;
              p.age += 1;
              if (p.age > p.life || p.x < -0.05 || p.x > 1.05 || p.y < -0.05 || p.y > 1.05) {
                p.x = Math.random();
                p.y = Math.random();
                p.age = 0;
                p.life = 48 + Math.random() * 55;
              }
            }
            gl.bufferData(gl.ARRAY_BUFFER, verts, gl.DYNAMIC_DRAW);
            gl.drawArrays(gl.LINES, 0, count * 2);
            rafId = requestAnimationFrame(drawGL);
          };
          rafId = requestAnimationFrame(drawGL);
          return () => {
            cancelAnimationFrame(rafId);
            ro.disconnect();
            gl.deleteBuffer(buf);
            gl.deleteProgram(prog);
            gl.deleteShader(vs);
            gl.deleteShader(fs);
          };
        }
      }
    }

    // Canvas2D fallback when WebGL is unavailable (e.g., restricted headless context)
    const ctx = canvas.getContext('2d');
    if (!ctx) return () => ro.disconnect();
    const draw2D = () => {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.lineWidth = 1.4;
      ctx.lineCap = 'round';
      for (const p of particles) {
        const [u, v, spd] = sampleUV(p.x, p.y);
        const dx = u * (isUpper ? 0.00024 : 0.00038);
        const dy = v * (isUpper ? 0.00024 : 0.00038);
        const alpha = Math.sin((p.age / p.life) * Math.PI) * 0.65;
        ctx.strokeStyle =
          spd > 18
            ? `rgba(250, 204, 21, ${alpha})`
            : isUpper
            ? `rgba(192, 132, 252, ${alpha})`
            : `rgba(56, 189, 248, ${alpha})`;
        ctx.beginPath();
        ctx.moveTo((p.x - dx * 7) * canvas.width, (p.y - dy * 7) * canvas.height);
        ctx.lineTo(p.x * canvas.width, p.y * canvas.height);
        ctx.stroke();
        p.x += dx;
        p.y += dy;
        p.age += 1;
        if (p.age > p.life || p.x < -0.05 || p.x > 1.05 || p.y < -0.05 || p.y > 1.05) {
          p.x = Math.random();
          p.y = Math.random();
          p.age = 0;
        }
      }
      rafId = requestAnimationFrame(draw2D);
    };
    rafId = requestAnimationFrame(draw2D);
    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
    };
  }, [spatialGrid, fallbackSpeedMs, fallbackDirDeg, level, enabled]);

  if (!enabled) return null;
  return (
    <canvas
      ref={canvasRef}
      data-wind-layer={level}
      className="absolute inset-0 w-full h-full pointer-events-none z-10"
    />
  );
};
