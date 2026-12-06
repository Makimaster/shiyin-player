<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import { usePlayerStore } from "@/stores/player";
import { useSystemStore } from "@/stores/system";
import { useAudioVisualizer } from "./useAudioVisualizer";

const player = usePlayerStore();
const system = useSystemStore();
const canvas = ref<HTMLCanvasElement>();
const audio = useAudioVisualizer(player.audio);

let ctx: CanvasRenderingContext2D | null = null;
let observer: ResizeObserver | undefined;
let observedStage: Element | null = null;
let frame: number | undefined;
let width = 0;
let height = 0;

// 动态追踪中央舞台（.stage-column）几何区域，确保极光重心与丝绸声波严格居中对齐
let targetCx = 0;
let targetCy = 0;
let targetStageW = 0;
let targetStageBottom = 0;
let curCx = 0;
let curCy = 0;
let curStageW = 0;
let curStageBottom = 0;
let anchorReady = false;
let waveAlpha = 1;

let smoothLow = 0;
let smoothMid = 0;
let smoothHigh = 0;
const smoothBins = new Float32Array(40);
let mounted = false;

interface SilkRibbonSpec {
  phaseSpeed: number;
  phaseOffset: number;
  ampScale: number;
  freqShift: number;
  stroke: [number, number, number];
  fillTop: [number, number, number];
  strokeAlpha: number;
  fillAlpha: number;
  lineWidth: number;
}

const SILK_RIBBONS: SilkRibbonSpec[] = [
  {
    phaseSpeed: 0.9,
    phaseOffset: 0,
    ampScale: 0.72,
    freqShift: 0.28,
    stroke: [99, 102, 241],
    fillTop: [99, 102, 241],
    strokeAlpha: 0.36,
    fillAlpha: 0.14,
    lineWidth: 1.15,
  },
  {
    phaseSpeed: -1.15,
    phaseOffset: 1.9,
    ampScale: 0.88,
    freqShift: 0.12,
    stroke: [56, 189, 248],
    fillTop: [56, 189, 248],
    strokeAlpha: 0.48,
    fillAlpha: 0.18,
    lineWidth: 1.3,
  },
  {
    phaseSpeed: 1.35,
    phaseOffset: 3.7,
    ampScale: 1.0,
    freqShift: 0,
    stroke: [111, 238, 225],
    fillTop: [52, 211, 153],
    strokeAlpha: 0.72,
    fillAlpha: 0.24,
    lineWidth: 1.5,
  },
];

function drawable() {
  return mounted && ctx && player.isPlaying && !document.hidden && !system.lowPowerMode;
}

function measureAnchor(snap = false) {
  if (!canvas.value) return;
  const canvasRect = canvas.value.getBoundingClientRect();
  const root = canvas.value.closest(".app-root");
  const stageEl = root?.querySelector(".stage-column");

  if (stageEl && stageEl !== observedStage && observer) {
    if (observedStage) observer.unobserve(observedStage);
    observer.observe(stageEl);
    observedStage = stageEl;
  }

  if (stageEl) {
    const rect = stageEl.getBoundingClientRect();
    if (rect.width > 0 && rect.height > 0) {
      targetCx = rect.left - canvasRect.left + rect.width * 0.5;
      targetCy = rect.top - canvasRect.top + rect.height * 0.44;
      targetStageW = rect.width;
      targetStageBottom = rect.top - canvasRect.top + rect.height;
    } else {
      fallbackAnchor();
    }
  } else {
    fallbackAnchor();
  }

  if (snap || !anchorReady) {
    curCx = targetCx;
    curCy = targetCy;
    curStageW = targetStageW;
    curStageBottom = targetStageBottom;
    anchorReady = true;
  }
}

function fallbackAnchor() {
  targetCx = width * 0.5;
  targetCy = height * 0.44;
  targetStageW = width * 0.65;
  targetStageBottom = height * 0.84;
}

function drawDormantBaseline() {
  if (!ctx || width <= 0 || height <= 0) return;
  if (typeof ctx.createLinearGradient !== "function") return;
  if (system.lowPowerMode || document.hidden || player.stageMode === "video") return;

  measureAnchor(true);
  const waveW = Math.max(200, Math.min(curStageW * 0.78, 560));
  const left = curCx - waveW * 0.5;
  const right = curCx + waveW * 0.5;
  const baseY = Math.min(height - 18, curStageBottom - Math.max(18, height * 0.03));

  const grad = ctx.createLinearGradient(left, baseY, right, baseY);
  grad.addColorStop(0, "rgba(111, 238, 225, 0)");
  grad.addColorStop(0.28, "rgba(74, 212, 180, 0.14)");
  grad.addColorStop(0.5, "rgba(111, 238, 225, 0.28)");
  grad.addColorStop(0.72, "rgba(56, 189, 248, 0.14)");
  grad.addColorStop(1, "rgba(56, 189, 248, 0)");

  ctx.save();
  ctx.beginPath();
  ctx.moveTo(left, baseY);
  ctx.lineTo(right, baseY);
  ctx.lineWidth = 1.1;
  ctx.strokeStyle = grad;
  ctx.stroke();
  ctx.restore();
}

function stop() {
  if (frame !== undefined) cancelAnimationFrame(frame);
  frame = undefined;
  smoothLow = 0;
  smoothMid = 0;
  smoothHigh = 0;
  smoothBins.fill(0);
  ctx?.clearRect(0, 0, width, height);
  if (mounted) drawDormantBaseline();
}

function drawNebulaOrb(
  context: CanvasRenderingContext2D,
  x: number,
  y: number,
  radius: number,
  color: [number, number, number],
  alpha: number,
) {
  if (alpha <= 0.002 || radius <= 1) return;
  const grad = context.createRadialGradient(x, y, 0, x, y, radius);
  grad.addColorStop(0, `rgba(${color[0]}, ${color[1]}, ${color[2]}, ${alpha})`);
  grad.addColorStop(0.42, `rgba(${color[0]}, ${color[1]}, ${color[2]}, ${alpha * 0.45})`);
  grad.addColorStop(1, `rgba(${color[0]}, ${color[1]}, ${color[2]}, 0)`);
  context.fillStyle = grad;
  context.fillRect(0, 0, width, height);
}

function drawSilkRibbon(
  context: CanvasRenderingContext2D,
  spec: SilkRibbonSpec,
  left: number,
  waveW: number,
  baseY: number,
  maxAmp: number,
  t: number,
  alphaScale: number,
) {
  const sampleCount = 44;
  const pts: Array<[number, number]> = [];
  const phase = t * spec.phaseSpeed + spec.phaseOffset;

  for (let i = 0; i <= sampleCount; i++) {
    const u = i / sampleCount;
    // Hanning window: 两端自然平滑归零融入暗夜背景
    const hanning = 0.5 * (1 - Math.cos(Math.PI * 2 * u));
    const envelope = Math.pow(hanning, 1.15);

    // 40 频段镜像对称映射（中央偏低中频、两侧柔和过渡高频）
    const distFromCenter = Math.abs(u * 2 - 1);
    const binNorm = Math.min(0.99, distFromCenter * 0.78 + spec.freqShift);
    const binFloat = binNorm * (smoothBins.length - 1);
    const idx0 = Math.floor(binFloat);
    const idx1 = Math.min(smoothBins.length - 1, idx0 + 1);
    const frac = binFloat - idx0;
    const binEnergy = (smoothBins[idx0] ?? 0) * (1 - frac) + (smoothBins[idx1] ?? 0) * frac;

    const harmonic =
      Math.sin(u * Math.PI * 4.5 + phase) * 0.52 +
      Math.sin(u * Math.PI * 8.0 - phase * 0.65) * 0.28 +
      Math.cos(u * Math.PI * 2.5 + phase * 0.4) * 0.2;

    const lift =
      (binEnergy * 0.85 + smoothLow * 0.22 + 0.14) * maxAmp * spec.ampScale +
      harmonic * (5 + smoothMid * 11 + binEnergy * 16) * spec.ampScale;

    const x = left + u * waveW;
    const y = baseY - Math.max(0, lift * envelope);
    pts.push([x, y]);
  }

  // 构建三次平滑贝塞尔曲线路径
  context.beginPath();
  context.moveTo(pts[0][0], pts[0][1]);
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    const cp1x = p1[0] + (p2[0] - p0[0]) / 6;
    const cp1y = p1[1] + (p2[1] - p0[1]) / 6;
    const cp2x = p2[0] - (p3[0] - p1[0]) / 6;
    const cp2y = p2[1] - (p3[1] - p1[1]) / 6;
    context.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, p2[0], p2[1]);
  }

  // 垂直渐隐填充（丝绸体积感）
  const fillGrad = context.createLinearGradient(0, baseY - maxAmp * 1.15, 0, baseY + 8);
  fillGrad.addColorStop(0, `rgba(${spec.fillTop[0]}, ${spec.fillTop[1]}, ${spec.fillTop[2]}, ${spec.fillAlpha * alphaScale})`);
  fillGrad.addColorStop(0.7, `rgba(${spec.fillTop[0]}, ${spec.fillTop[1]}, ${spec.fillTop[2]}, ${spec.fillAlpha * 0.28 * alphaScale})`);
  fillGrad.addColorStop(1, `rgba(${spec.fillTop[0]}, ${spec.fillTop[1]}, ${spec.fillTop[2]}, 0)`);

  context.save();
  context.lineTo(left + waveW, baseY + 6);
  context.lineTo(left, baseY + 6);
  context.closePath();
  context.fillStyle = fillGrad;
  context.fill();
  context.restore();

  // 重新描边顶部高光线（带两端水平淡出）
  const strokeGrad = context.createLinearGradient(left, baseY, left + waveW, baseY);
  strokeGrad.addColorStop(0, `rgba(${spec.stroke[0]}, ${spec.stroke[1]}, ${spec.stroke[2]}, 0)`);
  strokeGrad.addColorStop(0.18, `rgba(${spec.stroke[0]}, ${spec.stroke[1]}, ${spec.stroke[2]}, ${spec.strokeAlpha * alphaScale})`);
  strokeGrad.addColorStop(0.5, `rgba(${spec.stroke[0]}, ${spec.stroke[1]}, ${spec.stroke[2]}, ${Math.min(0.95, spec.strokeAlpha * 1.25) * alphaScale})`);
  strokeGrad.addColorStop(0.82, `rgba(${spec.stroke[0]}, ${spec.stroke[1]}, ${spec.stroke[2]}, ${spec.strokeAlpha * alphaScale})`);
  strokeGrad.addColorStop(1, `rgba(${spec.stroke[0]}, ${spec.stroke[1]}, ${spec.stroke[2]}, 0)`);

  context.save();
  context.beginPath();
  context.moveTo(pts[0][0], pts[0][1]);
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    const cp1x = p1[0] + (p2[0] - p0[0]) / 6;
    const cp1y = p1[1] + (p2[1] - p0[1]) / 6;
    const cp2x = p2[0] - (p3[0] - p1[0]) / 6;
    const cp2y = p2[1] - (p3[1] - p1[1]) / 6;
    context.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, p2[0], p2[1]);
  }
  context.lineWidth = spec.lineWidth;
  context.strokeStyle = strokeGrad;
  context.shadowColor = `rgba(${spec.stroke[0]}, ${spec.stroke[1]}, ${spec.stroke[2]}, ${0.35 * alphaScale})`;
  context.shadowBlur = 10;
  context.stroke();
  context.restore();
}

function draw(time: number) {
  frame = undefined;
  if (!drawable() || !ctx) return;

  measureAnchor(false);
  curCx += (targetCx - curCx) * 0.14;
  curCy += (targetCy - curCy) * 0.14;
  curStageW += (targetStageW - curStageW) * 0.14;
  curStageBottom += (targetStageBottom - curStageBottom) * 0.14;

  // MV 模式下柔和淡出前景声波，并将流体极光压暗为影院背光
  const targetWaveAlpha = player.stageMode === "video" ? 0 : 1;
  waveAlpha += (targetWaveAlpha - waveAlpha) * 0.12;

  const { low, mid, high, spectrum } = audio.sampleLevels();
  smoothLow += (low - smoothLow) * 0.1;
  smoothMid += (mid - smoothMid) * 0.11;
  smoothHigh += (high - smoothHigh) * 0.14;
  for (let i = 0; i < smoothBins.length; i++) {
    const target = spectrum[i] ?? 0;
    smoothBins[i] += (target - smoothBins[i]) * 0.16;
  }

  ctx.clearRect(0, 0, width, height);

  const t = time * 0.00042;
  const span = Math.max(240, Math.min(width, height));
  const nebulaIntensity = 0.42 + 0.58 * waveAlpha;

  // 1. 电影级动态流体极光（4 团大半径李萨如光斑 lighter 叠加）
  ctx.save();
  ctx.globalCompositeOperation = "lighter";

  // Orb 1: Acoustic Jade（低频呼吸主光团）
  drawNebulaOrb(
    ctx,
    curCx + Math.sin(t * 0.85) * span * 0.24,
    curCy + Math.cos(t * 0.62) * span * 0.16,
    span * (0.56 + smoothLow * 0.2),
    [52, 211, 153],
    (0.115 + smoothLow * 0.11) * nebulaIntensity,
  );

  // Orb 2: Mint-Sky Cyan（中频流动副光团）
  drawNebulaOrb(
    ctx,
    curCx + Math.cos(t * 0.7 + 1.4) * span * 0.3,
    curCy + Math.sin(t * 0.95 + 0.8) * span * 0.2,
    span * (0.5 + smoothMid * 0.16),
    [56, 189, 248],
    (0.085 + smoothMid * 0.085) * nebulaIntensity,
  );

  // Orb 3: Deep Indigo（沉静冷靛基底）
  drawNebulaOrb(
    ctx,
    curCx - Math.sin(t * 0.58 + 2.2) * span * 0.28,
    curCy + span * 0.14 + Math.cos(t * 0.74) * span * 0.15,
    span * (0.58 + (smoothMid + smoothHigh) * 0.1),
    [99, 102, 241],
    (0.085 + smoothMid * 0.07) * nebulaIntensity,
  );

  // Orb 4: Soft Violet-Aura（高频微紫点缀）
  drawNebulaOrb(
    ctx,
    curCx + Math.sin(t * 1.05 + 4.1) * span * 0.22,
    curCy - span * 0.12 + Math.cos(t * 0.8 + 1.1) * span * 0.16,
    span * (0.44 + smoothHigh * 0.15),
    [139, 92, 246],
    (0.055 + smoothHigh * 0.075) * nebulaIntensity,
  );

  ctx.restore();

  // 2. 舞台下方「丝绸流体声波曲线」（3 层三次贝塞尔 + Hanning 窗函数两端归零）
  if (waveAlpha > 0.01 && typeof ctx.createLinearGradient === "function") {
    const waveW = Math.max(220, Math.min(curStageW * 0.82, 600));
    const left = curCx - waveW * 0.5;
    const baseY = Math.min(height - 16, curStageBottom - Math.max(16, height * 0.028));
    const maxAmp = Math.max(26, Math.min(54, height * 0.078));

    for (const ribbon of SILK_RIBBONS) {
      drawSilkRibbon(ctx, ribbon, left, waveW, baseY, maxAmp, time * 0.0011, waveAlpha);
    }
  }

  frame = requestAnimationFrame(draw);
}

function sync() {
  if (!drawable()) {
    stop();
    return;
  }
  if (frame === undefined) frame = requestAnimationFrame(draw);
}

function resize() {
  if (!canvas.value || !ctx) return;
  const bounds = canvas.value.getBoundingClientRect();
  width = bounds.width;
  height = bounds.height;
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  canvas.value.width = Math.round(width * ratio);
  canvas.value.height = Math.round(height * ratio);
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  measureAnchor(!anchorReady);
  if (!drawable()) {
    ctx.clearRect(0, 0, width, height);
    if (mounted) drawDormantBaseline();
  }
}

onMounted(() => {
  mounted = true;
  waveAlpha = player.stageMode === "video" ? 0 : 1;
  if (typeof CanvasRenderingContext2D === "undefined") return;
  ctx = canvas.value?.getContext("2d") ?? null;
  if (!ctx || !canvas.value) return;
  if (typeof ResizeObserver !== "undefined") {
    observer = new ResizeObserver(resize);
    observer.observe(canvas.value);
  }
  resize();
  document.addEventListener("visibilitychange", sync);
  sync();
});

watch([() => player.isPlaying, () => system.lowPowerMode], sync, { flush: "sync" });
watch(() => player.stageMode, () => {
  if (!drawable() && ctx) {
    ctx.clearRect(0, 0, width, height);
    if (mounted) drawDormantBaseline();
  }
});

onUnmounted(() => {
  mounted = false;
  stop();
  observer?.disconnect();
  observedStage = null;
  document.removeEventListener("visibilitychange", sync);
});
</script>

<template>
  <div class="aurora" aria-hidden="true">
    <canvas ref="canvas" />
  </div>
</template>

<style scoped>
.aurora {
  pointer-events: none;
  background:
    radial-gradient(ellipse 60% 48% at 50% 34%, rgba(52, 211, 153, 0.085), transparent 64%),
    radial-gradient(ellipse 48% 44% at 76% 68%, rgba(99, 102, 241, 0.085), transparent 64%),
    radial-gradient(ellipse 46% 42% at 22% 72%, rgba(56, 189, 248, 0.065), transparent 62%),
    linear-gradient(180deg, #090b10 0%, #0b0e16 52%, #080a0f 100%);
}

canvas {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
