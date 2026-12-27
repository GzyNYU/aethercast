import React, { useEffect, useRef } from 'react';
import type { AtmosphericLevel, SpatialWeatherGrid } from '../../lib/types';

interface SpatialFieldCanvasProps {
  spatialGrid: SpatialWeatherGrid | null;
  showThermal: boolean;
  showIsobars: boolean;
  level: AtmosphericLevel;
  viewportTick: number;
}

/**
 * Renders bilinearly interpolated thermal field + pressure isobars (surface)
 * OR geopotential height contours (850 hPa / 500 hPa upper-air synoptic analysis).
 */
export const SpatialFieldCanvas: React.FC<SpatialFieldCanvasProps> = ({
  spatialGrid,
  showThermal,
  showIsobars,
  level,
  viewportTick,
}) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || (!showThermal && !showIsobars) || !spatialGrid) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const rect = canvas.getBoundingClientRect();
    canvas.width = Math.max(1, Math.floor(rect.width));
    canvas.height = Math.max(1, Math.floor(rect.height));
    ctx.clearRect(0, 0, canvas.width, canvas.height);

    const { rows, cols, points } = spatialGrid;
    if (points.length !== rows * cols) return;

    const bilerp = (nx: number, ny: number, pick: (i: number) => number): number => {
      const fx = Math.max(0, Math.min(1, nx)) * (cols - 1);
      const fy = (1 - Math.max(0, Math.min(1, ny))) * (rows - 1);
      const c0 = Math.floor(fx);
      const c1 = Math.min(cols - 1, c0 + 1);
      const r0 = Math.floor(fy);
      const r1 = Math.min(rows - 1, r0 + 1);
      const tx = fx - c0;
      const ty = fy - r0;
      const v00 = pick(r0 * cols + c0);
      const v10 = pick(r0 * cols + c1);
      const v01 = pick(r1 * cols + c0);
      const v11 = pick(r1 * cols + c1);
      return (v00 * (1 - tx) + v10 * tx) * (1 - ty) + (v01 * (1 - tx) + v11 * tx) * ty;
    };

    if (showThermal) {
      const step = 12;
      const tShift = level === '500hpa' ? -38 : level === '850hpa' ? -16 : -10;
      const tSpan = level === 'surface' ? 42 : 34;
      for (let y = 0; y < canvas.height; y += step) {
        for (let x = 0; x < canvas.width; x += step) {
          const t = bilerp(x / canvas.width, y / canvas.height, (i) => points[i].temp_c);
          const norm = Math.max(0, Math.min(1, (t - tShift) / tSpan));
          const hue = (1 - norm) * 230;
          ctx.fillStyle = `hsla(${hue}, 82%, 52%, 0.22)`;
          ctx.fillRect(x, y, step, step);
        }
      }
    }

    if (showIsobars) {
      const isUpper = level !== 'surface' && points.some((p) => p.geopotential_height_m != null);
      const pickContour = (i: number) =>
        isUpper ? points[i].geopotential_height_m ?? 0 : points[i].pressure_hpa;
      const stepVal = isUpper ? (level === '500hpa' ? 40 : 20) : 2;
      const unit = isUpper ? 'm' : 'hPa';

      const w = canvas.width;
      const h = canvas.height;
      const gridStep = 10;
      ctx.strokeStyle = isUpper ? 'rgba(196, 181, 253, 0.72)' : 'rgba(226, 232, 240, 0.58)';
      ctx.lineWidth = isUpper ? 1.5 : 1.15;

      const vals = points.map((_, i) => pickContour(i));
      const minV = Math.floor(Math.min(...vals) / stepVal) * stepVal;
      const maxV = Math.ceil(Math.max(...vals) / stepVal) * stepVal;

      for (let lvl = minV; lvl <= maxV; lvl += stepVal) {
        ctx.beginPath();
        for (let y = 0; y < h - gridStep; y += gridStep) {
          for (let x = 0; x < w - gridStep; x += gridStep) {
            const v0 = bilerp(x / w, y / h, pickContour) - lvl;
            const v1 = bilerp((x + gridStep) / w, y / h, pickContour) - lvl;
            const v2 = bilerp(x / w, (y + gridStep) / h, pickContour) - lvl;
            if ((v0 > 0) !== (v1 > 0) || (v0 > 0) !== (v2 > 0)) {
              ctx.moveTo(x, y);
              ctx.lineTo(x + gridStep * 0.7, y + gridStep * 0.4);
            }
          }
        }
        ctx.stroke();
      }

      // Label H / L synoptic centers
      const hiIdx = vals.indexOf(Math.max(...vals));
      const loIdx = vals.indexOf(Math.min(...vals));
      const drawBadge = (idx: number, label: string, color: string) => {
        const r = Math.floor(idx / cols);
        const c = idx % cols;
        const px = (c / (cols - 1)) * w;
        const py = (1 - r / (rows - 1)) * h;
        ctx.font = 'bold 13px system-ui, sans-serif';
        ctx.textAlign = 'center';
        ctx.fillStyle = color;
        ctx.fillText(label, px, Math.max(20, Math.min(h - 24, py)));
        ctx.font = '10px ui-monospace, monospace';
        ctx.fillText(`${Math.round(vals[idx])}${unit}`, px, Math.max(34, Math.min(h - 10, py + 13)));
      };
      drawBadge(hiIdx, 'H', '#fbbf24');
      if (loIdx !== hiIdx) drawBadge(loIdx, 'L', '#38bdf8');
    }
  }, [spatialGrid, showThermal, showIsobars, level, viewportTick]);

  if (!showThermal && !showIsobars) return null;
  return (
    <canvas
      ref={canvasRef}
      className="absolute inset-0 w-full h-full pointer-events-none z-[9]"
    />
  );
};
