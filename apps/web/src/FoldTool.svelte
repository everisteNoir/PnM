<script lang="ts">
  import { eased, glide, unfold } from './lib/motion';
  import { objectTitle } from './lib/objects';
  import type { SpaceItem } from './lib/viewer3d';
  import { isPointObject, isStraight, type Construction, type Crease, type FoldChoice, type FoldCondition, type PnmEngine, type PointPositions, type Vec2 } from './lib/types';

  // One tool for all seven axioms: what the crease has to do is said by tapping and dragging, and the engine finds every fold
  // that does it. While something is dragged the paper is folded under the hand.

  export let engine: PnmEngine | null;
  export let snapshot: Construction;
  export let positions: PointPositions;
  export let active: boolean;
  export let status: string;
  /** Where the bar stands when the panel at the bottom is open. */
  export let foot: string | null = null;
  /** What of the figure is at a place of the paper. */
  export let probe: (at: Vec2, finger: boolean) => { point: number | null; curve: number | null };
  /** So many pixels as a length on the paper. */
  export let reach: (px: number) => number;
  /** Whether a place is beside the paper. */
  export let beside: (at: Vec2) => boolean;
  /** Makes a point at a place. */
  export let place: (at: Vec2) => number;
  /** Tells of the creases that were made. */
  export let made: (ids: number[]) => void;
  export let kick: () => void;
  /** The folds to choose from as lines of the 3D view. */
  export let waiting: SpaceItem[] = [];

  const HINT = 'Drag a point or a side to where it is to land, or tap a point or a line the crease goes through';
  /** How long the paper takes over and back, and how long it lies folded in between. */
  const OVER_MS = 420, BACK_MS = 640, HURRY_MS = 200, REST_MS = 260;

  /** What the pointer holds: a point, a line, or (without `id`) an empty place of the paper; or it is on one of the folds to choose from. */
  interface Held { id: number | null; line: boolean; at: Vec2; moved: boolean; finger: boolean; choice: number | null; /** The choice was tried before the press. */ known: boolean }
  let held: Held | null = null;
  let cursor: Vec2 | null = null;
  let conditions: FoldCondition[] = [];
  let choices: FoldChoice[] = [];
  let axiom: number | null = null;
  let tried: number | null = null;
  /** The place that was taken hold of last: its side of the paper is the one that turns. */
  let grabbed: Vec2 | null = null;
  /** How brightly each of the folds to choose from is drawn. */
  let light: number[] = [];

  /** The paper on its way over (`goal` 1) or back; `by` is what folds it, and `then` whether it opens again by itself. */
  interface Turning { crease: Crease; aim: Crease; toward: number[]; t: number; goal: 0 | 1; rest: number; by: unknown; then: boolean }
  let paper: Turning | null = null;
  let next: Turning | null = null;
  export const folding = (): boolean => paper !== null;
  /** How far it is folded, 0..1. */
  export const share = (): number => (paper ? eased(paper.t) : 0);
  /** Whether something was said of the crease already. */
  export const pending = (): boolean => conditions.length > 0;

  $: usable = choices.filter((c) => c.cuts);
  $: said = conditions.length && (choices.length || axiom !== null || complete(conditions)) ? `${axiom === null ? 'Fold' : `O${axiom}`} · ${count(usable.length)}` : '';
  $: if (!active) clear();
  // What a condition speaks of may have been deleted.
  $: if (conditions.some((c) => Object.values(c).some((v) => typeof v === 'number' && !snapshot.objects.some((o) => o.id === v)))) clear();
  const count = (n: number) => (n === 0 ? 'no fold' : n === 1 ? '1 fold' : `${n} folds`);

  const object = (id: number) => snapshot.objects.find((o) => o.id === id);
  const isPoint = (id: number) => { const o = object(id); return !!o && isPointObject(o); };
  /** A condition that leaves no freedom: it is a fold alone. */
  const whole = (c: FoldCondition) => c.type === 'align' || (c.type === 'onto' && isPoint(c.target));
  const complete = (list: FoldCondition[]) => list.length === 2 || (list.length === 1 && whole(list[0]));

  /** What an object is called in a condition: a side of the paper or a segment by its ends. */
  function nameOf(id: number): string {
    const o = object(id);
    if (!o) return `#${id}`;
    if (o.label) return o.label;
    const { kind } = o;
    const ends = kind.type === 'segment' ? [kind.data.start, kind.data.end].map((end) => object(end)?.label)
      : kind.type === 'paper_edge' ? edgeEnds(kind.data.index) : [];
    return ends.length === 2 && ends.every(Boolean) ? ends.join('') : objectTitle(o);
  }
  function edgeEnds(index: number): (string | undefined)[] {
    const corners = snapshot.objects.flatMap((o) => (o.kind.type === 'paper_corner' ? [{ index: o.kind.data.index, label: o.label }] : []));
    return [index, (index + 1) % corners.length].map((at) => corners.find((c) => c.index === at)?.label);
  }
  // The names are read again when the objects change.
  const words = (c: FoldCondition, _of: Construction): string => (c.type === 'through' ? `through ${nameOf(c.point)}` : c.type === 'itself' ? `${nameOf(c.line)} onto itself` : `${nameOf(c.type === 'onto' ? c.point : c.line)} → ${nameOf(c.target)}`);

  /** What can be combined with what is being dragged now: the one condition that leaves the crease free to move. */
  const before = (): FoldCondition | null => (conditions.length === 1 && !whole(conditions[0]) ? conditions[0] : null);
  function joined(c: FoldCondition): FoldCondition[] {
    const first = before();
    return first && !whole(c) && !(first.type === 'itself' && c.type === 'itself') ? [first, c] : [c];
  }
  function ask(list: FoldCondition[]): { axiom: number | null; folds: FoldChoice[] } {
    return complete(list) ? JSON.parse(engine!.fold_choices(list)) : { axiom: null, folds: [] };
  }

  /** What a held thing can be brought onto at a place. */
  function targetAt(at: Vec2, h: Held): number | null {
    const { point, curve } = probe(at, h.finger);
    if (!h.line && point !== null && point !== h.id) return point;
    const on = curve === null || curve === h.id ? undefined : object(curve);
    if (!on) return null;
    return isStraight(on) || (!h.line && /circle|rim/.test(on.kind.type)) || on.kind.type === 'implicit' ? on.id : null;
  }
  const landing = (h: Held & { id: number }, target: number): FoldCondition => (h.line ? { type: 'align', line: h.id, target } : { type: 'onto', point: h.id, target });

  // --- The pointer ---
  /** Takes a press on the paper; false beside it, where the canvas is moved instead. */
  export function down(at: Vec2, finger: boolean): boolean {
    if (!engine) return false;
    const known = tried;
    hover(at, finger);
    const { point, curve } = probe(at, finger), line = curve === null ? undefined : object(curve);
    const on = point !== null ? { id: point, line: false } : line && isStraight(line) ? { id: line.id, line: true } : null;
    if (!on && tried === null && beside(at)) return false;
    const from = (on && !on.line && positions.get(on.id)) || at;
    held = { id: on?.id ?? null, line: !!on?.line, at: { x: from.x, y: from.y }, moved: false, finger, choice: tried, known: known !== null && known === tried };
    cursor = at;
    return true;
  }

  export function move(at: Vec2, finger: boolean): void {
    if (!held) { hover(at, finger); return; }
    if (!held.moved && Math.hypot(at.x - (cursor ?? at).x, at.y - (cursor ?? at).y) < reach(finger ? 9 : 5)) return;
    if (!held.moved) {
      held.moved = true;
      tried = null;
      if (paper && paper.by !== held) { paper.goal = 0; paper.then = false; }
    }
    cursor = at;
    kick();
  }

  export function up(): void {
    const h = held;
    held = null;
    if (!h || !engine) return;
    try {
      if (h.moved) drop(h);
      else tap(h);
    } catch (error) {
      open();
      status = error instanceof Error ? error.message : String(error);
    }
    kick();
  }

  /** Lets go of what is held without doing anything with it. */
  export function release(): void { if (held) { held = null; open(); } }

  export function clear(): void {
    held = cursor = grabbed = null;
    conditions = [];
    choices = [];
    axiom = tried = null;
    open();
  }

  /** Forgets the figure: another one was opened. */
  export function reset(): void {
    clear();
    paper = next = null;
    engine?.set_folding([], [], 0);
  }

  export function hover(at: Vec2 | null, finger = false): void {
    if (held?.moved || usable.length < 2) return;
    let best: number | null = null, near = reach(finger ? 24 : 14);
    if (at) usable.forEach(({ crease: [nx, ny, d], ends }, i) => {
      const away = Math.abs(nx * at.x + ny * at.y - d);
      if (!ends || away >= near) return;
      // Beyond its ends there is no crease to point at.
      const [ax, ay, bx, by] = ends, t = ((at.x - ax) * (bx - ax) + (at.y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2);
      if (t > -.05 && t < 1.05) { near = away; best = i; }
    });
    if (best === tried) return;
    tried = best;
    if (best === null) open(); else show(usable[best].crease, usable[best], false, []);
    kick();
  }

  function tap(h: Held): void {
    if (h.choice !== null && usable[h.choice]) {
      // A finger has not pointed at it before: the first touch tries it, the second takes it.
      if (h.known || !h.finger) take([usable[h.choice]]);
      return;
    }
    // Beside the folds to choose from, a click has only missed them.
    if (h.id === null && usable.length > 1) return;
    if (h.id === null) add({ type: 'through', point: place(h.at) });
    else add(h.line ? { type: 'itself', line: h.id } : { type: 'through', point: h.id });
  }

  function drop(h: Held): void {
    grabbed = h.at;
    const target = targetAt(cursor!, h);
    if (target === null && (h.line || before() || beside(cursor!))) {
      open();
      status = h.line ? 'Drop a line on another line' : before() ? 'Drop the point on a line or a circle' : 'Drop it on the paper: on a point, a line, or an empty place';
      return;
    }
    const id = h.id ?? place(h.at);
    add(landing({ ...h, id }, target ?? place(cursor!)));
  }

  function add(c: FoldCondition): void {
    const key = JSON.stringify(c), at = conditions.findIndex((other) => JSON.stringify(other) === key);
    if (at >= 0) { remove(at); return; }
    conditions = joined(c);
    solve();
  }

  function remove(at: number): void {
    conditions = conditions.filter((_, i) => i !== at);
    solve();
    kick();
  }

  function solve(): void {
    tried = null;
    ({ axiom, folds: choices } = ask(conditions));
    const found = choices.filter((c) => c.cuts);
    light = found.map(() => 0);
    if (found.length === 1) { take(found); return; }
    open();
    const [first] = conditions, name = axiom === null ? 'Fold' : `O${axiom}`;
    if (found.length) status = `${name} · ${count(found.length)} · point at one to try it, click it to make it`;
    else if (complete(conditions)) status = choices.length ? `${name} · the crease misses the paper` : `${name} · no fold does this`;
    else status = !first ? HINT
      : first.type === 'through' ? 'Through a point · now a second point, a line to fold onto itself, or drag a point onto a line'
      : first.type === 'itself' ? 'A line onto itself · now tap a point, or drag a point onto another line'
      : 'A point onto a line · now tap a point or a line, or drag a second point onto a line';
  }

  /** Makes the creases, the paper folded along the last one and opened again. */
  function take(list: FoldChoice[]): void {
    const of = conditions, name = axiom === null ? 'Fold' : `O${axiom}`;
    const ids = list.map(({ index }) => engine!.add_fold(of, index)), [last] = list.slice(-1);
    if (list.length === 1) show(last.crease, last, true); else open();
    status = `${name} · ${of.map((c) => words(c, snapshot)).join(', ')}`;
    conditions = [];
    choices = [];
    axiom = tried = null;
    made(ids);
  }

  // --- The paper on its way ---
  /** Which place of the paper turns over: what was taken hold of, or else (of an empty list) the smaller part does. */
  function sideOf(list: FoldCondition[]): number[] {
    const onto = list.filter((c) => c.type === 'onto').pop(), at = onto?.type === 'onto' ? positions.get(onto.point) : list.some((c) => c.type === 'align') ? grabbed : null;
    return at ? [at.x, at.y] : [];
  }
  function show(crease: Crease, by: unknown, then: boolean, toward = sideOf(conditions)): void {
    const to: Turning = { crease, aim: crease, toward, t: 0, goal: 1, rest: then ? REST_MS : 0, by, then };
    if (!paper) { paper = to; next = null; return; }
    // The fold that is there already is finished along the crease asked for; another one opens first.
    const [a, b] = [paper.crease, crease], alike = a[0] * b[0] + a[1] * b[1], off = Math.abs(a[2] - Math.sign(alike) * b[2]);
    if (Math.abs(alike) > .985 && off < reach(40)) { next = null; paper = { ...paper, aim: crease, goal: 1, rest: to.rest, by, then }; }
    else { paper.goal = 0; paper.then = false; next = to; }
  }
  function open(): void {
    next = null;
    if (paper) { paper.goal = 0; paper.then = false; paper.by = null; }
    kick();
  }

  /** The crease while something is dragged: the fold that brings it to what is under the pointer, or as near to the pointer as can be. */
  function follow(h: Held, at: Vec2): void {
    const target = targetAt(at, h), free = engine!.fold_toward(h.line ? null : before(), h.at.x, h.at.y, at.x, at.y);
    let crease: Crease | null = free.length ? [free[0], free[1], free[2]] : null;
    if (target !== null && h.id !== null) {
      const found = ask(joined(landing({ ...h, id: h.id }, target))).folds.filter((c) => c.cuts);
      const off = ({ crease: [nx, ny, d], images }: FoldChoice) => (images.length ? Math.hypot(images[images.length - 2] - at.x, images[images.length - 1] - at.y)
        : crease ? Math.min(Math.hypot(nx - crease[0], ny - crease[1], d - crease[2]), Math.hypot(nx + crease[0], ny + crease[1], d + crease[2])) : 0);
      if (found.length) crease = found.reduce((a, b) => (off(b) < off(a) ? b : a)).crease;
    }
    if (paper && paper.by !== h) return; // the fold before is still opening
    if (!crease) { if (paper) paper.goal = 0; return; }
    if (paper) { paper.aim = crease; paper.goal = 1; }
    else paper = { crease, aim: crease, toward: [h.at.x, h.at.y], t: 0, goal: 1, rest: 0, by: h, then: false };
  }

  /** One frame of whatever moves. Returns whether the paper has changed, and whether anything else is still on its way. */
  export function step(dt: number): { paper: boolean; busy: boolean } {
    let busy = false;
    light.forEach((now, i) => {
      const goal = i === tried ? 1 : tried === null ? .55 : .3;
      if (Math.abs(goal - now) < .01) light[i] = goal; else { light[i] = now + (goal - now) * (1 - Math.exp(-dt / 90)); busy = true; }
    });
    if (busy) waiting = lines();
    if (!engine) return { paper: false, busy };
    if (held?.moved && cursor) follow(held, cursor);
    if (!paper) return { paper: false, busy };
    const p = paper;
    if (p.t >= 1 && p.goal === 1 && p.then && (p.rest -= dt) <= 0) { p.goal = 0; p.then = false; }
    const speed = p.goal ? OVER_MS : next || held?.moved ? HURRY_MS : BACK_MS;
    p.t = p.goal ? Math.min(1, p.t + dt / speed) : Math.max(0, p.t - dt / speed);
    // The crease glides to where it is wanted; the same line has two normals.
    const way = p.crease[0] * p.aim[0] + p.crease[1] * p.aim[1] < 0 ? -1 : 1, part = 1 - Math.exp(-dt / 30);
    const [x, y, d] = p.crease.map((v, i) => v + (way * p.aim[i] - v) * part), size = Math.hypot(x, y) || 1;
    const settled = Math.hypot(x - way * p.aim[0], y - way * p.aim[1], d - way * p.aim[2]) < 1e-4;
    p.crease = settled ? p.aim : [x / size, y / size, d / size];
    if (p.t <= 0 && p.goal === 0) {
      paper = next;
      next = null;
      engine.set_folding([], [], 0);
      return { paper: true, busy: busy || paper !== null };
    }
    engine.set_folding(p.crease, p.toward, eased(p.t));
    return { paper: true, busy: busy || !settled || p.then || p.t !== p.goal };
  }

  // --- The folds to choose from ---
  const ACCENT = '#8fd8ff';
  function lines(): SpaceItem[] {
    return usable.flatMap(({ ends }, i) => (ends ? [{ color: ACCENT, opacity: .35 + .65 * (light[i] ?? 0), dashed: true, kind: { type: 'polyline' as const, data: { runs: [[{ x: ends[0], y: ends[1], z: .01 }, { x: ends[2], y: ends[3], z: .01 }]] } } }] : []));
  }
  $: waiting = usable.length > 1 ? lines() : [];

  export function draw(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2, accent: string): void {
    if (usable.length < 2) return;
    context.save();
    context.lineCap = 'round';
    context.setLineDash([7, 6]);
    usable.forEach(({ ends }, i) => {
      if (!ends) return;
      const a = screen({ x: ends[0], y: ends[1] }), b = screen({ x: ends[2], y: ends[3] }), on = light[i] ?? 0;
      context.beginPath();
      context.moveTo(a.x, a.y);
      context.lineTo(b.x, b.y);
      context.strokeStyle = `rgba(${accent},${Math.min(1, .1 + .9 * on)})`;
      context.lineWidth = 1.3 + on;
      context.stroke();
    });
    context.restore();
  }
</script>

{#if active && conditions.length}
  <div class="finish-chip fold-bar glass" role="group" aria-label="What the fold has to do" style:bottom={foot} transition:glide={{ y: 0, duration: 200 }}>
    {#each conditions as condition, i (JSON.stringify(condition))}
      <button class="fold-chip" aria-label="Remove: {words(condition, snapshot)}" transition:unfold={{ gap: 6, duration: 220 }} onclick={() => remove(i)}><span>{words(condition, snapshot)}</span><i aria-hidden="true">×</i></button>
    {/each}
    {#if said}<b class="fold-said" transition:unfold={{ gap: 6, duration: 220 }}>{said}</b>{/if}
    {#if usable.length > 1}<button class="fold-all" transition:unfold={{ gap: 6, duration: 220 }} onclick={() => { take(usable); kick(); }}>Take all</button>{/if}
  </div>
{/if}
