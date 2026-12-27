<script lang="ts">
  /**
   * The outline of the potter's wheel, to be shaped by hand. It is drawn on both sides of its axis, as the body is seen from
   * the side; the places to take hold of are on the right. The engine says where they are and what a drag does.
   */
  import { onMount } from 'svelte';
  import { accent } from './lib/renderer';
  import { ShapeHandles } from './lib/shapeHandles';
  import { onTheme } from './lib/theme';
  import type { Construction, PnmEngine, Vec2 } from './lib/types';

  export let engine: PnmEngine;
  export let snapshot: Construction;
  export let refresh: (sliding?: boolean) => void;
  /** Whatever still grows is done before a drag begins. */
  export let settle: () => void;
  export let status: string;

  /** The size of the picture, and how far it shows the outline either way from the middle. */
  const WIDTH = 232, HEIGHT = 156, WIDE = 3.8;
  const SCALE = WIDTH / 2 / WIDE, MORPH_MS = 420, STEP = .06;

  let canvas: HTMLCanvasElement;
  let mounted = false;
  /** The curve as it is, `r, z` of each point, the one it comes from while it changes by itself, and when that began. */
  let curve = new Float64Array(), from: Float64Array | null = null, t0 = 0;
  let places = new Float64Array();
  const marks = new ShapeHandles();
  let pointer: Vec2 | null = null;
  let grab: { handle: number; dx: number; dy: number } | null = null;
  /** The pointer has moved since the outline followed it: once in a frame is enough. */
  let behind = false;
  /** The node the arrow keys move, once the outline has been reached by keyboard. */
  let chosen: number | null = null;
  let frame = 0, last = 0;
  const finger = window.matchMedia('(pointer: coarse)');

  const screen = (at: Vec2): Vec2 => ({ x: WIDTH / 2 + at.x * SCALE, y: HEIGHT / 2 - at.y * SCALE });
  const back = (at: Vec2): Vec2 => ({ x: (at.x - WIDTH / 2) / SCALE, y: (HEIGHT / 2 - at.y) / SCALE });
  const reach = () => (finger.matches ? 22 : 13);

  $: if (mounted) take(snapshot);
  function take(_: Construction): void {
    const told = engine.outline(), count = 2 * told[0];
    if (!told.length) return;
    const next = told.slice(1, 1 + count);
    if (!next.some((v, i) => v !== curve[i])) return;
    places = told.slice(1 + count);
    // By hand it follows at once; another outline is come to smoothly.
    if (!grab && chosen === null && curve.length === next.length) { from = seen(performance.now()); t0 = performance.now(); } else from = null;
    curve = next;
    if (chosen !== null) marks.held = node(chosen);
    kick();
  }
  function seen(now: number): Float64Array {
    if (!from) return curve;
    const t = Math.min(1, (now - t0) / MORPH_MS), part = t * t * (3 - 2 * t);
    return curve.map((v, i) => from![i] + (v - from![i]) * part);
  }

  function kick(): void { if (!frame && mounted) frame = requestAnimationFrame(draw); }
  function draw(now: number): void {
    frame = 0;
    catchUp();
    const context = canvas.getContext('2d')!, ratio = window.devicePixelRatio || 1;
    if (canvas.width !== WIDTH * ratio) { canvas.width = WIDTH * ratio; canvas.height = HEIGHT * ratio; }
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, WIDTH, HEIGHT);
    const dt = Math.min(50, now - last), line = seen(now), rgb = accent(), count = line.length / 2;
    last = now;
    const point = (i: number, side: number) => screen({ x: side * line[2 * i], y: line[2 * i + 1] });
    context.lineWidth = 1;
    context.setLineDash([3, 4]);
    context.strokeStyle = 'rgba(255,255,255,.2)';
    context.beginPath();
    context.moveTo(WIDTH / 2, 0);
    context.lineTo(WIDTH / 2, HEIGHT);
    context.stroke();
    context.setLineDash([]);
    context.beginPath();
    for (let i = 0; i < count; i++) { const at = point(i, 1); context.lineTo(at.x, at.y); }
    for (let i = count - 1; i >= 0; i--) { const at = point(i, -1); context.lineTo(at.x, at.y); }
    context.fillStyle = `rgba(${rgb},.07)`;
    context.fill();
    // The circles the nodes go round.
    context.strokeStyle = `rgba(${rgb},.16)`;
    for (let i = 0; i < places.length; i += 3) {
      if (places[i + 2] || !places[i]) continue;
      const at = screen({ x: 0, y: places[i + 1] });
      context.beginPath();
      context.ellipse(at.x, at.y, places[i] * SCALE, places[i] * SCALE * .18, 0, 0, 2 * Math.PI);
      context.stroke();
    }
    // Beyond the last node a cone goes on, fainter and fainter.
    const nodes = places.filter((_, i) => i % 3 === 2 && !places[i]).length, [r, z] = places.subarray(3 * nodes - 3);
    let end = 0;
    for (let i = 1; i < count; i++) if (Math.hypot(curve[2 * i] - r, curve[2 * i + 1] - z) < Math.hypot(curve[2 * end] - r, curve[2 * end + 1] - z)) end = i;
    context.lineCap = 'round';
    for (const side of [-1, 1]) {
      const strength = side > 0 ? .95 : .4;
      context.lineWidth = side > 0 ? 2 : 1.4;
      context.strokeStyle = `rgba(${rgb},${strength})`;
      context.beginPath();
      for (let i = 0; i <= end; i++) { const at = point(i, side); context.lineTo(at.x, at.y); }
      context.stroke();
      for (let i = end; i < count - 1; i++) {
        context.strokeStyle = `rgba(${rgb},${strength * .7 * (1 - (i - end) / (count - 1 - end))})`;
        const a = point(i, side), b = point(i + 1, side);
        context.beginPath();
        context.moveTo(a.x, a.y);
        context.lineTo(b.x, b.y);
        context.stroke();
      }
    }
    const moving = !!from && now - t0 < MORPH_MS;
    if (!moving) from = null;
    const busy = marks.step(places, dt, !moving, pointer, reach(), screen, () => false);
    marks.draw(context, screen, rgb, finger.matches, { x: 0, y: 0 });
    if (busy || moving) kick();
  }

  function at(event: PointerEvent): Vec2 {
    const box = canvas.getBoundingClientRect();
    return { x: (event.clientX - box.left) * WIDTH / box.width, y: (event.clientY - box.top) * HEIGHT / box.height };
  }
  function down(event: PointerEvent): void {
    if (event.button !== 0) return;
    pointer = at(event);
    chosen = null;
    marks.held = null;
    settle();
    const handle = marks.at(pointer, reach(), screen);
    if (handle === null) { kick(); return; }
    canvas.setPointerCapture(event.pointerId);
    const place = marks.place(handle), under = back(pointer);
    engine.begin_action();
    grab = { handle, dx: place.x - under.x, dy: place.y - under.y };
    marks.held = place;
    status = marks.isSide(handle) ? 'Pull it out: the outline gets another place to be shaped by' : handle ? 'Drag it: the surface follows · onto its neighbour it is gone' : 'The middle of the surface goes up and down';
    kick();
  }
  function move(event: PointerEvent): void {
    pointer = at(event);
    behind = !!grab;
    kick();
  }
  function catchUp(): void {
    if (!behind || !grab || !pointer) return;
    behind = false;
    const to = back(pointer);
    shape(grab.handle, to.x + grab.dx, to.y + grab.dy);
  }
  function up(event: PointerEvent): void {
    catchUp();
    if (event.pointerType !== 'mouse') pointer = null;
    if (grab) { grab = null; marks.held = null; refresh(); }
    kick();
  }
  function shape(handle: number, r: number, z: number): void {
    const held = engine.drag_outline(handle, r, z);
    if (!held.length) return;
    marks.held = { x: held[0], y: held[1] };
    refresh(true);
  }

  const node = (i: number): Vec2 => ({ x: places[3 * i], y: places[3 * i + 1] });
  function key(event: KeyboardEvent): void {
    const count = places.filter((_, i) => i % 3 === 2 && !places[i]).length, i = Math.min(chosen ?? 1, count - 1);
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[event.key];
    const next = { PageUp: 1, PageDown: -1 }[event.key];
    if (!way && !next && event.key !== 'Delete') return;
    event.preventDefault();
    event.stopPropagation();
    chosen = next ? Math.max(0, Math.min(count - 1, chosen === null ? i : i + next)) : i;
    if (!next) {
      settle();
      if (!event.repeat) engine.begin_action();
      const from = node(i), to = way ? { x: from.x + STEP * way[0], y: from.y + STEP * way[1] } : node(i ? i - 1 : 1);
      if (way || i) shape(i, to.x, to.y);
      refresh();
    }
    marks.held = node(chosen);
    status = `Place ${chosen + 1} of ${count} on the outline`;
    kick();
  }

  onMount(() => {
    mounted = true;
    const stop = onTheme(kick);
    return () => { mounted = false; stop(); cancelAnimationFrame(frame); };
  });
</script>

<!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
<canvas bind:this={canvas} class="outline" style:width="{WIDTH}px" style:height="{HEIGHT}px" role="application" tabindex="0"
  aria-label="The outline that is turned about the dashed axis. Page up and Page down choose a place on it, the arrow keys move it, and Delete takes it away."
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={() => { if (!grab) { pointer = null; kick(); } }}
  onkeydown={key} onblur={() => { chosen = null; marks.held = null; kick(); }}></canvas>
