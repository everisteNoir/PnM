<script lang="ts">
  import { glide } from './lib/motion';
  import { wayColor } from './lib/palette';
  import { WAY_DASH, WAY_NAMES, type Way } from './lib/paper';
  import type { SpaceItem } from './lib/viewer3d';
  import type { PnmEngine, Vec2 } from './lib/types';

  // Folds a line on the paper for good, as a mountain or as a valley: the part of it that is tapped, between the two creases
  // that cross it next to there, or all of it.

  export let engine: PnmEngine | null;
  export let active: boolean;
  export let status: string;
  /** Where the bar stands when the panel at the bottom is open. */
  export let foot: string | null = null;
  export let probe: (at: Vec2, finger: boolean) => { point: number | null; curve: number | null };
  /** The two ends of a line on the paper. */
  export let ends: (id: number) => number[];
  export let marked: () => void;
  export let kick: () => void;
  /** The part under the pointer, as a line of the 3D view. */
  export let lit: SpaceItem[] = [];

  let way: 1 | 2 = 2, whole = false;
  interface Near { id: number; way: Way; ends: number[] }
  let near: Near | null = null, held: { near: Near; at: Vec2 } | null = null;
  /** The part that is lit, and how brightly: it stays until it has faded out. */
  let shown: number[] = [], light = 0;

  $: if (!active) { near = held = null; kick(); }
  $: lit = light > 0 && shown.length ? [{ color: wayColor(way), opacity: .8 * light, size: 2.2, kind: { type: 'polyline', data: { runs: [[{ x: shown[0], y: shown[1], z: .012 }, { x: shown[2], y: shown[3], z: .012 }]] } } }] : [];

  function find(at: Vec2, finger: boolean): Near | null {
    const id = probe(at, finger).curve;
    const [now, ...part] = id === null ? [] : engine!.crease_part_at(id, at.x, at.y);
    return id === null || part.length < 4 ? null : { id, way: now as Way, ends: whole ? ends(id) : part };
  }
  export function hover(at: Vec2 | null, finger = false): void {
    if (held) return;
    near = at && find(at, finger);
    if (near) shown = near.ends;
    kick();
  }
  /** Takes a press on a line; false elsewhere, where the canvas is moved instead. */
  export function down(at: Vec2, finger: boolean): boolean {
    hover(at, finger);
    if (near) held = { near, at };
    return !!near;
  }
  export function up(): void {
    const press = held;
    held = null;
    if (!press || !engine) return;
    const { near: { id, way: before }, at } = press, next: Way = before === way ? 0 : way;
    try {
      engine.fold_part(id, at.x, at.y, next, whole);
      status = next === 0 ? 'Not folded any more' : `${whole ? 'The whole line' : 'This part'} is a ${WAY_NAMES[next].toLowerCase()} · tap it again to take the fold away`;
      marked();
      hover(at);
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }
  /** Lets go without folding anything: a second finger has come down. */
  export function release(): void { held = null; }

  /** Lights the part up, or lets it fade; whether it is still on the way. */
  export function step(dt: number): boolean {
    const goal = near ? 1 : 0;
    if (light === goal) return false;
    light = goal > light ? Math.min(1, light + dt / 120) : Math.max(0, light - dt / 180);
    return true;
  }
  export function draw(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2): void {
    if (light <= 0 || shown.length < 4) return;
    const a = screen({ x: shown[0], y: shown[1] }), b = screen({ x: shown[2], y: shown[3] });
    context.save();
    context.lineCap = 'round';
    context.globalAlpha = .34 * light;
    context.lineWidth = 11;
    context.strokeStyle = wayColor(way);
    context.beginPath();
    context.moveTo(a.x, a.y);
    context.lineTo(b.x, b.y);
    context.stroke();
    context.restore();
  }
</script>

{#if active}
  <div class="finish-chip fold-bar glass" role="group" aria-label="How the crease is folded" style:bottom={foot} transition:glide={{ y: 0, duration: 200 }}>
    {#each [2, 1] as const as kind (kind)}
      <button class="fold-chip" class:on={way === kind} aria-pressed={way === kind} onclick={() => { way = kind; kick(); }}>
        <svg class="way-line" viewBox="0 0 30 8" aria-hidden="true"><line x1="2" y1="4" x2="28" y2="4" stroke={wayColor(kind)} stroke-dasharray={WAY_DASH[kind] === 'dashed' ? '6 4' : '7 3.500 .1 3.500'} /></svg><span>{WAY_NAMES[kind]}</span>
      </button>
    {/each}
    <button class="fold-chip" class:on={whole} aria-pressed={whole} data-tip="Folds the line from edge to edge, not only the part between two others" onclick={() => { whole = !whole; near = null; }}><span>Whole line</span></button>
  </div>
{/if}
