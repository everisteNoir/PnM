<script lang="ts">
  import { DrawnCrease, FoldArrow, type Chord, type Turn } from './lib/drawnCrease';
  import { eased, glide, unfold } from './lib/motion';
  import { objectTitle } from './lib/objects';
  import { toneOfKind, wayColor } from './lib/palette';
  import { WAY_DASH } from './lib/paper';
  import { accent, uiFont } from './lib/renderer';
  import { isManim } from './lib/theme';
  import type { SpaceItem, Vec3 } from './lib/viewer3d';
  import { isPointObject, isStraight, type Construction, type Crease, type FoldChoice, type FoldCondition, type FoldReasons, type KeptPaper, type PnmEngine, type PointPositions, type Vec2 } from './lib/types';

  // The seven folds. For O1 a crease is drawn across the paper, and the side is chosen that turns over; for the others what is to
  // land where is said by tapping and dragging, and the engine finds every fold that does it. While something is on its way the
  // paper is folded under the hand. It is opened again afterwards or stays folded, and then the next fold goes through its layers:
  // every place here is one of the paper as it lies.

  export let engine: PnmEngine | null;
  export let snapshot: Construction;
  /** Where the points are on the paper as it lies. */
  export let positions: PointPositions;
  /** The paper that lies folded, and whether it lies open. */
  export let kept: KeptPaper | null;
  export let flat: boolean;
  export let active: boolean;
  /** Which of the seven axioms a fold is asked for by. */
  export let nth: number;
  export let status: string;
  /** Where the bar stands when the panel at the bottom is open. */
  export let foot: string | null = null;
  /** What of the figure is at a place of the paper. */
  export let probe: (at: Vec2, finger: boolean, lines?: boolean) => { point: number | null; curve: number | null };
  /** So many pixels as a length on the paper. */
  export let reach: (px: number) => number;
  /** Whether a place is beside the paper. */
  export let beside: (at: Vec2) => boolean;
  /** Makes a point at a place. */
  export let place: (at: Vec2) => number;
  /** Says how far the paper is folded that stays so. */
  export let carried: (share: number) => void;
  /** Tells of the creases that were made. */
  export let made: (ids: number[]) => void;
  export let kick: () => void;
  /** Whether the curves behind a fold are shown, and the object that is selected, which may be a crease. */
  export let why: boolean;
  export let selectedId: number | null;
  /** Whether there is such a curve behind what is being said, or behind the crease that is chosen. */
  export let explains = false;
  /** The folds to choose from and what explains them, as lines of the 3D view. */
  export let waiting: SpaceItem[] = [];

  const DRAW_HINT = 'Drag across the paper, or tap two places, to draw a crease';
  /** What a fold is told: a point meets a point, a line a line, a point lands on a line, the crease goes through a point, a line is
   * folded onto itself. */
  type Step = 'meet' | 'lines' | 'land' | 'through' | 'itself';
  /** What each axiom has to be told, in this order; O4 in any. */
  const STEPS: Step[][] = [[], [], ['meet'], ['lines'], ['through', 'itself'], ['land', 'through'], ['land', 'land'], ['land', 'itself']];
  /** What to do for it, and what is left to do once the first of two things was tapped. */
  const SAY: Record<Step, [string, string]> = {
    meet: ['Drag a point onto another, or tap the one and then the other', 'Now the point it lands on'],
    lines: ['Drag a line onto another, or tap the one and then the other', 'Now the line it lands on'],
    land: ['Drag a point onto a line, or tap the point and then the line', 'Now the line it lands on'],
    through: ['Tap the point the crease goes through', ''],
    itself: ['Tap the line that is folded onto itself: the crease is square to it', ''],
  };
  /** Whether creases are drawn, or something is brought onto something else. */
  $: drawing = nth === 1;
  const drawn = new DrawnCrease();
  /** What the pointer pressed while a crease is drawn. */
  let pressed: { at: Vec2; finger: boolean; moved: boolean } | null = null;
  /** The key that lets an end lie anywhere. */
  let free = false;
  /** The pointer has moved the line since the last frame. */
  let stale = false;
  /** How far a part of the paper is lifted that the pointer is at. */
  const LIFT = .27;
  export const hint = (of = nth): string => (of === 1 ? DRAW_HINT : of === 4 ? 'Tap a point and a line: the crease goes through the one and square to the other' : SAY[STEPS[of][0]][0]);
  let told = nth;
  $: if (nth !== told) { told = nth; clear(); }

  /** How long the paper takes over and back, and how long it lies folded in between. */
  const OVER_MS = 420, BACK_MS = 640, HURRY_MS = 200, REST_MS = 260;

  /** What the pointer holds: a point, a line, or (without `id`) an empty place of the paper; or it is on one of the folds to choose from. */
  interface Held { id: number | null; line: boolean; /** What it is there for; a fold to choose is there for nothing. */ step?: Step; at: Vec2; moved: boolean; finger: boolean; choice: number | null; /** The choice was tried before the press. */ known: boolean;
    /** It was tapped, and stays in the hand until the next press, `again`. */ stuck?: boolean; again?: boolean }
  let held: Held | null = null;
  let cursor: Vec2 | null = null;
  let conditions: FoldCondition[] = [];
  let choices: FoldChoice[] = [];
  let axiom: number | null = null;
  let tried: number | null = null;
  /** The place that was taken hold of last: its side of the paper is the one that turns. */
  let grabbed: Vec2 | null = null;
  /** Where on its target the last point was let go, and the crease made last. */
  let landed: Vec2 | null = null, last: number | null = null;
  /** How brightly each of the folds to choose from is drawn. */
  let light: number[] = [];

  /** How the paper stays folded: 0 not at all, 1 with the part that turns beneath the rest, 2 over it; and how many layers turn, 0 for all. */
  type How = { way: 0 | 1 | 2; layers: number };
  let how: How = { way: 0, layers: 0 }, side: 1 | 2 = 2;
  /** Where each line of the conditions was pointed at: on folded paper it may be seen in several layers. */
  const spots = new Map<number, Vec2>();

  /** The paper on its way over (`goal` 1), lifted a little, or on its way back; `by` is what folds it, and `then` whether it opens
   *  again by itself. It goes on from `folds` kept folds, and is one more of them itself when it `stays`. */
  interface Turning extends How { crease: Crease; aim: Crease; toward: number[]; t: number; goal: number; rest: number; by: unknown; then: boolean; folds: number; stays: boolean; /** For the arrow that goes with it. */ chord?: Chord | null }
  let paper: Turning | null = null;
  let next: Turning | null = null;
  export const folding = (): boolean => paper !== null;
  /** How far it is folded, 0..1. */
  export const share = (): number => (paper ? eased(paper.t) : 0);
  /** The same of paper that has layers, or will have; `null` otherwise. */
  export const layered = (): number | null => (!paper || !(paper.folds || paper.way) ? null : paper.folds ? 1 : share());
  /** Whether it is on its way to stay folded: nothing else is done with it meanwhile. */
  export const staying = (): boolean => !!paper?.stays;
  /** Whether creases are drawn now. */
  export const draws = (): boolean => drawing;
  /** Whether something was said of the crease already. */
  export const pending = (): boolean => conditions.length > 0 || !!held?.stuck || !!drawn.from || drawn.choosing;

  $: usable = choices.filter((c) => c.cuts);
  $: said = `O${nth}${conditions.length && (choices.length || axiom !== null || complete(conditions)) ? ` · ${count(usable.length)}` : ''}`;
  $: if (!active) clear();
  $: if (how.layers >= (kept?.deep ?? 1)) how.layers = 0;
  // What a condition speaks of may have been deleted.
  $: if (conditions.some((c) => Object.values(c).some((v) => typeof v === 'number' && !snapshot.objects.some((o) => o.id === v)))) clear();
  const count = (n: number) => (n === 0 ? 'no fold' : n === 1 ? '1 fold' : `${n} folds`);

  const object = (id: number) => snapshot.objects.find((o) => o.id === id);
  const isPoint = (id: number) => { const o = object(id); return !!o && isPointObject(o); };
  /** A condition that leaves no freedom: it is a fold alone. */
  const whole = (c: FoldCondition) => c.type === 'align' || (c.type === 'onto' && isPoint(c.target));
  const complete = (list: FoldCondition[]) => list.length === 2 || (list.length === 1 && whole(list[0]));
  const stepOf = (c: FoldCondition): Step => (c.type === 'onto' ? (isPoint(c.target) ? 'meet' : 'land') : c.type === 'align' ? 'lines' : c.type);
  /** What is to be told next; when nothing is left, another fold begins. */
  function asks(): Step[] {
    const left = [...STEPS[nth]];
    if (!complete(conditions)) for (const c of conditions) left.splice(left.indexOf(stepOf(c)), 1);
    return nth === 4 ? left : left.slice(0, 1);
  }
  const ofLines = (step: Step) => step === 'lines' || step === 'itself';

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
    return complete(list) ? JSON.parse(engine!.fold_choices(list, placesOf(list))) : { axiom: null, folds: [] };
  }
  /** Where the lines of some conditions were pointed at, `[id, x, y, ...]`. */
  const placesOf = (list: FoldCondition[]): number[] => list.flatMap((c) => ('line' in c ? [c.line] : []).concat('target' in c ? [c.target] : [])).flatMap((id) => { const at = spots.get(id); return at ? [id, at.x, at.y] : []; });

  /** What a held thing can be brought onto at a place. */
  function targetAt(at: Vec2, h: Held): number | null {
    const meets = h.step === 'meet', { point, curve } = probe(at, h.finger, !meets);
    if (meets) return point === h.id ? null : point;
    const on = curve === null || curve === h.id ? undefined : object(curve);
    if (!on) return null;
    return isStraight(on) || (!h.line && /circle|rim/.test(on.kind.type)) || on.kind.type === 'implicit' ? on.id : null;
  }
  const landing = (h: Held & { id: number }, target: number): FoldCondition => (h.line ? { type: 'align', line: h.id, target } : { type: 'onto', point: h.id, target });

  // --- The pointer ---
  /** Takes a press on the paper; false beside it, where the canvas is moved instead. */
  export function down(at: Vec2, finger: boolean): boolean {
    if (!engine) return false;
    if (staying()) return true;
    if (drawing) return press(at, finger);
    if (held?.stuck) {
      if (beside(at) && targetAt(at, held) === null) return false;
      held.again = true;
      cursor = at;
      return true;
    }
    const known = tried;
    hover(at, finger);
    const steps = asks(), dots = steps.some((step) => !ofLines(step)), { point, curve } = probe(at, finger, !dots), line = curve === null ? undefined : object(curve);
    const on = dots && point !== null ? { id: point, line: false } : steps.some(ofLines) && line && isStraight(line) ? { id: line.id, line: true } : null;
    if (!on && tried === null && beside(at)) return false;
    // Only a point can be put where there is nothing.
    if (!on && tried === null && !dots) { status = `O${nth} · ${SAY[steps[0]][0]}`; return true; }
    const from = (on && !on.line && positions.get(on.id)) || at;
    held = { id: on?.id ?? null, line: !!on?.line, step: steps.find((step) => ofLines(step) === !!on?.line), at: { x: from.x, y: from.y }, moved: false, finger, choice: tried, known: known !== null && known === tried };
    cursor = at;
    return true;
  }

  export function move(at: Vec2, finger: boolean): void {
    if (pressed) { rule(at, finger); return; }
    if (!held) { hover(at, finger); return; }
    if (!held.moved && !(held.step && SAY[held.step][1])) return; // it is only tapped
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
    if (pressed) { lift(); return; }
    if (held?.stuck && !held.again) return;
    const h = held;
    held = null;
    if (!h || !engine) return;
    try {
      // Tapped once more it is let go of; in the wrong place it stays in the hand.
      if (h.stuck && Math.hypot(h.at.x - cursor!.x, h.at.y - cursor!.y) < reach(h.finger ? 14 : 8)) { open(); status = `O${nth} · ${SAY[h.step!][0]}`; }
      else if (h.moved) { if (!drop(h) && h.stuck) { h.again = false; held = h; } }
      else tap(h);
    } catch (error) {
      open();
      status = error instanceof Error ? error.message : String(error);
    }
    kick();
  }

  /** Lets go of what is held without doing anything with it. */
  export function release(): void {
    if (pressed?.moved) drawn.clear();
    pressed = null;
    if (held) { held = null; open(); }
  }

  // --- A crease that is drawn ---
  const catchAt = (at: Vec2, finger: boolean) => drawn.catch(engine!, at, free ? 0 : reach(finger ? 24 : 14));
  function press(at: Vec2, finger: boolean): boolean {
    if (!drawn.from && beside(at) && (drawn.choosing || catchAt(at, finger).kind === null)) return false;
    pressed = { at, finger, moved: false };
    if (!drawn.choosing && !drawn.from) { drawn.begin(catchAt(at, finger)); status = 'Now the other end of the crease'; }
    kick();
    return true;
  }
  function rule(at: Vec2, finger: boolean): void {
    const p = pressed!;
    if (!p.moved && Math.hypot(at.x - p.at.x, at.y - p.at.y) < reach(finger ? 9 : 5)) return;
    // A stroke begins a new line, whatever was there.
    if (!p.moved) { p.moved = true; open(); drawn.begin(catchAt(p.at, finger)); }
    drawn.draw(engine!, catchAt(at, finger), reach(12));
    stale = true;
    kick();
  }
  function lift(): void {
    const p = pressed!;
    pressed = null;
    kick();
    if (p.moved) { if (drawn.line) sides(); else { drawn.clear(); status = 'This line does not go across the paper · draw it a little longer'; } return; }
    if (drawn.choosing) { over(drawn.sideAt(p.at)); return; }
    // The first tap is one end; the next one, somewhere else, is the other.
    const end = catchAt(p.at, p.finger), from = drawn.from!;
    if (Math.hypot(end.raw.x - from.raw.x, end.raw.y - from.raw.y) < reach(3)) return;
    if (drawn.draw(engine!, end, reach(12))) sides(); else status = 'This line does not go across the paper · tap another place';
  }
  function sides(): void {
    drawn.choose();
    status = how.way ? 'Choose the side that is to fold: it stays folded' : 'Choose the side that is to fold over';
  }
  /** Lifts the side the pointer is at, for it to be seen what would turn. */
  function point(at: Vec2 | null, finger: boolean): void {
    if (drawn.choosing) {
      const side = at && !beside(at) ? drawn.sideAt(at) : null;
      if (side === drawn.side) return;
      drawn.side = side;
      if (side === null) open(); else show(drawn.line!.crease, 'lifted', false, drawn.toward(side), false, drawn.chordTo(side), LIFT);
    } else if (!at || drawn.from) {
      drawn.point(null);
      if (at && !drawn.draw(engine!, catchAt(at, finger), reach(12))) drawn.point(catchAt(at, finger));
    } else drawn.point(catchAt(at, finger));
    stale = true;
    kick();
  }
  /** Folds the paper along the line, from one of its sides. */
  function over(side: 1 | -1): void {
    const { crease, a, b } = drawn.line!, toward = drawn.toward(side), chord = drawn.chordTo(side), stays = how.way > 0, anew = stays && !kept && snapshot.objects.some((o) => o.folds?.length);
    try {
      const ids = [...engine!.draw_fold([a.raw.x, a.raw.y, a.reach, b.raw.x, b.raw.y, b.reach], toward, how.way, how.layers)];
      turned.set(ids[0], toward);
      drawn.clear();
      show(crease, 'drawn', !stays, toward, stays, chord);
      last = !stays && !kept ? ids[0] : null;
      status = stays ? `The paper stays folded${anew ? ', and what was folded before is only creased now' : ''}` : 'Folded, and opened again · the slider Fold folds it as far as you like';
      made(ids);
    } catch (error) {
      drawn.clear();
      open();
      status = error instanceof Error ? error.message : String(error);
    }
  }

  export function clear(): void {
    spots.clear();
    drawn.clear();
    pressed = null;
    held = cursor = grabbed = landed = null;
    last = null;
    conditions = [];
    choices = [];
    axiom = tried = null;
    open();
  }

  /** Forgets the figure: another one was opened. */
  export function reset(): void {
    clear();
    reasons = [];
    swept = [];
    paper = next = null;
    engine?.set_folding([], [], 0, 0, 0, 0);
  }

  /** Folds the paper once more along the crease of the last kept fold (`over`), or opens that one: it came or went by itself. */
  export function carry({ crease, way, layers, folds: { length } }: KeptPaper, over: boolean): void {
    const [nx, ny, d] = crease;
    next = null;
    paper = { crease, aim: crease, toward: [nx * (d + 1), ny * (d + 1)], t: over ? 0 : 1, goal: over ? 1 : 0, rest: 0, by: null, then: false, way, layers, folds: length - 1, stays: over };
    send(paper);
    kick();
  }

  export function hover(at: Vec2 | null, finger = false): void {
    if (!flat && !kept) at = null; // folded by the slider, the paper has none of its places where they are on the sheet
    if (drawing && active) { if (engine && !staying() && !finger) point(at, finger); return; }
    if (held?.moved || usable.length < 2 || staying()) return;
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
    if (h.line && h.id !== null) spots.set(h.id, h.at);
    const step = h.step!;
    if (step === 'through') add({ type: 'through', point: h.id ?? place(h.at) });
    else if (step === 'itself') add({ type: 'itself', line: h.id! });
    else { held = { ...h, moved: true, stuck: true }; status = `O${nth} · ${SAY[step][1]}`; }
  }

  /** Brings what was held to where it is; false when it cannot land there. */
  function drop(h: Held): boolean {
    grabbed = h.at;
    landed = cursor;
    const target = targetAt(cursor!, h), { step } = h;
    if (target === null && (step !== 'meet' || beside(cursor!))) {
      if (!h.stuck) open();
      status = step === 'lines' ? 'A line lands on another line' : step === 'land' ? 'The point lands on a line or a circle' : 'It lands on the paper: on a point or an empty place';
      return false;
    }
    const id = h.id ?? place(h.at);
    if (h.line) spots.set(id, h.at);
    if (target !== null) spots.set(target, landed!);
    add(landing({ ...h, id }, target ?? place(cursor!)));
    return true;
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
    if (found.length === 1) {
      try { take(found); } catch (error) { conditions = []; choices = []; axiom = null; throw error; }
      return;
    }
    open();
    const name = `O${nth}`;
    if (found.length) status = `${name} · ${count(found.length)} · point at one to try it, click it to make it`;
    else if (complete(conditions)) status = choices.length ? `${name} · the crease misses the paper` : `${name} · no fold does this`;
    else status = conditions.length ? `${name} · ${nth === 6 ? 'Now a second point and its line' : SAY[asks()[0]][0]}` : hint();
  }

  /** Makes the creases, the paper folded along the last one and opened again, unless it stays folded. */
  function take(list: FoldChoice[]): void {
    const of = conditions, name = `O${nth}`, stays = how.way > 0, anew = stays && !kept && snapshot.objects.some((o) => o.folds?.length);
    const chord = list.length === 1 ? chordOf(list[0].crease, sideOf(of)) : null;
    const ids = list.flatMap(({ index }) => [...engine!.add_fold(of, index, placesOf(of), sideOf(of), how.way, how.layers)]), [one] = list;
    if (list.length === 1) show(one.crease, one, !stays, sideOf(of), stays, chord); else open();
    last = list.length === 1 && !stays && !kept ? ids[0] : null;
    status = `${name} · ${of.map((c) => words(c, snapshot)).join(', ')}${stays ? ` · it stays folded${anew ? ', and what was folded before is only creased now' : ''}` : ''}`;
    conditions = [];
    choices = [];
    axiom = tried = null;
    made(ids);
  }

  /** Lets the place a point is folded onto run along its target: the creases of all those folds, and the curve they touch. */
  function trace(): void {
    const [c] = conditions, from = c?.type === 'onto' ? positions.get(c.point) : undefined;
    if (c?.type !== 'onto' || !engine || !from) return;
    const near = landed ?? from, said = `${nameOf(c.point)} onto ${nameOf(c.target)}`;
    try {
      const curve = engine.add_fold_trace(c.point, c.target, near.x, near.y);
      conditions = [];
      choices = [];
      axiom = tried = null;
      open();
      made([curve - 2, curve - 1, curve]);
      status = `Every fold of ${said} touches this curve · drag the new point along to see them one by one`;
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
    kick();
  }

  // --- Why a crease is where it is ---
  /** What explains the folds of some conditions: `light` how brightly it is seen, `shown` the same of the places a crease touches. */
  interface Shown { key: string; curves: FoldReasons['curves']; touches: number[][]; light: number; shown: number; goal: 0 | 1; touching: boolean }
  let reasons: Shown[] = [];
  /** The creases that sweep out an envelope; a new family appears one crease after another. */
  interface Swept { id: number; creases: Float64Array; light: number; goal: 0 | 1 }
  let swept: Swept[] = [];
  const SWEEP_MS = 1500, REASON_MS = 260;
  const keyOf = (list: FoldCondition[]) => list.map((c) => Object.values(c).join(' ')).sort().join();
  $: chosen = [selectedId, active ? last : null].map((id) => snapshot.objects.find((o) => o.id === id)).find((o) => o?.kind.type === 'fold');
  $: explains = (active && nth > 4) || (chosen?.kind.type === 'fold' && chosen.kind.data.conditions.some((c) => c.type === 'onto' && !isPoint(c.target)));
  $: explain(why && flat, conditions, tried, chosen, positions, engine);
  $: sweep(snapshot, positions, engine, flat);

  function explain(..._of: unknown[]): void {
    const list = !why || !flat ? [] : conditions.length ? conditions : chosen?.kind.type === 'fold' && !chosen.kind.data.folded?.on ? chosen.kind.data.conditions : [];
    const crease = conditions.length ? (tried !== null ? usable[tried]?.crease : held?.moved ? paper?.crease : undefined) : chosen && engine?.crease(chosen.id);
    const key = keyOf(list), found: FoldReasons | null = key && engine ? JSON.parse(engine.fold_reasons(list, crease ?? [])) : null;
    for (const shown of reasons) if (shown.key !== key) shown.goal = 0;
    if (found && (found.curves.length || found.touches.length)) {
      let shown = reasons.find((r) => r.key === key);
      if (!shown) reasons.push((shown = { key, curves: [], touches: [], light: 0, shown: 0, goal: 1, touching: false }));
      Object.assign(shown, { curves: found.curves, goal: 1, touching: found.touches.length > 0 });
      if (shown.touching) shown.touches = found.touches;
    }
    if (reasons.length) { waiting = lines(); kick(); }
  }
  function sweep(..._of: unknown[]): void {
    const all = flat && snapshot.objects.some((o) => o.kind.type === 'envelope') && engine ? engine.swept_creases() : new Float64Array(), now = new Map<number, Float64Array>();
    for (let i = 0; i < all.length; i += 2 + 4 * all[i + 1]) now.set(all[i], all.slice(i + 2, i + 2 + 4 * all[i + 1]));
    for (const family of swept) { const creases = now.get(family.id); family.goal = creases ? 1 : 0; if (creases) family.creases = creases; now.delete(family.id); }
    for (const [id, creases] of now) swept.push({ id, creases, light: 0, goal: 1 });
    if (swept.length) { waiting = lines(); kick(); }
  }
  /** Moves what comes and goes on by a frame; whether any of it is still on its way. */
  function fade(dt: number): boolean {
    let busy = false;
    const toward = (now: number, goal: number, ms: number) => { const next = goal > now ? Math.min(goal, now + dt / ms) : Math.max(goal, now - dt / ms); if (next !== now) busy = true; return next; };
    for (const r of reasons) { r.light = toward(r.light, r.goal, REASON_MS); r.shown = toward(r.shown, r.goal && r.touching ? 1 : 0, REASON_MS); }
    for (const f of swept) f.light = toward(f.light, f.goal, f.goal ? SWEEP_MS : REASON_MS);
    if (held?.stuck && pick?.at !== held.at) pick = { at: held.at, light: 0 };
    if (pick) { pick.light = toward(pick.light, held?.stuck ? 1 : 0, 200); if (!pick.light && !held?.stuck) pick = null; }
    const kept = reasons.filter((r) => r.light > 0 || r.goal), left = swept.filter((f) => f.light > 0 || f.goal);
    if (kept.length !== reasons.length) reasons = kept;
    if (left.length !== swept.length) swept = left;
    return busy;
  }

  // --- The paper on its way ---
  /** Which place of the paper turns over: what was taken hold of, or else (of an empty list) the smaller part does. */
  function sideOf(list: FoldCondition[]): number[] {
    const onto = list.filter((c) => c.type === 'onto').pop(), at = onto?.type === 'onto' ? positions.get(onto.point) : list.some((c) => c.type === 'align') ? grabbed : null;
    return at ? [at.x, at.y] : [];
  }
  /** From which side each crease was folded that was drawn. */
  const turned = new Map<number, number[]>();
  /** Which place of the paper turns over when it is folded again along a crease that is there. */
  export function sideFor(id: number): number[] {
    const { kind } = object(id)!, onto = kind.type === 'fold' ? kind.data.conditions.filter((c) => c.type === 'onto').pop() : undefined, at = onto?.type === 'onto' ? positions.get(onto.point) : null;
    return turned.get(id) ?? (at ? [at.x, at.y] : []);
  }
  /** Where a crease goes over the paper as it lies, and which part turns. */
  function chordOf([nx, ny, d]: Crease, toward: number[]): Chord | null {
    const [x, y, , ax, ay, bx, by] = engine!.drawn_crease(nx * d, ny * d, nx * d - ny, ny * d + nx, toward);
    return x === undefined ? null : { middle: { x: (ax + bx) / 2, y: (ay + by) / 2 }, to: { x, y } };
  }
  function show(crease: Crease, by: unknown, then: boolean, toward = sideOf(conditions), stays = false, chord: Chord | null = chordOf(crease, toward), goal = 1): void {
    const to: Turning = { ...how, crease, aim: crease, toward, t: 0, goal, rest: then ? REST_MS : 0, by, then, folds: kept?.folds.length ?? 0, stays, chord };
    if (!paper) { paper = to; next = null; return; }
    // The fold that is there already is finished along the crease asked for; another one opens first.
    const [a, b] = [paper.crease, crease], alike = a[0] * b[0] + a[1] * b[1], off = Math.abs(a[2] - Math.sign(alike) * b[2]);
    // Its other side may be the one that is wanted now.
    const side = ({ toward: [x, y], crease: [nx, ny, d] }: Turning) => (x === undefined ? 0 : Math.sign(nx * x + ny * y - d)), same = side(paper) * side({ ...to, crease: paper.crease }) >= 0;
    if (Math.abs(alike) > .985 && off < reach(40) && same) { next = null; paper = { ...paper, ...how, aim: crease, goal, rest: to.rest, by, then, stays, chord }; }
    else { paper.goal = 0; paper.then = false; next = to; }
  }
  function open(): void {
    if (staying()) return;
    if (!next?.stays) next = null;
    if (paper) { paper.goal = 0; paper.then = false; paper.by = null; }
    kick();
  }

  /** The crease while something is dragged: the fold that brings it to what is under the pointer, or as near to the pointer as can be. */
  function follow(h: Held, at: Vec2): void {
    // What was only tapped has not been brought anywhere yet.
    if (h.stuck && Math.hypot(at.x - h.at.x, at.y - h.at.y) < reach(12)) { if (paper?.by === h) paper.goal = 0; return; }
    const target = targetAt(at, h), free = engine!.fold_toward(h.line ? null : before(), h.at.x, h.at.y, at.x, at.y, placesOf(conditions));
    let crease: Crease | null = free.length ? [free[0], free[1], free[2]] : null;
    if (target !== null && h.id !== null) {
      if (h.line) spots.set(h.id, h.at);
      spots.set(target, at);
      const found = ask(joined(landing({ ...h, id: h.id }, target))).folds.filter((c) => c.cuts);
      const off = ({ crease: [nx, ny, d], images }: FoldChoice) => (images.length ? Math.hypot(images[images.length - 2] - at.x, images[images.length - 1] - at.y)
        : crease ? Math.min(Math.hypot(nx - crease[0], ny - crease[1], d - crease[2]), Math.hypot(nx + crease[0], ny + crease[1], d + crease[2])) : 0);
      if (found.length) crease = found.reduce((a, b) => (off(b) < off(a) ? b : a)).crease;
    }
    if (paper && paper.by !== h) return; // the fold before is still opening
    if (!crease) { if (paper) paper.goal = 0; return; }
    const chord = chordOf(crease, [h.at.x, h.at.y]);
    if (paper) { paper.aim = crease; paper.goal = 1; paper.chord = chord; }
    else paper = { ...how, crease, aim: crease, toward: [h.at.x, h.at.y], t: 0, goal: 1, rest: 0, by: h, then: false, folds: kept?.folds.length ?? 0, stays: false, chord };
  }

  const send = (p: Turning): boolean => engine!.set_folding(p.crease, p.toward, eased(p.t), p.way, p.layers, p.folds);
  /** One frame of whatever moves. Returns whether the paper has changed, and whether anything else is still on its way. */
  export function step(dt: number): { paper: boolean; busy: boolean } {
    let busy = false;
    light.forEach((now, i) => {
      const goal = i === tried ? 1 : tried === null ? .55 : .3;
      if (Math.abs(goal - now) < .01) light[i] = goal; else { light[i] = now + (goal - now) * (1 - Math.exp(-dt / 90)); busy = true; }
    });
    // The crease under the hand touches the curve in one place after another.
    if (why && held?.moved && paper && before()) explain();
    if (fade(dt)) busy = true;
    if (drawn.step(dt) || stale) busy = true;
    stale = false;
    if (arrow.step(dt, shownTurn())) busy = true;
    if (busy) waiting = lines();
    if (!engine) return { paper: false, busy };
    if (held?.moved && cursor) follow(held, cursor);
    if (!paper) return { paper: false, busy };
    const p = paper, from = p.crease;
    if (p.t >= 1 && p.goal === 1 && p.then && (p.rest -= dt) <= 0) { p.goal = 0; p.then = false; }
    const speed = p.goal ? OVER_MS : next || held?.moved ? HURRY_MS : BACK_MS;
    p.t = p.goal > p.t ? Math.min(p.goal, p.t + dt / speed) : Math.max(p.goal, p.t - dt / speed);
    // The crease glides to where it is wanted; the same line has two normals.
    const way = p.crease[0] * p.aim[0] + p.crease[1] * p.aim[1] < 0 ? -1 : 1, part = 1 - Math.exp(-dt / 30);
    const [x, y, d] = p.crease.map((v, i) => v + (way * p.aim[i] - v) * part), size = Math.hypot(x, y) || 1;
    const settled = Math.hypot(x - way * p.aim[0], y - way * p.aim[1], d - way * p.aim[2]) < 1e-4;
    p.crease = settled ? p.aim : [x / size, y / size, d / size];
    const over = p.stays && p.t >= 1 && settled;
    if (p.stays) carried(over ? 1 : (p.folds + eased(p.t)) / (p.folds + 1));
    if (over || (p.t <= 0 && p.goal === 0)) {
      paper = next;
      next = null;
      if (paper) send(paper); else engine.set_folding([], [], 0, 0, 0, 0);
      return { paper: true, busy: busy || paper !== null };
    }
    // Where layers would tear, the paper stays along the crease it could be folded at.
    if (!send(p) && p.folds) { p.crease = from; send(p); }
    return { paper: true, busy: busy || !settled || p.then || p.t !== p.goal };
  }

  /** The ring round what was tapped first, and how much of it is there. */
  let pick: { at: Vec2; light: number } | null = null;
  function drawPick(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2 | null, accent: string): void {
    const at = pick && screen(pick.at), light = eased(pick?.light ?? 0);
    if (!at || !light) return;
    context.save();
    context.beginPath();
    context.arc(at.x, at.y, 16 - 6 * light, 0, 2 * Math.PI);
    context.strokeStyle = `rgba(${accent},${.9 * light})`;
    context.lineWidth = 2;
    context.stroke();
    context.restore();
  }

  /** The arrow of the side that is pointed at, or of the paper that goes over. */
  const arrow = new FoldArrow();
  const shownTurn = (): Turn | null => (paper && paper.t < 1 && paper.goal > 0 && paper.chord ? { chord: paper.chord, share: share(), mountain: paper.way === 1 } : null);

  // --- The folds to choose from ---
  const tone = () => `#${accent().split(',').map((v) => (+v).toString(16).padStart(2, '0')).join('')}`;
  /** What is seen of a fold stands over the paper as it lies. */
  $: high = (kept?.high ?? 0) + .01;
  const runOf = (flat: ArrayLike<number>, z = .01) => Array.from({ length: flat.length / 2 }, (_, i) => ({ x: flat[2 * i], y: flat[2 * i + 1], z }));
  function lines(): SpaceItem[] {
    const ink = toneOfKind('envelope') ?? tone(), line = (runs: { x: number; y: number; z: number }[][], opacity: number, dashed = false, color = ink): SpaceItem => ({ color, opacity, dashed, kind: { type: 'polyline', data: { runs } } });
    return [
      ...swept.filter((f) => f.light > 0).map((f) => line(chords(f).map(([ax, ay, bx, by]) => runOf([ax, ay, bx, by], .006)), .28 * (f.goal ? 1 : f.light), true, tone())),
      ...reasons.flatMap((r) => [
        ...(r.light > 0 ? r.curves.map((c) => line(c.runs.map((run) => runOf(run)), .85 * eased(r.light))) : []),
        ...(r.shown > 0 ? r.touches.map((t) => line([runOf(t)], .7 * eased(r.shown))) : []),
      ]),
      ...waitingLines(),
      ...drawn.items(reach, tone(), high),
    ];
  }
  /** The creases of a family that are there so far. */
  const chords = (f: Swept): number[][] => { const n = f.creases.length / 4, there = f.goal ? Math.ceil(n * f.light) : n; return Array.from({ length: there }, (_, i) => [...f.creases.subarray(4 * i, 4 * i + 4)]); };
  function waitingLines(): SpaceItem[] {
    if (usable.length < 2) return [];
    return usable.flatMap(({ ends }, i) => (ends ? [{ color: tone(), opacity: .35 + .65 * (light[i] ?? 0), dashed: true, kind: { type: 'polyline' as const, data: { runs: [runOf(ends, high)] } } }] : []));
  }
  $: if (usable && high) waiting = lines();

  /** The arrow in space: it lies over the whole picture. */
  export function drawOver(context: CanvasRenderingContext2D, screen: (at: Vec3) => Vec2 | null): void { drawPick(context, (at) => screen({ ...at, z: high }), accent()); arrow.paint(context, screen, reach, accent(), isManim(), high); }
  export function draw(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2, accent: string, plain: boolean): void {
    context.save();
    context.lineCap = context.lineJoin = 'round';
    drawWhy(context, screen, accent, plain);
    if (usable.length > 1) drawChoices(context, screen, accent);
    context.restore();
    drawn.paint(context, screen, reach, accent, uiFont(12));
    drawPick(context, screen, accent);
    arrow.paint(context, screen, reach, accent, plain);
  }
  /** The creases that sweep a curve out, and the curves that explain a fold with the two equal lengths at the place it touches. */
  function drawWhy(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2, accent: string, plain: boolean): void {
    const trace = (run: ArrayLike<number>) => { for (let i = 0; i + 1 < run.length; i += 2) { const p = screen({ x: run[i], y: run[i + 1] }); if (i) context.lineTo(p.x, p.y); else context.moveTo(p.x, p.y); } };
    const ink = toneOfKind('envelope') ?? '#fff';
    for (const f of swept) {
      if (f.light <= 0) continue;
      context.beginPath();
      chords(f).forEach(trace);
      context.setLineDash([5, 5]);
      context.lineWidth = 1;
      context.globalAlpha = 1;
      context.strokeStyle = `rgba(${accent},${.2 * (f.goal ? 1 : eased(f.light))})`;
      context.stroke();
    }
    context.setLineDash([]);
    context.strokeStyle = context.fillStyle = ink;
    for (const r of reasons) {
      const light = eased(r.light), shown = eased(r.shown);
      for (const c of r.curves) {
        context.beginPath();
        c.runs.forEach(trace);
        // The stage draws flat strokes; in space a line glows.
        if (!plain) { context.globalAlpha = .16 * light; context.lineWidth = 6; context.stroke(); }
        context.globalAlpha = .9 * light;
        context.lineWidth = plain ? 2 : 1.5;
        context.stroke();
      }
      if (shown <= 0) continue;
      for (const [px, py, x, y, qx, qy] of r.touches) {
        const at = screen({ x, y });
        context.globalAlpha = .8 * shown;
        context.lineWidth = 1.5;
        context.beginPath();
        trace([px, py, x, y, qx, qy]);
        // One stroke across each of the two lengths: they are equal.
        for (const [ex, ey] of [[px, py], [qx, qy]]) {
          const e = screen({ x: ex, y: ey }), long = Math.hypot(e.x - at.x, e.y - at.y), mx = (e.x + at.x) / 2, my = (e.y + at.y) / 2;
          if (long < 24) continue;
          const nx = -(e.y - at.y) / long * 5, ny = (e.x - at.x) / long * 5;
          context.moveTo(mx - nx, my - ny);
          context.lineTo(mx + nx, my + ny);
        }
        context.stroke();
        context.globalAlpha = shown;
        context.beginPath();
        context.arc(at.x, at.y, 3.6, 0, 2 * Math.PI);
        context.fill();
      }
    }
    context.globalAlpha = 1;
  }
  function drawChoices(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2, accent: string): void {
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
  }
</script>

<svelte:window onkeydown={(event) => { if (event.key === 'Alt' && active && drawing) { free = true; event.preventDefault(); } }} onkeyup={(event) => { if (event.key === 'Alt') free = false; }} onblur={() => (free = false)} />
{#if active}
  <div class="finish-chip fold-bar glass" role="group" aria-label="What the fold has to do" style:bottom={foot} transition:glide={{ y: 0, duration: 200 }}>
    {#key said}<b class="fold-said" in:glide={{ y: 0, duration: 200 }}>{said}</b>{/key}
    {#each conditions as condition, i (JSON.stringify(condition))}
      <button class="fold-chip" aria-label="Remove: {words(condition, snapshot)}" transition:unfold={{ gap: 6, duration: 220 }} onclick={() => remove(i)}><span>{words(condition, snapshot)}</span><i aria-hidden="true">×</i></button>
    {/each}
    {#if held?.stuck}<button class="fold-chip" aria-label="Let go of what was tapped" transition:unfold={{ gap: 6, duration: 220 }} onclick={() => { held = null; open(); status = hint(); }}><span>{held.id === null ? 'New point' : nameOf(held.id)} → …</span><i aria-hidden="true">×</i></button>{/if}
    {#if conditions.length === 1 && conditions[0].type === 'onto' && !whole(conditions[0]) && flat}<button class="fold-all" data-tip="All the folds that do this, and the curve they touch" transition:unfold={{ gap: 6, duration: 220 }} onclick={trace}>Trace</button>{/if}
    {#if usable.length > 1 && !how.way}<button class="fold-all" transition:unfold={{ gap: 6, duration: 220 }} onclick={() => { take(usable); kick(); }}>Take all</button>{/if}
    <button class="fold-chip fold-keep" class:on={how.way > 0} aria-pressed={how.way > 0} data-tip="The paper stays folded, and the next fold goes through its layers" onclick={() => { how.way = how.way ? 0 : side; }}><span>Keep folded</span></button>
    {#if how.way}
      <button class="fold-chip fold-keep" aria-label="The part that turns goes {side === 2 ? 'over' : 'under'} the rest" data-tip={side === 2 ? 'A valley: what turns goes over the rest' : 'A mountain: what turns goes under the rest'} transition:unfold={{ gap: 6, duration: 220 }} onclick={() => { how.way = side = side === 2 ? 1 : 2; }}>
        <svg class="way-line" viewBox="0 0 30 8" aria-hidden="true"><line x1="2" y1="4" x2="28" y2="4" stroke={wayColor(side)} stroke-dasharray={WAY_DASH[side] === 'dashed' ? '6 4' : '7 3.500 .1 3.500'} /></svg><span>{side === 2 ? 'Over' : 'Under'}</span>
      </button>
      {#if kept && kept.deep > 1}<button class="fold-chip fold-keep" data-tip="How many layers are folded, counted from the side they turn to" transition:unfold={{ gap: 6, duration: 220 }} onclick={() => { how.layers = (how.layers + 1) % kept!.deep; }}><span>{how.layers ? `${how.layers} layer${how.layers > 1 ? 's' : ''}` : 'All layers'}</span></button>{/if}
    {/if}
  </div>
{/if}
