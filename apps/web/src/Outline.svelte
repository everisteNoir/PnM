<script lang="ts">
  /**
   * The outline of the potter's wheel, to be shaped by hand. It is drawn on both sides of its axis, as the body is seen from
   * the side; the places to take hold of are on the right. Or the growth of an expanding universe: its size over the time. The
   * engine says where the places are and what a drag does.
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
  export let growth = false;
  /** Something else moves the curve step by step, and it is followed at once. */
  export let led = false;

  /** The size of the picture, and how far it shows the outline either way from the middle. */
  const WIDTH = 232, HEIGHT = 156, WIDE = 3.8;
  /** Of the growth: how long it is shown, the pixels of a unit of either, and the room under it and on its left. */
  const LAST = 10, UNIT = 20.6, FOOT = 16;
  const SCALE = WIDTH / 2 / WIDE, MORPH_MS = 420, STEP = growth ? .1 : .06;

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

  const middle = growth ? { x: FOOT, y: HEIGHT - FOOT } : { x: WIDTH / 2, y: HEIGHT / 2 }, scale = growth ? UNIT : SCALE;
  const screen = (at: Vec2): Vec2 => ({ x: middle.x + at.x * scale, y: middle.y - at.y * scale });
  const back = (at: Vec2): Vec2 => ({ x: (at.x - middle.x) / scale, y: (middle.y - at.y) / scale });
  const reach = () => (finger.matches ? 22 : 13);

  $: if (mounted) take(snapshot);
  function take(_: Construction): void {
    const told = growth ? engine.ask_plane('outline', new Float64Array([LAST, 100])) : engine.outline(), count = 2 * told[0];
    if (!told.length) return;
    const next = told.slice(1, 1 + count);
    if (!next.some((v, i) => v !== curve[i])) return;
    places = told.slice(1 + count);
    // By hand it follows at once; another outline is come to smoothly.
    if (!led && !grab && chosen === null && curve.length === next.length) { from = seen(performance.now()); t0 = performance.now(); } else from = null;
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
    context.strokeStyle = 'rgba(255,255,255,.2)';
    if (growth) { drawGrowth(context, line, rgb); return follow(now, dt, context, rgb); }
    context.setLineDash([3, 4]);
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
    follow(now, dt, context, rgb);
  }
  /** The size over the time, with a mark at every unit of both; after the last node it goes on as it grew there, fainter and fainter. */
  function drawGrowth(context: CanvasRenderingContext2D, line: Float64Array, rgb: string): void {
    const count = line.length / 2, nodes = places.filter((_, i) => i % 3 === 2 && !places[i]).length, end = screen({ x: places[3 * nodes - 3], y: 0 }).x;
    context.beginPath();
    context.moveTo(middle.x + .5, 4);
    context.lineTo(middle.x + .5, middle.y + .5);
    context.lineTo(WIDTH - 4, middle.y + .5);
    for (let i = 1; i < LAST; i++) { context.moveTo(middle.x + i * UNIT, middle.y); context.lineTo(middle.x + i * UNIT, middle.y + 3); }
    for (let i = 1; i * UNIT < middle.y - 8; i++) { context.moveTo(middle.x, middle.y - i * UNIT); context.lineTo(middle.x - 3, middle.y - i * UNIT); }
    context.stroke();
    context.font = '10.5px Inter, system-ui, sans-serif';
    context.fillStyle = 'rgba(255,255,255,.5)';
    context.fillText('a', 3, 12);
    context.fillText('t', WIDTH - 9, HEIGHT - 3);
    context.save();
    context.beginPath();
    context.rect(middle.x, 0, WIDTH - middle.x, middle.y);
    context.clip();
    const trace = () => { context.moveTo(middle.x, middle.y); for (let i = 0; i < count; i++) { const at = screen({ x: line[2 * i], y: line[2 * i + 1] }); context.lineTo(at.x, at.y); } };
    context.beginPath();
    trace();
    context.lineTo(screen({ x: LAST, y: 0 }).x, middle.y);
    context.fillStyle = `rgba(${rgb},.07)`;
    context.fill();
    const ink = context.createLinearGradient(end, 0, Math.max(end + 1, WIDTH), 0);
    ink.addColorStop(0, `rgba(${rgb},.95)`);
    ink.addColorStop(1, `rgba(${rgb},.25)`);
    context.lineCap = context.lineJoin = 'round';
    context.lineWidth = 2;
    context.strokeStyle = ink;
    context.beginPath();
    trace();
    context.stroke();
    context.restore();
  }
  /** The places to take hold of, over the curve; another frame while anything still moves. */
  function follow(now: number, dt: number, context: CanvasRenderingContext2D, rgb: string): void {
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
    begun = snapshot.geometry?.plane?.universe?.nodes as Vec2[] | undefined ?? [];
    marks.held = place;
    status = growth ? marks.isSide(handle) ? 'Pull it: the curve gets another place to be shaped by' : 'Drag it: the whole figure follows · onto its neighbour it is gone' : marks.isSide(handle) ? 'Pull it out: the outline gets another place to be shaped by' : handle ? 'Drag it: the surface follows · onto its neighbour it is gone' : 'The middle of the surface goes up and down';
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
  /** The nodes of the growth as they were before it was changed: what is taken hold of is counted by them. */
  let begun: Vec2[] = [];
  function grow(handle: number, t: number, a: number): Float64Array {
    const held = engine.ask_plane('dragged', new Float64Array([handle, t, a, ...begun.flatMap((p) => [p.x, p.y])]));
    if (held.length) engine.set_plane(JSON.stringify({ universe: { nodes: Array.from({ length: held.length / 2 - 1 }, (_, i) => ({ x: held[2 * i + 2], y: held[2 * i + 3] })) } }));
    return held;
  }
  function shape(handle: number, r: number, z: number): void {
    const held = growth ? grow(handle, r, z) : engine.drag_outline(handle, r, z);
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
      begun = [];
      const from = node(i), to = way ? { x: from.x + STEP * way[0], y: from.y + STEP * way[1] } : node(i ? i - 1 : 1);
      if (way || i) shape(i, to.x, to.y);
      refresh();
    }
    marks.held = node(chosen);
    status = `Place ${chosen + 1} of ${count} on the ${growth ? 'curve' : 'outline'}`;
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
  aria-label="{growth ? 'The size of space over the time.' : 'The outline that is turned about the dashed axis.'} Page up and Page down choose a place on it, the arrow keys move it, and Delete takes it away."
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={() => { if (!grab) { pointer = null; kick(); } }}
  onkeydown={key} onblur={() => { chosen = null; marks.held = null; kick(); }}></canvas>
