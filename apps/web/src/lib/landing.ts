/** The title on the landing page: a few hundred points of light drift in from all over and settle into the letters.
 *  Built to be cheap: the text is sampled once into a grid of points, a frame is a handful of batched rects, and the
 *  animation loop stops for good once the letters are formed (a resize just paints the finished picture again). */
export interface Wordmark {
  /** Stops the animation and releases the observers. */
  stop(): void;
  /** Paints the frame `ms` after the start; used by the loop, and handy for checking the animation without waiting. */
  drawAt(ms: number): void;
  /** Number of points forming the letters. */
  readonly count: number;
}

/** Aim for about this many points; the sampling grid widens until the letters fit it. */
const TARGET_POINTS = 1300;
const MAX_POINTS = 2000;
/** Each point flies for this long, after a start delay of up to `SPREAD_MS` (sweeping left to right, with jitter). */
const FLIGHT_MS = 1500;
const SPREAD_MS = 800;
const ACCENT_SHARE = .07;
const ACCENT_RGB = '127,212,255';
const LEVELS = 4;

interface Layout {
  width: number;
  height: number;
  tx: Float32Array;
  ty: Float32Array;
  sx: Float32Array;
  sy: Float32Array;
  delay: Float32Array;
  tint: Uint8Array;
  size: number;
}

export function startWordmark(canvas: HTMLCanvasElement, lines: (width: number) => string[]): Wordmark {
  const context = canvas.getContext('2d', { alpha: true });
  if (!context) return { stop() {}, drawAt() {}, count: 0 };
  const ctx = context;
  let layout: Layout | null = null;
  let started = performance.now();
  let raf = 0;
  let finished = false;
  let stopped = false;

  /** Draws the words into a scratch canvas and turns the lit pixels into points. */
  const build = (): Layout | null => {
    const rect = canvas.getBoundingClientRect();
    const width = Math.max(1, Math.round(rect.width)), height = Math.max(1, Math.round(rect.height));
    if (width < 40 || height < 20) return null;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const rows = lines(width);
    const scratch = document.createElement('canvas');
    scratch.width = width;
    scratch.height = height;
    const g = scratch.getContext('2d', { willReadFrequently: true });
    if (!g) return null;
    const family = getComputedStyle(canvas).fontFamily || 'system-ui, sans-serif';
    const TRACK = .2; // letter spacing as a share of the font size
    // Measure at a reference size, then scale to what fits the width and the height.
    const REF = 100;
    g.font = `700 ${REF}px ${family}`;
    const measure = (text: string) => [...text].reduce((sum, ch) => sum + g.measureText(ch).width, 0) + REF * TRACK * (text.length - 1);
    const widths = rows.map(measure); // at the reference size
    const widest = Math.max(...widths);
    const size = Math.max(10, Math.min(width * .94 / widest * REF, (height * .86 / rows.length) / 1.0, 120));
    g.font = `700 ${size}px ${family}`;
    g.fillStyle = '#fff';
    g.textBaseline = 'middle';
    rows.forEach((row, index) => {
      let x = (width - (widths[index] * size) / REF) / 2;
      const y = height * (index + .5) / rows.length;
      for (const ch of row) { g.fillText(ch, x, y); x += g.measureText(ch).width + size * TRACK; }
    });

    const pixels = g.getImageData(0, 0, width, height).data;
    let lit = 0;
    for (let i = 3; i < pixels.length; i += 4) if (pixels[i] > 110) lit++;
    let step = Math.max(2, Math.ceil(Math.sqrt(lit / TARGET_POINTS)));
    const sample = (): number[] => {
      const found: number[] = [];
      for (let y = step >> 1; y < height; y += step) for (let x = step >> 1; x < width; x += step) if (pixels[(y * width + x) * 4 + 3] > 110) found.push(x, y);
      return found;
    };
    let found = sample();
    while (found.length / 2 > MAX_POINTS) { step++; found = sample(); }

    // Deterministic scatter, so the page opens the same way every time.
    let seed = 20240607;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const n = found.length / 2;
    const out: Layout = { width, height, tx: new Float32Array(n), ty: new Float32Array(n), sx: new Float32Array(n), sy: new Float32Array(n), delay: new Float32Array(n), tint: new Uint8Array(n), size: Math.max(1.4, step * .62) };
    for (let i = 0; i < n; i++) {
      const x = found[i * 2], y = found[i * 2 + 1];
      out.tx[i] = x;
      out.ty[i] = y;
      out.sx[i] = x + (random() - .5) * width * .9;
      out.sy[i] = y + (random() - .5) * height * 3.2;
      out.delay[i] = (x / width) * SPREAD_MS * .6 + random() * SPREAD_MS * .4;
      out.tint[i] = random() < ACCENT_SHARE ? 1 : 0;
    }
    return out;
  };

  const drawAt = (ms: number): void => {
    if (!layout) return;
    const l = layout;
    const paths = Array.from({ length: LEVELS * 2 }, () => new Path2D());
    const half = l.size / 2;
    for (let i = 0; i < l.tx.length; i++) {
      const p = Math.min(1, Math.max(0, (ms - l.delay[i]) / FLIGHT_MS));
      if (p <= 0) continue;
      const e = 1 - Math.pow(1 - p, 4);
      const level = Math.max(1, Math.ceil(Math.min(1, p * 3) * LEVELS));
      paths[l.tint[i] * LEVELS + level - 1].rect(l.sx[i] + (l.tx[i] - l.sx[i]) * e - half, l.sy[i] + (l.ty[i] - l.sy[i]) * e - half, l.size, l.size);
    }
    ctx.clearRect(0, 0, l.width, l.height);
    for (let k = 0; k < paths.length; k++) {
      const level = (k % LEVELS) + 1;
      ctx.fillStyle = k < LEVELS ? `rgba(255,255,255,${.92 * level / LEVELS})` : `rgba(${ACCENT_RGB},${level / LEVELS})`;
      ctx.fill(paths[k]);
    }
  };

  const total = () => SPREAD_MS + FLIGHT_MS + 40;
  const tick = (now: number): void => {
    raf = 0;
    const elapsed = now - started;
    drawAt(elapsed);
    if (elapsed >= total()) { finished = true; return; } // the picture is final: no more frames until a resize
    raf = requestAnimationFrame(tick);
  };

  const relayout = (): void => {
    layout = build();
    if (finished) drawAt(Infinity);
    else if (!raf && !stopped) raf = requestAnimationFrame(tick);
  };
  const observer = new ResizeObserver(() => relayout());
  observer.observe(canvas);
  started = performance.now();
  relayout();

  return {
    stop() { stopped = true; observer.disconnect(); if (raf) cancelAnimationFrame(raf); raf = 0; },
    drawAt,
    get count() { return layout ? layout.tx.length : 0; },
  };
}
