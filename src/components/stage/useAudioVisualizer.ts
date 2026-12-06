const bands = 40;
const visualizers = new WeakMap<HTMLAudioElement, ReturnType<typeof createVisualizer>>();
export function useAudioVisualizer(audio: HTMLAudioElement) {
  const existing = visualizers.get(audio);
  if (existing) return existing;
  const visualizer = createVisualizer(audio);
  visualizers.set(audio, visualizer);
  return visualizer;
}

function createVisualizer(audio: HTMLAudioElement) {
  const empty = new Float32Array(bands);
  let context: AudioContext | undefined, analyser: AnalyserNode | undefined, data: Uint8Array | undefined;
  let attempted = false, connecting = false, disposed = false;
  async function resume() {
    if (disposed || connecting) return;
    if (!attempted) {
      attempted = true;
      if (typeof AudioContext === "undefined") return;
      try {
        context = new AudioContext();
      } catch { return; }
    }
    if (!context) return;
    connecting = true;
    try {
      if (context.state === "suspended") await context.resume();
      if (!disposed && context.state === "running" && !analyser) {
        const node = context.createAnalyser();
        node.fftSize = 2048;
        node.smoothingTimeConstant = 0.8;
        const source = context.createMediaElementSource(audio);
        source.connect(node);
        node.connect(context.destination);
        analyser = node;
        data = new Uint8Array(node.frequencyBinCount);
      }
    } catch { /* Native playback remains available if Web Audio is blocked. */ }
    finally { connecting = false; }
  }
  function sampleLevels() {
    if (!analyser || !data) return { low: 0, mid: 0, high: 0, spectrum: empty };
    analyser.getByteFrequencyData(data);
    const average = (start: number, end: number) => {
      let sum = 0;
      for (let i = start; i < end; i++) sum += data![i];
      return sum / (Math.max(1, end - start) * 255);
    };
    for (let i = 0; i < bands; i++) {
      const start = Math.floor(2 ** (i / bands * 9));
      const end = Math.floor(2 ** ((i + 1) / bands * 9));
      empty[i] = average(start, Math.max(start + 1, end));
    }
    return { low: average(1, 10), mid: average(10, 96), high: average(96, 400), spectrum: empty };
  }
  function dispose() {
    disposed = true;
    void context?.close().catch(() => {});
  }
  return { resume, sampleLevels, dispose };
}
