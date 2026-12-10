/** The title on the landing page: a couple of thousand points of light drift in from all over and settle into the
 *  letters, then the real, smoothly drawn lettering fades in over them (so the final picture has true curves and
 *  hairlines, not a dot-matrix approximation). Built to be cheap: the text is sampled once into a grid of points, a
 *  frame is a handful of batched rects, and the animation loop stops for good once the lettering is in (a resize just
 *  paints the finished picture again). */
export interface Run {
  text: string;
  /** Set in italic and the accent colour. */
  accent?: boolean;
}

export interface Wordmark {
  /** Stops the animation and releases the observers. */
  stop(): void;
  /** Paints the frame `ms` after the start; used by the loop, and handy for checking the animation without waiting. */
  drawAt(ms: number): void;
  /** Number of points forming the letters. */
  readonly count: number;
}

/** Aim for about this many points; the sampling grid widens until the letters fit it. */
const TARGET_POINTS = 2200;
const MAX_POINTS = 3200;
/** Each point flies for this long, after a start delay of up to `SPREAD_MS` (sweeping left to right, with jitter). */
const FLIGHT_MS = 1500;
const SPREAD_MS = 800;
/** Then the lettering fades in while the points fade out. */
const FADE_MS = 800;
const ACCENT_RGB = '127,212,255';
const LEVELS = 4;

interface Placed { text: string; x: number; y: number; width: number; accent: boolean; }
interface Layout {
  width: number;
  height: number;
  font: (accent: boolean) => string;
  placed: Placed[];
  tx: Float32Array;
  ty: Float32Array;
  sx: Float32Array;
  sy: Float32Array;
  delay: Float32Array;
  tint: Uint8Array;
  size: number;
}

export function startWordmark(canvas: HTMLCanvasElement, lines: (width: number) => Run[][]): Wordmark {
  const context = canvas.getContext('2d', { alpha: true });
  if (!context) return { stop() {}, drawAt() {}, count: 0 };
  const ctx = context;
  let layout: Layout | null = null;
  let started = performance.now();
  let raf = 0;
  let finished = false;
  let stopped = false;

  /** Lays the words out, draws them into a scratch canvas and turns the lit pixels into points. */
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
    const font = (accent: boolean, px: number) => `${accent ? 'italic ' : ''}300 ${px}px ${family}`;
    // Measure at a reference size, then scale to what fits the width and the height.
    const REF = 100;
    const widths = rows.map((row) => row.reduce((sum, run) => { g.font = font(!!run.accent, REF); return sum + g.measureText(run.text).width; }, 0));
    const widest = Math.max(...widths);
    const size = Math.max(10, Math.min(width * .94 / widest * REF, height * .8 / rows.length, 132));
    const placed: Placed[] = [];
    g.fillStyle = '#fff';
    g.textBaseline = 'alphabetic';
    rows.forEach((row, index) => {
      let x = (width - (widths[index] * size) / REF) / 2;
      // Baseline: the row's slot, with the letters sitting a little below the middle of it.
      const y = height * (index + .5) / rows.length + size * .3;
      for (const run of row) {
        g.font = font(!!run.accent, size);
        const w = g.measureText(run.text).width;
        g.fillText(run.text, x, y);
        placed.push({ text: run.text, x, y, width: w, accent: !!run.accent });
        x += w;
      }
    });

    const pixels = g.getImageData(0, 0, width, height).data;
    let lit = 0;
    for (let i = 3; i < pixels.length; i += 4) if (pixels[i] > 110) lit++;
    let stride = Math.max(2, Math.ceil(Math.sqrt(lit / TARGET_POINTS)));
    const sample = (): number[] => {
      const found: number[] = [];
      for (let y = stride >> 1; y < height; y += stride) for (let x = stride >> 1; x < width; x += stride) if (pixels[(y * width + x) * 4 + 3] > 110) found.push(x, y);
      return found;
    };
    let found = sample();
    while (found.length / 2 > MAX_POINTS) { stride++; found = sample(); }

    // Deterministic scatter, so the page opens the same way every time.
    let seed = 20240607;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const n = found.length / 2;
    const out: Layout = {
      width, height, placed, font: (accent) => font(accent, size),
      tx: new Float32Array(n), ty: new Float32Array(n), sx: new Float32Array(n), sy: new Float32Array(n),
      delay: new Float32Array(n), tint: new Uint8Array(n), size: Math.max(1.3, stride * .7),
    };
    const accented = placed.filter((p) => p.accent);
    for (let i = 0; i < n; i++) {
      const x = found[i * 2], y = found[i * 2 + 1];
      out.tx[i] = x;
      out.ty[i] = y;
      out.sx[i] = x + (random() - .5) * width * .9;
      out.sy[i] = y + (random() - .5) * height * 3.2;
      out.delay[i] = (x / width) * SPREAD_MS * .6 + random() * SPREAD_MS * .4;
      out.tint[i] = accented.some((r) => x >= r.x && x <= r.x + r.width && Math.abs(y - r.y) < size) ? 1 : 0;
    }
    return out;
  };

  const drawAt = (ms: number): void => {
    if (!layout) return;
    const l = layout;
    const settled = Math.min(1, Math.max(0, (ms - SPREAD_MS - FLIGHT_MS) / FADE_MS));
    const letters = settled * settled * (3 - 2 * settled);
    // Clear whole device pixels: at a fractional pixel ratio the CSS-sized rectangle leaves the last row and column half-cleared,
    // and points flying in from outside would pile up there as a faint line.
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.restore();
    if (letters < 1) {
      const paths = Array.from({ length: LEVELS * 2 }, () => new Path2D());
      const half = l.size / 2;
      for (let i = 0; i < l.tx.length; i++) {
        const p = Math.min(1, Math.max(0, (ms - l.delay[i]) / FLIGHT_MS));
        if (p <= 0) continue;
        const e = 1 - Math.pow(1 - p, 4);
        const level = Math.max(1, Math.ceil(Math.min(1, p * 3) * LEVELS));
        paths[l.tint[i] * LEVELS + level - 1].rect(l.sx[i] + (l.tx[i] - l.sx[i]) * e - half, l.sy[i] + (l.ty[i] - l.sy[i]) * e - half, l.size, l.size);
      }
      const fade = 1 - letters;
      for (let k = 0; k < paths.length; k++) {
        const level = (k % LEVELS) + 1;
        ctx.fillStyle = k < LEVELS ? `rgba(255,255,255,${.92 * fade * level / LEVELS})` : `rgba(${ACCENT_RGB},${fade * level / LEVELS})`;
        ctx.fill(paths[k]);
      }
    }
    if (letters > 0) {
      ctx.textBaseline = 'alphabetic';
      for (const word of l.placed) {
        ctx.font = l.font(word.accent);
        ctx.fillStyle = word.accent ? `rgba(${ACCENT_RGB},${letters})` : `rgba(255,255,255,${.96 * letters})`;
        ctx.fillText(word.text, word.x, word.y);
      }
    }
  };

  const total = () => SPREAD_MS + FLIGHT_MS + FADE_MS + 40;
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
