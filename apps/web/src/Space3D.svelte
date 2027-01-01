<script lang="ts">
  import FormulaText from './lib/FormulaText.svelte';
  import { BESIDE_SANS, laidText, paint } from './lib/formula';
  import { arrowColor, toneOfKind, wayColor } from './lib/palette';
  import { blended } from './lib/paper';
  import Slider from './Slider.svelte';
  import { glide } from './lib/motion';
  import { onDestroy, onMount, tick } from 'svelte';
  import { embedded } from './lib/embed';
  import { legibleHex } from './lib/ground';
  import { isManim, onTheme } from './lib/theme';
  import type { SpaceName } from './lib/curveNames';
  import { readCopies } from './lib/spaceCopies';
  import { FADING_SOLIDS, PAPER_SHOWS, Viewer3D, eachCorner, type GlobeHit, type Laid, type SpaceData, type SpaceItem, type TableView, type Vec3 } from './lib/viewer3d';
  import { downloadFile, measured, type PdfFace } from './lib/files';
  import { Stack } from './lib/layers';
  import type { Held } from './lib/keyMoves';
  import { NAME_REACH, PLANE_FIGURE, type PnmEngine } from './lib/types';

  /** The 3D view: canvas, tool palette and view controls. App owns the engine and the 2D/3D switch. */
  export let engine: PnmEngine | null = null;
  export let visible = false;
  /** Whether the view goes back into the flat picture: it is still seen, and no longer built in. */
  export let leaving = false;
  /** Told in each frame while the view passes between the flat picture and space: see `Viewer3D.pass`. */
  export let onpass: ((time: number, share: number) => void) | null = null;
  /**
   * The 3D view of a spherical document. The figure is built with the plane's tools: this view only turns the pointer into
   * what is under it (a point, a curve, the plane position of the spot on the globe) and tells `onglobe`.
   */
  export let globe = false;
  /** Hyperbolic space: the unit ball fills the window. */
  export let ball = false;
  /** Spherical space, the 3-sphere: it closes up on itself, and its far half is beyond the edge of the view. */
  export let closed = false;
  /** The plane of a hyperbolic document shown on a surface, which is then built on like a globe; empty otherwise. */
  export let surface = '';
  /** Whether the plane on it has only a few points. */
  export let finite = false;
  /** How much of the view the panel at the bottom covers, and the tools at the top. */
  export let foot = 0;
  /** How much of it the panel covers at the right, in a low window. */
  export let aside = 0;
  export let head = 0;
  /** Where a point of the construction is on the plane, to keep a drag on a surface near it. */
  export let onspot: (id: number) => { x: number; y: number } | undefined = () => undefined;
  /** Default colours of the document's objects on the globe, by object id. */
  export let tones: ReadonlyMap<number, string> = new Map();
  /** The texts of a document on the globe. They have no place on it, and stand in the corner of the view. */
  export let words: { id: number; text: string; /** What was written, if it has formulas. */ source?: string; color?: string }[] = [];
  export let onglobe: (phase: 'down' | 'move' | 'hover' | 'up' | 'click', hit: GlobeHit) => boolean | void = () => false;
  /** Whether the pointer is told of also while nothing is held. */
  export let trail = false;
  /** The front and the back of a sheet of paper, as `r,g,b`, the same in pictures on white, and the objects drawn dashed on it. */
  export let paper: [string, string] | null = null;
  export let pale: [string, string] = ['', ''];
  export let creases: ReadonlySet<number> = new Set();
  /** How much of the creases is seen, and how much of the edges of the paper where they are not. */
  export let foldsShown = 1;
  export let edgesShown = 0;
  /** How much of an object on the paper is seen. */
  export let shareOf: (id: number) => number = () => 1;
  /** How far the faces between the creases show in two colours. */
  export let two = 0;
  /** How the sheet is seen in the flat picture. */
  export let table: () => TableView = () => ({ x: 0, y: 0, unit: 1 });
  export let filename = 'construction';
  /** Draws over the finished picture, given the time since the last frame and where the pointer is; true while it moves. */
  export let over: (context: CanvasRenderingContext2D, dt: number, pointer: { x: number; y: number } | null) => boolean = () => false;
  export let onstatus: (text: string) => void = () => {};
  export let onchange: () => void = () => {};
  /** Something in space moves: called on every step of a drag. */
  export let onmoving: () => void = () => {};
  /** View switches owned by the shared bars in App. */
  /** Numbers typed next to the dock for the tools that need one (rotation angle, scale factor, sphere radius). */
  export let angle = 90;
  export let factor = 2;
  export let radius = 2;
  /** The half-angle of a cone and the tilt of a plane on one, in degrees: numbers or formulas of the sliders. */
  export let half = '30';
  export let tilt = '40';
  /** The radii of a cylinder or cone (`base`) and of a frustum: numbers or formulas of the sliders. */
  export let base = '2';
  export let top = '1';
  /** A solid of revolution: the graph, its two ends and by how many degrees it is turned. */
  export let turning = { expression: 'sqrt(x)', from: '0', to: '4', degrees: '360' };
  /** Whether there is a cone in the space, whose figure shows the texts of the document. */
  export let cone = false;
  export let perspective = true;
  export let showHidden = false;
  export let technical = true;
  export let workZ = 0;
  export let count = 0;
  export let grid = true;
  /** Manim: whether the grid on the model (the globe, a hyperbolic surface) is drawn. */
  export let mesh = false;
  export let axes = true;
  /** Whether a curved surface is coloured by its curvature. */
  export let tint = true;
  /** Items of the 2D construction, drawn flat on the Oxy plane. */
  export let plane: SpaceItem[] = [];
  /** The free part of the canvas, `[left, right, top, bottom]` in pixels from its edges. */
  export let room: () => number[] = () => [0, 0, 0, 0];
  export let onplanemove: (id: number, x: number, y: number, first: boolean) => void = () => {};
  export let onplanedone: (id: number) => void = () => {};
  /** Solid kinds and what body they make; a transform makes the body of what it carries. */
  const BODIES: Record<string, SpaceItem['body']> = { sphere: 'round', sphere_radius: 'round', dandelin: 'round', cone: 'cone', frustum: 'turned', revolution: 'turned', cube: 'flat', pyramid: 'flat', prism: 'flat', hull: 'flat', regular: 'flat', reflect: 'image', rotate: 'image', translate: 'image', dilate: 'image' };
  export let onzoom: (zoom: number) => void = () => {};

  type Cat = 'point' | 'straight' | 'plane' | 'sphere' | 'cone' | 'solid' | 'any';
  interface Tool { id: string; label: string; title: string; picks: Cat[]; hints: string[]; variable?: boolean; param?: 'angle' | 'factor' | 'radius'; build: (ids: number[], param: number) => object[]; /** For a tool whose objects the engine makes together. */ make?: (ids: number[]) => number; }

  const kind = (type: string, data: object) => ({ type, data });
  const TOOLS: Tool[] = [
    { id: 'select', label: 'Move', title: 'Select and drag points · Shift+drag moves up and down', picks: [], hints: [], build: () => [] },
    { id: 'point', label: 'Point', title: 'Point on the work plane', picks: ['point'], hints: ['Click to place a point on the work plane'], build: () => [] },
    { id: 'segment', label: 'Segment', title: 'Segment', picks: ['point', 'point'], hints: ['Choose the first end', 'choose the second end'], build: ([a, b]) => [kind('segment', { a, b })] },
    { id: 'line', label: 'Line', title: 'Line through two points', picks: ['point', 'point'], hints: ['Choose a point on the line', 'choose a second point'], build: ([a, b]) => [kind('line', { a, b })] },
    { id: 'ray', label: 'Ray', title: 'Ray', picks: ['point', 'point'], hints: ['Choose the start', 'choose a point on the ray'], build: ([a, b]) => [kind('ray', { a, b })] },
    { id: 'midpoint', label: 'Midpoint', title: 'Midpoint', picks: ['point', 'point'], hints: ['Choose the first point', 'choose the second point'], build: ([a, b]) => [kind('midpoint', { a, b })] },
    { id: 'plane', label: 'Plane', title: 'Plane through three points', picks: ['point', 'point', 'point'], hints: ['Choose the first point', 'the second', 'the third'], build: ([a, b, c]) => [kind('plane', { a, b, c })] },
    { id: 'perp_plane', label: 'Perp plane', title: 'Plane through a point, perpendicular to a line direction', picks: ['point', 'point', 'point'], hints: ['Choose the point it passes through', 'choose the start of the direction', 'choose its end'], build: ([through, a, b]) => [kind('perp_plane', { through, a, b })] },
    { id: 'parallel_plane', label: 'Parallel plane', title: 'Plane through a point, parallel to a plane', picks: ['point', 'plane'], hints: ['Choose the point', 'choose the plane'], build: ([through, plane]) => [kind('parallel_plane', { through, plane })] },
    { id: 'perp_line', label: 'Perp line', title: 'Line through a point, perpendicular to a plane', picks: ['point', 'plane'], hints: ['Choose the point', 'choose the plane'], build: ([through, plane]) => [kind('perp_line', { through, plane })] },
    { id: 'parallel_line', label: 'Parallel line', title: 'Line through a point, parallel to a line', picks: ['point', 'straight'], hints: ['Choose the point', 'choose the line'], build: ([through, line]) => (ball ? [0, 1].map((index) => kind('limiting_line', { through, line, index })) : [kind('parallel_line', { through, line })]) },
    { id: 'sphere', label: 'Sphere', title: 'Sphere from centre and a point on it', picks: ['point', 'point'], hints: ['Choose the centre', 'choose a point on the sphere'], build: ([center, through]) => [kind('sphere', { center, through })] },
    { id: 'circle', label: 'Circle', title: 'Circle through three points', picks: ['point', 'point', 'point'], hints: ['Choose the first point', 'the second', 'the third'], build: ([a, b, c]) => [kind('circle', { a, b, c })] },
    { id: 'polygon', label: 'Polygon', title: 'Polygon: click vertices, then Enter or the first vertex', picks: ['point'], variable: true, hints: ['Choose the vertices, then press Enter'], build: (ids) => [kind('polygon', { vertices: ids })] },
    { id: 'pyramid', label: 'Pyramid', title: 'Pyramid: the corners of its base, then its apex', picks: ['point'], variable: true, hints: ['Choose the corners of the base, then the first one again'], build: (ids) => [kind('pyramid', { base: ids.slice(0, -1), apex: ids[ids.length - 1] })] },
    { id: 'prism', label: 'Prism', title: 'Prism: the corners of its base, then where the first one goes', picks: ['point'], variable: true, hints: ['Choose the corners of the base, then the first one again'], build: (ids) => [kind('prism', { base: ids.slice(0, -1), top: ids[ids.length - 1] })] },
    { id: 'cube', label: 'Cube', title: 'Cube on an edge, standing on the side of the third point', picks: ['point', 'point', 'point'], hints: ['Choose one end of an edge', 'choose the other end', 'choose a point on the side where the base lies'], build: ([a, b, c]) => [kind('cube', { a, b, c })] },
    ...(['tetrahedron', 'octahedron', 'dodecahedron', 'icosahedron', 'cuboctahedron', 'truncated_octahedron'] as const).map((shape): Tool => ({ id: shape, label: `${shape[0].toUpperCase()}${shape.slice(1).replace('_', ' ')}`, title: 'Solid with all its edges alike, on one of them, standing on the side of the third point', picks: ['point', 'point', 'point'], hints: ['Choose one end of an edge', 'choose the other end', 'choose a point on the side where the base lies'], build: ([a, b, c]) => [kind('regular', { shape, a, b, c })] })),
    { id: 'hull', label: 'Polyhedron', title: 'The solid that four or more points span', picks: ['point'], variable: true, hints: ['Choose four points or more, not all in one plane, then press Enter'], build: (points) => [kind('hull', { points })] },
    { id: 'vector', label: 'Vector', title: 'Arrow from one point to another', picks: ['point', 'point'], hints: ['Choose the start', 'choose the end (the arrow points there)'], build: ([a, b]) => [kind('vector', { a, b })] },
    { id: 'tangent_plane', label: 'Tangent plane', title: 'Plane touching a sphere at a point on it', picks: ['sphere', 'point'], hints: ['Choose the sphere', 'choose the point of contact (a point on the sphere)'], build: ([sphere, point]) => [kind('tangent_plane', { sphere, point })] },
    { id: 'tangent_line', label: 'Tangent line', title: 'Lines from a point touching a sphere', picks: ['point', 'sphere', 'point'], hints: ['Choose the point the line starts from', 'choose the sphere', 'choose a point fixing the plane of the tangent'], build: ([from, sphere, toward]) => [0, 1].map((index) => kind('tangent_line', { sphere, from, toward, index })) },
    { id: 'arc', label: 'Arc', title: 'Arc about a centre', picks: ['point', 'point', 'point'], hints: ['Choose the centre', 'choose the start of the arc', 'choose a point towards its end'], build: ([center, start, end]) => [kind('arc', { center, start, end })] },
    { id: 'sector', label: 'Sector', title: 'Sector about a centre', picks: ['point', 'point', 'point'], hints: ['Choose the centre', 'choose the start of the arc', 'choose a point towards its end'], build: ([center, start, end]) => [kind('sector', { center, start, end })] },
    { id: 'semicircle', label: 'Semicircle', title: 'Half circle on a diameter', picks: ['point', 'point', 'point'], hints: ['Choose one end of the diameter', 'choose the other end', 'choose a point on the side it bulges to'], build: ([a, b, toward]) => [kind('semicircle', { a, b, toward })] },
    { id: 'bisector_plane', label: 'Bisector plane', title: 'Plane through the middle of a segment, perpendicular to it', picks: ['point', 'point'], hints: ['Choose one end of the segment', 'choose the other end'], build: ([a, b]) => [kind('bisector_plane', { a, b })] },
    { id: 'angle_bisector', label: 'Angle bisector', title: 'Line splitting an angle', picks: ['point', 'point', 'point'], hints: ['Choose a point on the first side', 'choose the vertex', 'choose a point on the second side'], build: ([a, vertex, b]) => [kind('angle_bisector', { a, vertex, b })] },
    { id: 'reflect', label: 'Reflect', title: 'Mirror image of a point in a plane', picks: ['point', 'plane'], hints: ['Choose the point to reflect', 'choose the mirror plane'], build: ([point, plane]) => [kind('reflect', { point, plane })] },
    { id: 'rotate', label: 'Rotate', title: 'Turn a point about a line', picks: ['point', 'straight'], param: 'angle', hints: ['Choose the point to rotate', 'choose the axis (a line, segment or ray)'], build: ([point, axis], degrees) => [kind('rotate', { point, axis, degrees })] },
    { id: 'translate', label: 'Translate', title: 'Move a point by the vector between two points', picks: ['point', 'point', 'point'], hints: ['Choose the point to move', 'choose the start of the vector', 'choose the end of the vector'], build: ([point, from, to]) => [kind('translate', { point, from, to })] },
    { id: 'dilate', label: 'Dilate', title: 'Scale a point about a centre', picks: ['point', 'point'], param: 'factor', hints: ['Choose the point to scale', 'choose the centre'], build: ([point, center], factor) => [kind('dilate', { point, center, factor })] },
    { id: 'sphere_radius', label: 'Sphere with radius', title: 'Sphere from its centre and a radius', picks: ['point'], param: 'radius', hints: ['Choose the centre'], build: ([center], radius) => [kind('sphere_radius', { center, radius })] },
    { id: 'cone', label: 'Cone', title: 'Cone of two nappes from its apex, a point on its axis and the angle between them and a generator', picks: ['point', 'point'], hints: ['Choose the apex', 'choose a point on the axis (each nappe is drawn as far)'], build: ([apex, toward]) => [kind('cone', { apex, toward, degrees: 0, by: String(half) })] },
    { id: 'tilted_plane', label: 'Tilted plane', title: 'Plane through a point, tilted from standing across the axis of a cone', picks: ['cone', 'point'], hints: ['Choose the cone', 'choose the point the plane goes through'], build: ([cone, through]) => [kind('tilted_plane', { cone, through, degrees: 0, by: String(tilt) })] },
    { id: 'dandelin', label: 'Dandelin spheres', title: 'Spheres that touch a cone along a circle and a plane at a focus of the section', picks: ['cone', 'plane'], hints: ['Choose the cone', 'choose the plane that cuts it'], build: () => [], make: ([cone, plane]) => engine!.add_dandelin(plane, cone) },
    ...([['cylinder', 'Cylinder', 'Cylinder on the segment between the centres of its bases', () => [base, base]], ['solid_cone', 'Cone', 'Cone with a base, from the centre of that and its apex', () => [base, '0']], ['frustum', 'Frustum', 'Frustum of a cone, from the centres of its two bases', () => [base, top]]] as [string, string, string, () => string[]][]).map(([id, label, title, radii]): Tool => ({ id, label, title, picks: ['point', 'point'], hints: ['Choose the centre of the base', id === 'solid_cone' ? 'choose the apex' : 'choose the centre of the other base'], build: ([base, top]) => { const [by, top_by] = radii(); return [kind('frustum', { base, top, radius: 0, by, top_radius: 0, top_by })]; } })),
    { id: 'revolution', label: 'Solid of revolution', title: 'What a graph makes as it turns about Ox', picks: [], hints: ['Write a function and its two ends, then press Turn'], build: () => [] },
    { id: 'measure_distance', label: 'Distance', title: 'Distance between two points', picks: ['point', 'point'], hints: ['Choose the first point', 'choose the second point'], build: (targets) => [kind('measure', { quantity: 'distance', targets })] },
    { id: 'measure_angle', label: 'Angle', title: 'Angle between three points, at the middle one', picks: ['point', 'point', 'point'], hints: ['Choose a point on the first side', 'choose the vertex', 'choose a point on the second side'], build: (targets) => [kind('measure', { quantity: 'angle', targets })] },
    ...(['length', 'perimeter', 'area', 'volume', 'radius'] as const).map((quantity): Tool => ({ id: `measure_${quantity}`, label: quantity[0].toUpperCase() + quantity.slice(1), title: `Measure the ${quantity} of a segment, circle, polygon or solid`, picks: ['any'], hints: [`Choose what to measure the ${quantity} of`], build: (targets) => [kind('measure', { quantity, targets })] })),
    { id: 'intersect', label: 'Intersect', title: 'Intersection of two objects', picks: [], hints: ['Choose the first object', 'choose the second object'], build: () => [] },
  ];

  const CATEGORY: Record<string, Cat | 'shape' | 'circle' | 'section'> = {
    point: 'point', midpoint: 'point', line_plane: 'point', line_sphere: 'point',
    segment: 'straight', line: 'straight', ray: 'straight', parallel_line: 'straight', limiting_line: 'straight', perp_line: 'straight', plane_plane: 'straight',
    plane: 'plane', perp_plane: 'plane', parallel_plane: 'plane', bisector_plane: 'plane', tangent_plane: 'plane', vector: 'straight',
    angle_bisector: 'straight', reflect: 'point', rotate: 'point', translate: 'point', dilate: 'point',
    sphere: 'sphere', sphere_radius: 'sphere', circle: 'circle', plane_sphere: 'circle',
    polygon: 'shape', pyramid: 'shape', prism: 'shape', cube: 'shape', hull: 'shape', regular: 'shape', arc: 'shape', sector: 'shape', semicircle: 'shape',
    point_on: 'point', tangent_line: 'straight',
    cone: 'cone', tilted_plane: 'plane', dandelin: 'sphere', cone_touch: 'circle', plane_cone: 'section', plane_touch: 'point', line_circle: 'point', frustum: 'solid', revolution: 'solid',
  };

  /** A right click: `ids` are the objects it is about (none for empty space); `figure` says they are
   *  objects of the plane's figure (on a globe or a surface) rather than objects of space. */
  /** The keyboard comes to the 3D view, and leaves it. */
  export let onfocus: (event: FocusEvent) => void = () => {};
  export let onblur: (event: FocusEvent) => void = () => {};
  export let onmenu: (x: number, y: number, ids: number[], figure: boolean) => void = () => {};

  let canvas: HTMLCanvasElement;
  /** What holds the canvas and the layers under it. */
  let figure: HTMLDivElement;
  let viewer: Viewer3D | null = null;
  let kinds = new Map<number, string>();
  let free = new Set<number>();
  let held = new Set<number>(); // points that slide on an object
  let hiddenIds = new Set<number>();
  let tool = 'select';
  let picked: number[] = [];
  let selected: number | null = null;
  /** Every object, after Ctrl+A. A click on one object or Esc drops it. */
  let marked: number[] = [];
  let canUndo = false;
  let canRedo = false;
  let first = true;
  let message = '';

  $: current = TOOLS.find((t) => t.id === tool)!;
  $: selectedHidden = selected !== null && hiddenIds.has(selected);
  $: viewer?.set({ pickFaces: tool === 'intersect' || current.picks[picked.length] === 'cone' });

  onMount(() => {
    viewer = new Viewer3D(canvas);
    viewer.handler = { down: onDown, move: onMove, up: onUp };
    viewer.onview = (z) => onzoom(z);
    viewer.over = (context, dt) => over(context, dt, pointer);
    viewer.roundEdges = (x, y, z) => engine?.space_edges(x, y, z) ?? [];
    viewer.placeNames = (width, height, lines) => {
      const [left, right, top, bottom] = room();
      return engine?.names_beside(new Float64Array([left, bottom, width - right, height - top]), lines) ?? [];
    };
    const key = (e: KeyboardEvent) => { if (visible && !globe && !embedded) onKey(e); };
    window.addEventListener('keydown', key);
    let start: { x: number; y: number; t: number } | null = null;
    const pdown = (e: PointerEvent) => {
      if (e.button === 2) { rightAt = { x: e.clientX, y: e.clientY }; return; }
      start = { x: e.clientX, y: e.clientY, t: performance.now() }; globeSpent = false; if (!globe && marked.length) mark([]);
    };
    const pup = (e: PointerEvent) => {
      if (!start || e.button !== 0) return;
      const moved = Math.hypot(e.clientX - start.x, e.clientY - start.y);
      start = null;
      if (globe) {
        if (moved < 5 && !globeSpent) { const r = canvas.getBoundingClientRect(); onglobe('click', globeProbe(e.clientX - r.left, e.clientY - r.top, true)); }
        return;
      }
      if (moved < 5) { const r = canvas.getBoundingClientRect(); onClick(e.clientX - r.left, e.clientY - r.top); }
    };
    canvas.addEventListener('pointerdown', pdown);
    canvas.addEventListener('pointerup', pup);
    sync(false);
    // Default colours belong to the look: read again (once the page has its new tones) when it changes.
    const stopTheme = onTheme(() => void tick().then(() => sync(false)));
    return () => { stopTheme(); window.removeEventListener('keydown', key); canvas.removeEventListener('pointerdown', pdown); canvas.removeEventListener('pointerup', pup); };
  });
  onDestroy(() => viewer?.dispose());

  /** Re-reads the objects from the engine. `animate` false shows a freshly opened document at once. */
  type SolidInfo = { id: number; kind: { type: string; data?: unknown }; hidden?: boolean; /** How far it is opened to its net. */ unfold?: number; label?: string; name_shown?: boolean; name_offset?: [number, number] };
  let solidsCache: SolidInfo[] | null = null;
  /** The skin of the ball's sphere, which never changes: read once and kept. */
  let ballSkin: SpaceItem[] | null = null;
  /** The plane on its quadric whose grid the viewer has. */
  let netOf = '';
  /** What the engine shows in 3D, with the points it gives as numbers put back in place. */
  function readSpace(from: PnmEngine): SpaceData {
    const items: SpaceItem[] = [];
    const list = (JSON.parse(from.space_json()) as SpaceData).items, numbers = from.space_lines();
    let i = 0;
    for (const item of list) {
      const { kind } = item;
      if (kind.type !== 'polyline' && kind.type !== 'polygon') { items.push(item); continue; }
      const from = i;
      while (numbers[i] > 0) i += 1 + 3 * numbers[i];
      const faces = numbers.subarray(from, i++);
      const all = () => {
        const runs: Vec3[][] = [];
        eachCorner(faces, (x, y, z) => runs[runs.length - 1].push({ x, y, z }), () => runs.push([]));
        return runs;
      };
      if (kind.type === 'polygon') items.push(...(closed ? [{ ...item, kind: { type: 'faces' as const, data: { faces } } }] : all().map((ring) => ({ ...item, kind: { type: 'polygon' as const, data: { ring } } }))));
      else {
        // The finer layers of a grid are thousands of points, and are seldom looked at.
        let runs = item.detail ? null : all();
        items.push({ ...item, kind: { type: 'polyline', data: { get runs() { return runs ??= all(); } } } });
      }
    }
    return { items };
  }

  /**
   * `moving` is for a point being dragged: what each object is made of cannot change then, so the definitions are
   * not read and parsed again on every pointer move (only the geometry is). `still` keeps the size of the scene.
   */
  export function sync(animate = true, moving = false, still = false): void {
    if (!engine || !viewer) return;
    const shaded = isManim();
    engine.set_skin(shaded && !(ball && ballSkin));
    // The grid of a quadric or a curved surface depends on the plane alone, so it is not made again while a point is dragged.
    const signature = `${engine.surface_reach()}|${engine.signature()}|${engine.surface_state()}`;
    if (signature !== netOf) { netOf = signature; engine.fit_surface(); viewer.setNet(engine.surface_grid(), engine.surface_reach()); viewer.setSheet(engine.surface_mesh()); }
    // The grid of a quadric goes with it out of the flat picture and back.
    else if (still && surface === 'sheet') viewer.setNet(engine.surface_grid(), engine.surface_reach());
    // Twisted open, the wormhole becomes a staircase that needs more room.
    const twisted = engine.surface_state()[2];
    if (twisted !== undefined) viewer.set({ minExtent: roomFor(surface) + 1.6 * twisted });
    const data = readSpace(engine);
    if (ball && shaded) {
      if (ballSkin) data.items.push(...ballSkin);
      else ballSkin = data.items.filter((item) => item.label === 'skin');
    }
    data.copies = readCopies(engine.space_copies());
    // The figure of the plane comes with the closed space, and its objects have ids of their own among those of space.
    if (closed) for (const item of data.items) {
      if (item.id === undefined || item.id < PLANE_FIGURE) continue;
      const id = item.id - PLANE_FIGURE;
      if (item.kind.type !== 'label') item.color ??= tones.get(id);
      item.id = -(id + 1);
    }
    const reuse = moving && solidsCache !== null;
    const solids = reuse ? solidsCache! : (JSON.parse(engine.solids_json()) as SolidInfo[]);
    solidsCache = solids;
    const typeOf = new Map(solids.map((s) => [s.id, s.kind.type]));
    if (!reuse) {
      refs = new Map(solids.map((s) => [s.id, new Set(Object.values((s.kind.data ?? {}) as Record<string, unknown>).flat().filter((v): v is number => typeof v === 'number'))]));
      // A plane tilted on a cone moves with the points of the cone.
      for (const s of solids) if (s.kind.type === 'tilted_plane') refs.get((s.kind.data as { cone: number }).cone)?.forEach((id) => refs.get(s.id)!.add(id));
      cone = solids.some((s) => s.kind.type === 'cone');
      rounded = solids.some((s) => CATEGORY[s.kind.type] === 'solid');
    }
    // In curved space planes are curved, and a dragged point is not drawn to them.
    planes = ball || closed ? [] : data.items.flatMap((item) => {
      if (item.id === undefined || item.id < 0 || item.kind.type !== 'polygon') return [];
      const t = typeOf.get(item.id) ?? '';
      if (!/plane/.test(t) || t === 'plane_sphere' || t === 'plane_plane') return [];
      const [a, b, c] = item.kind.data.ring;
      if (!a || !b || !c) return [];
      const u = { x: b.x - a.x, y: b.y - a.y, z: b.z - a.z }, v = { x: c.x - a.x, y: c.y - a.y, z: c.z - a.z };
      const n = { x: u.y * v.z - u.z * v.y, y: u.z * v.x - u.x * v.z, z: u.x * v.y - u.y * v.x };
      const len = Math.hypot(n.x, n.y, n.z);
      return len > 1e-9 ? [{ id: item.id, n: { x: n.x / len, y: n.y / len, z: n.z / len }, c: a }] : [];
    });
    if (!reuse) {
      kinds = typeOf;
      free = new Set(solids.filter((s) => s.kind.type === 'point').map((s) => s.id));
      held = new Set(solids.filter((s) => s.kind.type === 'point_on').map((s) => s.id));
      hiddenIds = new Set(solids.filter((s) => s.hidden).map((s) => s.id));
      if (selected !== null && selected > 0 && !kinds.has(selected)) selected = null;
    }
    // The parts of a line that are folded are told by their dashes and their colour.
    if (paper) for (const item of data.items) {
      const way = item.label === 'mountain' ? 1 : item.label === 'valley' ? 2 : 0;
      if (way) Object.assign(item, { color: item.color ?? wayColor(way), dashed: true, dashes: way === 1 ? [8, 4, .1, 4] : [6.5, 4.5], size: 1.35 });
    }
    // Items without a colour of their own take the colour of their kind: on the globe the items are the document's objects.
    for (const item of data.items) {
      if (item.color || item.id === undefined) continue;
      // The size of an angle on the globe is written in the ink of the names, as on the plane.
      if (globe && !surface && item.kind.type === 'label') continue;
      // The objects of the space fading into or out of a surface come with ids set apart.
      item.color = item.id >= FADING_SOLIDS ? toneOfKind(typeOf.get(item.id - FADING_SOLIDS) ?? '') ?? tones.get(item.id - FADING_SOLIDS) : globe ? tones.get(item.id) : toneOfKind(typeOf.get(item.id) ?? '');
    }
    if (paper) for (const item of data.items) {
      if (item.label === 'paper' || item.label === 'paper other') { const other = item.label === 'paper' ? 0 : 1, faces = (of: [string, string]): [string, string] => [blended(of[0], of[other], two), blended(of[1], of[other], two)]; item.paper = faces(paper); item.pale = faces(pale); item.shows = PAPER_SHOWS * foldsShown; }
      if (item.id !== undefined && creases.has(item.id)) item.dashed = true;
      const share = item.id === undefined ? 1 : shareOf(item.id);
      if (share < 1) item.share = share;
      if (item.label === 'fold arrow') Object.assign(item, { label: undefined, color: arrowColor(), share: item.opacity, size: 1.35 });
      if (item.label === 'edge') { item.label = undefined; item.opacity = .5; item.size = .8; item.share = edgesShown; }
    }
    // Which items are bodies, for the plain grey solids of the Manim stage. On the globe every item is a figure.
    for (const item of data.items) {
      if (item.id === undefined || (globe && item.id < FADING_SOLIDS)) continue;
      const type = typeOf.get(item.id >= FADING_SOLIDS ? item.id - FADING_SOLIDS : item.id) ?? '';
      item.body = item.id >= FADING_SOLIDS || ball || closed ? (BODIES[type] === 'flat' ? 'hull' : BODIES[type]) : BODIES[type];
    }
    data.items.push(...plane);
    // The shades of a surface's skin are those of a grey body, on any ground.
    for (const item of data.items) if (item.color && item.label !== 'skin') item.color = legibleHex(item.color);
    // What has no name of its own is a shape of an imported file, or the ball's sphere.
    count = new Set(data.items.flatMap((item) => (item.id === undefined || item.id >= FADING_SOLIDS ? [] : item.id))).size + (ball || closed ? 0 : data.items.filter((item) => item.id === undefined).length);
    const fade = engine.surface_fade();
    viewer.set({ horizon: fade.length === 2 ? { from: fade[0], to: fade[1] } : null });
    viewer.setData(data, animate && !first, still && !first);
    // The objects of the plane have ids of their own in the scene, unless it is their surface that is shown.
    const names = JSON.parse(engine.space_names()) as SpaceName[], idOf = (id: number) => (globe ? id : -(id + 1));
    viewer.setNames(names.filter((name) => (name.plane || !globe) && (!paper || shareOf(name.id) > 0)).map((name) => (name.plane ? { ...name, id: idOf(name.id), inside: name.inside === null ? null : idOf(name.inside) } : name)));
    viewer.setSelected(selected);
    if (rounded || lacking) tellLacking();
    first = false;
    canUndo = engine.can_undo_solid();
    canRedo = engine.can_redo_solid();
    viewer.kick();
  }

  /** Whether there is a cylinder, cone, frustum or solid of revolution, and what was said last of those that are not there. */
  let rounded = false;
  let lacking = '';
  function tellLacking(): void {
    const missing = JSON.parse(engine!.missing_round_solids()) as [number, string][];
    const told = missing.map(([id, why]) => `${titleOf(id)} is not drawn: ${why}`).join(' · ');
    if (told === lacking) return;
    lacking = told;
    say(told || (current.hints[0] ?? ''));
  }

  /** Shows what the sliders have changed. A figure with a cone or round solids keeps its size meanwhile, and what comes and goes on it fades. */
  export function slid(): void { const still = cone || rounded; sync(still, still, still); }

  export function fitted(): number { return viewer?.fitted ?? 3; }
  /** The least scene size fitted round a surface: the pseudosphere flares out below and needs more room, and so does the ring. */
  const roomFor = (name: string) => (name === 'pseudosphere' ? 1.75 : name === 'ring' ? 1.9 : name === 'wormhole' ? 3.4 : name === 'wheel' ? 2.7 : name === 'net' ? 1 : 1.3);
  /** The scene size the view would settle on for what the engine shows now, on the surface named. */
  export function fitFor(name: string): number {
    if (!viewer) return 3;
    viewer.set({ held: null, minExtent: roomFor(name) });
    sync(false);
    return viewer.fitted;
  }
  /** What was shown fades out over what is shown next. */
  export const layer = (): HTMLElement => figure;
  export function crossfade(): void {
    const was = figure.cloneNode() as HTMLElement, copy = canvas.cloneNode() as HTMLCanvasElement, context = copy.getContext('2d');
    for (const layer of Stack.of(canvas).picture()) context?.drawImage(layer, 0, 0);
    copy.style.pointerEvents = 'none';
    was.setAttribute('aria-hidden', 'true');
    was.append(copy);
    figure.after(was);
    const timing = { duration: 420, easing: 'ease' };
    was.animate([{ opacity: 1 }, { opacity: 0 }], timing).onfinish = () => was.remove();
    figure.animate([{ opacity: 0 }, { opacity: 1 }], timing);
    viewer?.spreadNet();
  }
  export function holdFit(size: number | null): void { viewer?.set({ held: size }); }

  export function reloaded(): void { engine?.fit_surface(); first = true; selected = null; mark([]); picked = []; sync(false); }

  function mark(ids: number[]): void { marked = ids; viewer?.setMarked(ids); }

  /** Selects every object of the space that is shown. */
  export function selectAll(): void {
    const ids = [...kinds.keys()].filter((id) => !hiddenIds.has(id));
    if (!ids.length) return;
    selected = null;
    viewer?.setSelected(null);
    mark(ids);
    say(`Selected ${ids.length} object${ids.length === 1 ? '' : 's'}`);
  }
  export function undo(): void { if (engine?.undo_solid()) { picked = []; changed('Undo completed'); } }
  export function redo(): void { if (engine?.redo_solid()) { picked = []; changed('Redo completed'); } }

  function say(text: string): void { message = text; onstatus(text); }
  /** Shows what the app says in the hint of this view, where the app builds: on a globe or a surface. */
  export function announce(text: string): void { message = text; }
  function changed(text?: string): void { sync(); onchange(); if (text) say(text); }
  function fail(error: unknown): void { say(error instanceof Error ? error.message : String(error)); }

  /** The shared dock's tool ids and what they do in space. */
  const FROM_DOCK: Record<string, string> = {
    select: 'select', point: 'point', midpoint: 'midpoint', intersection: 'intersect', line: 'line', segment: 'segment', ray: 'ray',
    perpendicular: 'perp_line', parallel: 'parallel_line', circle: 'sphere', circle_three: 'circle', polygon: 'polygon',
    plane: 'plane', perp_plane: 'perp_plane', parallel_plane: 'parallel_plane', cube: 'cube', pyramid: 'pyramid', prism: 'prism', hull: 'hull',
    tetrahedron: 'tetrahedron', octahedron: 'octahedron', dodecahedron: 'dodecahedron', icosahedron: 'icosahedron', cuboctahedron: 'cuboctahedron', truncated_octahedron: 'truncated_octahedron',
    vector: 'vector', tangent: 'tangent_plane', tangent_line: 'tangent_line', cone: 'cone', tilted_plane: 'tilted_plane', dandelin: 'dandelin', cylinder: 'cylinder', solid_cone: 'solid_cone', frustum: 'frustum', revolution: 'revolution', arc: 'arc', sector: 'sector', semicircle: 'semicircle', perpendicular_bisector: 'bisector_plane', angle_bisector: 'angle_bisector', reflect: 'reflect', rotate: 'rotate', translate: 'translate', dilate: 'dilate', circle_radius: 'sphere_radius',
    measure_distance: 'measure_distance', angle: 'measure_angle', measure_length: 'measure_length', measure_perimeter: 'measure_perimeter', measure_area: 'measure_area', measure_volume: 'measure_volume', measure_radius: 'measure_radius',
  };

  /** Called by the dock; returns the prompt to show. */
  export function useTool(dockId: string): string {
    const mapped = FROM_DOCK[dockId];
    if (!mapped) { selectTool('select'); return dockId === 'function' ? 'Function graphs are 2D: switch back to 2D to plot one' : 'This tool is not available in 3D yet'; }
    selectTool(mapped);
    return message;
  }

  function selectTool(id: string): void {
    disarm();
    tool = id;
    picked = [];
    const t = TOOLS.find((x) => x.id === id)!;
    say(globe ? 'The globe · drag to orbit · scroll to zoom · build and move points in the 2D view' : t.hints[0] ?? 'Drag points to move them · drag empty space to orbit · scroll to zoom');
  }

  function categoryOf(id: number): string | undefined { return CATEGORY[kinds.get(id) ?? '']; }

  function hit(x: number, y: number): number | null { return viewer?.pick(x, y) ?? null; }

  /** Takes the point under the cursor, or creates one on the work plane there. */
  function pointAt(x: number, y: number): number | null {
    const id = hit(x, y);
    if (id !== null && categoryOf(id) === 'point') return id;
    if (id !== null) return null;
    const world = viewer?.unproject(x, y, workZ);
    if (!world || !engine) return null;
    return engine.add_solid_point(round(world.x), round(world.y), workZ);
  }

  const paramOf = (t: Tool) => (t.param === 'angle' ? angle : t.param === 'factor' ? factor : t.param === 'radius' ? radius : 0);
  /** The ball, and the near half of the closed space, is one unit wide to each side: points are placed ten times finer there. */
  const round = (v: number) => (ball || closed ? Math.round(v * 1000) / 1000 : Math.round(v * 100) / 100);

  function onClick(x: number, y: number): void {
    if (!engine || !viewer || tool === 'select') return;
    try {
      if (tool === 'point') {
        // On a line, plane, sphere or circle the new point is held on it.
        const under = hit(x, y);
        const holds = under !== null && under > 0 && ['straight', 'plane', 'sphere', 'circle', 'section', 'solid'].includes(categoryOf(under) ?? '');
        const ray = holds ? viewer.ray(x, y) : null;
        const id = ray ? engine.add_solid_point_on(under!, ray.eye.x, ray.eye.y, ray.eye.z, ray.look.x, ray.look.y, ray.look.z) : pointAt(x, y);
        if (id !== null) { changed(`Created P${id}`); selected = id; viewer.setSelected(id); }
        return;
      }
      if (tool === 'intersect') { intersectClick(x, y); return; }
      const t = current;
      if (!t.picks.length) { say(t.hints[0]); return; }
      if (t.variable) { variableClick(t, x, y); return; }
      const want = t.picks[picked.length];
      let id: number | null;
      if (want === 'point') id = pointAt(x, y);
      else { id = hit(x, y); if (id !== null && want !== 'any' && categoryOf(id) !== want) id = null; }
      if (id !== null && want === 'any' && kinds.get(id) === 'measure') id = null;
      if (id === null) { say(want === 'any' ? 'Choose a segment, circle, polygon, sphere or solid' : `Choose ${want === 'straight' ? 'a line, segment or ray' : `a ${want}`}`); return; }
      picked = [...picked, id];
      viewer.setSelected(id);
      if (picked.length < t.picks.length) { sync(); say(t.hints[picked.length]); return; }
      const made = t.make ? [t.make(picked)] : t.build(picked, paramOf(t)).map((k) => engine!.add_solid(JSON.stringify(k)));
      picked = [];
      selected = made[made.length - 1];
      changed(t.make ? `Created ${t.label}` : `Created ${t.label.toLowerCase()} #${selected}`);
    } catch (error) {
      picked = [];
      sync();
      fail(error);
    }
  }

  /** Makes the solid of revolution that the boxes describe. */
  export function revolve(): void {
    if (!engine) return;
    const { expression, from, to, degrees } = turning;
    try {
      selected = engine.add_solid(JSON.stringify(kind('revolution', { expression, from: 0, from_by: from, to: 0, to_by: to, degrees: 0, by: degrees })));
      changed(`Created ${titleOf(selected).toLowerCase()}`);
    } catch (error) { fail(error); }
  }

  function variableClick(t: Tool, x: number, y: number): void {
    disarm();
    // A click beside every point, on the plane of the base, is no apex: it is raised over the base.
    if (waitingForTop && hit(x, y) === null && picked.every((id) => Math.abs((pointPosition(id)?.z ?? Infinity) - workZ) < 1e-6)) { finishVariable(); return; }
    const id = pointAt(x, y);
    if (id === null) return;
    if (picked.length >= 3 && id === picked[0] && t.id !== 'hull') { finishVariable(); return; }
    if (picked.includes(id)) return;
    picked = [...picked, id];
    viewer?.setSelected(id);
    sync();
    say(picked.length < least ? `${picked.length} chosen` : `${picked.length} chosen · press Enter${t.id === 'hull' ? '' : ' or choose the first one again'} to finish`);
    // The apex or top of a pyramid or prism is the point after the base.
    if (waitingForTop) finishVariable(true);
  }

  let waitingForTop = false;
  /** How many points the shape in hand needs at least. */
  $: least = tool === 'hull' ? 4 : 3;

  /** `topped` says that the last point is the top of a pyramid or prism; without one it is raised over the base. */
  function finishVariable(topped = false): void {
    if (!engine) return;
    const t = current;
    const needTop = t.id === 'pyramid' || t.id === 'prism';
    try {
      if (picked.length < least) { say(`This needs at least ${least === 4 ? 'four' : 'three'} points`); return; }
      if (needTop && !waitingForTop) {
        waitingForTop = true;
        say(t.id === 'pyramid' ? 'Now choose its apex, or click beside it to raise one' : 'Now choose where the first corner goes, or click beside it to raise it');
        return;
      }
      if (needTop && !topped) {
        const [top, solid] = engine.raise_solid(Uint32Array.from(picked), t.id === 'prism');
        selected = top;
        zArmed = top;
        changed(`Created ${t.label.toLowerCase()} #${solid} · drag ${t.id === 'pyramid' ? 'its apex' : 'the corner of its top'} up or down`);
        const at = pointPosition(top);
        if (at) viewer?.setGuide({ kind: 'axis', at });
        picked = [];
        waitingForTop = false;
        return;
      }
      const made = t.build(picked, paramOf(t)).map((k) => engine!.add_solid(JSON.stringify(k)));
      selected = made[made.length - 1];
      changed(`Created ${t.label.toLowerCase()} #${selected}`);
    } catch (error) { fail(error); sync(); }
    picked = [];
    waitingForTop = false;
  }

  function intersectClick(x: number, y: number): void {
    if (!engine) return;
    const id = hit(x, y);
    if (id === null) { say('Choose an object to intersect'); return; }
    picked = [...picked, id];
    viewer?.setSelected(id);
    if (picked.length < 2) { say(TOOLS.find((t) => t.id === 'intersect')!.hints[1]); sync(); return; }
    const [a, b] = picked;
    picked = [];
    const ca = categoryOf(a), cb = categoryOf(b);
    const pair = (p: string, q: string) => (ca === p && cb === q) || (ca === q && cb === p);
    const [first, second] = ca === 'straight' || (ca === 'plane' && (cb === 'sphere' || cb === 'cone')) ? [a, b] : [b, a];
    let made: object[] = [];
    if (pair('straight', 'plane')) made = [kind('line_plane', { line: first, plane: second })];
    else if (pair('plane', 'plane')) made = [kind('plane_plane', { a, b })];
    else if (pair('straight', 'sphere')) made = [kind('line_sphere', { line: first, sphere: second, index: 0 }), kind('line_sphere', { line: first, sphere: second, index: 1 })];
    else if (pair('plane', 'sphere')) made = [kind('plane_sphere', { plane: first, sphere: second })];
    else if (pair('plane', 'cone')) made = [kind('plane_cone', { plane: first, cone: second })];
    else if (pair('straight', 'circle')) made = [kind('line_circle', { line: first, circle: second })];
    else { say('These objects have no intersection tool yet (use pairs of lines, planes and spheres, a plane and a cone, or a line and a circle)'); sync(); return; }
    let created = 0;
    let lastError = 'These objects do not intersect';
    for (const k of made) {
      try { selected = engine.add_solid(JSON.stringify(k)); created++; } catch (error) { lastError = error instanceof Error ? error.message : String(error); }
    }
    if (created) changed(created > 1 ? `Created ${created} intersections` : `Created intersection #${selected}`);
    else { sync(); say(lastError); }
  }

  // --- dragging free points ---
  // One press drags a point in the plane parallel to Oxy (z kept). Clicking an already selected
  // point arms Oz mode: the next drag moves it up and down along the vertical axis.
  // Snapping: planes and heights a dragged point is drawn to when it comes close. What is hidden draws nothing to it.
  let planes: { id: number; n: { x: number; y: number; z: number }; c: { x: number; y: number; z: number } }[] = [];
  let refs = new Map<number, Set<number>>();

  /** Pulls a point onto a nearby plane (or, going up and down, onto a nearby height) so it lands exactly instead of near. */
  function snapPoint(id: number, p: { x: number; y: number; z: number }, verticalOnly: boolean): { p: { x: number; y: number; z: number }; note: string } {
    const tol = (viewer?.unitsPerPixel ?? 0.05) * 9;
    if (verticalOnly) {
      const heights: [number, string][] = [[0, 'the Oxy plane']];
      for (const pl of planes) if (Math.abs(pl.n.z) > 0.999 && !hiddenIds.has(pl.id) && !refs.get(pl.id)?.has(id)) heights.push([pl.c.z, `plane #${pl.id}`]);
      for (const [other, set] of kinds) if (other !== id && set === 'point' && !hiddenIds.has(other)) { const q = pointPosition(other); if (q) heights.push([q.z, `the height of P${other}`]); }
      const best = heights.filter(([z]) => Math.abs(z - p.z) < tol).sort((a, b) => Math.abs(a[0] - p.z) - Math.abs(b[0] - p.z))[0];
      return best ? { p: { ...p, z: best[0] }, note: `Snapped to ${best[1]}` } : { p, note: '' };
    }
    let best: { p: { x: number; y: number; z: number }; d: number; id: number } | null = null;
    for (const pl of planes) {
      if (hiddenIds.has(pl.id) || refs.get(pl.id)?.has(id)) continue;
      const d = (p.x - pl.c.x) * pl.n.x + (p.y - pl.c.y) * pl.n.y + (p.z - pl.c.z) * pl.n.z;
      if (Math.abs(d) < tol && (!best || Math.abs(d) < best.d)) best = { p: { x: p.x - d * pl.n.x, y: p.y - d * pl.n.y, z: p.z - d * pl.n.z }, d: Math.abs(d), id: pl.id };
    }
    return best ? { p: best.p, note: `Snapped onto plane #${best.id}` } : { p, note: '' };
  }

  let drag: { id: number; mode: 'xy' | 'z' | 'held'; z: number; moved: boolean; wasSelected: boolean; lastY: number } | null = null;
  /** A point of the 2D construction (negative id) being slid across the Oxy plane. */
  let planeDrag: { id: number; moved: boolean } | null = null;
  let zArmed: number | null = null;
  /** The name of a line being moved: where the press was, its offset then, which ways the offset goes, and where it is now. */
  let nameDrag: { id: number; x: number; y: number; moved: [number, number]; along: { x: number; y: number }; away: { x: number; y: number }; to: [number, number] | null } | null = null;

  function disarm(): void {
    if (zArmed !== null) { zArmed = null; viewer?.setGuide(null); }
  }

  /** A press the app took for itself (it grabbed a point), so the click that follows it is not another action. */
  let globeHeld = false;
  let globeSpent = false;
  /** Where the pointer is over a surface. */
  let pointer: { x: number; y: number } | null = null;

  /** A plane seen as a figure in space that is its own, which is neither a surface nor paper. */
  $: sheet = surface === 'sheet' && !paper;
  /** The place of the plane last found on a surface. */
  let lastSpot: number[] = [];

  function globeProbe(x: number, y: number, full: boolean): GlobeHit {
    const near = full && viewer ? viewer.pickGlobe(x, y) : { point: null, curve: null };
    let spot: ArrayLike<number> = [], at: number[] | null = null;
    if (surface) {
      // A press on a point starts from where that point is; a move goes on from the place before.
      if (full) { const at = near.point === null ? undefined : onspot(near.point); lastSpot = at ? [at.x, at.y] : []; }
      // On a sheet only what is held has a place that it goes on from.
      const from = sheet && !full && !globeHeld ? [] : lastSpot;
      if (viewer && engine) spot = engine.surface_to_plane(viewer.rayAt(x, y), Float64Array.from(from));
      if (spot.length === 2 && !full) lastSpot = [spot[0], spot[1]];
    } else {
      const direction = viewer?.globeAt(x, y);
      if (direction) at = [direction.x, direction.y, direction.z];
      if (at && engine) spot = engine.globe_to_plane(at[0], at[1], at[2]);
    }
    return { x, y, at, ...near, world: spot.length === 2 ? { x: spot[0], y: spot[1] } : null };
  }

  function onDown(e: PointerEvent, x: number, y: number): boolean {
    if (globe) { globeHeld = onglobe('down', globeProbe(x, y, true)) === true; if (globeHeld && sheet) viewer?.keepSize(true); return globeHeld; }
    // The top of a pyramid or prism just raised can be moved with the tool still in hand.
    if (!viewer || !engine || (tool !== 'select' && (zArmed === null || hit(x, y) !== zArmed))) return false;
    const named = viewer.nameAt(x, y), id = hit(x, y) ?? named;
    const wasSelected = id !== null && id === selected;
    if (id !== zArmed) disarm();
    selected = id;
    viewer.setSelected(id);
    if (id === null) return false;
    const hold = id === named && id > 0 && !embedded ? viewer.nameHold(id) : null;
    if (hold) { nameDrag = { id, x, y, ...hold, to: null }; return true; }
    if (id < 0) { planeDrag = { id: -id - 1, moved: false }; if (!closed) viewer.setGuide({ kind: 'plane', at: { x: 0, y: 0, z: 0 } }); return true; }
    if (held.has(id)) {
      drag = { id, mode: 'held', z: 0, moved: false, wasSelected, lastY: y };
      return true;
    }
    if (free.has(id)) {
      const p = pointPosition(id);
      if (!p) return true;
      const mode = zArmed === id || e.shiftKey ? 'z' : 'xy';
      drag = { id, mode, z: p.z, moved: false, wasSelected, lastY: y };
      viewer.setGuide(mode === 'z' ? { kind: 'axis', at: p } : { kind: 'plane', at: p });
    }
    return true;
  }

  /** The place of the plane that is seen at `(x, y)` on the floor, and where one is seen: not the same in a closed space that is turned. */
  const kept = (x: number, y: number): ArrayLike<number> | null => { const p = closed ? engine!.kept_in_space(x, y, 0) : [x, y]; return p.length ? p : null; };
  const seen = (x: number, y: number): ArrayLike<number> | null => { const p = closed ? engine!.seen_in_space(x, y, 0) : [x, y]; return p.length ? p : null; };

  function pointPosition(id: number): { x: number; y: number; z: number } | null {
    const p = engine!.space_point(id);
    return p.length === 3 ? { x: p[0], y: p[1], z: p[2] } : null;
  }

  function onMove(e: PointerEvent, x: number, y: number): void {
    if (!viewer || !engine) return;
    if (globe) {
      pointer = { x, y };
      if (surface === 'wheel') viewer.kick();
      if (globeHeld) onglobe('move', globeProbe(x, y, false));
      else {
        viewer.hoverLater(x, y);
        if (trail) { lastSpot = []; onglobe('hover', globeProbe(x, y, false)); lastSpot = []; }
      }
      return;
    }
    if (nameDrag) {
      const { id, moved, along, away } = nameDrag, dx = x - nameDrag.x, dy = y - nameDrag.y;
      if (!nameDrag.to && Math.hypot(dx, dy) < 4) return;
      const to = [along, away].map((way, i) => Math.round(Math.max(-NAME_REACH, Math.min(NAME_REACH, moved[i] + dx * way.x + dy * way.y)))) as [number, number];
      nameDrag.to = to;
      viewer.moveName(id, to);
      return;
    }
    if (planeDrag) {
      const world = viewer.unproject(x, y, 0), at = world && kept(world.x, world.y);
      if (at) { onplanemove(planeDrag.id, round(at[0]), round(at[1]), !planeDrag.moved); planeDrag.moved = true; }
      return;
    }
    if (!drag) { viewer.hoverLater(x, y); return; }
    try {
      const p = pointPosition(drag.id);
      if (!p) return;
      if (!drag.moved) { engine.solid_checkpoint(); drag.moved = true; }
      if (drag.mode === 'held') {
        const { eye, look } = viewer.ray(x, y);
        engine.slide_solid_point(drag.id, eye.x, eye.y, eye.z, look.x, look.y, look.z);
      } else if (drag.mode === 'z' || e.shiftKey) {
        const z = viewer.solveZ(x, y, p.x, p.y, p.z);
        const s = z !== null ? snapPoint(drag.id, { x: p.x, y: p.y, z }, true) : null;
        const zz = s ? s.p.z : null;
        if (zz !== null) engine.move_solid_point(drag.id, p.x, p.y, round(zz));
        if (s?.note) say(s.note);
        viewer.setGuide({ kind: 'axis', at: { x: p.x, y: p.y, z: zz ?? p.z } });
      } else {
        const world = viewer.unproject(x, y, drag.z);
        if (world) {
          const s = snapPoint(drag.id, world, false);
          engine.move_solid_point(drag.id, round(s.p.x), round(s.p.y), round(s.p.z));
          if (s.note) say(s.note);
        }
        viewer.setGuide({ kind: 'plane', at: { x: p.x, y: p.y, z: drag.z } });
      }
      drag.lastY = y;
      sync(true, true);
      onmoving();
    } catch (error) { fail(error); }
  }

  function onUp(): void {
    if (globe) {
      if (globeHeld) { globeHeld = false; globeSpent = true; if (sheet) viewer?.keepSize(false); onglobe('up', { x: 0, y: 0, at: null, point: null, curve: null, world: null }); }
      return;
    }
    if (nameDrag) {
      const { id, to } = nameDrag;
      nameDrag = null;
      if (to) try { engine?.move_solid_name(id, Float64Array.from(to)); changed(); } catch (error) { fail(error); }
      return;
    }
    if (planeDrag) { const d = planeDrag; planeDrag = null; viewer?.setGuide(null); if (d.moved) onplanedone(d.id); return; }
    if (!drag) return;
    const d = drag;
    drag = null;
    if (d.moved) { onchange(); }
    if (!d.moved && d.wasSelected && free.has(d.id) && d.mode === 'xy') {
      // A second click on the same point: switch to dragging along Oz.
      zArmed = d.id;
      const p = pointPosition(d.id);
      if (p) viewer?.setGuide({ kind: 'axis', at: p });
      say('Oz mode: drag the point up or down · Esc to leave');
      return;
    }
    if (zArmed === d.id) { const p = pointPosition(d.id); if (p) viewer?.setGuide({ kind: 'axis', at: p }); }
    else viewer?.setGuide(null);
  }

  // --- With the keyboard ---
  /** The points of space that can be moved. */
  export function movable(): number[] { return [...kinds.keys()].filter((id) => (free.has(id) || held.has(id)) && !hiddenIds.has(id)); }
  export function selection(): number | null { return selected; }
  /** Selects one object or nothing; a point of the figure on the floor has a negative id. */
  export function hold(id: number | null): void { disarm(); mark([]); selected = id; viewer?.setSelected(id); }
  export function setRing(id: number | null): void { viewer?.setRing(id); if (id !== null) viewer?.bringRound(id); }
  /** On a globe or a surface, the place of the plane that many pixels beside the point with the ring, which is at `from`. */
  export function besideOnGlobe(from: number[], dx: number, dy: number): number[] {
    const at = viewer?.ringPlace;
    if (!at) return from;
    lastSpot = from;
    const { world } = globeProbe(at.x + dx, at.y + dy, false);
    return world ? [world.x, world.y] : from;
  }
  /** What the arrow keys move: the selected point, or all free points of a selection. */
  export function takeByKeys(told: (text: string) => void): Held | null {
    if (!viewer || !engine) return null;
    const view = viewer, e = engine;
    if (selected !== null && selected < 0) {
      const id = -selected - 1;
      let moved = false;
      return {
        at: () => { const p = onspot(id); return p ? [p.x, p.y] : [0, 0]; },
        beside: ([x, y], dx, dy) => {
          const from = seen(x, y), at = from && view.spot({ x: from[0], y: from[1], z: 0 }), to = at && view.unproject(at.x + dx, at.y + dy, 0), next = to && kept(to.x, to.y);
          return next ? [next[0], next[1]] : [x, y];
        },
        put: ([x, y]) => { onplanemove(id, x, y, !moved); moved = true; },
        done: () => { if (moved) onplanedone(id); },
      };
    }
    const slides = selected !== null && held.has(selected);
    const ids = marked.length ? marked.filter((id) => free.has(id)) : selected !== null && (slides || free.has(selected)) ? [selected] : [];
    if (!ids.length) return null;
    let moved = false;
    return {
      at: () => ids.flatMap((id) => { const p = pointPosition(id); return p ? [p.x, p.y, p.z] : [0, 0, 0]; }),
      beside: (from, dx, dy) => {
        const to = view.beside({ x: from[0], y: from[1], z: from[2] }, dx, dy);
        if (!to) return from;
        const by = [to.x - from[0], to.y - from[1], to.z - from[2]];
        return from.map((v, i) => v + by[i % 3]);
      },
      put: (to) => {
        if (!moved) { e.solid_checkpoint(); moved = true; }
        if (slides) {
          const at = view.spot({ x: to[0], y: to[1], z: to[2] });
          if (at) { const { eye, look } = view.ray(at.x, at.y); e.slide_solid_point(ids[0], eye.x, eye.y, eye.z, look.x, look.y, look.z); }
        } else ids.forEach((id, k) => e.move_solid_point(id, to[3 * k], to[3 * k + 1], to[3 * k + 2]));
        sync(true, true);
        onmoving();
      },
      done: () => { onchange(); told(ids.length === 1 ? spotSaid(ids[0]) : `Moved ${ids.length} points`); },
    };
  }
  /** The name of a point and where it is. */
  export function spotSaid(id: number): string {
    const p = pointPosition(id);
    return p ? `${titleOf(id)} · (${[p.x, p.y, p.z].map((v) => v.toFixed(2)).join(', ')})` : titleOf(id);
  }

  /** Esc, or the Cancel chip on touch screens: drop whatever is half-built. */
  function cancel(): void {
    disarm(); drag = null; picked = []; waitingForTop = false; selected = null; viewer?.setSelected(null); mark([]); sync(); say('Cancelled');
  }

  function onKey(e: KeyboardEvent): void {
    const target = e.target as HTMLElement | null;
    if (target && /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return;
    if (e.key === 'Escape') cancel();
    else if (e.key === 'Enter' && current.variable) { e.preventDefault(); finishVariable(); }
    else if ((e.key === 'Delete' || e.key === 'Backspace') && marked.length) { e.preventDefault(); removeMarked(); }
    else if ((e.key === 'Delete' || e.key === 'Backspace') && selected !== null) { e.preventDefault(); removeSelected(); }
  }

  /** Where the right button went down: a right drag turns the view and opens no menu. */
  let rightAt: { x: number; y: number } | null = null;
  function contextMenu(e: MouseEvent): void {
    e.preventDefault();
    if (!visible || !viewer) return;
    const from = rightAt;
    rightAt = null;
    if (from && Math.hypot(e.clientX - from.x, e.clientY - from.y) >= 5) return;
    const r = canvas.getBoundingClientRect();
    const x = e.clientX - r.left, y = e.clientY - r.top;
    if (globe || surface) {
      const near = viewer.pickGlobe(x, y);
      const id = near.point ?? near.curve;
      onmenu(e.clientX, e.clientY, id === null ? [] : [id], true);
      return;
    }
    const id = hit(x, y) ?? viewer.nameAt(x, y);
    if (id === null || !kinds.has(id)) { onmenu(e.clientX, e.clientY, [], false); return; }
    const ids = marked.includes(id) ? marked : [id];
    if (ids.length === 1) { mark([]); selected = id; viewer.setSelected(id); }
    onmenu(e.clientX, e.clientY, ids, false);
  }

  /** What the selection is: everything after Ctrl+A, else the selected object. */
  const chosen = (): number[] => (marked.length ? marked : selected !== null && selected > 0 ? [selected] : []);

  /** Copies objects with what they are built from a little to the side, and selects the copies. */
  export function duplicate(ids: number[] = chosen()): void {
    if (!engine || !viewer) return;
    if (!ids.length) { say('Select something to duplicate'); return; }
    const step = viewer.fitted * 0.08;
    try {
      const copies = Array.from(engine.duplicate_solids(Uint32Array.from(ids), step, -step, 0));
      changed(`Duplicated ${copies.length} object${copies.length === 1 ? '' : 's'}`);
      if (copies.length === 1) { mark([]); selected = copies[0]; viewer.setSelected(copies[0]); }
      else { selected = null; viewer.setSelected(null); mark(copies); }
    } catch (error) { fail(error); }
  }

  export function remove(ids: number[]): void {
    if (!engine || !ids.length) return;
    try {
      const gone = engine.delete_solids(Uint32Array.from(ids));
      if (selected !== null && gone.includes(selected)) { selected = null; viewer?.setSelected(null); }
      mark([]);
      changed(`Deleted ${gone.length} object${gone.length === 1 ? '' : 's'}`);
    } catch (error) { fail(error); }
  }

  export function setHidden(ids: number[], hidden: boolean): void {
    if (!engine) return;
    try { for (const id of ids) engine.set_solid_hidden(id, hidden); changed(hidden ? 'Hidden' : 'Shown'); } catch (error) { fail(error); }
  }

  export const isHidden = (id: number): boolean => hiddenIds.has(id);
  const solidOf = (id: number) => solidsCache?.find((s) => s.id === id);
  export function titleOf(id: number): string {
    const { type, data } = solidOf(id)?.kind ?? { type: 'object' }, { radius, by, top_radius, top_by } = (data ?? {}) as Record<string, unknown>;
    const kind = type === 'revolution' ? 'solid of revolution' : type === 'hull' ? 'polyhedron' : type === 'regular' ? String((data as { shape: string }).shape).replace('_', ' ') : type !== 'frustum' ? type.replace(/_/g, ' ') : radius === top_radius && by === top_by ? 'cylinder' : (radius === 0 && !by) || (top_radius === 0 && !top_by) ? 'cone' : 'frustum';
    return `${kind[0].toUpperCase()}${kind.slice(1)} ${solidOf(id)?.label ?? `#${id}`}`;
  }

  /** The straight lines among some objects, whose names can stand beside them, and whether all of those are hidden. A polygon or
   *  a solid lies over the segments that are its sides: for one alone it is those. */
  export function lines(ids: number[]): { ids: number[]; nameless: boolean; sides: boolean } {
    const body = ids.length === 1 ? solidOf(ids[0])?.kind : undefined, sides = /^(polygon|pyramid|prism|cube|hull|regular)$/.test(body?.type ?? '');
    const ring = body?.type === 'polygon' ? (body.data as { vertices: number[] }).vertices : [], corners = refs.get(ids[0]);
    const isSide = ({ kind: { type, data } }: SolidInfo) => {
      if (type !== 'segment' && type !== 'vector') return false;
      const { a, b } = data as { a: number; b: number };
      return ring.length ? ring.some((id, i) => (id === a && ring[(i + 1) % ring.length] === b) || (id === b && ring[(i + 1) % ring.length] === a)) : !!corners?.has(a) && corners.has(b);
    };
    const straight = sides ? (solidsCache ?? []).filter(isSide).map((s) => s.id) : ids.filter((id) => categoryOf(id) === 'straight');
    return { ids: straight, nameless: straight.every((id) => !solidOf(id)?.name_shown), sides };
  }
  export function showNames(ids: number[], shown: boolean): void {
    if (!engine) return;
    try { engine.show_solid_names(Uint32Array.from(ids), shown); changed(); } catch (error) { fail(error); }
  }
  export function placeNameBack(id: number): void {
    if (!engine) return;
    try { engine.move_solid_name(id, new Float64Array()); changed(); } catch (error) { fail(error); }
  }
  export const nameMoved = (id: number): boolean => !!solidOf(id)?.name_offset;

  // --- Solids with flat faces, which open to their nets ---
  const FACED = /^(cube|pyramid|prism|hull|regular)$/;
  /** The one that is selected, in flat space. */
  $: faced = tool === 'select' && !globe && !ball && !closed ? solidsCache?.find((s) => s.id === selected && FACED.test(s.kind.type)) : undefined;
  export const opens = (id: number): boolean => !ball && !closed && FACED.test(solidOf(id)?.kind.type ?? '');
  export const opened = (id: number): boolean => (solidOf(id)?.unfold ?? 0) > .5;
  let opening = 0, openedLast = 0;
  /** One drag of the slider, or one way there, is one undo step. */
  function beginOpening(): void { cancelAnimationFrame(opening); engine?.solid_checkpoint(); }
  function openTo(id: number, share: number): void {
    const solid = solidOf(id);
    if (!engine || !solid) return;
    try { engine.set_solid_unfold(id, share); } catch (error) { fail(error); return; }
    solid.unfold = share;
    solidsCache = solidsCache;
    sync(true, true);
    onmoving();
    clearTimeout(openedLast);
    openedLast = window.setTimeout(onchange, 250);
  }
  export function unfold(id: number, to = opened(id) ? 0 : 1): void {
    beginOpening();
    const from = solidOf(id)?.unfold ?? 0, began = performance.now(), ms = 300 + 1100 * Math.abs(to - from);
    const step = (now: number): void => {
      const p = Math.max(0, Math.min(1, (now - began) / ms));
      openTo(id, from + (to - from) * p * p * (3 - 2 * p));
      if (p < 1) opening = requestAnimationFrame(step);
    };
    opening = requestAnimationFrame(step);
  }

  let renaming: { id: number; name: string } | null = null;
  export function rename(id: number): void { renaming = { id, name: solidOf(id)?.label ?? '' }; }
  function applyName(): void {
    const to = renaming;
    renaming = null;
    if (!engine || !to || to.name.trim() === (solidOf(to.id)?.label ?? '')) return;
    try { engine.set_solid_label(to.id, to.name.trim()); changed(); } catch (error) { fail(error); }
  }

  function removeMarked(): void {
    if (!engine) return;
    try {
      const gone = engine.delete_solids(Uint32Array.from(marked));
      mark([]);
      changed(`Deleted ${gone.length} object${gone.length === 1 ? '' : 's'}`);
    } catch (error) { fail(error); }
  }

  function removeSelected(): void {
    if (!engine || selected === null || selected < 0) return;
    try {
      const gone = engine.delete_solid(selected);
      selected = null;
      changed(gone.length > 1 ? `Deleted ${gone.length} objects` : 'Deleted');
    } catch (error) { fail(error); }
  }

  function toggleSelectedHidden(): void {
    if (!engine || selected === null) return;
    try { engine.set_solid_hidden(selected, !hiddenIds.has(selected)); changed(); } catch (error) { fail(error); }
  }

  function save(blob: Blob, name: string): void {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = name; a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  const bare = () => filename.replace(/\.pnm\.json$/i, '').replace(/\.json$/i, '') || 'construction';
  /** Lights up objects of the globe's figure; the app owns the selection there. */
  export function select(id: number | null, many: number[] = []): void { viewer?.setSelected(id); viewer?.setMarked(many); }
  export function zoomBy(factor: number): void { viewer?.zoomBy(factor); }
  export function fit(): void { viewer?.reset(); }
  /** Goes back into the flat picture, or up again from there. */
  export function pass(to: 0 | 1): void { viewer?.pass(table(), to); }
  export function arrive(): void { viewer?.arrive(); }
  /** How far the axes of space go in the flat picture, in its pixels, and what draws the floor there. */
  export function groundIn(at: TableView): { reach: number; floor: (context: CanvasRenderingContext2D) => void } {
    if (!visible) sync(false);
    return { reach: viewer?.axesIn(at) ?? 0, floor: (context) => viewer?.floorIn(at, context) };
  }
  export function warm(): void { viewer?.warm(); }
  export function planeTransform(): string { return viewer?.planeTransform() ?? 'none'; }
  export function getOrbit(): { yaw: number; pitch: number; zoom: number } { return viewer?.getOrbit() ?? { yaw: 0.9, pitch: 0.45, zoom: 1 }; }
  export function setOrbit(yaw: number, pitch: number, zoom: number): void { viewer?.setOrbit(yaw, pitch, zoom); }
  /** Draws the view again, when the letters of a formula have come. */
  export function redraw(): void { viewer?.kick(); }
  export function placeOf(at: Vec3): { x: number; y: number } | null { return viewer!.place(at); }
  export function rayAt(x: number, y: number): Float64Array { return viewer!.rayAt(x, y); }
  /** Where a place of the outline is on the screen, on the right of the body: as far from the axis as `x` and as high as `y`. */
  export function rimSpot(at: { x: number; y: number }): { x: number; y: number } | null { return viewer?.across(at.x, at.y) ?? null; }
  /** The texts with formulas, laid out for a picture. */
  const formulas = () => [...words.flatMap(({ id, text, source }) => (source === undefined ? [] : [{ id, shown: text, source }])), ...viewer!.formulas()];
  async function typeset(): Promise<Laid | undefined> {
    if (!formulas().length || !engine) return undefined;
    const { asSvg, typesetTexts } = await import('./lib/outlines');
    return new Map((await typesetTexts(engine, formulas())).map((text) => [text.id, { w: text.w, h: text.h, svg: (x: number, y: number, px: number, ink: string) => asSvg(text, x, y, px, ink) }]));
  }
  /** Writes the words of the corner on a video, whose picture is only of the canvas. */
  export function paintWords(context: CanvasRenderingContext2D): void {
    const node = figure.parentElement?.querySelector<HTMLElement>('.globe-words');
    if (!node) return;
    const style = getComputedStyle(node), px = parseFloat(style.fontSize), line = parseFloat(style.lineHeight), font = `${px}px ${style.fontFamily}`, manim = style.fontFamily.includes('KaTeX_Main');
    const { left, top } = canvas.getBoundingClientRect();
    context.save();
    context.font = font;
    context.globalAlpha = +style.opacity;
    context.textBaseline = 'middle';
    node.querySelectorAll('p').forEach((p, i) => {
      const box = p.getBoundingClientRect(), { id, text } = words[i] ?? {};
      if (text === undefined) return;
      context.fillStyle = getComputedStyle(p).color;
      const laid = laidText(id, text, font, px, line, manim ? px : px * BESIDE_SANS);
      if (laid) paint(context, laid, box.left - left, box.top - top, font);
      else text.split('\n').forEach((words, row) => context.fillText(words, box.left - left, box.top - top + line * (row + .5)));
    });
    context.restore();
  }
  export async function exportSvg(): Promise<void> { if (viewer) { try { save(new Blob([viewer.toSvg(words, await typeset())], { type: 'image/svg+xml' }), `${bare()}-3d.svg`); say('3D view exported as SVG'); } catch (error) { fail(error); } } }
  export async function exportPng(): Promise<void> { if (viewer) { try { save(await viewer.toPng(words, await typeset()), `${bare()}-3d.png`); say('3D view exported as PNG'); } catch (error) { fail(error); } } }

  /** The view as PDF or TikZ, which the engine writes. */
  export async function exportFlat(format: 'pdf' | 'tikz', face: PdfFace, font: Uint8Array | null): Promise<void> {
    if (!viewer || !engine) return;
    try {
      const flat = viewer.flat(words, await typeset());
      const picture = JSON.stringify({ ...flat, words: flat.words.map(({ of, text, at, from_left }) => ({ of, text, at, from_left })) });
      if (format === 'tikz') downloadFile(engine.picture_tikz(picture), 'text/x-tex;charset=utf-8', `${bare()}-3d.tex`);
      else {
        const { forEngine, typesetTexts } = await import('./lib/outlines'), texts = formulas(), own = face === 'custom' && font ? font : undefined;
        downloadFile(engine.picture_pdf(picture, face, own, texts.length ? forEngine(await typesetTexts(engine, texts, await measured(face, font))) : undefined), 'application/pdf', `${bare()}-3d.pdf`);
      }
      say(`3D view exported as ${format === 'pdf' ? 'PDF' : 'TikZ'}`);
    } catch (error) { fail(error); }
  }

  let wasVisible = false;
  $: if (!visible) wasVisible = false;
  $: if (!leaving) viewer?.set({ minExtent: surface ? roomFor(surface) : globe ? 1.45 : ball || closed ? 1.3 : 3, snug: surface === 'net', globe, surface: !!surface, nearOnly: !surface, bent: ball, finite });
  $: if (viewer && visible) { follow(globe, ball, closed, surface, tones, plane, paper?.join()); if (!wasVisible) { wasVisible = true; viewer.snapGuides(); viewer.spreadNet(); viewer.pass(table(), 0); } }
  // A sheet of paper is looked at from higher up.
  $: if (paper) viewer?.rest(.35, .85); else viewer?.rest(.9, .45);
  $: { viewer?.set({ mesh, tint, foot, head, aside }); viewer?.kick(); }
  /** Reads the scene again when what it is told from outside changes (the arguments are only there to be watched).
   *  The viewer is never assigned to: that would count as a change of it, and read every scene twice. */
  function follow(...watched: unknown[]): void {
    // They are asked for whenever something near them changes: the same again is no reason to read thousands of lines.
    const same = wasVisible && watched.every((of, i) => of === told[i] || (Array.isArray(of) && !of.length && (told[i] as unknown[])?.length === 0));
    told = watched;
    if (!same) sync(wasVisible);
  }
  let told: unknown[] = [];
  $: if (viewer) { viewer.onpass = onpass; viewer.setVisible(visible || leaving); }
  $: viewer?.setPerspective(perspective);
  $: viewer?.setShowHidden(showHidden);
  $: viewer?.setTechnical(technical);
  $: viewer?.setGround(grid);
  $: viewer?.setAxes(axes);
</script>

<!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
<div bind:this={figure} class="figure3d" class:visible={visible || leaving}>
  <canvas bind:this={canvas} class="space3d" class:visible aria-label="3D view" role="application" tabindex="0" aria-describedby="canvas-keys" {onfocus} {onblur} oncontextmenu={contextMenu} onpointerleave={() => { pointer = null; if (surface === 'wheel') viewer?.kick(); }}></canvas>
</div>

{#if visible}
  {#if words.length}
    <div class="globe-words" transition:glide={{ y: 0, duration: 200 }}>
      {#each words as { id, text, source, color } (id)}<p style:color={color ? legibleHex(color) : null} transition:glide={{ y: 0, duration: 200 }}>{#if source === undefined}{text}{:else}<FormulaText {id} {text} />{/if}</p>{/each}
    </div>
  {/if}
  {#if renaming}
    <div class="finish-chip name-chip glass" transition:glide={{ y: 0, duration: 200 }}>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="name-input" type="text" maxlength="64" aria-label="Name in space" placeholder={titleOf(renaming.id)} autofocus bind:value={renaming.name} onblur={applyName} onkeydown={(event) => { if (event.key === 'Escape') { event.stopPropagation(); renaming = null; } else if (event.key === 'Enter') applyName(); }} />
    </div>
  {:else if picked.length > 0 || zArmed !== null}
    <div class="finish-chip in-space glass" transition:glide={{ y: 0, duration: 200 }}>
      {#if current.variable && picked.length >= least}<button onclick={() => finishVariable()}>{waitingForTop ? 'Raise it' : 'Done'}</button>{/if}
      <button onclick={cancel}>Cancel</button>
    </div>
  {:else if faced}
    <div class="finish-chip in-space unfold-bar glass" transition:glide={{ y: 0, duration: 200 }}>
      <div class="time-slider"><span class="time-name">Unfold <b>{(faced.unfold ?? 0).toFixed(2)}</b></span>
      <Slider min={0} max={1} step={0.005} value={faced.unfold ?? 0} label="Unfold: from the solid (0) to its net (1)" begin={beginOpening} put={(to) => faced && openTo(faced.id, to)} marks={[
        { at: 0, text: '0', name: 'solid', pick: () => faced && unfold(faced.id, 0) },
        { at: 1, text: '1', name: 'net', pick: () => faced && unfold(faced.id, 1) },
      ]} /></div>
    </div>
  {/if}
  {#if message && !embedded}<p class="hint3d glass" aria-live="polite" transition:glide={{ y: 0, duration: 200 }}>{message}</p>{/if}
{/if}
