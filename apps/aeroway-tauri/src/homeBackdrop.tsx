import { useEffect, useRef } from "react";
import type { Snapshot } from "./api";

type Sample = Snapshot["net"]["samples"][number];

const WINDOW_MS = 60_000;

function ceilingMegabits(peak: number) {
  const steps = [10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000];
  const value = Math.max(0, peak);
  return steps.find((step) => value < step) ?? steps[steps.length - 1];
}

function megabitsFromBytes(bytes: number) {
  return Math.max(0, bytes) * 8 / 1_000_000;
}

function formatScale(megabits: number) {
  if (megabits >= 1000) {
    const gigabits = megabits / 1000;
    const text = Math.abs(gigabits - Math.round(gigabits)) < 0.05
      ? String(Math.round(gigabits))
      : gigabits.toFixed(1).replace(/\.0$/, "");
    return `${text} Гбит`;
  }
  return `${Math.round(megabits)} Мбит`;
}

function formatLive(megabits: number) {
  const value = Math.max(0, megabits);
  if (value >= 1000) return formatScale(value);
  if (value >= 100) return `${Math.round(value)} Мбит`;
  return `${value.toFixed(1).replace(/\.0$/, "")} Мбит`;
}

function crest(flow: number, milliseconds: number) {
  const shown = Math.min(1, Math.max(0, flow));
  const base = 10 + shown * 120;
  const pump = 0.72 + 0.28 * Math.sin(milliseconds / 700);
  return base * pump;
}

export function HomeBackdrop(props: { snap: Snapshot; active: boolean }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const snapRef = useRef(props.snap);
  const flowRef = useRef(0);
  snapRef.current = props.snap;

  useEffect(() => {
    if (!props.active) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let frame = 0;
    let last = performance.now();
    const started = performance.now();

    const draw = (now: number) => {
      if (document.hidden) {
        frame = requestAnimationFrame(draw);
        return;
      }
      const dt = Math.min(0.05, Math.max(0.001, (now - last) / 1000));
      last = now;
      const snap = snapRef.current;
      const running = snap.bypass.running;
      const target = running ? Math.min(1, Math.max(0, snap.net.flow)) : 0;
      flowRef.current += (target - flowRef.current) * (1 - Math.exp(-dt * 4));

      const parent = canvas.parentElement;
      const width = parent?.clientWidth ?? canvas.clientWidth;
      const height = parent?.clientHeight ?? canvas.clientHeight;
      const dpr = window.devicePixelRatio || 1;
      if (canvas.width !== Math.floor(width * dpr) || canvas.height !== Math.floor(height * dpr)) {
        canvas.width = Math.floor(width * dpr);
        canvas.height = Math.floor(height * dpr);
        canvas.style.width = `${width}px`;
        canvas.style.height = `${height}px`;
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);
      ctx.fillStyle = "#050b1b";
      ctx.fillRect(0, 0, width, height);

      const timeMs = now - started;
      const flow = flowRef.current;
      const speed = running ? 1.05 : 0.07;
      const amplitude = running ? crest(flow, timeMs) : 3;
      const alpha = running ? 34 : 10;
      const t = (timeMs / 1000) * speed;
      for (let wave = 0; wave < 4; wave += 1) {
        ctx.beginPath();
        ctx.moveTo(0, height);
        for (let x = 0; x <= width; x += 8) {
          const y = height * (0.48 + wave * 0.09)
            + Math.sin(x * 0.011 + t * 1.15 + wave * 0.7) * amplitude * (0.55 + wave * 0.18);
          ctx.lineTo(x, y);
        }
        ctx.lineTo(width, height);
        ctx.closePath();
        ctx.fillStyle = `rgba(224, 178, 64, ${alpha / 255})`;
        ctx.fill();
      }

      drawRateChart(ctx, width, height, snap.net.samples, snap.net.now_ms);
      frame = requestAnimationFrame(draw);
    };

    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [props.active]);

  if (!props.active) return null;
  return <canvas ref={canvasRef} className="home-backdrop" aria-hidden="true" />;
}

function drawRateChart(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  samples: Sample[],
  snapshotNow: number,
) {
  if (width < 160 || height < 80) return;
  const inset = 16;
  const band = Math.min(132, Math.max(120, height * 0.16));
  const plotLeft = inset;
  const plotRight = width - 78;
  const plotBottom = height - inset - 14;
  const plotTop = height - band + 6;
  if (plotRight - plotLeft < 40 || plotBottom - plotTop < 16) return;

  const now = snapshotNow;
  let peakBytes = 0;
  let currentBytes = 0;
  for (const sample of samples) {
    const age = now - sample.tick_ms;
    if (age < 0 || age > WINDOW_MS) continue;
    currentBytes = sample.bytes_per_second;
    peakBytes = Math.max(peakBytes, sample.bytes_per_second);
  }
  const ceiling = ceilingMegabits(megabitsFromBytes(peakBytes));
  const ceilingBytes = ceiling * 1_000_000 / 8;

  ctx.strokeStyle = "rgba(201, 184, 150, 0.16)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(plotLeft, plotTop);
  ctx.lineTo(plotRight, plotTop);
  ctx.moveTo(plotLeft, plotBottom);
  ctx.lineTo(plotRight, plotBottom);
  ctx.stroke();

  ctx.fillStyle = "rgba(244, 231, 198, 0.92)";
  ctx.font = "12px Segoe UI, sans-serif";
  ctx.fillText(formatScale(ceiling), plotRight + 8, plotTop + 4);
  ctx.fillText("0", plotRight + 8, plotBottom + 4);
  ctx.fillStyle = "rgba(201, 184, 150, 0.78)";
  ctx.fillText("60 с", plotLeft, plotBottom + 16);
  const nowLabel = "сейчас";
  ctx.fillText(nowLabel, plotRight - ctx.measureText(nowLabel).width, plotBottom + 16);

  const live = `сейчас ${formatLive(megabitsFromBytes(currentBytes))}`;
  const peak = `пик ${formatLive(megabitsFromBytes(peakBytes))}`;
  ctx.font = "13px Segoe UI, sans-serif";
  const liveWidth = ctx.measureText(live).width;
  ctx.font = "12px Segoe UI, sans-serif";
  const peakWidth = ctx.measureText(peak).width;
  const labelWidth = Math.max(liveWidth, peakWidth) + 16;
  ctx.fillStyle = "rgba(5, 11, 27, 0.72)";
  ctx.fillRect(plotLeft, plotTop + 4, labelWidth, 34);
  ctx.font = "13px Segoe UI, sans-serif";
  ctx.fillStyle = "#f8fafc";
  ctx.fillText(live, plotLeft + 8, plotTop + 18);
  ctx.font = "12px Segoe UI, sans-serif";
  ctx.fillStyle = "#f5c451";
  ctx.fillText(peak, plotLeft + 8, plotTop + 33);

  if (samples.length === 0 || ceilingBytes <= 0) return;
  const points: { x: number; y: number }[] = [];
  for (const sample of samples) {
    const age = now - sample.tick_ms;
    if (age < 0 || age > WINDOW_MS) continue;
    const x = plotRight - (age / WINDOW_MS) * (plotRight - plotLeft);
    const unit = Math.min(1, Math.max(0, sample.bytes_per_second / ceilingBytes));
    const y = plotBottom - unit * (plotBottom - plotTop);
    points.push({ x, y });
  }
  if (points.length === 0) return;

  ctx.beginPath();
  ctx.moveTo(points[0].x, plotBottom);
  for (const point of points) ctx.lineTo(point.x, point.y);
  ctx.lineTo(points[points.length - 1].x, plotBottom);
  ctx.closePath();
  const fill = ctx.createLinearGradient(0, plotTop, 0, plotBottom);
  fill.addColorStop(0, "rgba(245, 196, 81, 0.38)");
  fill.addColorStop(1, "rgba(245, 196, 81, 0.04)");
  ctx.fillStyle = fill;
  ctx.fill();

  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  for (const point of points.slice(1)) ctx.lineTo(point.x, point.y);
  ctx.strokeStyle = "rgba(245, 196, 81, 0.95)";
  ctx.lineWidth = 2;
  ctx.stroke();
}
