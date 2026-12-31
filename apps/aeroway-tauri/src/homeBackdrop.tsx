import { useEffect, useRef } from "react";
import type { Snapshot } from "./api";

type Sample = Snapshot["net"]["samples"][number];
type Point = { x: number; y: number };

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

function prefersReducedMotion() {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function HomeBackdrop(props: { snap: Snapshot; active: boolean }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const snapRef = useRef(props.snap);
  const flowRef = useRef(0);
  const chartRef = useRef({
    liveBytes: 0,
    ceiling: 10,
    sampleNow: props.snap.net.now_ms,
    sampleTick: props.snap.net.samples.at(-1)?.tick_ms ?? props.snap.net.now_ms,
    receivedAt: 0,
  });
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
    chartRef.current.receivedAt = performance.now();
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");

    const paint = (now: number, animate: boolean) => {
      const dt = animate ? Math.min(0.05, Math.max(0.001, (now - last) / 1000)) : 0.016;
      last = now;
      const snap = snapRef.current;
      const running = snap.bypass.running;
      const target = running ? Math.min(1, Math.max(0, snap.net.flow)) : 0;
      if (animate) {
        flowRef.current += (target - flowRef.current) * (1 - Math.exp(-dt * 4));
      } else {
        flowRef.current = target;
      }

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
      const amplitude = running ? crest(flow, animate ? timeMs : 0) : 3;
      const alpha = running ? 34 : 10;
      const t = (animate ? timeMs / 1000 : 0) * speed;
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

      drawRateChart(ctx, width, height, snap.net.samples, snap.net.now_ms, now, dt, animate, chartRef.current);
    };

    const stop = () => {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
    };

    const draw = (now: number) => {
      frame = 0;
      if (document.hidden || prefersReducedMotion()) {
        paint(now, false);
        return;
      }
      paint(now, true);
      frame = requestAnimationFrame(draw);
    };

    const resume = () => {
      last = performance.now();
      chartRef.current.receivedAt = performance.now();
      chartRef.current.sampleNow = snapRef.current.net.now_ms;
      chartRef.current.sampleTick = snapRef.current.net.samples.at(-1)?.tick_ms ?? snapRef.current.net.now_ms;
      stop();
      if (document.hidden || prefersReducedMotion()) {
        paint(performance.now(), false);
        return;
      }
      frame = requestAnimationFrame(draw);
    };

    const onVisibility = () => resume();
    document.addEventListener("visibilitychange", onVisibility);
    motion.addEventListener("change", resume);
    resume();
    return () => {
      stop();
      document.removeEventListener("visibilitychange", onVisibility);
      motion.removeEventListener("change", resume);
    };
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
  frameNow: number,
  dt: number,
  animate: boolean,
  chart: { liveBytes: number; ceiling: number; sampleNow: number; sampleTick: number; receivedAt: number },
) {
  if (width < 160 || height < 80) return;
  const inset = 16;
  const band = Math.min(132, Math.max(120, height * 0.16));
  const plotLeft = inset;
  const plotRight = width - 78;
  const plotBottom = height - inset - 14;
  const plotTop = height - band + 6;
  if (plotRight - plotLeft < 40 || plotBottom - plotTop < 16) return;

  const latestTick = samples.at(-1)?.tick_ms ?? snapshotNow;
  if (latestTick !== chart.sampleTick) {
    chart.sampleTick = latestTick;
    chart.sampleNow = snapshotNow;
    chart.receivedAt = frameNow;
  }
  const elapsed = animate ? Math.max(0, frameNow - chart.receivedAt) : 0;
  const now = (animate ? chart.sampleNow : snapshotNow) + elapsed;

  let peakBytes = 0;
  let currentBytes = 0;
  for (const sample of samples) {
    const age = snapshotNow - sample.tick_ms;
    if (age < 0 || age > WINDOW_MS) continue;
    currentBytes = sample.bytes_per_second;
    peakBytes = Math.max(peakBytes, sample.bytes_per_second);
  }
  const targetCeiling = ceilingMegabits(megabitsFromBytes(peakBytes));
  const ease = animate ? 1 - Math.exp(-dt * 20) : 1;
  chart.liveBytes += (currentBytes - chart.liveBytes) * ease;
  chart.ceiling += (targetCeiling - chart.ceiling) * ease;
  const ceilingBytes = Math.max(0.001, chart.ceiling) * 1_000_000 / 8;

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
  ctx.fillText(formatScale(targetCeiling), plotRight + 8, plotTop + 4);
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
  const visible: Sample[] = [];
  for (const sample of samples) {
    const age = now - sample.tick_ms;
    if (age < -250 || age > WINDOW_MS + 250) continue;
    visible.push(sample);
  }
  const points: Point[] = visible.map((sample, index) => {
    const age = now - sample.tick_ms;
    const x = plotRight - (age / WINDOW_MS) * (plotRight - plotLeft);
    const bytes = index === visible.length - 1 ? chart.liveBytes : sample.bytes_per_second;
    const unit = Math.min(1, Math.max(0, bytes / ceilingBytes));
    const y = plotBottom - unit * (plotBottom - plotTop);
    return { x, y };
  });
  if (points.length === 0) return;

  ctx.save();
  ctx.beginPath();
  ctx.rect(plotLeft, plotTop, plotRight - plotLeft, plotBottom - plotTop);
  ctx.clip();

  ctx.beginPath();
  ctx.moveTo(points[0].x, plotBottom);
  ctx.lineTo(points[0].x, Math.min(plotBottom, Math.max(plotTop, points[0].y)));
  traceSmoothCurve(ctx, points, plotTop, plotBottom);
  ctx.lineTo(points[points.length - 1].x, plotBottom);
  ctx.closePath();
  const fill = ctx.createLinearGradient(0, plotTop, 0, plotBottom);
  fill.addColorStop(0, "rgba(245, 196, 81, 0.38)");
  fill.addColorStop(1, "rgba(245, 196, 81, 0.04)");
  ctx.fillStyle = fill;
  ctx.fill();

  ctx.beginPath();
  ctx.moveTo(points[0].x, Math.min(plotBottom, Math.max(plotTop, points[0].y)));
  traceSmoothCurve(ctx, points, plotTop, plotBottom);
  ctx.strokeStyle = "rgba(245, 196, 81, 0.95)";
  ctx.lineWidth = 2;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.stroke();
  ctx.restore();
}

function traceSmoothCurve(
  ctx: CanvasRenderingContext2D,
  points: Point[],
  plotTop: number,
  plotBottom: number,
) {
  const clampY = (value: number) => Math.min(plotBottom, Math.max(plotTop, value));
  if (points.length === 1) return;
  if (points.length === 2) {
    ctx.lineTo(points[1].x, clampY(points[1].y));
    return;
  }
  for (let index = 0; index < points.length - 1; index += 1) {
    const p0 = points[index - 1] ?? points[index];
    const p1 = points[index];
    const p2 = points[index + 1];
    const p3 = points[index + 2] ?? p2;
    const lever = 18;
    const lo = Math.min(p1.y, p2.y);
    const hi = Math.max(p1.y, p2.y);
    const cp1x = p1.x + (p2.x - p0.x) / lever;
    const cp1y = clampY(Math.min(hi, Math.max(lo, p1.y + (p2.y - p0.y) / lever)));
    const cp2x = p2.x - (p3.x - p1.x) / lever;
    const cp2y = clampY(Math.min(hi, Math.max(lo, p2.y - (p3.y - p1.y) / lever)));
    ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, p2.x, clampY(p2.y));
  }
}
