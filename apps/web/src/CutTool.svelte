<script lang="ts">
  import { paperInk } from './lib/paper';
  import { isManim } from './lib/theme';
  import type { SpaceItem } from './lib/viewer3d';
  import type { KeptPaper, PaperColours, PnmEngine, PointPositions, Vec2 } from './lib/types';

  // Cuts the paper as it lies, through all of its layers, along a straight line drawn across it. What is going to go is shaded
  // while the line is drawn, and falls away when it is let go. An end at a point follows that point.

  export let engine: PnmEngine | null;
  /** Where the points are on the paper as it lies, and the paper when it lies folded. */
  export let positions: PointPositions;
  export let kept: KeptPaper | null;
  export let colours: PaperColours | undefined;
  export let active: boolean;
  export let status: string;
  export let probe: (at: Vec2, finger: boolean) => { point: number | null; curve: number | null };
  /** So many pixels as a length on the paper. */
  export let reach: (px: number) => number;
  /** Tells of the cut that was made. */
  export let made: (id: number) => void;
  export let kick: () => void;
  /** The line and what goes, as items of the 3D view. */
  export let lit: SpaceItem[] = [];

  interface End { id: number | null; at: Vec2 }
  let from: End | null = null, to: End | null = null;
  /** Where the line enters and leaves the paper, and the parts that go, the last on top. */
  interface Off { ends: Vec2[]; rings: Vec2[][] }
  let off: Off | null = null, light = 0;
  /** What has been cut off, on its way down. */
  let falls: { rings: Vec2[][]; t: number } | null = null;
  const FALL_MS = 760;

  $: if (!active) { from = to = null; kick(); }
  /** Whether a cut is just being made, so that nothing else has to show what has gone. */
  export const falling = (): boolean => falls !== null;

  function endAt(at: Vec2, finger: boolean): End {
    const id = probe(at, finger).point, point = id === null ? undefined : positions.get(id);
    return point ? { id, at: point } : { id: null, at };
  }
  const paired = (list: ArrayLike<number>): Vec2[] => Array.from({ length: list.length / 2 }, (_, i) => ({ x: list[2 * i], y: list[2 * i + 1] }));
  function readOff(a: Vec2, b: Vec2): Off | null {
    const list = engine!.cut_off(a.x, a.y, b.x, b.y), rings: Vec2[][] = [];
    for (let i = 4; i < list.length;) { const n = list[i]; rings.push(paired(list.subarray(i + 1, i += n + 1))); }
    return list.length ? { ends: paired(list.subarray(0, 4)), rings } : null;
  }

  export function down(at: Vec2, finger: boolean): void {
    from = endAt(at, finger);
    to = null;
    kick();
  }
  export function move(at: Vec2, finger: boolean): void {
    if (!from || !engine) return;
    const end = endAt(at, finger);
    to = Math.hypot(end.at.x - from.at.x, end.at.y - from.at.y) > reach(8) ? end : null;
    off = (to && readOff(from.at, to.at)) ?? (light > 0 ? off : null);
    if (to && !readOff(from.at, to.at)) to = null;
    kick();
  }
  export function up(): void {
    const [a, b] = [from, to];
    from = to = null;
    kick();
    if (!a || !b || !off || !engine) return;
    try {
      const id = engine.add_cut([a.at.x, a.at.y, b.at.x, b.at.y], a.id ?? undefined, b.id ?? undefined);
      falls = { rings: off.rings, t: 0 };
      off = null;
      light = 0;
      made(id);
      status = kept ? 'Cut through every layer · open the paper with the Fold slider to see it' : 'Cut · the smaller part is gone; the Inspector keeps the other one instead';
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }
  /** Lets go without cutting: a second finger has come down. */
  export function release(): void { from = to = null; kick(); }

  /** Moves what is shown on; whether it is still on the way. */
  export function step(dt: number): boolean {
    const goal = from && to ? 1 : 0, was = light;
    light = goal > light ? Math.min(1, light + dt / 110) : Math.max(goal, light - dt / 170);
    if (!light && !goal) off = null;
    if (falls && (falls.t += dt / FALL_MS) >= 1) falls = null;
    lit = items();
    return was !== light || falls !== null;
  }

  const GONE = (): string => (isManim() ? '252,98,85' : '255,120,110');
  /** The side of a part that is seen: the back where its corners go round the other way. */
  const isBack = (ring: Vec2[]) => ring.reduce((sum, p, i) => { const q = ring[(i + 1) % ring.length]; return sum + p.x * q.y - q.x * p.y; }, 0) < 0;
  function items(): SpaceItem[] {
    const high = (kept?.high ?? 0) + .012, ink = `rgb(${GONE()})`, [front, back] = paperInk(colours).map((rgb) => `rgb(${rgb})`), out: SpaceItem[] = [];
    if (off && light > 0) {
      const at = (p: Vec2) => ({ ...p, z: high });
      out.push(...off.rings.slice(-1).map((ring): SpaceItem => ({ color: ink, opacity: .34 * light, kind: { type: 'polygon', data: { ring: ring.map(at) } } })));
      out.push({ color: ink, opacity: light, size: 1.6, kind: { type: 'polyline', data: { runs: [off.ends.map(at)] } } });
    }
    if (falls) {
      const { t, rings } = falls;
      out.push(...rings.map((ring): SpaceItem => ({ color: isBack(ring) ? back : front, opacity: (1 - t) ** 1.5, kind: { type: 'polygon', data: { ring: ring.map((p) => ({ ...p, z: -4.5 * t * t })) } } })));
    }
    return out;
  }

  export function draw(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2): void {
    const trace = (ring: Vec2[]) => { context.beginPath(); ring.forEach((p, i) => { const at = screen(p); if (i) context.lineTo(at.x, at.y); else context.moveTo(at.x, at.y); }); };
    context.save();
    context.lineCap = context.lineJoin = 'round';
    if (falls) {
      const { t, rings } = falls, [front, back] = paperInk(colours), corners = rings.flat().map(screen);
      const middle = corners.reduce((sum, p) => ({ x: sum.x + p.x / corners.length, y: sum.y + p.y / corners.length }), { x: 0, y: 0 });
      context.translate(middle.x, middle.y + 260 * t * t);
      context.rotate(.35 * t * t);
      context.translate(-middle.x, -middle.y);
      context.globalAlpha = (1 - t) ** 1.5;
      for (const ring of rings) {
        trace(ring);
        context.closePath();
        context.fillStyle = `rgb(${isBack(ring) ? back : front})`;
        context.fill();
      }
      context.setTransform(1, 0, 0, 1, 0, 0);
    }
    context.restore();
    if (!off || light <= 0) return;
    context.save();
    context.lineCap = context.lineJoin = 'round';
    context.globalAlpha = light;
    context.fillStyle = `rgba(${GONE()},.3)`;
    // The layers lie on each other: what goes is shaded once.
    context.beginPath();
    for (const ring of off.rings) {
      const way = isBack(ring) ? [...ring].reverse() : ring;
      way.forEach((p, i) => { const at = screen(p); if (i) context.lineTo(at.x, at.y); else context.moveTo(at.x, at.y); });
      context.closePath();
    }
    context.fill();
    context.strokeStyle = `rgb(${GONE()})`;
    context.lineWidth = isManim() ? 3 : 2;
    trace(off.ends);
    context.stroke();
    context.restore();
  }
</script>
