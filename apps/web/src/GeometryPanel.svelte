<script lang="ts" module>
  import type { PlaneId, SurfaceKind } from './lib/geometries';

  /** What stopped a change of the plane short, and what was asked for: a curvature, or another flat plane. */
  export interface Blocked { k: number; elliptic: boolean; plane: PlaneId | null; /** The curved surface asked for, or `null` for the black holes. */ surface?: PlaceKind | null; /** The solid asked for. */ solid?: PolyhedronKind; /** The sheet of paper asked for. */ paper?: { kind: PaperKind; ratio?: number }; /** The end of the Time slider could not be passed on the way to this Time. */ time?: number; /** The globe was asked for. */ globe?: boolean; names: string; ids: number[] }
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { slide } from 'svelte/transition';
  import { beside, CROSSFADE_MS, eased, glide, grow, unfold } from './lib/motion';
  import GeometryList from './GeometryList.svelte';
  import GeometryMap, { loadPictures } from './GeometryMap.svelte';
  import Outline from './Outline.svelte';
  import OwnPlanePanel from './OwnPlanePanel.svelte';
  import Slider from './Slider.svelte';
  import { cellNamed, type MapId, NINE, nineOf } from './lib/kin';
  import MathText from './lib/MathText.svelte';
  import { isOwn, OWN, ownSettings } from './lib/planes';
  import { scrolls } from './lib/scroll';
  import { PRIMES, finiteSays, DOMAINS, gaugeName, CK_CELLS, CK_ROWS, movesPoints, type CkCell, type EntryId, entryOf, type SpaceId, spaceOf, bends, ofNine, type GeometryId, SLIDER_MASS, snapMass, SLIDER_PART, snapPart, degreesOf, placeOf, type PlaceKind, snapSize, surfaceNamed, OUTLINES, SOLIDS, BOX_EDGES, type SphereId, formatK, snapK, snapT } from './lib/geometries';
  import type { CanvasView } from './lib/renderer';
  import type { Construction, DomainKind, FlowKind, PaperColours, PaperConfig, PaperKind, PnmEngine, PolyhedronKind } from './lib/types';
  import { embedded } from './lib/embed';
  import { COLOURS, PAPERS, paperEntry, paperInk, RATIOS, SIZES, sizeOf } from './lib/paper';

  const WORLD_SCALE = 52;

  // --- What App holds: the document, and the bend, which undo and the canvas also settle ---
  export let engine: PnmEngine | null;
  export let canvas: HTMLCanvasElement;
  export let snapshot: Construction;
  export let selectedId: number | null;
  export let family: string;
  export let proj: boolean;
  export let normed: boolean;
  export let hilbert: boolean;
  export let riemann: boolean;
  export let inversive: boolean;
  export let enterInversive: (remove?: boolean) => void;
  /** Shows the picture of an inversive plane as the document has it again. */
  export let settleMotion: (ms?: number) => void;
  export let enterRiemann: (remove?: boolean) => void;
  export let firstHole: () => void;
  export let growMasses: (goals: Map<number, number>, ms?: number) => void;
  /** Which curved surface the Riemannian plane is; `null` for the plane of the black holes. */
  export let surfaceKind: SurfaceKind | null;
  export let mode: '2d' | '3d';
  /** Whether this is a view in which there is nothing to set: then only a geometry is chosen here. */
  export let away: boolean;
  /** Goes to the flat view; false when it did not get there. */
  export let toFlat: () => Promise<boolean>;
  /** How far the wormhole of the 3D view is twisted. */
  export let twist: number;
  export let enterSurface: (next: PlaceKind | null, remove?: boolean) => void;
  export let growSurface: (goal: number, ms?: number) => void;
  export let settleGrowing: () => void;
  /** Gives the potter's wheel one of the outlines to begin with. */
  export let turnOutline: (name: string) => void;
  export let sizeSurface: (size: number) => void;
  export let setTwist: (next: number) => void;
  /** How far the solid of the 3D view is folded. */
  export let fold: number;
  export let setFold: (next: number) => void;
  /** Whether a spherical document is space in the 3D view, how far that is turned (in radians), and what turns it. */
  export let closed: boolean;
  export let spaceTurn: number;
  export let turnSpace: (next: number, moving?: boolean) => void;
  export let showSphere: (next: SphereId, remove?: boolean) => void;
  export let setBox: (size: [number, number, number]) => void;
  export let enterSolid: (kind: PolyhedronKind, remove?: boolean) => void;
  export let enterPaper: (kind: PaperKind, ratio?: number, remove?: boolean) => void;
  /** Gives the sheet of paper another size, proportion or colour. */
  export let setPaper: (paper: PaperConfig) => void;
  export let documentK: number;
  export let documentT: number;
  export let bendShown: boolean;
  export let bendable: boolean;
  export let view: CanvasView;
  export let viewTarget: CanvasView | null;
  export let nowCell: CkCell | null;
  export let nowName: string;
  export let blocked: Blocked | null;
  export let elliptic: boolean;
  export let flatView: { was: CanvasView; framed: CanvasView } | null;
  export let planeOpen: 'geometry' | 'shape' | null;
  export let bendFrame: number;
  export let bendGoal: number | null;
  export let bendNamed: boolean;
  export let bendHeight: number;
  export let geometryButton: HTMLButtonElement | null;
  export let showAbsolute: boolean;
  /** Whether the dual of a projective figure is drawn beside it. */
  export let showDual: boolean;
  export let toggleDual: () => void;
  export let showWhy: boolean;
  /** Whether the faces between the creases are painted in two colours. */
  export let twoColours: boolean;
  export let toggleTwo: () => void;
  /** Whether there are creases, and whether they are shown on the paper as it is now. */
  export let creased: boolean;
  export let creasesOn: boolean;
  export let toggleCreases: () => void;
  export let showArrows: boolean;
  export let toggleArrows: () => void;
  /** Whether anything on the paper is folded for good, and what comes of it. */
  export let marked: boolean;
  /** Which crease the slider folds as long as nothing is: the chosen one or the last, if there is any. */
  export let lone: 'chosen' | 'last' | null;
  /** Whether there are curves that a crease has to touch. */
  export let explains: boolean;
  export let pattern: { flat: boolean; stiff: unknown[]; loose: number } | null;
  /** Whether the paper stops at an angle, and does not lie on itself in the end. */
  export let short: boolean;
  /** How many folds the paper is kept in. */
  export let kept: number;
  /** How far the slider asks it to be folded, and how far it is. */
  export let share: number;
  export let moving: number;
  export let foldPaper: (to: number, ms?: number) => void;
  export let toggleWhy: () => void;
  /** Whether the plane is coloured by its curvature. */
  export let tinted: boolean;
  export let status: string;
  export let refresh: (sliding?: boolean) => void;
  export let redraw: () => void;
  export let kick: () => void;
  /** Which model the plane is drawn in; a half plane is closed into the disk before it is bent flat. */
  export let model: string;
  export let closeHalfPlane: () => number;
  export let glideTo: (target: CanvasView, ms?: number) => void;
  export let crossfade: () => void;
  export let bend: (k: number, asElliptic?: boolean, remove?: boolean) => void;
  export let steer: (k1: number, k2: number) => void;
  export let crossTime: (goal?: number, remove?: boolean) => boolean;
  export let switchPlane: (target: Exclude<PlaneId, 'polyhedral' | 'origami'>, remove?: boolean) => void;
  export let chooseGeometry: (next: GeometryId) => void;
  export let planeName: (of: string, k: number, t: number) => string;
  export let stopBend: () => void;
  export let settleBend: () => void;
  export let clearBlocked: () => void;
  export let toggleBend: () => void;
  export let clearing: () => { top: number; bottom: number; right: number };

  // --- The curvature slider ---
  /** The names under the K slider: in a Cayley–Klein plane, those of the three cells of the row it is in. */
  $: kMarks = family === 'cayley_klein' || family === 'minkowski' ? CK_CELLS.filter((cell) => cell.k2 === Math.sign(documentT)).map((cell) => cell.name) : ['hyperbolic', 'flat', 'positive'];
  /** One drag, or one run of key presses, of the slider is one undo step. */
  function beginBend(): void {
    stopBend();
    flatView = null;
    engine?.begin_action();
  }

  /** What could not go all the way is told of the curvature that was asked for. */
  function stoppedShort(goal: number): void {
    if (blocked) blocked = { ...blocked, k: goal };
    stopBend();
  }

  /** The plane follows the slider smoothly, however far it is asked to go at once. */
  function easeBend(goal: number): void {
    bendGoal = goal;
    bendNamed = false;
    if (bendFrame) return;
    // Kept apart from the document's curvature, which reads nearly flat as flat.
    let at = documentK, last = performance.now();
    const step = (now: number): void => {
      if (bendGoal === null) return;
      at += (bendGoal - at) * (1 - Math.exp(-Math.max(0, Math.min(48, now - last)) / 80));
      last = now;
      if (Math.abs(bendGoal - at) < .006) at = bendGoal;
      const target = bendGoal;
      bend(at);
      if (blocked || !bendable) { stoppedShort(target); return; }
      if (at === target) { stopBend(); return; }
      bendFrame = requestAnimationFrame(step);
    };
    bendFrame = requestAnimationFrame(step);
  }

  /** The camera for a named curvature, there in `ms`: the whole plane comes into view, and the flat one comes back as it was. */
  function frameBend(target: number, ms = 0): void {
    const near = (a: CanvasView, b: CanvasView) => Math.abs(a.x - b.x) < 1 && Math.abs(a.y - b.y) < 1 && Math.abs(a.zoom - b.zoom) < .002;
    if (target === 0) {
      // Some models draw the plane twice as large as it is once it is flat.
      if (flatView && near(viewTarget ?? view, flatView.framed)) glideTo({ ...flatView.was, zoom: flatView.was.zoom / (movesPoints(model) ? 2 : 1) }, ms);
      flatView = null;
      return;
    }
    const rim = engine?.curvature_rim();
    if (!rim || !canvas) return;
    // The boundary is as large as the unit over the root of the curvature.
    const radius = rim * Math.sqrt(Math.abs(documentK) / Math.abs(target));
    const rect = canvas.getBoundingClientRect();
    const room = Math.min(rect.width, rect.height);
    const now = viewTarget ?? view;
    const size = radius * WORLD_SCALE * now.zoom;
    // On a phone the panel can reach over it: it then stands between the tools and the panel.
    const { top: head, bottom: foot, right } = clearing(), over = foot < .7 * rect.height || right < rect.width;
    if (!over && size <= .43 * room && size >= .2 * room) return;
    const framed = { x: (right - rect.width) / 2, y: over ? (head + foot - rect.height) / 2 : 0, zoom: (over ? Math.max(.2 * room, Math.min(.4 * room, (foot - head) / 2 - 14)) : .4 * room) / (WORLD_SCALE * radius) };
    flatView = { was: flatView?.was ?? now, framed };
    glideTo(framed, ms);
  }

  const BEND_MS = 900;
  /** Bends the plane smoothly to a named curvature, deleting what stands in the way when `remove`. */
  function bendTo(target: number, remove = false): void {
    const kept = flatView;
    beginBend();
    flatView = kept;
    const from = documentK;
    if (from === target && !remove) return;
    const started = performance.now() + (Math.sign(target) === Math.sign(from) ? 0 : closeHalfPlane());
    let framed = false;
    bendGoal = target;
    bendNamed = true;
    const step = (now: number): void => {
      if (now < started) { bendFrame = requestAnimationFrame(step); return; }
      const t = Math.min(1, (now - started) / BEND_MS);
      bend(t < 1 ? from + (target - from) * eased(t) : target, elliptic, remove);
      // The size of the boundary is known once the plane is curved.
      if (!framed && (target === 0 || documentK !== 0)) { framed = true; frameBend(target, BEND_MS * (1 - t)); }
      if (blocked || !bendable) { stoppedShort(target); return; }
      if (t < 1) bendFrame = requestAnimationFrame(step);
      else stopBend();
    };
    bendFrame = requestAnimationFrame(step);
  }

  /** The switch between the sphere and the elliptic plane: the same curvature, the same figure. */
  function toggleElliptic(): void {
    settleBend();
    crossfade();
    beginBend();
    bend(documentK, family !== 'elliptic');
  }

  // --- The kaleidoscope ---
  /** Its two numbers and how the figure is repeated; the copies themselves are made and drawn elsewhere. */
  /** In space there is one plane of many, and nothing to bend. */
  $: inSpace = closed && mode === '3d';
  $: symmetry = inSpace ? null : snapshot.geometry?.symmetry ?? null;
  /** The numbers asked for, while the plane is still bending to the curvature they need. */
  let orders: [number, number] | null = null;
  const STARTS: Record<string, [number, number]> = { '-1': [7, 3], '0': [4, 4], '1': [5, 3] };
  const SIDES = ['', '', '', 'triangles', 'squares', 'pentagons', 'hexagons', 'heptagons', 'octagons'];
  const orderedText = (p: number, q: number) => `{${p}, ${q}}: ${SIDES[p] ?? `polygons of ${p} sides`}, ${q} at each corner`;

  /** Gives the document a kaleidoscope, bending the plane first when its tiles need another curvature; one undo step. */
  async function setOrders(p: number, q: number): Promise<void> {
    if (!engine) return;
    const waiting = orders !== null;
    orders = [p, q];
    if (waiting) return;
    const { turns = false, plain = false } = symmetry ?? {};
    beginBend();
    try {
      let set = '';
      while (orders && set !== String(orders)) {
        const [a, b]: [number, number] = orders, k = engine.symmetry_curvature(a, b);
        if (Math.sign(documentK) !== k) {
          bendTo(k);
          await settled();
          if (blocked || Math.sign(documentK) !== k) return;
          continue; // other numbers may have been asked for meanwhile
        }
        if (family === 'elliptic') return;
        set = String([a, b]);
        engine.set_symmetry(a, b, turns, plain);
        refresh();
        status = `${orderedText(a, b)} · drag any copy and all of them follow`;
        redraw();
      }
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    } finally {
      orders = null;
    }
  }

  function changeSymmetry(change: { turns?: boolean; plain?: boolean } | null): void {
    if (!engine || !symmetry) return;
    settleBend();
    engine.begin_action();
    const { p, q, turns = false, plain = false } = { ...symmetry, ...change };
    engine.set_symmetry(change ? p : 0, q, turns, plain);
    refresh();
    status = !change ? 'The figure alone' : change.turns ? 'Only the turns: a copy is never a mirror image' : change.turns === false ? 'Every line between two tiles is a mirror' : plain ? 'The copies without their tiles' : 'The tiles: three mirrors make them all';
    redraw();
    kick();
  }

  function toggleSymmetry(): void {
    if (symmetry) changeSymmetry(null);
    else void setOrders(...STARTS[Math.sign(documentK)]);
  }

  // --- The Cayley–Klein table and the time slider ---
  let timeFrame = 0;
  /** The kind of angle the plane is on its way to, while it is; `timeNamed` when the slider travels with it. */
  let timeGoal: number | null = null;
  let timeNamed = false;
  /** A cell of the table that a switch on the way to it could not reach yet. */
  let pendingCell: CkCell | null = null;
  let cellBusy = false;
  // --- The norm of a normed plane and the domain of a Hilbert geometry ---
  /** `q = 1/p` on its way, while a mark of the p slider is being glided to. */
  let gaugeGoal: number | null = null;
  let gaugeFrame = 0;
  /** Near taxicab, Euclid and Chebyshev is that norm. */
  const snapQ = (q: number) => (Math.abs(q - .5) <= .012 ? .5 : q >= .99 ? 1 : q <= .01 ? 0 : q);
  /** `p = 3`, `p = ∞`, or what the unit circle is when it is not that of an ℓp norm. */
  function pText(gauge: { kind: string; q?: number } | undefined): string {
    if (gauge && gauge.kind !== 'lp') return 'Unit circle';
    const q = gaugeGoal ?? gauge?.q ?? 0;
    return q <= 0 ? '$p = \\infty$' : `$p = ${Number((1 / q).toFixed(2))}$`;
  }

  /** One drag, or one run of key presses, of the p slider is one undo step. */
  function beginGauge(): void {
    cancelAnimationFrame(gaugeFrame);
    gaugeGoal = null;
    engine?.begin_action();
  }

  /** Gives the plane the norm; the lengths drawn keep their measure where they can. */
  function setGauge(kind: 'lp' | 'hexagon', q: number, share = 1): boolean {
    return changeGauge((engine) => engine.set_gauge(kind, q, share), share);
  }
  function changeGauge(change: (engine: PnmEngine) => number, share: number): boolean {
    if (!engine || family !== 'normed') return false;
    try {
      const loosened = change(engine);
      refresh(share < 1);
      status = loosened ? `${loosened} length${loosened === 1 ? '' : 's'} could not be kept with this norm` : `${gaugeName(snapshot.geometry?.gauge)} — a circle is a copy of its unit circle`;
      return true;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      return false;
    }
  }

  /** The change from one shape to another that is on its way, and the one chosen meanwhile, which comes after it. */
  let shaping: { at: (share: number) => boolean; next: (() => void) | null } | null = null;
  /** Changes the unit circle or the domain smoothly in one undo step: `at` puts it a share of the way, and stops it with false. */
  function reshape(at: (share: number) => boolean): void {
    if (shaping) { shaping.next = () => reshape(at); return; }
    beginGauge();
    const own = shaping = { at, next: null as (() => void) | null };
    let t = 0, last = performance.now();
    const step = (now: number) => {
      if (shaping !== own) return;
      // What waits for it makes it hurry.
      t = Math.min(1, t + Math.max(0, now - last) / (own.next ? 150 : 600));
      last = now;
      if (at(t < .5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2) && t < 1) { gaugeFrame = requestAnimationFrame(step); return; }
      shaping = null;
      own.next?.();
    };
    gaugeFrame = requestAnimationFrame(step);
  }
  /** Whatever is done next finds the shape as it is going to be; only another choice of shape waits. */
  function settleShape(event: Event): void {
    if (!shaping || (event.target as Element | null)?.closest?.('.domain-row button, .bend-marks button, #ck-table button')) return;
    const { at } = shaping;
    shaping = null;
    at(1);
  }

  /** Glides the p slider to `q`, the circles changing shape on the way; one undo step. */
  function gaugeTo(q: number): void {
    if (shaping) { shaping.next = () => gaugeTo(q); return; }
    const from = snapshot.geometry?.gauge?.kind === 'lp' ? snapshot.geometry.gauge.q ?? 0 : null;
    if (from === null) { reshape((share) => setGauge('lp', q, share)); return; }
    beginGauge();
    const t0 = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - t0) / 420), e = t < .5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
      gaugeGoal = from + (q - from) * e;
      if (!setGauge('lp', t >= 1 ? q : gaugeGoal) || t >= 1) { gaugeGoal = null; return; }
      gaugeFrame = requestAnimationFrame(step);
    };
    gaugeFrame = requestAnimationFrame(step);
  }

  /** Bends the plane flat, from where it takes another metric; false when something stood in the way. */
  async function flatten(): Promise<boolean> {
    if (bends(family) && documentK !== 0) { bendTo(0); await settled(); if (blocked || documentK !== 0) return false; }
    // A Cayley–Klein cell flattens to the Euclidean one first, the way it goes to the Euclidean plane.
    if (family === 'cayley_klein') { beginTime(); await glideSignature(0, 1); return bends(family); }
    return true;
  }

  // --- Black holes ---
  /** The holes the slider is for: the one that is selected, or whose centre is, and otherwise all of them. */
  $: allHoles = snapshot.objects.flatMap((o) => (o.kind.type === 'hole' ? [{ id: o.id, center: o.kind.data.center, mass: o.kind.data.mass }] : []));
  $: oneHole = allHoles.find((h) => h.id === selectedId || h.center === selectedId);
  $: massHoles = oneHole ? [oneHole] : allHoles;

  /** Whether the holes are cosmic strings, and the masses parts of a turn. */
  $: strings = !!snapshot.geometry?.strings;
  $: space = spaceOf(family, placeOf(snapshot.geometry));
  function chooseSpace(next: SpaceId): void {
    if (next === space) return;
    if (next === 'holes') enterSurface(null);
    else if (next === 'polyhedral') enterSolid('box');
    else if (next === 'wormhole' || next === 'saddle' || next === 'wheel' || next === 'strings') enterSurface(next);
    else switchPlane(next);
  }

  $: entry = entryOf(snapshot.geometry)?.id ?? null;
  /** Goes to a geometry of the list, over the flat plane where the document is one that can be bent. */
  /** These are planes on a surface that is seen in space. */
  const IN_SPACE = new Set<EntryId>(['holes', 'wormhole', 'saddle', 'wheel', 'strings', 'polyhedral', 'torus', 'mobius', 'klein_bottle'] satisfies SpaceId[]);
  async function choose(next: EntryId): Promise<void> {
    if (next === 'lp' || next === 'hexagonal') {
      planeOpen = null;
      if (!(await toFlat())) return;
      if (symmetry) changeSymmetry(null);
      void chooseNorm(next === 'lp' ? 'lp' : 'hexagon', 1);
      return;
    }
    planeOpen = null;
    if (next === entry) return;
    // The surfaces take each other's place in space as well; for the others the plane is laid flat first.
    if (!(space && IN_SPACE.has(next)) && !(await toFlat())) return;
    if (symmetry) changeSymmetry(null);
    if (next === 'hilbert' || next === 'projective') { chooseGeometry(next); return; }
    const home = next === 'inversive' || next === 'finite' || next === 'origami' || isOwn(next) ? next : 'riemannian', among = !!space;
    if (!bendable) { chooseGeometry(home); if (family !== home) return; }
    else if (!(await flatten())) return;
    if (next === 'inversive') enterInversive();
    else if (next === 'finite' || isOwn(next)) switchPlane(next);
    else if (next === 'origami') enterPaper('square');
    else if (next === 'holes' && !among) enterRiemann();
    else chooseSpace(next);
  }

  /** What the sliders of this plane are being asked for, while the plane is on its way there. */
  let goals: { mass: number | null; size: number | null; twist: number | null; flow: number | null; start: number | null; fold: number | null; edge0: number | null; edge1: number | null; edge2: number | null; around: number | null } = { mass: null, size: null, twist: null, flow: null, start: null, fold: null, edge0: null, edge1: null, edge2: null, around: null };
  const chases = { mass: 0, size: 0, twist: 0, flow: 0, start: 0, fold: 0, edge0: 0, edge1: 0, edge2: 0, around: 0 };
  function rest(what: keyof typeof chases): void {
    cancelAnimationFrame(chases[what]);
    chases[what] = 0;
    goals[what] = null;
  }
  /** One drag, or one run of key presses, of a slider is one undo step. */
  function begin(what: keyof typeof chases): void {
    rest(what);
    engine?.begin_action();
  }
  /** What a slider sets follows it smoothly, however far it is asked to go at once. */
  function chase(what: keyof typeof chases, from: number, goal: number, put: (at: number) => void, ms = 80): void {
    goals[what] = goal;
    if (chases[what]) return;
    let at = from, last = performance.now();
    const step = (now: number): void => {
      chases[what] = 0;
      const goal = goals[what];
      if (goal === null || !engine || !(riemann || inversive || solid || inSpace)) { goals[what] = null; return; }
      at += (goal - at) * (1 - Math.exp(-Math.max(0, Math.min(48, now - last)) / ms));
      last = now;
      if (Math.abs(goal - at) < .004) at = goal;
      try { put(at); } catch { goals[what] = null; return; } // what it belongs to was deleted meanwhile
      if (at === goal) { goals[what] = null; return; }
      chases[what] = requestAnimationFrame(step);
    };
    chases[what] = requestAnimationFrame(step);
  }

  function easeMass(goal: number): void {
    const ids = massHoles.map((h) => h.id);
    chase('mass', massHoles[0]?.mass ?? 0, goal, (at) => {
      engine!.set_masses(ids, at);
      refresh(true);
      if (strings) {
        const part = snapshot.objects.find((o) => o.id === ids[0]);
        const now = part?.kind.type === 'hole' ? part.kind.data.mass : at;
        status = now === 0 ? 'Nothing is missing: the flat plane' : `${degreesOf(now)} missing — a triangle round the string has ${degreesOf(.5 + now)}, and light that goes by on both sides meets at ${degreesOf(now)}`;
        return;
      }
      status = at === 0 ? 'No mass: the flat plane, where light runs straight' : `Mass ${at.toFixed(2)} — light circles a hole of this mass at the distance ${at.toFixed(2)}`;
    });
  }

  function massTo(goal: number): void {
    begin('mass');
    growMasses(new Map(massHoles.map((h) => [h.id, goal])), 700);
  }

  // --- Inversive geometry: the flow, and what a chain or a packing is made of ---
  const FLOWS: { kind: FlowKind; name: string; says: string }[] = [
    { kind: 'turn', name: 'Turn', says: 'Round the two points on circles: the whole slider is one turn each way' },
    { kind: 'spiral', name: 'Spiral', says: 'Out of one point and into the other on spirals' },
    { kind: 'stretch', name: 'Stretch', says: 'From one point to the other along circles through both' },
  ];
  $: motion = snapshot.geometry?.motion;
  $: flowKind = motion?.kind ?? 'spiral';
  $: ringed = snapshot.objects.find((o) => o.id === selectedId && (o.kind.type === 'steiner_chain' || o.kind.type === 'gasket' || o.kind.type === 'limit_set'));
  $: chain = ringed?.kind.type === 'steiner_chain' ? ringed.kind.data : null;
  $: gasket = ringed?.kind.type === 'gasket' ? ringed.kind.data : null;
  $: limit = ringed?.kind.type === 'limit_set' ? ringed.kind.data : null;

  // --- The sheet of paper ---
  $: paper = snapshot.geometry?.paper ?? null;
  $: sheet = paper ? paperEntry(paper) : undefined;
  /** Whether what the sheet can be is unfolded. */
  let paperOpen = false;
  /** Whether the solids to choose from, and the edges of the box, are unfolded in the panel. */
  let solidOpen = false;
  const halves = (colours: PaperColours): string => { const [front, back] = paperInk(colours); return `linear-gradient(135deg, rgb(${front}) 50%, rgb(${back}) 50%)`; };
  /** What the sliders of the sheet are being asked for, while it is on its way there. */
  let paperGoal: { size: number; ratio: number } | null = null;
  let paperFrame = 0;
  function beginPaper(): void {
    cancelAnimationFrame(paperFrame);
    paperGoal = null;
    engine?.begin_action();
  }
  /** The sheet grows smoothly to what the sliders ask for. */
  function paperTo(goal: { size?: number; ratio?: number }): void {
    if (!paper) return;
    const running = paperGoal !== null, now = { size: paper.size, ratio: paper.ratio ?? 1 };
    paperGoal = { ...(paperGoal ?? now), ...goal };
    if (running) return;
    let last = performance.now();
    const step = (time: number): void => {
      if (!paperGoal || !paper) { paperGoal = null; return; }
      const part = 1 - Math.exp(-Math.max(0, Math.min(48, time - last)) / 70), near = (from: number, to: number) => (Math.abs(to - from) < .004 ? to : from + (to - from) * part);
      last = time;
      const size = near(paper.size, paperGoal.size), ratio = near(paper.ratio ?? 1, paperGoal.ratio);
      setPaper({ ...paper, size, ...(paper.kind === 'rectangle' ? { ratio } : {}) });
      if (size === paperGoal.size && ratio === paperGoal.ratio) { paperGoal = null; return; }
      paperFrame = requestAnimationFrame(step);
    };
    paperFrame = requestAnimationFrame(step);
  }

  /** What is to be known of the paper as it is folded: between the flat sheet and the end it only bends as paper would. */
  $: foldNote = lone && moving < 1 ? `The ${lone} crease` : pattern?.loose && moving > 0 ? 'A crease stops short' : pattern && !pattern.flat && moving > 0 ? 'Does not fold flat' : moving > 0 && moving < 1 ? kept ? `Fold ${Math.min(kept, Math.floor(moving * kept) + 1)} of ${kept}` : 'Simulated' : moving === 1 ? short ? 'Folded' : 'Folded flat' : kept ? 'Open' : 'All marked creases';

  // --- The finite plane ---
  /** What it counts by; 0 in every other plane. */
  $: prime = snapshot.geometry?.finite?.p ?? 0;
  /** The settings of a geometry that has a module of its own. */
  $: own = ownSettings(snapshot.geometry);
  function setPrime(next: number): void {
    if (!engine || next === prime) return;
    engine.set_modulus(next);
    refresh();
    status = `The numbers mod ${next}: ${finiteSays(next).replaceAll('$', '')}`;
  }
  function flowTo(goal: number, ms = 80): void {
    chase('flow', motion?.flow ?? 0, goal, (at) => {
      engine!.set_flow(at, flowKind);
      refresh(true);
      status = at === 0 ? 'The figure as it was drawn' : `Flow ${formatK(Number(at.toFixed(2)))} — circles stay circles, and every angle and cross-ratio stays the same`;
    }, ms);
  }
  function setFlowKind(kind: FlowKind): void {
    if (kind === flowKind) return;
    rest('flow');
    crossfade();
    engine?.set_flow(motion?.flow ?? 0, kind);
    refresh();
    status = FLOWS.find((f) => f.kind === kind)!.says;
  }
  function asDrawn(): void {
    rest('flow');
    settleMotion();
    status = 'The figure as it was drawn';
  }
  /** One drag of a slider of a chain or a packing is one undo step. */
  function beginCount(): void {
    rest('start');
    engine?.begin_action();
  }
  function setCount(count: number): void {
    if (!ringed || !engine || count === (chain?.count ?? (gasket ?? limit)?.depth)) return;
    crossfade();
    engine.set_circle_count(ringed.id, count, chain?.turn ?? 0);
    refresh(true);
    status = chain ? `${count} circles, each touching the next: they close up wherever the first one stands` : `Filled ${count} deep`;
  }
  function startAt(goal: number): void {
    const id = ringed?.id;
    if (!chain || id === undefined) return;
    chase('start', chain.turn, goal, (at) => {
      if (!chain || ringed?.id !== id) throw new Error('another object was chosen');
      engine!.set_circle_count(id, chain.count, at);
      refresh(true);
      status = 'The chain goes round and stays closed: Steiner’s porism';
    });
  }

  // --- Curved surfaces ---
  $: curvedSurface = surfaceKind && surfaceNamed(surfaceKind);
  $: surfaceSize = goals.size ?? snapshot.geometry?.surface?.size ?? 0;
  function easeSize(goal: number): void {
    const surface = curvedSurface;
    if (!surface) return;
    chase('size', snapshot.geometry?.surface?.size ?? goal, snapSize(surface, goal), (at) => {
      if (surfaceKind !== surface.id) throw new Error('another surface was chosen');
      sizeSurface(at);
      refresh(true);
      status = surface.says(at);
    });
  }
  function sizeTo(goal: number): void {
    begin('size');
    growSurface(goal, 700);
    if (curvedSurface) status = curvedSurface.says(goal);
  }
  // --- The surface of a solid ---
  $: solid = snapshot.geometry?.polyhedron ?? null;
  $: solidName = SOLIDS.find((entry) => entry.kind === solid?.kind)?.name;
  function foldTo(goal: number, ms?: number): void {
    chase('fold', mode === '3d' ? fold : 0, goal, setFold, ms);
  }
  const EDGES = [{ goal: 'edge0', name: 'Length' }, { goal: 'edge1', name: 'Width' }, { goal: 'edge2', name: 'Height' }] as const;
  /** Makes one edge of the box longer or shorter; the others may be on their way too. */
  function edgeTo(i: number, goal: number): void {
    chase(EDGES[i].goal, solid!.size![i], goal, (at) => {
      const size = [...solid!.size!] as [number, number, number];
      size[i] = at;
      setBox(size);
      status = `A box of ${size.map((edge) => edge.toFixed(1)).join(' × ')}`;
    });
  }

  function turnTo(goal: number, ms?: number): void {
    chase('around', spaceTurn, goal, (next) => turnSpace(next, true), ms);
  }

  function twistTo(goal: number, ms?: number): void {
    chase('twist', twist, goal, setTwist, ms);
    status = goal === 0 ? 'The catenoid: a wormhole between two planes' : 'Twisting changes no length and no angle on the surface: to whoever lives on it nothing happens';
  }
  function toggleTint(): void {
    tinted = !tinted;
    if (!embedded) try { window.localStorage.setItem('pnm-curvature-colour', String(tinted)); } catch { /* Storage may be unavailable. */ }
    kick();
  }

  /** Takes the flat plane to a normed one, through K = 0, and gives it the norm. */
  async function chooseNorm(kind: 'lp' | 'hexagon', q: number): Promise<void> {
    if (!engine) return;
    planeOpen = null;
    if (family !== 'normed') {
      if (!bendable) { chooseGeometry('normed'); if (family !== 'normed') return; }
      else {
        if (!(await flatten())) return;
        switchPlane('normed');
        if (family !== 'normed') return;
      }
    } else if (kind === 'lp' && (snapshot.geometry?.gauge?.kind ?? 'lp') === 'lp') return;
    if (kind === 'lp') { gaugeTo(q); return; }
    reshape((share) => setGauge(kind, q, share));
  }

  /** Whether the geometries are shown as a map; otherwise they are the table and the list. */
  let mapped = false;
  if (!embedded) try { mapped = window.localStorage.getItem('pnm-geometry-view') === 'map'; } catch { /* Storage may be unavailable. */ }
  let picker: HTMLDivElement;
  /** Puts the picker where there is room for it as it is now. */
  let stand = (): void => {};
  /** The row of the table that belongs to the folder pointed at, by its kind of time. */
  let framed: 1 | -1 | null = null;
  /** How large the picker was before it changed: what leaves it keeps that size. */
  let was = { width: 0, height: 0 };
  /** The nine planes of the one go to their places in the other, and so do the switch and the edges of the picker. */
  async function showAs(map: boolean): Promise<void> {
    if (map === mapped) return;
    const places = (): Map<string, DOMRect> => new Map([...picker.querySelectorAll<HTMLElement>('.ck-page:not(.leaving) [data-nine], .ck-view')].map((node) => [node.dataset.nine ?? 'view', node.getBoundingClientRect()]));
    if (map) await loadPictures();
    const before = places(), box = picker.getBoundingClientRect();
    was = { width: picker.clientWidth, height: picker.clientHeight };
    framed = null;
    mapped = map;
    if (!embedded) try { window.localStorage.setItem('pnm-geometry-view', map ? 'map' : 'list'); } catch { /* Storage may be unavailable. */ }
    await tick();
    stand();
    const now = picker.getBoundingClientRect(), timing = { duration: 460, easing: 'cubic-bezier(.22, 1, .36, 1)' };
    picker.animate({ inset: [`${box.top - now.top - 1}px ${now.right - box.right - 1}px ${now.bottom - box.bottom - 1}px ${box.left - now.left - 1}px`, '-1px'] }, { ...timing, pseudoElement: '::before' });
    for (const [id, to] of places()) {
      const from = before.get(id), node = picker.querySelector<HTMLElement>(id === 'view' ? '.ck-view' : `.ck-page:not(.leaving) [data-nine="${id}"]`);
      if (from && node) node.animate({ translate: [`${(from.left + from.right - to.left - to.right) / 2}px ${(from.top + from.bottom - to.top - to.bottom) / 2}px`, '0 0'] }, timing);
    }
    picker.querySelector<HTMLElement>('.ck-view .on')?.focus({ preventScroll: true });
  }
  /** What leaves the picker fades where it was, over what has come. */
  function stays(node: HTMLElement) {
    if (planeOpen !== 'geometry') return { duration: 200 };
    node.classList.add('leaving');
    return { duration: 180, css: (t: number) => `position:absolute;left:50%;bottom:0;translate:-50% 0;width:${was.width}px;height:${was.height}px;opacity:${t};pointer-events:none;` };
  }
  export function pickOnMap(id: MapId): void {
    const nine = NINE.find((n) => n === id);
    if (!nine) { void choose(id as EntryId); return; }
    planeOpen = null;
    void pickCell(cellNamed(nine));
  }

  /** Lets the picker be as high as there is room for between the button and the toolbar, over which it only goes where that is little, and
   * keeps both its sides on the screen. */
  function rises(node: HTMLElement) {
    const measure = (): void => {
      // On a phone it stands in the panel, elsewhere in its button.
      const { top, left, width } = node.offsetParent!.getBoundingClientRect(), half = node.offsetWidth / 2, middle = left + width / 2, wished = node.classList.contains('mapped') ? window.innerWidth / 2 : middle, clear = top - (document.querySelector('.dock')?.getBoundingClientRect().bottom ?? 0) - 18;
      node.style.setProperty('--room', `${clear >= 380 ? clear : top - 22}px`);
      node.style.setProperty('--aside', `${Math.max(half + 12, Math.min(window.innerWidth - half - 12, wished)) - middle}px`);
    };
    const sizes = new ResizeObserver(measure);
    // The panel glides to its new width, and its button with it.
    sizes.observe(node.closest('.bend-panel')!);
    sizes.observe(document.documentElement);
    measure();
    stand = measure;
    return { destroy: () => sizes.disconnect() };
  }

  /** Gives a Hilbert geometry another domain, or Funk's distance; the figure stays where it is. */
  function setDomain(kind: DomainKind, funk: boolean): void {
    if (!engine || family !== 'hilbert') return;
    reshape((share) => {
      if (!engine || family !== 'hilbert') return false;
      try {
        engine.set_domain(kind, funk, share);
        refresh(share < 1);
        status = `${planeName(family, 0, 1)} — the edge is infinitely far away`;
        return true;
      } catch (error) {
        status = error instanceof Error ? error.message : String(error);
        return false;
      }
    });
  }

  function toggleAbsolute(): void {
    showAbsolute = !showAbsolute;
    try { window.localStorage.setItem('pnm-show-absolute', String(showAbsolute)); } catch { /* Storage may be unavailable. */ }
    kick();
  }

  function stopTime(): void {
    if (timeFrame) cancelAnimationFrame(timeFrame);
    timeFrame = 0;
    timeGoal = null;
    timeNamed = false;
  }

  /** One drag, or one run of key presses, of the time slider is one undo step. */
  function beginTime(): void {
    stopTime();
    settleBend();
    if (blocked?.time !== undefined) clearBlocked();
    engine?.begin_action();
  }

  /** Waits for a bend under way to end. */
  const settled = () => new Promise<void>((done) => { const wait = () => (bendFrame ? requestAnimationFrame(wait) : done()); requestAnimationFrame(wait); });

  /** Takes the plane into the Cayley–Klein geometry on its way to the Time `goal`; false when something stood in the way. */
  function enterCk(goal: number): boolean {
    if (family === 'cayley_klein') return true;
    if (ofNine(family)) return crossTime(goal);
    switchPlane('cayley_klein');
    return family === 'cayley_klein';
  }

  /** At the end of the Time slider the plane is the ordinary one of its curvature, which comes into view whole. */
  function arrive(): void {
    // The old picture fades out over the new one, so the camera starts when it is gone.
    if (family === 'cayley_klein' && documentT === 1 && crossTime()) setTimeout(() => { if (bends(family) && !bendFrame) frameBend(documentK); }, CROSSFADE_MS);
  }

  /** The plane follows the time slider smoothly, however far it is asked to go at once. */
  function easeTime(goal: number): void {
    timeGoal = snapT(goal);
    timeNamed = false;
    if (timeFrame) return;
    if (blocked?.time !== undefined || timeGoal === documentT || !enterCk(timeGoal)) {
      stopTime();
      return;
    }
    let at = documentT, last = performance.now();
    const step = (now: number): void => {
      if (timeGoal === null) return;
      at += (timeGoal - at) * (1 - Math.exp(-Math.max(0, Math.min(48, now - last)) / 80));
      last = now;
      if (Math.abs(timeGoal - at) < .006) at = timeGoal;
      const target = timeGoal;
      steer(documentK, at);
      if (family !== 'cayley_klein' || at === target) { stopTime(); arrive(); return; }
      timeFrame = requestAnimationFrame(step);
    };
    timeFrame = requestAnimationFrame(step);
  }

  /** Both numbers travel together to `(k1, k2)`, the sliders with them, as part of the undo step that is open. */
  function glideSignature(k1: number, k2: number, ms = 900): Promise<void> {
    return new Promise((done) => {
      stopTime();
      stopBend();
      if (!engine || family !== 'cayley_klein' || (documentK === k1 && documentT === k2)) { arrive(); done(); return; }
      const [fromK, fromT] = [documentK, documentT], started = performance.now();
      timeGoal = k2;
      timeNamed = true;
      const step = (now: number): void => {
        const t = Math.max(0, Math.min(1, (now - started) / ms)), e = eased(t);
        steer(fromK + (k1 - fromK) * e, fromT + (k2 - fromT) * e);
        if (family !== 'cayley_klein' || t >= 1) { stopTime(); arrive(); done(); return; }
        timeFrame = requestAnimationFrame(step);
      };
      timeFrame = requestAnimationFrame(step);
    });
  }

  /** The time slider's named stops. */
  async function timeTo(target: number): Promise<void> {
    if (target === documentT) return;
    beginTime();
    if (enterCk(target)) await glideSignature(documentK, target);
  }

  /** Goes to a cell of the table: K and time slide there together, and through the flat plane between two
   * geometries, so that nothing changes at once. The cells that were geometries before keep being those. */
  async function pickCell(cell: CkCell): Promise<void> {
    if (!engine || cellBusy || !(await toFlat())) return;
    if (symmetry && cell !== nowCell) changeSymmetry(null);
    // From a geometry that no slider leads out of a cell starts a new plane, as switching geometry always does.
    if (family === 'projective' || family === 'hilbert') { chooseGeometry('euclidean'); if (!bends(family)) return; }
    beginTime();
    cellBusy = true;
    pendingCell = cell;
    try {
      if (cell.plane === 'hyperbolic' || cell.plane === 'euclidean' || cell.plane === 'spherical') {
        if (family === 'cayley_klein') {
          await glideSignature(0, 1);
          if (!bends(family)) return;
        } else if (!bends(family)) switchPlane('euclidean');
        if (blocked || !bends(family)) return;
        if (cell.k1 !== documentK) { bendTo(cell.k1); await settled(); }
        return;
      }
      if (!enterCk(cell.k2) || blocked) return;
      await glideSignature(cell.k1, cell.k2);
      if (cell.plane === 'minkowski' && family === 'cayley_klein' && documentK === 0 && documentT === -1) switchPlane('minkowski');
    } finally {
      cellBusy = false;
      if (!blocked) pendingCell = null;
    }
  }

  /** Arrow keys walk the table; Enter or Space chooses. */
  function tableKeys(event: KeyboardEvent): void {
    const moves: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -3, ArrowDown: 3 };
    if (!(event.key in moves)) return;
    const cells = [...(event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>('.ck-cell')];
    const at = cells.indexOf(document.activeElement as HTMLButtonElement);
    const next = cells[(at + moves[event.key] + cells.length) % cells.length];
    event.preventDefault();
    for (const c of cells) c.tabIndex = c === next ? 0 : -1;
    next?.focus();
  }

  /** A small picture of a cell's absolute, in a 24 × 24 box round the origin (y downwards). */
  function absoluteIcon(cell: CkCell): string {
    const hyperbola = (up: boolean) => {
      const pts = Array.from({ length: 13 }, (_, i) => { const t = -1.4 + i * (2.8 / 12); return [Math.sinh(t) * 4.2, Math.cosh(t) * 4.2]; });
      const branch = (sign: number) => pts.map(([a, b], i) => `${i ? 'L' : 'M'}${(up ? a : sign * b).toFixed(2)} ${(up ? sign * b : a).toFixed(2)}`).join('');
      return `<path d="${branch(1)}${branch(-1)}" />`;
    };
    const rim = '<rect x="-10" y="-10" width="20" height="20" rx="3" stroke-dasharray="2 2.4" opacity=".55" />';
    if (cell.k1 === 0) {
      if (cell.k2 === 1) return `${rim}<circle cx="-10" cy="0" r="1.4" /><circle cx="10" cy="0" r="1.4" />`;
      if (cell.k2 === 0) return `${rim}<circle cx="10" cy="0" r="1.8" fill="currentColor" />`;
      return `${rim}<path d="M-7 -7 7 7M-7 7 7 -7" stroke-dasharray="2 2" />`;
    }
    if (cell.k2 === 1) return `<circle r="8.5" ${cell.k1 > 0 ? 'stroke-dasharray="1.6 2.2"' : ''} />`;
    if (cell.k2 === 0) return `<path d="M-10 -6H10M-10 6H10" ${cell.k1 > 0 ? 'stroke-dasharray="1.6 2.2"' : ''} />`;
    // 1 + k1 (k2 x² + y²) = 0 with k2 = −1: across (K > 0) or along the time axis (K < 0).
    return hyperbola(cell.k1 < 0);
  }

  function removeBlockers(): void {
    if (!blocked) return;
    const { k, elliptic: asElliptic, plane, surface, solid, time, globe } = blocked;
    if (globe) { showSphere('globe', true); return; }
    if (time !== undefined) {
      // On the way there again, to a cell of the table or by the slider.
      const cell = pendingCell;
      pendingCell = null;
      beginTime();
      if (!crossTime(time, true)) return;
      if (cell) void pickCell(cell); else if (family === 'cayley_klein') void glideSignature(documentK, time); else frameBend(documentK);
      return;
    }
    if (plane) {
      if (solid) enterSolid(solid, true);
      else if (blocked.paper) enterPaper(blocked.paper.kind, blocked.paper.ratio, true);
      else if (plane === 'riemannian' && surface !== undefined) enterSurface(surface, true);
      else if (plane === 'riemannian') enterRiemann(true); else if (plane === 'inversive') enterInversive(true); else if (plane !== 'polyhedral' && plane !== 'origami') switchPlane(plane, true);
      // The table asked for a cell beyond this plane: on the way there again.
      const cell = pendingCell;
      pendingCell = null;
      if (cell && !blocked) void pickCell(cell);
      return;
    }
    elliptic = asElliptic;
    if (k === documentK) crossfade();
    bendTo(k, true);
  }
</script>

<svelte:window onpointerdowncapture={settleShape} onkeydowncapture={settleShape} />

{#if bendShown}
  <div id="bend-panel" use:scrolls bind:offsetHeight={bendHeight} class="glass bend-panel" class:roomy={bends(family) || !!space || proj || !!prime || !!paper} class:nine={ofNine(family) && !embedded} class:alone={!!symmetry} class:moving={bendGoal !== null || timeGoal !== null} role="group" aria-label="Curvature of the plane" in:grow={{ duration: 260 }} out:grow={{ duration: 170 }}>
    {#if blocked}
      <div class="bend-blocked" role="alert" transition:slide={{ duration: 260 }}>
        <p>No meaning there: {blocked.names}</p>
        <div>
          <button onclick={removeBlockers}>Delete and switch</button>
          <button onclick={() => { clearBlocked(); pendingCell = null; redraw(); }}>Keep</button>
        </div>
      </div>
    {/if}
    <!-- Embedded, there is no other geometry, sheet or solid to choose. -->
    {#if !(embedded && paper)}
    <div class="bend-head">
      {#if away}<strong>Geometry of the plane</strong>{:else if inSpace}<strong>The 3-sphere</strong>{:else if proj}<strong>Projective · no K</strong>{:else if paper}<button class="plane-pick paper-pick" aria-expanded={paperOpen} aria-controls="paper-sheet" aria-label="Paper: {sheet?.name ?? 'Rectangle'}" data-tip="Another sheet, its size and its colours" onclick={() => (paperOpen = !paperOpen)}><b style:background={halves(paper.colours ?? 'blue')}></b>{#key sheet}<span>{sheet?.name ?? 'Rectangle'}</span>{/key}<i class:up={paperOpen}></i></button>{:else if prime}<strong>Finite · <MathText text={`$p = ${prime}$`} /></strong>{:else if own && isOwn(family)}<strong>{#each OWN[family].sliders.slice(0, 1) as slider (slider.key)}{slider.name} {Number(own[slider.key].toFixed(2))}{/each}</strong>{:else if inversive}<strong>Flow {formatK(Number((goals.flow ?? motion?.flow ?? 0).toFixed(2)))}{#if Math.abs(motion?.ball?.[0] ?? 1) < 1}<span in:glide={{ y: 0, duration: 220 }}> · ball turned</span>{/if}</strong>{:else if symmetry}<strong>{`{${(orders ?? [symmetry.p])[0]}, ${(orders ?? [0, symmetry.q])[1]}}`}</strong>{:else if normed}<strong><MathText text={pText(snapshot.geometry?.gauge)} /></strong>{:else if hilbert}<strong>{snapshot.geometry?.domain?.funk ? 'Funk' : 'Hilbert'}</strong>{:else if riemann}<strong><MathText text={curvedSurface ? `$${curvedSurface.sign} = ${curvedSurface.id === 'wheel' ? `${Math.round(100 * surfaceSize)}\\%` : surfaceSize.toFixed(2)}$` : massHoles.length ? (strings ? `$\\delta = ${degreesOf(goals.mass ?? massHoles[0].mass).replace('°', '^\\circ')}$` : `$m = ${(goals.mass ?? massHoles[0].mass).toFixed(2)}$`) : strings ? 'No string' : 'No hole'} /></strong>{:else if solid && embedded}<strong>{solidName}</strong>{:else if solid}<button class="plane-pick solid-pick" aria-expanded={solidOpen} aria-controls="solid-sheet" aria-label="Solid: {solidName}" data-tip="Another solid{solid.size ? ', or other edges of the box' : ''}" onclick={() => (solidOpen = !solidOpen)}>{#key solidName}<span>{solidName}</span>{/key}<i class:up={solidOpen}></i></button>{:else}<strong><MathText text={`$K = ${formatK(Number(documentK.toFixed(2))).replace('−', '-')}$`} /></strong>{/if}
      {#if symmetry && !away}
        <button class="bend-switch" role="switch" aria-checked={!!symmetry.turns} aria-label="Turns only" data-tip="With the mirrors, every other copy is a mirror image; with the turns alone, none is" onclick={() => changeSymmetry({ turns: !symmetry?.turns })} transition:unfold={{ gap: 14 }}><span class:on={!symmetry.turns}>Mirrors</span><i class:on={!!symmetry.turns}></i><span class:on={!!symmetry.turns}>Turns</span></button>
        <button class="bend-switch" role="switch" aria-checked={!symmetry.plain} aria-label="Tiles" onclick={() => changeSymmetry({ plain: !symmetry?.plain })} transition:unfold={{ gap: 14 }}><span class:on={!symmetry.plain}>Tiles</span><i class:on={!symmetry.plain}></i></button>
      {/if}
      {#if documentK > 0 && family !== 'cayley_klein' && !symmetry && !inSpace && !away}
        <button class="bend-switch" role="switch" aria-checked={family === 'elliptic'} aria-label="Elliptic plane" onclick={toggleElliptic} transition:unfold={{ gap: 14 }}><span class:on={family !== 'elliptic'}>Sphere</span><i class:on={family === 'elliptic'}></i><span class:on={family === 'elliptic'}>Elliptic</span></button>
      {/if}
        {#if !embedded}<div class="plane-wrap">
          <button bind:this={geometryButton} class="plane-pick" aria-haspopup="dialog" aria-expanded={planeOpen === 'geometry'} aria-controls="ck-table" aria-label="Geometry" onclick={() => (planeOpen = planeOpen === 'geometry' ? null : 'geometry')}><small>Geometry</small>{#key nowName}<span><MathText text={nowName} /></span>{/key}<i class:up={planeOpen === 'geometry'}></i></button>
          {#if planeOpen === 'geometry'}
            <div bind:this={picker} id="ck-table" use:rises class="menu plane-menu ck-menu" class:mapped role="dialog" aria-label="Geometries" in:glide={{ y: 8, duration: 260 }} out:glide={{ y: 8, duration: 200 }}>
              <div class="ck-view" role="radiogroup" aria-label="Show the geometries as">{#each [false, true] as on (on)}<button role="radio" aria-checked={mapped === on} class:on={mapped === on} tabindex={mapped === on ? 0 : -1} onclick={() => void showAs(on)} onkeydown={(event) => { if (event.key.startsWith('Arrow')) { event.preventDefault(); event.stopPropagation(); void showAs(!mapped); } }}>{on ? 'Map' : 'List'}</button>{/each}</div>
              {#if mapped}<div class="ck-page" out:stays><GeometryMap current={nineOf(nowCell) ?? entry} choose={pickOnMap} /></div>
              {:else}<div class="ck-page ck-listed" out:stays>
              <div class="ck-nine">
              <p class="geo-head"><b>Cayley–Klein</b><small>curved alike everywhere</small></p>
              <!-- svelte-ignore a11y_interactive_supports_focus -->
              <div class="ck-grid" style:--framed={framed === 1 ? 2 : 4} class:framed={framed !== null} role="radiogroup" aria-label="Distances (columns) and angles (rows)" onkeydown={tableKeys}>
                <span></span>
                {#each [-1, 0, 1] as k (k)}<span class="ck-col">{k < 0 ? 'K < 0' : k > 0 ? 'K > 0' : 'K = 0'}</span>{/each}
                {#each CK_ROWS as row (row.k2)}
                  <span class="ck-row">{row.name}</span>
                  {#each CK_CELLS.filter((c) => c.k2 === row.k2) as cell (cell.name)}
                    {@const on = nowCell === cell}
                    <button role="radio" aria-checked={on} tabindex={on || (!nowCell && cell.k1 === 0 && cell.k2 === 1) ? 0 : -1} class="ck-cell" data-nine={nineOf(cell)} class:current={on} onclick={() => { planeOpen = null; void pickCell(cell); }} aria-label="{cell.name}, {cell.tag}" data-tip={cell.tag}>
                      <svg viewBox="-12 -12 24 24" aria-hidden="true">{@html absoluteIcon(cell)}</svg>
                      <b>{cell.name}</b>
                      {#if on}<span class="ck-check" aria-hidden="true" transition:glide={{ y: 0, duration: 200 }}></span>{/if}
                    </button>
                  {/each}
                {/each}
              </div>
              {#if family === 'cayley_klein'}<button class="bend-switch ck-absolute" transition:slide={{ duration: 240 }} role="switch" aria-checked={showAbsolute} onclick={toggleAbsolute}><span class:on={showAbsolute}>Absolute</span><i class:on={showAbsolute}></i></button>{/if}
              </div>
              <GeometryList current={entry} choose={(next) => void choose(next)} over={(folder) => (framed = folder === 'riemann' ? 1 : folder === 'lorentz' ? -1 : null)} />
              </div>{/if}
            </div>
          {/if}
        </div>{/if}
      {#if proj}
          <button class="bend-switch" role="switch" aria-checked={showDual} aria-label="Dual figure" data-tip="A line for every point and a point for every line, in rose" onclick={toggleDual} transition:unfold={{ gap: 14 }}><span class:on={showDual}>Dual</span><i class:on={showDual}></i></button>
      {/if}
      {#if riemann && !strings}
          <button class="bend-switch" role="switch" aria-checked={tinted} aria-label="Colour by curvature" data-tip="Blue where the plane is curved like a saddle, orange where it is like a ball" onclick={toggleTint} transition:unfold={{ gap: 14 }}><span class:on={tinted}>Colour</span><i class:on={tinted}></i></button>
      {/if}
      {#if !embedded}<button class="bend-fold" aria-expanded="true" aria-controls="bend-panel" aria-label="Fold the curvature panel" data-tip="Fold · ⇧ K" onclick={toggleBend}><i></i></button>{/if}
    </div>
    {/if}
    {#if away}
      <p class="bend-note">The figure is laid flat first, and then takes on the geometry you choose.</p>
    {:else if inSpace}
      {@const turn = goals.around ?? spaceTurn}
      <div class="time-slider">
        <span class="time-name">Turn <b>{Math.round(turn * 180 / Math.PI)}°</b></span>
        <Slider min={0} max={2 * Math.PI} step={Math.PI / 180} value={turn} label="Turn: brings the far half of space to the middle (180°) and back (360°)" said="{Math.round(turn * 180 / Math.PI)}°" put={turnTo} marks={[
          { at: 0, text: '0°', name: 'near half', pick: () => turnTo(0, 420) },
          { at: Math.PI, text: '180°', name: 'far half', pick: () => turnTo(Math.PI, 420) },
          { at: 2 * Math.PI, text: '360°', name: 'all round', pick: () => turnTo(2 * Math.PI, 420) },
        ]} />
      </div>
    {:else if normed}
      {@const gauge = snapshot.geometry?.gauge}
      {#if (gauge?.kind ?? 'lp') === 'lp'}
        <Slider min={0} max={1} step={0.005} value={1 - (gaugeGoal ?? gauge?.q ?? 0)} label="p: the norm, from taxicab (1) through Euclid (2) to Chebyshev (∞)" begin={beginGauge} put={(to) => setGauge('lp', snapQ(1 - to))} marks={[
          { at: 0, text: '1', name: 'taxicab', pick: () => gaugeTo(1) },
          { at: .5, text: '2', name: 'Euclid', pick: () => gaugeTo(.5) },
          { at: 1, text: '∞', name: 'Chebyshev', pick: () => gaugeTo(0) },
        ]} />
      {/if}
      <p class="bend-note">Drag the marks of the unit circle to shape it, and its middle to raise a wind. {#if gauge?.kind === 'polygon'}<button class="link" transition:glide={{ y: 0, duration: 200 }} onclick={() => reshape((share) => setGauge('hexagon', 0, share))}>Regular hexagon</button> {/if}{#if gauge?.wind}<button class="link" transition:glide={{ y: 0, duration: 200 }} onclick={() => reshape((share) => changeGauge((engine) => engine.still_air(share), share))}>Still air</button>{/if}</p>
    {:else if hilbert}
      <div class="domain-row" role="radiogroup" aria-label="Domain">
        {#each DOMAINS.filter((entry) => entry.kind !== 'disk' || snapshot.geometry?.domain?.kind === 'disk') as entry (entry.kind)}
          {@const on = (snapshot.geometry?.domain?.kind ?? 'triangle') === entry.kind}
          <button transition:unfold={{ gap: 4 }} role="radio" aria-checked={on} class:current={on} onclick={() => setDomain(entry.kind, !!snapshot.geometry?.domain?.funk)}>{entry.name}</button>
        {/each}
        <button class="bend-switch" role="switch" aria-checked={!!snapshot.geometry?.domain?.funk} aria-label="Funk distance" data-tip="Funk's distance is not symmetric: Hilbert's is the mean of the two ways" onclick={() => setDomain(snapshot.geometry?.domain?.kind ?? 'triangle', !snapshot.geometry?.domain?.funk)}><span class:on={!snapshot.geometry?.domain?.funk}>Hilbert</span><i class:on={!!snapshot.geometry?.domain?.funk}></i><span class:on={!!snapshot.geometry?.domain?.funk}>Funk</span></button>
      </div>
      <p class="bend-note">Drag a corner to shape the domain, or pull out a side.</p>
    {:else if paper}
      {#if paperOpen}
        <div id="paper-sheet" class="paper-sheet" transition:slide={{ duration: 260 }}>
          <div class="domain-row papers" role="radiogroup" aria-label="Paper">
            {#each PAPERS as entry (entry.id)}
              <button role="radio" aria-checked={sheet === entry} class:current={sheet === entry} data-tip={entry.says.replaceAll('$', '').replaceAll('\\sqrt2', '√2')} onclick={() => enterPaper(entry.kind, entry.ratio)}>{entry.name}</button>
            {/each}
          </div>
          <div class="order-row paper-sizes">
            {#if paper.kind !== 'drawn'}
              <label transition:slide={{ duration: 260 }}><span>{sizeOf(paper.kind)} <b>{(paperGoal?.size ?? paper.size).toFixed(1)}</b></span><Slider min={SIZES[0]} max={SIZES[1]} step={0.1} value={paperGoal?.size ?? paper.size} label="{sizeOf(paper.kind)} of the paper" begin={beginPaper} put={(size) => paperTo({ size })} /></label>
            {/if}
            {#if paper.kind === 'rectangle'}
              <label transition:slide={{ duration: 260 }}><span>Width : height <b>{(paperGoal?.ratio ?? paper.ratio ?? 1).toFixed(2)}</b></span><Slider min={RATIOS[0]} max={RATIOS[1]} step={0.01} value={paperGoal?.ratio ?? paper.ratio ?? 1} label="Width of the paper by its height" begin={beginPaper} put={(ratio) => paperTo({ ratio })} /></label>
            {/if}
            <div class="paper-colours" role="radiogroup" aria-label="Colour of the paper">
              {#each COLOURS as colours (colours)}
                <button role="radio" aria-checked={paper.colours === colours} class:current={paper.colours === colours} aria-label={colours[0].toUpperCase() + colours.slice(1)} style:background={halves(colours)} onclick={() => { beginPaper(); setPaper({ ...paper!, colours }); }}></button>
              {/each}
            </div>
          </div>
        </div>
      {:else}
      <!-- What folds the paper and what is seen of it make room for the sheets, or a phone would have none left for the paper. -->
      <div class="paper-sheet" transition:slide={{ duration: 260 }}>
      {#if marked || lone}
        <div class="time-row paper-fold" transition:slide={{ duration: 280 }}>
          <div class="time-slider">
            <span class="time-name">Fold <b>{share.toFixed(2)}</b></span>
            <Slider min={0} max={1} step={0.005} value={share} label="Fold: from the flat sheet (0) to {lone ? 'this crease' : 'everything that is marked'} folded all the way (1)" put={foldPaper} marks={[
              { at: 0, text: '0', name: 'flat', pick: () => foldPaper(0, 280) },
              ...Array.from({ length: kept > 8 ? 0 : kept - 1 }, (_, i) => ({ at: (i + 1) / kept, text: `${i + 1}/${kept}`, pick: () => foldPaper((i + 1) / kept, 280) })),
              { at: 1, text: '1', name: 'folded', pick: () => foldPaper(1, 280) },
            ]} />
            {#key foldNote}<span class="fold-note" class:wrong={!!pattern && !pattern.flat && moving > 0} in:glide={{ y: 0, duration: 200 }}>{foldNote}</span>{/key}
          </div>
        </div>
      {:else}
        <p class="bend-note" transition:slide={{ duration: 280 }}>Make a crease, and a slider here folds the paper along it.</p>
      {/if}
      {#if creased || explains}
        <!-- Each is there only while there is something for it to show. -->
        <div class="paper-shows" transition:slide={{ duration: 260 }}>
          {#if creased}<button class="bend-switch" role="switch" aria-checked={creasesOn} aria-label="Creases" data-tip="Folded paper hides its creases until you ask for them" onclick={toggleCreases} transition:unfold={{ gap: 14 }}><span class:on={creasesOn}>Creases</span><i class:on={creasesOn}></i></button>{/if}
          {#if lone}<button class="bend-switch" role="switch" aria-checked={showArrows} aria-label="Arrows" data-tip="Which way the paper goes, here and in the pictures you export" onclick={toggleArrows} transition:unfold={{ gap: 14 }}><span class:on={showArrows}>Arrows</span><i class:on={showArrows}></i></button>{/if}
          {#if marked}<button class="bend-switch" role="switch" aria-checked={twoColours} aria-label="Two colours" data-tip="Paints the faces between the creases in the two colours of the paper" onclick={toggleTwo} transition:unfold={{ gap: 14 }}><span class:on={twoColours}>Two colours</span><i class:on={twoColours}></i></button>{/if}
          {#if explains}<button class="bend-switch" role="switch" aria-checked={showWhy} aria-label="Show why" data-tip="The curves that a crease has to touch" onclick={toggleWhy} transition:unfold={{ gap: 14 }}><span class:on={showWhy}>Show why</span><i class:on={showWhy}></i></button>{/if}
        </div>
      {/if}
      </div>
      {/if}
    {:else if prime}
      <Slider min={0} max={PRIMES.length - 1} value={PRIMES.indexOf(prime)} label="p: the prime that the plane counts by" said={String(prime)} begin={() => engine?.begin_action()} put={(to) => setPrime(PRIMES[to])} marks={PRIMES.map((p, at) => ({ at, text: String(p), pick: () => { engine?.begin_action(); setPrime(p); } }))} />
      <p class="bend-note"><MathText text={finiteSays(prime)} /></p>
    {:else if own && engine && isOwn(family)}
      <OwnPlanePanel {engine} {snapshot} {mode} id={family} settings={own} {refresh} say={(words) => (status = words)} />
    {:else if inversive}
      <div class="domain-row" role="radiogroup" aria-label="Kind of flow">
        {#each FLOWS as entry (entry.kind)}
          <button role="radio" aria-checked={flowKind === entry.kind} class:current={flowKind === entry.kind} data-tip={entry.says} onclick={() => setFlowKind(entry.kind)}>{entry.name}</button>
        {/each}
      </div>
      <Slider min={-1} max={1} step={0.005} from={0} value={goals.flow ?? motion?.flow ?? 0} label="Flow: how far the plane is carried from one point towards the other" begin={() => rest('flow')} put={(to) => flowTo(Math.abs(to) < .015 ? 0 : to)} marks={[
        { at: -1, text: '−1', name: 'back', pick: () => flowTo(-1, 420) },
        { at: 0, text: '0', name: 'as drawn', pick: asDrawn },
        { at: 1, text: '+1', name: 'on', pick: () => flowTo(1, 420) },
      ]} />
      {#if chain || gasket || limit}
        <div class="time-row" transition:slide={{ duration: 320 }}>
          <div class="order-row">
            {#if chain}
              <label>{chain.count} circles<Slider min={3} max={36} value={chain.count} label="How many circles are in the chain" begin={beginCount} put={setCount} /></label>
              <label>Start {Math.round(goals.start ?? chain.turn)}°<Slider min={-180} max={180} from={0} value={goals.start ?? chain.turn} label="Where the chain starts" begin={beginCount} put={startAt} /></label>
            {:else if gasket}
              <label>{gasket.depth} deep<Slider min={0} max={9} value={gasket.depth} label="How deep the packing goes" begin={beginCount} put={setCount} /></label>
            {:else if limit}
              <label>{limit.depth} {limit.depth === 1 ? 'step' : 'steps'}<Slider min={0} max={24} value={limit.depth} label="How many steps of mirrors are drawn" begin={beginCount} put={setCount} /></label>
            {/if}
          </div>
        </div>
      {/if}
    {:else if space}
      {#if space === 'torus'}
        <div class="domain-row" transition:slide={{ duration: 260 }}>
          <button class="bend-switch" role="switch" aria-checked={riemann} aria-label="Round torus" data-tip="Flat: K = 0 everywhere. Round: as it stands in space, curved like a ball outside and like a saddle inside" onclick={() => (riemann ? switchPlane('torus') : enterSurface('ring'))}><span class:on={!riemann}>Flat</span><i class:on={riemann}></i><span class:on={riemann}>Round</span></button>
        </div>
      {/if}
      {#if solid}
        <!-- As with paper, what is chosen now and then takes the place of the slider while it is unfolded. -->
        {#if solidOpen}
        <div id="solid-sheet" class="paper-sheet" transition:slide={{ duration: 260 }}>
          <div class="domain-row" role="radiogroup" aria-label="Solid">
            {#each SOLIDS as entry (entry.kind)}
              {#if entry.kind === 'tetrahedron' || entry.kind === 'cuboctahedron'}<i class="row-end"></i>{/if}
              <button role="radio" aria-checked={solid.kind === entry.kind} class:current={solid.kind === entry.kind} onclick={() => enterSolid(entry.kind)}>{entry.name}</button>
            {/each}
          </div>
          {#if solid.size}
            <div class="order-row edges" transition:slide={{ duration: 260 }}>
              {#each EDGES as { goal, name }, i (goal)}
                {@const edge = goals[goal] ?? solid.size[i]}
                <label><span>{name} <b>{edge.toFixed(1)}</b></span><Slider min={BOX_EDGES[0]} max={BOX_EDGES[1]} step={0.1} value={edge} label="{name} of the box" begin={() => begin(goal)} put={(to) => edgeTo(i, to)} /></label>
              {/each}
            </div>
          {/if}
        </div>
        {:else}
        <div transition:slide={{ duration: 260 }}>
          <div class="time-row">
            <div class="time-slider">
              <span class="time-name">Fold <b>{(goals.fold ?? (mode === '3d' ? fold : 0)).toFixed(2)}</b></span>
              <Slider min={0} max={1} step={0.005} value={goals.fold ?? (mode === '3d' ? fold : 0)} label="Fold: from the net (0) to the solid (1), keeping every length" begin={() => rest('fold')} put={foldTo} marks={[
                { at: 0, text: '0', name: 'net', pick: () => foldTo(0, 420) },
                { at: 1, text: '1', name: 'solid', pick: () => foldTo(1, 420) },
              ]} />
            </div>
          </div>
        </div>
        {/if}
      {/if}
      {#if riemann}
        <div transition:slide={{ duration: 260 }}>
          {#if curvedSurface}
            {@const surface = curvedSurface}
            {#if surface.id === 'wheel' && engine}
              {@const named = snapshot && engine.outline_name()}
              <div class="wheel-row" class:low={mode === '3d'} transition:slide={{ duration: 320 }}>
                <!-- In 3D the body itself has the places to take hold of. -->
                {#if mode === '2d'}<div transition:slide={{ duration: 320 }}><Outline {engine} {snapshot} {refresh} settle={settleGrowing} bind:status /></div>{/if}
                <div class="outlines" role="radiogroup" aria-label="Outline">
                  {#each OUTLINES as entry (entry.id)}
                    <button role="radio" aria-checked={named === entry.id} class:current={named === entry.id} onclick={() => turnOutline(entry.id)}>{entry.name}</button>
                  {/each}
                </div>
              </div>
            {/if}
            <Slider min={surface.min} max={surface.max} step={(surface.max - surface.min) / 200} value={surfaceSize} label={surface.of} begin={() => begin('size')} put={easeSize} marks={surface.marks.map(([size, name]) => ({ at: size, text: String(size), name, pick: () => sizeTo(size) }))} />
            {#if surface.id === 'wormhole' && mode === '3d'}
              <div class="time-row" transition:slide={{ duration: 320 }}>
                <div class="time-slider">
                  <span class="time-name">Twist <b>{(goals.twist ?? twist).toFixed(2)}</b></span>
                  <Slider min={0} max={1} step={0.005} value={goals.twist ?? twist} label="Twist: from the catenoid (0) to the helicoid (1), keeping every length" put={twistTo} marks={[
                    { at: 0, text: '0', name: 'catenoid', pick: () => twistTo(0, 420) },
                    { at: 1, text: '1', name: 'helicoid', pick: () => twistTo(1, 420) },
                  ]} />
                </div>
              </div>
            {/if}
          {:else if massHoles.length && strings}
            <Slider min={0} max={SLIDER_PART} step={1 / 720} value={goals.mass ?? massHoles[0].mass} label={oneHole ? 'What is missing round the selected cosmic string' : 'What is missing round each cosmic string'} said={degreesOf(goals.mass ?? massHoles[0].mass)} begin={() => begin('mass')} put={(to) => easeMass(snapPart(to))} marks={[
              { at: 0, text: '0', name: 'flat', pick: () => massTo(0) },
              { at: SLIDER_PART / 2, text: degreesOf(SLIDER_PART / 2), name: oneHole && allHoles.length > 1 ? 'this string' : allHoles.length > 1 ? 'all strings' : 'missing', pick: () => massTo(SLIDER_PART / 2) },
              { at: SLIDER_PART, text: degreesOf(SLIDER_PART), name: 'half a turn', pick: () => massTo(SLIDER_PART) },
            ]} />
          {:else if massHoles.length}
            <Slider min={0} max={SLIDER_MASS} step={0.01} value={goals.mass ?? massHoles[0].mass} label={oneHole ? 'Mass of the selected black hole' : 'Mass of the black holes'} begin={() => begin('mass')} put={(to) => easeMass(snapMass(to))} marks={[
              { at: 0, text: '0', name: 'flat', pick: () => massTo(0) },
              { at: 1, text: '1', name: oneHole && allHoles.length > 1 ? 'this hole' : allHoles.length > 1 ? 'all holes' : 'mass', pick: () => massTo(1) },
              { at: SLIDER_MASS, text: String(SLIDER_MASS), name: 'heavy', pick: () => massTo(SLIDER_MASS) },
            ]} />
          {:else}
            <p class="bend-note">Without a {strings ? 'string' : 'hole'} this is the flat plane. <button class="link" onclick={firstHole}>Put a {strings ? 'cosmic string' : 'black hole'} in it</button></p>
          {/if}
        </div>
      {/if}
    {:else if !proj}
    {@const repeats = bends(family) && family !== 'elliptic'}
    <div class="sliders">
    <div class="k-row">
      <div class="k-slider">
        {#if symmetry && repeats}
          {@const shown = orders ?? [symmetry.p, symmetry.q]}
          <div class="k-face" in:glide={{ y: 0, duration: 320 }} out:glide={{ y: 0, duration: 120 }}>
            <div class="order-row">
              {#each ['p', 'q'] as name, i (name)}
                <label><MathText text={`$${name} = ${shown[i]}$`} /><Slider min={3} max={12} value={shown[i]} label={i ? 'q: how many meet at each corner' : 'p: the sides of the polygons'} put={(to) => void setOrders(i ? shown[0] : to, i ? to : shown[1])} /></label>
              {/each}
            </div>
            <div class="bend-marks">
              <button onclick={() => void setOrders(7, 3)}>{'{7, 3}'} hyperbolic</button>
              <button onclick={() => void setOrders(4, 4)}>{'{4, 4}'} flat</button>
              <button onclick={() => void setOrders(5, 3)}>{'{5, 3}'} ball</button>
            </div>
          </div>
        {:else}
          <div class="k-face" in:glide={{ y: 0, duration: 320 }} out:glide={{ y: 0, duration: 120 }}>
            <Slider min={-1} max={1} step={0.01} from={0} value={bendGoal !== null && !bendNamed ? bendGoal : documentK} label="Curvature K" begin={beginBend} put={(to) => easeBend(snapK(to))} marks={kMarks.map((name, index) => ({ at: index - 1, text: ['−1', '0', '+1'][index], name, pick: () => bendTo(index - 1) }))} />
          </div>
        {/if}
      </div>
      {#if repeats}
        <button class="symmetry-switch" role="switch" aria-checked={!!symmetry || !!orders} aria-label="Symmetry" data-tip="Repeats the figure in a kaleidoscope" onclick={toggleSymmetry} transition:unfold={{ gap: 12 }}><svg viewBox="-12 -12 24 24" aria-hidden="true"><path d="M0 0V-10M0 0 8.7 5M0 0-8.7 5M0-10 8.7-5V5L0 10-8.7 5V-5Z" /></svg><span>Symmetry</span></button>
      {/if}
    </div>
    {#if ofNine(family) && !symmetry}
      <div class="time-row" transition:beside>
        <div class="time-slider">
          <span class="time-name">Time <b>{formatK(Number(documentT.toFixed(2)))}</b></span>
          <Slider min={-1} max={1} step={0.01} from={0} value={timeGoal !== null && !timeNamed ? timeGoal : documentT} label="Time: the kind of angle, from a Lorentz boost (−1) through a Galilean shear (0) to a turn (+1)" begin={beginTime} put={easeTime} marks={[
            { at: -1, text: '−1', name: 'relativistic', pick: () => void timeTo(-1) },
            { at: 0, text: '0', name: 'Newtonian', pick: () => void timeTo(0) },
            { at: 1, text: '+1', name: 'rotation', pick: () => void timeTo(1) },
          ]} />
        </div>
      </div>
    {/if}
    </div>
  {/if}
  </div>
{/if}
