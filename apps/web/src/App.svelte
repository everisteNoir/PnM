<script lang="ts">
  import { glide, grow, unfold } from './lib/motion';
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { fixedPoints, toneOf } from './lib/palette';
  import { Pins } from './lib/pins';
  import ContextMenu, { type MenuItem } from './ContextMenu.svelte';
  import CommandPalette, { type Command } from './CommandPalette.svelte';
  import { readDraft, writeDraft } from './lib/draftStore';
  import { startRecording, type Recording } from './lib/record';
  import { groupObjects, parentMap, isFunctionObject, GROUP_MODES, type GroupMode } from './lib/objectGroups';
  import { onMount, tick } from 'svelte';
  import Space3D from './Space3D.svelte';
  import KnowledgeGuide from './KnowledgeGuide.svelte';
  import MathText from './lib/MathText.svelte';
  import { plainText } from './lib/math';
  import type { GlobeHit } from './lib/viewer3d';
  import type { SpaceData, SpaceItem } from './lib/viewer3d';
  import { MENU, NORMED, DOMAINS, gaugeName, isChart, CK_CELLS, CK_ROWS, cellOf, type CkCell, SHAPES, bends, isPlane, type PlaneId, geometryOf, curvatureLabel, formatK, toolAvailable, placeInPlane, movesPoints, modelFrame, modelOf, nextModel, traitsOf, MODELS, OUTSIDE_DISK_PX, surfaceOf, SURFACES, type GeometryId, type SurfaceId } from './lib/geometries';
  import { readMeasurements } from './lib/measure';
  import type { BendReport } from './lib/types';
  import type { BentPlane, GluedView } from './lib/renderer';
  import { drawConstruction, onLayerLost, setHyperbolicCurves, setSphericalView, setProjectiveDisk, setEllipticDisk, setBentPlane, setSpacetime, setAbsolute, setLightCone, coneMoving, type LightCone, setGlued, setModelView, readHyperbolicCurves, clipRunsToView, curveShapes, setHyperbolicAngles, readHyperbolicAngles, setMeasurements, setCircleGeometries, setArcGeometries, setConicGeometries, setFunctionSampler, setImplicitSampler, invalidateImplicit, type ArcShape, FADE_MS, SWEEP_MS, GHOST_MS, type Fade, type Ghost, hitTestCurve, hitTestPoint, hitTestText, hitTestMeasure, setTextPositions, textPosition, type CanvasView, type Preview, type Pulse, REVEAL_MS } from './lib/renderer';
  import { startCosmos } from './lib/cosmos';
  import { EXAMPLES, type Example } from './lib/examples';
  import { startWordmark } from './lib/landing';
  import { ICONS, ICONS3D } from './lib/icons';
  import { runBenchmark } from './lib/bench';
  import { noteFrame, glowMoving, onLag } from './lib/quality';
  import { theme, setTheme, onTheme, smooth, type Theme } from './lib/theme';
  import { loadToolbar, saveToolbar, arrange, ordered, toggled, moved, ALWAYS_SHOWN, DEFAULT_TOOLBAR, type ToolbarPrefs } from './lib/toolbar';
  import { readGeogebraXml, writeGgb } from './lib/ggb';
  import { pngFromSvg } from './lib/png';
  import { isPointObject, type CircleGeometries, type ExportFormat, type ImportReport, type SolveReport, type ObjectStyle, type DashKind, type Construction, type GeometryObject, type PnmEngine, type PnmWasmModule, type PointPositions, type StraightGeometries, type Tool, type Vec2 } from './lib/types';

  const EMPTY_CONSTRUCTION: Construction = { schema_version: 2, next_id: 1, objects: [] };
  const WORLD_SCALE = 52;
  const MAX_IMPORT_BYTES = 16 * 1024 * 1024;

  let engine: PnmEngine | null = null;
  let canvas: HTMLCanvasElement;
  let fileInput: HTMLInputElement;
  let snapshot: Construction = EMPTY_CONSTRUCTION;
  let positions: PointPositions = new Map();
  let straights: StraightGeometries = new Map();
  let circles: CircleGeometries = new Map();
  let arcs: Map<number, ArcShape> = new Map();
  let conics: Map<number, { x: number; y: number }[]> = new Map();
  let selectedId: number | null = null;
  /** Objects picked by a marquee drag; empty unless a marquee selection is active. */
  let marqueeIds: number[] = [];
  let marquee: { x0: number; y0: number; x1: number; y1: number } | null = null;
  let tool: Tool = 'select';
  type DockItem = Tool;
  const TOOL_META: { id: DockItem; label: string; shortcut: string }[] = [
    { id: 'select', label: 'Move', shortcut: 'V' },
    { id: 'point', label: 'Point', shortcut: 'P' },
    { id: 'midpoint', label: 'Midpoint', shortcut: 'M' },
    { id: 'center', label: 'Centre of a circle or conic', shortcut: '' },
    { id: 'antipode', label: 'Antipode of a point', shortcut: '' },
    { id: 'centre_on', label: 'Turn the sphere to put a point at the centre', shortcut: '' },
    { id: 'pole', label: 'Pole of a line', shortcut: '' },
    { id: 'polar', label: 'Polar of a point', shortcut: '' },
    { id: 'infinity_point', label: 'Point at infinity of a line', shortcut: '' },
    { id: 'conic_polar', label: 'Polar of a point for a circle or conic', shortcut: '' },
    { id: 'conic_pole', label: 'Pole of a line for a circle or conic', shortcut: '' },
    { id: 'harmonic', label: 'Harmonic conjugate of a point', shortcut: '' },
    { id: 'perspectivity', label: 'Perspectivity from a centre onto a line', shortcut: '' },
    { id: 'involution', label: 'Involution with a centre and an axis', shortcut: '' },
    { id: 'centroid', label: 'Centroid of a triangle', shortcut: '' },
    { id: 'circumcentre', label: 'Circumcentre of a triangle', shortcut: '' },
    { id: 'incentre', label: 'Incentre of a triangle', shortcut: '' },
    { id: 'orthocentre', label: 'Orthocentre of a triangle', shortcut: '' },
    { id: 'inversion', label: 'Invert a point in a circle', shortcut: '' },
    { id: 'quadrangle', label: 'Complete quadrangle of four points', shortcut: '' },
    { id: 'projective_map', label: 'Projective map from four pairs of points', shortcut: '' },
    { id: 'text', label: 'Text', shortcut: '' },
    { id: 'measure_cross_ratio', label: 'Cross-ratio of four collinear points', shortcut: '' },
    { id: 'segment_length', label: 'Segment with given length', shortcut: '' },
    { id: 'angle_size', label: 'Angle with given size', shortcut: '' },
    { id: 'intersection', label: 'Intersect', shortcut: 'X' },
    { id: 'line', label: 'Line', shortcut: 'L' },
    { id: 'segment', label: 'Segment', shortcut: 'S' },
    { id: 'ray', label: 'Ray', shortcut: 'R' },
    { id: 'perpendicular', label: 'Perpendicular', shortcut: 'N' },
    { id: 'parallel', label: 'Parallel', shortcut: 'A' },
    { id: 'limiting_parallel', label: 'Limiting parallels', shortcut: '' },
    { id: 'horocycle', label: 'Horocycle about a point on the boundary', shortcut: '' },
    { id: 'hypercycle', label: 'Hypercycle of a line through a point', shortcut: '' },
    { id: 'measure_parallel_angle', label: 'Angle of parallelism', shortcut: '' },
    { id: 'circle', label: 'Circle', shortcut: 'C' },
    { id: 'circle_three', label: 'Circle through 3 points', shortcut: 'K' },
    { id: 'perpendicular_bisector', label: 'Perpendicular bisector', shortcut: 'B' },
    { id: 'angle_bisector', label: 'Angle bisector', shortcut: 'W' },
    { id: 'polygon', label: 'Polygon', shortcut: 'Y' },
    { id: 'reflect', label: 'Reflect in line', shortcut: 'E' },
    { id: 'rotate', label: 'Rotate about point', shortcut: 'T' },
    { id: 'translate', label: 'Translate by vector', shortcut: 'U' },
    { id: 'dilate', label: 'Dilate from point', shortcut: 'D' },
    { id: 'median', label: 'Median (vertex to the midpoint of the opposite side)', shortcut: '' },
    { id: 'foot', label: 'Foot of the perpendicular from a point', shortcut: '' },
    { id: 'common_perpendicular', label: 'Common perpendicular of two lines', shortcut: '' },
    { id: 'reflect_point', label: 'Reflect about point (half-turn)', shortcut: '' },
    { id: 'regular_polygon_center', label: 'Regular polygon (centre, corner, number of sides)', shortcut: '' },
    { id: 'circle_radius', label: 'Circle with radius', shortcut: 'Q' },
    { id: 'compass', label: 'Compass (radius from two points)', shortcut: '' },
    { id: 'regular_polygon', label: 'Regular polygon (side, number of sides)', shortcut: '' },
    { id: 'tangent', label: 'Tangent from point', shortcut: 'J' },
    { id: 'arc', label: 'Arc (centre, start, end)', shortcut: '' },
    { id: 'sector', label: 'Sector (centre, start, end)', shortcut: '' },
    { id: 'semicircle', label: 'Semicircle', shortcut: 'H' },
    { id: 'function', label: 'Function graph y = f(x)', shortcut: 'F' },
    { id: 'ellipse', label: 'Ellipse (2 foci, point)', shortcut: '' },
    { id: 'hyperbola', label: 'Hyperbola (2 foci, point)', shortcut: 'I' },
    { id: 'parabola', label: 'Parabola (focus, directrix)', shortcut: '' },
    { id: 'conic_five', label: 'Conic through 5 points', shortcut: '' },
    { id: 'tangent_at', label: 'Tangent at a point on a curve', shortcut: 'Z' },
    { id: 'vector', label: 'Vector (two points)', shortcut: '' },
    { id: 'boost', label: 'Boost about a point', shortcut: '' },
    { id: 'light_cone', label: 'Light cone of a point', shortcut: '' },
    { id: 'angle', label: 'Angle (point, vertex, point)', shortcut: '' },
    { id: 'angle_lines', label: 'Angle between two lines', shortcut: '' },
    { id: 'measure_distance', label: 'Distance between two points', shortcut: '' },
    { id: 'measure_length', label: 'Length of a segment, arc or circle', shortcut: '' },
    { id: 'measure_perimeter', label: 'Perimeter of a polygon', shortcut: '' },
    { id: 'measure_area', label: 'Area of a polygon, circle or sector', shortcut: '' },
    { id: 'measure_radius', label: 'Radius of a circle', shortcut: '' },
    { id: 'measure_slope', label: 'Slope of a line', shortcut: '' },
    { id: 'measure_volume', label: 'Volume of a sphere or solid', shortcut: '' },
    { id: 'locus', label: 'Locus (traced point, moving point)', shortcut: '' },
    { id: 'envelope', label: 'Envelope (line or circle, moving point)', shortcut: '' },
    { id: 'constrain_on_conic', label: 'Point on conic through five points', shortcut: '' },
    { id: 'constrain_on_ellipse', label: 'Point on ellipse (point, foci, through)', shortcut: '8' },
    { id: 'constrain_on_hyperbola', label: 'Point on hyperbola (point, foci, through)', shortcut: '9' },
    { id: 'constrain_on_parabola', label: 'Point on parabola (point, focus, directrix points)', shortcut: '' },
    { id: 'constrain_fixed', label: 'Fix point', shortcut: '1' },
    { id: 'constrain_horizontal', label: 'Horizontal', shortcut: '2' },
    { id: 'constrain_vertical', label: 'Vertical', shortcut: '3' },
    { id: 'constrain_distance', label: 'Distance', shortcut: '4' },
    { id: 'constrain_parallel', label: 'Parallel segments', shortcut: '5' },
    { id: 'constrain_perpendicular', label: 'Perpendicular segments', shortcut: '6' },
    { id: 'constrain_equal', label: 'Equal length', shortcut: '7' },
    // 3D only
    { id: 'plane', label: 'Plane through 3 points', shortcut: '=' },
    { id: 'perp_plane', label: 'Plane perpendicular to a direction', shortcut: ',' },
    { id: 'parallel_plane', label: 'Plane parallel to a plane', shortcut: '.' },
    { id: 'cube', label: 'Cube', shortcut: '/' },
    { id: 'tangent_line', label: 'Tangent lines to a sphere', shortcut: '' },
    { id: 'pyramid', label: 'Pyramid', shortcut: ';' },
    { id: 'prism', label: 'Prism', shortcut: "'" },
  ];
  /** Tools that exist only in the 3D view, and the 2D tools that have a 3D behaviour. */
  const SPACE_ONLY: DockItem[] = ['plane', 'perp_plane', 'parallel_plane', 'cube', 'pyramid', 'prism', 'measure_volume', 'tangent_line'];
  const IN_3D = new Set<DockItem>(['select', 'point', 'midpoint', 'intersection', 'line', 'segment', 'ray', 'perpendicular', 'parallel', 'circle', 'circle_three', 'polygon', 'function', 'vector', 'tangent', 'perpendicular_bisector', 'angle_bisector', 'angle', 'reflect', 'rotate', 'translate', 'dilate', 'circle_radius', 'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius', 'arc', 'sector', 'semicircle', ...SPACE_ONLY]);
  /** What hyperbolic space (the ball) offers so far. */
  const HYPERBOLIC_3D = new Set<DockItem>(['select', 'point', 'midpoint', 'line', 'segment', 'ray', 'plane', 'polygon', 'circle', 'circle_radius']);
  const LABELS_3D: Record<string, string> = {
    intersection: 'Intersect (line, plane, sphere)', perpendicular: 'Line perpendicular to a plane', parallel: 'Line parallel to a line',
    vector: 'Vector', tangent: 'Tangent plane to a sphere', perpendicular_bisector: 'Bisector plane of a segment', angle_bisector: 'Angle bisector (line)', angle: 'Angle between three points', reflect: 'Reflect in plane', rotate: 'Rotate about a line', circle_radius: 'Sphere with radius',
    circle: 'Sphere (centre, point)', circle_three: 'Circle through 3 points', polygon: 'Polygon', select: 'Select / move point',
  };
  // GeoGebra-style families: one dock button per family, the others live in its flyout.
  const TOOL_GROUPS: { id: string; label: string; tools: DockItem[] }[] = [
    { id: 'move', label: 'Move', tools: ['select'] },
    { id: 'points', label: 'Points', tools: ['point', 'midpoint', 'center', 'foot', 'antipode', 'pole', 'intersection', 'infinity_point', 'conic_pole', 'harmonic', 'centroid', 'circumcentre', 'incentre', 'orthocentre'] },
    { id: 'lines', label: 'Lines', tools: ['line', 'segment', 'segment_length', 'ray', 'median', 'vector', 'light_cone'] },
    { id: 'relations', label: 'Relations', tools: ['perpendicular', 'parallel', 'limiting_parallel', 'common_perpendicular', 'polar', 'conic_polar', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'tangent_line', 'angle_size'] },
    { id: 'circles', label: 'Circle', tools: ['circle', 'circle_three', 'circle_radius', 'compass', 'semicircle', 'arc', 'sector'] },
    { id: 'conics', label: 'Conic', tools: ['ellipse', 'hyperbola', 'parabola', 'conic_five', 'tangent_at', 'locus', 'envelope'] },
    { id: 'polygons', label: 'Polygon', tools: ['polygon', 'regular_polygon', 'regular_polygon_center', 'quadrangle'] },
    { id: 'measure', label: 'Measure', tools: ['measure_distance', 'angle', 'angle_lines', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_volume', 'measure_radius', 'measure_slope', 'measure_cross_ratio', 'measure_parallel_angle', 'text'] },
    { id: 'transforms', label: 'Transform', tools: ['reflect', 'reflect_point', 'rotate', 'boost', 'translate', 'dilate', 'inversion', 'centre_on', 'projective_map', 'perspectivity', 'involution'] },
    { id: 'constraints', label: 'Constraints', tools: ['constrain_fixed', 'constrain_horizontal', 'constrain_vertical', 'constrain_distance', 'constrain_parallel', 'constrain_perpendicular', 'constrain_equal', 'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola', 'constrain_on_conic'] },
    { id: 'space', label: 'Space', tools: ['plane', 'perp_plane', 'parallel_plane', 'cube', 'pyramid', 'prism'] },
    { id: 'functions', label: 'Function', tools: ['function'] },
  ];
  let groupTool: Record<string, DockItem> = { move: 'select', points: 'point', lines: 'line', relations: 'perpendicular', circles: 'circle', polygons: 'polygon', functions: 'function', conics: 'ellipse', space: 'plane', transforms: 'reflect', constraints: 'constrain_horizontal', measure: 'measure_distance' };
  let openGroup: string | null = null;
  let menuOpen = false;
  const toolMeta = (id: DockItem) => TOOL_META.find((item) => item.id === id)!;
  /** The dock for the current view: 3D hides what has no 3D behaviour, 2D hides the solids. */
  $: family = (snapshot.geometry?.family ?? 'euclidean') as string;
  $: hyper = family === 'hyperbolic';
  $: proj = family === 'projective';
  /** Straight lines of the picture with a metric of their own: a Cayley–Klein chart, a normed plane or a Hilbert geometry. */
  $: chart = isChart(family);
  $: normed = family === 'normed';
  $: hilbert = family === 'hilbert';
  /** What is particular to the geometry: see the table in `geometries.ts`. */
  $: traits = traitsOf(family);
  /** Which model of its geometry the document is drawn in. */
  $: model = snapshot.geometry?.model ?? 'cartesian';
  /** Whether this is a bent plane drawn in its own disk or sphere. */
  function isPlain(of: string, drawn: string): boolean {
    return bends(of) && of !== 'euclidean' && drawn === MODELS[geometryOf(of).id]?.[0].id;
  }
  /** A projective document drawn as the unit disk (opposite rim points are one point) rather than in its affine chart. */
  $: projDisk = proj && model === 'projective_disk';
  /** Non-Euclidean documents: their curves come from the engine as polylines. */
  $: curved = traits.curved(model);
  /** No axes: a curved space has none (a plane bent from flat loses them as it bends), and a projective plane has no distance to measure them by. */
  $: gridless = !traits.axes;
  // The sphere has a grid of its own, latitude and longitude.
  $: noGrid = traits.grid === null && !isPlain(family, model);
  /** The documents shown in 3D as a sphere with the figure on it, not as a room of solids. */
  $: round = traits.globe || (mode === '3d' && (!!traits.sheet || (hyper && onSurface)));
  // The surface the 3D view of a hyperbolic document shows the plane on, built on
  // like a globe. `onSurface` also holds while one turns into another.
  let surface: SurfaceId = 'hemisphere';
  let onSurface = false;
  $: geometry = geometryOf(family);
  /** The curvature K of the document: stored with it when it has one, else the family's own value. */
  $: documentK = family === 'cayley_klein' ? snapshot.geometry?.signature?.k1 ?? 0 : snapshot.geometry?.curvature ?? (geometry.curvature.kind === 'none' ? 0 : geometry.curvature.k);
  /** The kind of angle, the second number of a Cayley–Klein plane: +1 a turn, 0 a Galilean shear, −1 a boost. */
  $: documentT = timeOf(family, snapshot.geometry?.signature?.k2);
  $: curvatureText = curvatureLabel(geometry, documentK);
  /** The name on the geometry button: the cell of a Cayley–Klein plane rather than the family's name. */
  $: geometryName = chart ? nowName : geometry.name;

  /** The names under the K slider: in a Cayley–Klein plane, those of the three cells of the row it is in. */
  $: kMarks = family === 'cayley_klein' ? CK_CELLS.filter((cell) => cell.k2 === Math.sign(documentT)).map((cell) => cell.name) : ['hyperbolic', 'flat', 'positive'];
  /** Whether the panel at the bottom is on screen. */
  $: bendShown = (bendable || proj || hilbert) && !landing && mode === '2d' && bendOpen;
  /** Whether the curvature is chosen with the slider. */
  $: bendable = isPlane(family);
  $: offered = TOOL_GROUPS
    .map((group) => ({ ...group, tools: group.tools.filter((id) => (hyper && mode === '3d' && !round ? HYPERBOLIC_3D.has(id) : !toolAvailable(family, id) ? false : mode === '3d' ? (round ? !SPACE_ONLY.includes(id) : IN_3D.has(id)) : !SPACE_ONLY.includes(id))) }))
    .filter((group) => group.tools.length > 0);
  /** The toolbar as the user arranged it (Customize toolbar): hidden tools left out, the rest in their order. */
  let toolbarPrefs: ToolbarPrefs = loadToolbar();
  let toolbarOpen = false;
  $: groups = arrange(offered, toolbarPrefs);
  $: offeredHere = new Set(offered.flatMap((group) => group.tools));
  function arrangeToolbar(next: ToolbarPrefs): void {
    toolbarPrefs = next;
    saveToolbar(next);
  }
  // Takes the map as an argument so the template re-runs when it changes.
  const shownTool = (group: { id: string; tools: DockItem[] }, chosen: Record<string, DockItem>) => (group.tools.includes(chosen[group.id]) ? chosen[group.id] : group.tools[0]);
  const labelOf = (id: DockItem, view: string) => (view === '3d' ? LABELS_3D[id] ?? toolMeta(id).label : toolMeta(id).label);
  const iconOf = (id: DockItem, view: string) => (view === '3d' && ICONS3D[id] ? ICONS3D[id] : ICONS[id]);
  const groupOf = (id: DockItem) => TOOL_GROUPS.find((group) => group.tools.includes(id))!;
  const isActive = (id: DockItem) => tool === id;
  $: activeGroupId = groupOf(tool).id;
  let anchorId: number | null = null;
  let draggingId: number | null = null;
  let canUndo = false;
  let canRedo = false;
  let showGrid = true;
  /** The globe (3D view of a spherical document) starts clean: no Oxyz grid or axes unless asked for. */
  let globeGrid = false;
  let globeAxes = false;
  $: onGlobe = round && mode === '3d';
  // On a globe or a surface the app builds, so its words go where the 3D view shows its own.
  $: if (onGlobe) space3d?.announce(status);
  /** Which set of tool names and icons the dock shows: the globe is built with the plane's tools. */
  $: dockView = mode === '3d' && !round ? '3d' : '2d';
  /** Whether the 3D view shows objects of space (not the plane's figure on a globe or a surface). */
  $: solids3d = mode === '3d' && !round && !(hyper && onSurface) && !traits.sheet;
  $: if (onGlobe) space3d?.select(selectedId, marqueeIds);
  let showAxes = true;
  /** 0..1 animation state of the grid and axes, easing towards their on/off switches. */
  let gridP = 1;
  /** How far the polar grid of positive curvature has taken the place of the square one, 0..1. */
  let polarP = 0;
  let axesP = 1;
  let gridSnap = false;
  let objectSnap = true;
  const GRID_STEP = 0.5;
  let cosmosCanvas: HTMLCanvasElement;
  let aura: HTMLDivElement;
  let hoverId: number | null = null;
  let cursorWorld: Vec2 | null = null;
  let pulses: Pulse[] = [];
  /** Where the camera is gliding to; the animation loop eases `view` toward it. */
  let viewTarget: CanvasView | null = null;
  let reveals = new Map<number, number>();
  /** A spark of light runs once along an object when it is picked; the same object is not sparked again for a few seconds. */
  let sweeps = new Map<number, number>();
  const sweepLast = new Map<number, number>();
  let fades = new Map<number, Fade>();
  let ghosts: Ghost[] = [];
  let raf = 0;
  let lagging = false;
  let skyStopped = false; // the faded sky is not painted at all
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  /** A benchmark scene must never overwrite the user's saved draft. */
  let benchmarking = false;
  let lastFrame = 0;
  /** Select-area mode: the next drag on empty canvas draws a box instead of moving the view. */
  let boxSelect = false;
  /** Fingers currently on the 2D canvas, for pinch and two-finger pan. */
  const touches = new Map<number, { x: number; y: number }>();
  let gesture: { dist: number; x: number; y: number } | null = null;
  let spacePressed = false;
  /** A free point pressed while a construction tool is active: a drag moves it, a plain click runs the tool. */
  let pendingDrag: { id: number; x: number; y: number; world: Vec2 } | null = null;
  let panStart: { x: number; y: number; viewX: number; viewY: number } | null = null;
  let view: CanvasView = { x: 0, y: 0, zoom: 1 };
  let showInspector = false;
  let ready = false;
  /** The landing page: shows on every visit (not while benchmarking) until the origin is clicked. */
  let landing = !(Number(new URLSearchParams(window.location.search).get('bench')) > 0);
  let entering = false;
  /** What the status line says without the count it opens with: a number that runs while a slider moves changes in
   *  place, where a new line gliding in at every step would never be read. */
  $: statusKey = status.replace(/^\d+ lengths?/, 'lengths');
  let status = 'Loading geometry engine…';
  let filename = 'untitled.pnm.json';
  let engineError = '';
  let selectedObject: GeometryObject | null = null;
  $: selectedObject = snapshot.objects.find((object) => object.id === selectedId) ?? null;
  // Dependency relations of the selected object, recomputed whenever the construction changes.
  let selectedParents: number[] = [];
  let selectedChildren: number[] = [];
  let selectedDescendantCount = 0;
  $: {
    snapshot;
    if (engine && selectedObject) {
      selectedParents = Array.from(engine.parents_of(selectedObject.id));
      selectedChildren = Array.from(engine.children_of(selectedObject.id));
      selectedDescendantCount = engine.descendants_of(selectedObject.id).length;
    } else {
      selectedParents = [];
      selectedChildren = [];
      selectedDescendantCount = 0;
    }
  }

  onMount(() => {
    let observer: ResizeObserver | undefined;
    let active = true;
    const stopCosmos = cosmosCanvas ? startCosmos(cosmosCanvas, () => view) : () => {};
    // While the machine lags the sky behind the drawing fades away; it fades back once that is over.
    const stopLag = onLag((now) => { lagging = now; if (!now) skyStopped = false; kick(); });
    onLayerLost(kick);
    // The Manim look has no sky; the drawing is redrawn in the new look as soon as it changes.
    // Default colours depend on the look, so everything that shows them is worked out again.
    // A new look brings its own grid and axes; they fold away or spread out as they do when toggled.
    const stopTheme = onTheme((next) => { const changed = next !== look; look = next; if (changed) readGuides(); snapshot = snapshot; if (next === 'space') skyStopped = false; kick(); });

    const start = async () => {
      try {
        const wasmUrl = new URL(`${import.meta.env.BASE_URL}wasm/pnm_core.js`, window.location.href).href;
        const wasmModule = (await import(/* @vite-ignore */ wasmUrl)) as PnmWasmModule;
        await wasmModule.default();
        if (!active) return;
        engine = new wasmModule.PnmEngine();
        if (import.meta.env.DEV) (window as unknown as { __pnmEngine?: PnmEngine }).__pnmEngine = engine; // for trying things from the console
        try {
          readGuides();
          gridP = showGrid ? 1 : 0; // start in the saved state; only later toggles animate
          axesP = showAxes ? 1 : 0;
          if (landing) { gridP = 0; axesP = 0; } // they spread out from the origin once it is entered
          gridSnap = window.localStorage.getItem('pnm-grid-snap') === 'true';
          objectSnap = window.localStorage.getItem('pnm-object-snap') !== 'false';
          bendOpen = window.localStorage.getItem('pnm-bend-open') !== 'false';
          showAbsolute = window.localStorage.getItem('pnm-show-absolute') === 'true';
          const draft = await readDraft();
          if (!active) return;
          if (draft) { engine.load_json(draft); status = 'Restored your latest local draft'; }
          else status = 'Ready · create a point to begin';
        } catch { status = 'Ready · create a point to begin'; }
        ready = true;
        refresh();
        settleGrid();
        // `?bench=1000` builds a repeatable scene and times redraws (PLAN.md §9.4).
        const benchCount = Number(new URLSearchParams(window.location.search).get('bench'));
        if (benchCount > 0 && engine) {
          benchmarking = true;
          status = 'Running benchmark…';
          await new Promise((resolve) => setTimeout(resolve, 50));
          status = runBenchmark(engine, canvas, benchCount, readPositions, readStraights, (id, x, y) => { engine?.move_point(id, x, y); refreshGeometry(); });
          refresh();
        }
        if (canvas) {
          observer = new ResizeObserver(() => redraw());
          observer.observe(canvas);
        }
      } catch (error) {
        engineError = error instanceof Error ? error.message : String(error);
        status = 'Could not load the Rust geometry engine';
      }
    };

    const handleKey = (event: KeyboardEvent) => {
      settleTurn();
      settleModel();
      const target = event.target as HTMLElement | null;
      const key = event.key.toLowerCase();
      // Ctrl+A takes the whole canvas, also from a checkbox, a slider or a menu; only typed text keeps its own.
      const typing = target?.tagName === 'TEXTAREA' || (target?.tagName === 'INPUT' && !['checkbox', 'radio', 'range', 'button', 'color', 'file'].includes((target as HTMLInputElement).type));
      if (key === 'a' && (event.ctrlKey || event.metaKey) && !event.shiftKey && !typing && !landing && !paletteOpen && !contextMenu) { event.preventDefault(); selectAll(); return; }
      if (target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName)) return;
      // A modifier on its own is not yet a command.
      if (!['control', 'shift', 'alt', 'meta'].includes(key)) settleBend();
      if (landing) return; // the landing page only has the origin to click
      if (paletteOpen || contextMenu) return; // they handle their own keys
      if (event.ctrlKey || event.metaKey) {
        if (key === 'k') { event.preventDefault(); openGroup = null; menuOpen = false; paletteOpen = true; return; }
        if (key === 'd') { event.preventDefault(); duplicate(); return; }
        if (key === 'z') { event.preventDefault(); if (event.shiftKey) redo(); else undo(); }
        else if (key === 'y') { event.preventDefault(); redo(); }
        else if (key === 's') { event.preventDefault(); saveProject(); }
        return;
      }
      if (mode === '3d' && !round) {
        if (key === 'escape') { openGroup = null; menuOpen = false; keysOpen = false; toolbarOpen = false; return; }
        if (key === '?') { keysOpen = !keysOpen; return; }
        const item = TOOL_META.find((entry) => entry.shortcut.toLowerCase() === key);
        if (item && !event.shiftKey && IN_3D.has(item.id) && item.id !== 'function') { event.preventDefault(); setTool(item.id as Tool); }
        return;
      }
      if (key === 'escape' && planeOpen) { planeOpen = null; geometryButton?.focus(); return; }
      if (key === 'escape' && bendOpen && target?.closest('.bend-panel')) { toggleBend(); return; }
      if (key === 'escape') {
        openGroup = null; menuOpen = false; keysOpen = false;
        if (anchorId !== null || picked.length) { resetPicks(); cursorWorld = null; status = 'Cancelled'; redraw(); }
        else if (tool !== 'select') setTool('select');
        else { selectedId = null; marqueeIds = []; redraw(); }
      } else if (event.shiftKey && key === 'g') toggleGrid();
      else if (event.shiftKey && key === 'a') toggleAxes();
      else if (event.shiftKey && key === 'k') { if (bendable || proj || hilbert) toggleBend(); }
      else if (key === 'v') setTool('select');
      else if (key === 'p') setTool('point');
      else if (key === 'l') setTool('line');
      else if (key === 'c') setTool('circle');
      else if (key === 's') setTool('segment');
      else if (key === 'r') setTool('ray');
      else if (key === 'm') setTool('midpoint');
      else if (key === 'x') setTool('intersection');
      else if (key === 'n') setTool('perpendicular');
      else if (key === 'a') setTool('parallel');
      else if (key === 'enter' && tool === 'polygon' && picked.length >= 3) finishMulti();
      else if (key === '?') keysOpen = !keysOpen;
      // The space tools' keys belong to the 3D view; here "=" zooms in.
      else if (!event.shiftKey && TOOL_META.some((item) => item.shortcut.toLowerCase() === key && !SPACE_ONLY.includes(item.id))) activate(TOOL_META.find((item) => item.shortcut.toLowerCase() === key)!.id);
      else if (key === 'g') toggleGridSnap();
      else if (key === 'o') toggleObjectSnap();
      else if (key === '0' || key === 'f') fitView();
      else if (key === '+' || key === '=') zoomBy(1.3);
      else if (key === '-' || key === '_') zoomBy(1 / 1.3);
      else if (key === 'delete' || key === 'backspace') deleteSelected();
      else if (key === ' ') { event.preventDefault(); spacePressed = true; }
    };

    const handleDocumentPointer = (event: PointerEvent) => {
      const el = event.target as HTMLElement | null;
      if (openGroup && !el?.closest('.tool-group')) openGroup = null;
      if (menuOpen && !el?.closest('.menu-wrap')) menuOpen = false;
      if (surfaceOpen && !el?.closest('.surface-wrap')) surfaceOpen = false;
      if (planeOpen && !el?.closest('.plane-wrap')) planeOpen = null;
    };
    const handleKeyUp = (event: KeyboardEvent) => { if (event.key === ' ') spacePressed = false; };
    window.addEventListener('keydown', handleKey);
    window.addEventListener('keyup', handleKeyUp);
    window.addEventListener('pointerdown', handleDocumentPointer);
    // Touch has no hover: holding a finger on a labelled control shows its tooltip for a moment.
    let tipTimer: ReturnType<typeof setTimeout> | undefined;
    let tipShown: Element | null = null;
    const hideTip = () => { clearTimeout(tipTimer); if (tipShown) { const el = tipShown; tipShown = null; setTimeout(() => el.classList.remove('tip-show'), 1400); } };
    const holdTip = (event: PointerEvent) => {
      if (event.pointerType !== 'touch') return;
      const el = (event.target as HTMLElement | null)?.closest('[data-tip]');
      if (!el) return;
      clearTimeout(tipTimer);
      tipTimer = setTimeout(() => { el.classList.add('tip-show'); tipShown = el; }, 500);
    };
    window.addEventListener('pointerdown', holdTip);
    window.addEventListener('pointerup', hideTip);
    window.addEventListener('pointercancel', hideTip);
    window.addEventListener('pagehide', flushDraft);
    void start();
    // The toolbar and the buttons beside it change width with the tools, the geometry and the file name.
    const dockObserver = new ResizeObserver(fitDock);
    for (const selector of ['.dock', '.hud-left', '.hud-right']) {
      const element = document.querySelector(selector);
      if (element) dockObserver.observe(element);
    }
    window.addEventListener('resize', fitDock);
    fitDock();
    return () => {
      active = false;
      observer?.disconnect();
      dockObserver.disconnect();
      window.removeEventListener('resize', fitDock);
      stopCosmos();
      stopLag();
      stopTheme();
      cancelAnimationFrame(raf);
      clearTimeout(saveTimer);
      window.removeEventListener('pagehide', flushDraft);
      window.removeEventListener('keydown', handleKey);
      window.removeEventListener('keyup', handleKeyUp);
      window.removeEventListener('pointerdown', handleDocumentPointer);
      window.removeEventListener('pointerdown', holdTip);
      window.removeEventListener('pointerup', hideTip);
      window.removeEventListener('pointercancel', hideTip);
      clearTimeout(tipTimer);
    };
  });

  /** `sliding`: a step of a slider, many times a second. The 3D view, which counts its items by building them all, is counted then only when it shows, and the canvas is left to the frame that `kick` asks for, so it is drawn once. */
  function refresh(sliding = false): void {
    if (!engine) return;
    marqueeIds = [];
    invalidateImplicit();
    try {
      oldMaps = { positions, straights, circles, texts, shapes: curveShapes() };
      const before = new Set(snapshot.objects.map((o) => o.id));
      snapshot = engine.snapshot();
      pins.update(fixedPoints(snapshot.constraints), (id) => before.has(id), performance.now());
      kick();
      readTexts();
      positions = readPositions(engine.point_positions());
      straights = readStraights(engine.straight_geometries());
      circles = readCircles(engine.circle_geometries());
      arcs = readArcs(engine.arc_geometries());
      conics = readConics(engine.conic_geometries());
      // Everything a step brings into being is drawn in, not only the one object a tool selects.
      if (!previewing) arrive(snapshot.objects.filter((o) => !before.has(o.id)));
      // What is only being shown is not saved.
      if (!previewing) scheduleSave();
      readParameters();
      if (!sliding || mode === '3d') spaceItems = engine.space_item_count();
      trackHistory();
      family = snapshot.geometry?.family ?? 'euclidean';
      bendable = isPlane(family);
      const rule = geometryOf(family).curvature;
      documentK = family === 'cayley_klein' ? snapshot.geometry?.signature?.k1 ?? 0 : snapshot.geometry?.curvature ?? (rule.kind === 'none' ? 0 : rule.k);
      documentT = timeOf(family, snapshot.geometry?.signature?.k2);
      if (family === 'spherical' || family === 'elliptic') elliptic = family === 'elliptic';
      // Any edit settles what was said about a bend that could not go all the way.
      if (!bending) clearBlocked();
      hyper = family === 'hyperbolic';
      proj = family === 'projective';
      traits = traitsOf(family);
      model = snapshot.geometry?.model ?? 'cartesian';
      projDisk = proj && model === 'projective_disk';
      curved = traits.curved(model);
      gridless = !traits.axes;
      noGrid = traits.grid === null && !isPlain(family, model);
      round = traits.globe || (mode === '3d' && (!!traits.sheet || (hyper && onSurface)));
      followGeometry();
      if (!sliding) redraw();
      if (onGlobe) space3d?.sync();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** The document as saved: while presenting, sliders the timeline is driving are written with the values they had before it started. */
  function documentJson(): string {
    if (!engine) return '';
    if (!presenting || !baseParameters.length) return engine.to_json();
    const current = parameters.map((p) => ({ ...p }));
    const put = (list: ParameterInfo[]) => { for (const p of list) { try { engine!.set_parameter(p.name, p.value, p.min, p.max); } catch { /* removed meanwhile */ } } };
    put(baseParameters);
    try { return engine.to_json(); } finally { put(current); }
  }

  /** Autosave is debounced: serialising the whole construction on every drag event is wasteful. */
  function scheduleSave(): void {
    trackHistory();
    if (benchmarking) return;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(saveDraft, 350);
  }

  let draftFailed = false;
  /** Writes the local draft. Storage may be unavailable or full: the user is told once, and can still save a file. */
  function saveDraft(): void {
    clearTimeout(saveTimer);
    saveTimer = undefined;
    if (!engine) return;
    const failed = () => {
      if (!draftFailed) status = 'The local draft could not be saved in this browser · press Ctrl S to keep a file';
      draftFailed = true;
    };
    try {
      writeDraft(documentJson()).then(() => { draftFailed = false; }, failed);
    } catch {
      failed();
    }
  }
  /** An edit still waiting for its delayed write is saved before the page is hidden or closed. */
  const flushDraft = () => { if (saveTimer !== undefined) saveDraft(); };

  /** Cheap refresh for drags: only positions change, so skip the full snapshot until the gesture ends. */
  function refreshGeometry(): void {
    if (!engine) return;
    positions = readPositions(engine.point_positions());
    readTexts();
    straights = readStraights(engine.straight_geometries());
    circles = readCircles(engine.circle_geometries());
      arcs = readArcs(engine.arc_geometries());
      conics = readConics(engine.conic_geometries());
    scheduleSave();
    kick();
    if (onGlobe) space3d?.sync(true, true);
  }

  /** The toolbar sits in the top row, centred; when that row is too narrow for it between the buttons on either side, it drops to a row of its own below them. */
  let stackDock = false;
  function fitDock(): void {
    const dock = document.querySelector<HTMLElement>('.dock');
    const left = document.querySelector<HTMLElement>('.hud-left');
    const right = document.querySelector<HTMLElement>('.hud-right');
    // Phones lay the toolbar out on their own (it wraps), so only the single-row layout is judged.
    if (!dock || !left || !right || window.innerWidth <= 760) { stackDock = false; return; }
    const gap = 14;
    const half = dock.offsetWidth / 2;
    const middle = window.innerWidth / 2;
    stackDock = middle - half < left.getBoundingClientRect().right + gap || middle + half > right.getBoundingClientRect().left - gap;
  }

  /** Lets a mouse drag scroll an overflowing element (the tool rail); a drag never triggers a click. */
  function dragScroll(node: HTMLElement) {
    let start: { x: number; y: number; left: number; top: number } | null = null;
    let dragged = false;
    const onDown = (event: PointerEvent) => {
      if (event.pointerType === 'touch' || event.button !== 0) return;
      start = { x: event.clientX, y: event.clientY, left: node.scrollLeft, top: node.scrollTop };
      dragged = false;
    };
    const onMove = (event: PointerEvent) => {
      if (!start) return;
      const dx = event.clientX - start.x;
      const dy = event.clientY - start.y;
      if (!dragged && Math.hypot(dx, dy) < 5) return;
      dragged = true;
      node.scrollLeft = start.left - dx;
      node.scrollTop = start.top - dy;
      node.classList.add('is-drag-scrolling');
    };
    const onUp = () => {
      start = null;
      node.classList.remove('is-drag-scrolling');
    };
    const onClick = (event: MouseEvent) => {
      if (dragged) {
        event.preventDefault();
        event.stopPropagation();
        dragged = false;
      }
    };
    // With the scrollbar hidden, let the mouse wheel scroll a horizontally overflowing rail.
    const onWheel = (event: WheelEvent) => {
      if (node.scrollWidth > node.clientWidth && node.scrollHeight <= node.clientHeight && event.deltaY !== 0) {
        node.scrollLeft += event.deltaY;
        event.preventDefault();
      }
    };
    node.addEventListener('wheel', onWheel, { passive: false });
    node.addEventListener('pointerdown', onDown);
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
    node.addEventListener('click', onClick, true);
    return {
      destroy() {
        node.removeEventListener('wheel', onWheel);
        node.removeEventListener('pointerdown', onDown);
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onUp);
        node.removeEventListener('click', onClick, true);
      },
    };
  }

  function readPositions(flat: ArrayLike<number>): PointPositions {
    const result: PointPositions = new Map();
    for (let i = 0; i + 2 < flat.length; i += 3) result.set(flat[i], { x: flat[i + 1], y: flat[i + 2] });
    return result;
  }

  function readCircles(flat: ArrayLike<number>): CircleGeometries {
    const result: CircleGeometries = new Map();
    for (let i = 0; i + 3 < flat.length; i += 4) result.set(flat[i], { center: { x: flat[i + 1], y: flat[i + 2] }, radius: flat[i + 3] });
    return result;
  }

  function readConics(flat: ArrayLike<number>): Map<number, { x: number; y: number }[]> {
    const result = new Map<number, { x: number; y: number }[]>();
    for (let i = 0; i + 1 < flat.length;) {
      const id = flat[i], count = flat[i + 1];
      const run: { x: number; y: number }[] = [];
      for (let k = 0; k < count; k++) run.push({ x: flat[i + 2 + 2 * k], y: flat[i + 3 + 2 * k] });
      result.set(id, run);
      i += 2 + 2 * count;
    }
    return result;
  }

  function readArcs(flat: ArrayLike<number>): Map<number, ArcShape> {
    const result = new Map<number, ArcShape>();
    for (let i = 0; i + 5 < flat.length; i += 6) result.set(flat[i], { center: { x: flat[i + 1], y: flat[i + 2] }, radius: flat[i + 3], start: flat[i + 4], sweep: flat[i + 5] });
    return result;
  }

  function readStraights(flat: ArrayLike<number>): StraightGeometries {
    const result: StraightGeometries = new Map();
    for (let i = 0; i + 6 < flat.length; i += 7) {
      result.set(flat[i], {
        origin: { x: flat[i + 1], y: flat[i + 2] },
        direction: { x: flat[i + 3], y: flat[i + 4] },
        min: flat[i + 5],
        max: flat[i + 6],
      });
    }
    return result;
  }

  // Tools that take two clicks. `picks` says whether each click targets a point or a curve.
  /** `any`: a point, or a whole figure (segment, line, ray, polygon, circle) that a transformation carries over. */
  type Pick = 'point' | 'curve' | 'any';
  const TWO_STEP_TOOLS: Record<string, { picks: [Pick, Pick]; first: string; second: string; noun: string }> = {
    line: { picks: ['point', 'point'], first: 'Choose two points to create a line', second: 'choose the second point', noun: 'line' },
    circle: { picks: ['point', 'point'], first: 'Choose a centre and a point on the circle', second: 'choose a point on the circle', noun: 'circle' },
    segment: { picks: ['point', 'point'], first: 'Choose two end points for the segment', second: 'choose the second end point', noun: 'segment' },
    ray: { picks: ['point', 'point'], first: 'Choose the ray start, then a point it passes through', second: 'choose a point the ray passes through', noun: 'ray' },
    midpoint: { picks: ['point', 'point'], first: 'Choose two points to find their midpoint', second: 'choose the second point', noun: 'midpoint' },
    perpendicular: { picks: ['point', 'curve'], first: 'Choose a point, then a line, segment or ray to be perpendicular to', second: 'choose the line, segment or ray', noun: 'perpendicular line' },
    parallel: { picks: ['point', 'curve'], first: 'Choose a point, then a line, segment or ray to be parallel to', second: 'choose the line, segment or ray', noun: 'parallel line' },
    intersection: { picks: ['curve', 'curve'], first: 'Choose two lines, segments, rays or circles', second: 'choose the second curve', noun: 'intersection' },
  };

  // Tools with more steps or a numeric parameter. `picks` lists what each click chooses, in order.
  interface MultiTool { picks: Pick[]; prompts: string[]; noun: string; param?: 'angle' | 'factor' | 'radius' | 'distance' | 'sides' | 'rapidity'; constraint?: string; /** What the status says when the tool changes the figure without making an object. */ done?: (ids: number[]) => string; build: (e: PnmEngine, ids: number[], param: number) => number; }
  const MULTI_TOOLS: Record<string, MultiTool> = {
    perpendicular_bisector: { picks: ['point', 'point'], prompts: ['Choose two points', 'choose the second point'], noun: 'perpendicular bisector', build: (e, i) => e.add_perpendicular_bisector(i[0], i[1]) },
    angle_bisector: { picks: ['point', 'point', 'point'], prompts: ['Choose a point on the first side of the angle', 'choose the vertex', 'choose a point on the second side'], noun: 'angle bisector', build: (e, i) => e.add_angle_bisector(i[0], i[1], i[2]) },
    circle_three: { picks: ['point', 'point', 'point'], prompts: ['Choose three points on the circle', 'choose the second point', 'choose the third point'], noun: 'circle', build: (e, i) => e.add_circle_three(i[0], i[1], i[2]) },
    polygon: { picks: [], prompts: ['Choose the first vertex', 'choose the next vertex', 'choose the next vertex, or click the first vertex / press Enter to close'], noun: 'polygon', build: (e, i) => e.add_polygon(i) },
    reflect: { picks: ['any', 'curve'], prompts: ['Choose the point or figure to reflect', 'choose the mirror line, segment or ray'], noun: 'reflection', build: (e, i) => carryOver(e, i[0], (p) => e.add_reflection(p, i[1])) },
    reflect_point: { picks: ['any', 'point'], prompts: ['Choose the point or figure to reflect', 'choose the centre of the half-turn'], noun: 'reflection', build: (e, i) => carryOver(e, i[0], (p) => (family === 'minkowski' ? e.add_dilation(p, i[1], -1) : e.add_rotation(p, i[1], 180))) },
    boost: { picks: ['any', 'point'], prompts: ['Choose the point or figure to boost', 'choose the centre of the boost'], noun: 'boost', param: 'rapidity', build: (e, i, p) => carryOver(e, i[0], (q) => e.add_boost(q, i[1], p)) },
    light_cone: { picks: ['point'], prompts: ['Choose an event to draw its light cone'], noun: 'light cone', build: (e, i) => { createdByTool.push(e.add_null_line(i[0], 0)); return e.add_null_line(i[0], 1); } },
    rotate: { picks: ['any', 'point'], prompts: ['Choose the point or figure to rotate', 'choose the centre of rotation'], noun: 'rotation', param: 'angle', build: (e, i, p) => carryOver(e, i[0], (q) => e.add_rotation(q, i[1], p)) },
    translate: { picks: ['any', 'point', 'point'], prompts: ['Choose the point or figure to move', 'choose the start of the vector', 'choose the end of the vector'], noun: 'translation', build: (e, i) => carryOver(e, i[0], (p) => e.add_translation(p, i[1], i[2])) },
    compass: { picks: ['point', 'point', 'point'], prompts: ['Choose two points that give the radius', 'choose the second point', 'choose the centre of the circle'], noun: 'circle', build: (e, i) => e.add_compass(i[2], i[0], i[1]) },
    regular_polygon: { picks: ['point', 'point'], prompts: ['Choose the first corner of the polygon', 'choose the next corner (the polygon turns anticlockwise)'], noun: 'regular polygon', param: 'sides', build: (e, i, p) => e.add_regular_polygon(i[0], i[1], Math.round(p)) },
    circle_radius: { picks: ['point'], prompts: ['Choose the centre'], noun: 'circle', param: 'radius', build: (e, i, p) => e.add_circle_radius(i[0], p) },
    center: { picks: ['curve'], prompts: ['Choose a circle, ellipse or hyperbola'], noun: 'centre', build: (e, i) => e.add_center(i[0]) },
    antipode: { picks: ['point'], prompts: ['Choose a point'], noun: 'antipode', build: (e, i) => e.add_antipode(i[0]) },
    centre_on: { picks: ['point'], prompts: ['Choose the point to bring to the centre'], noun: 'turn', done: (i) => `Turned the sphere to put #${i[0]} at the centre`, build: (_e, i) => { turnSphere(i[0]); return i[0]; } },
    pole: { picks: ['curve'], prompts: ['Choose a line, segment or ray (a great circle)'], noun: 'pole', build: (e, i) => e.add_pole(i[0]) },
    polar: { picks: ['point'], prompts: ['Choose a point'], noun: 'polar line', build: (e, i) => e.add_polar(i[0]) },
    conic_polar: { picks: ['point', 'curve'], prompts: ['Choose a point', 'choose the circle or conic'], noun: 'polar line', build: (e, i) => e.add_conic_polar(i[0], i[1]) },
    conic_pole: { picks: ['curve', 'curve'], prompts: ['Choose a line', 'choose the circle or conic'], noun: 'pole', build: (e, i) => e.add_conic_pole(i[0], i[1]) },
    inversion: { picks: ['point', 'curve'], prompts: ['Choose the point to invert', 'choose the circle'], noun: 'inverse point', build: (e, i) => e.add_inversion(i[0], i[1]) },
    ...Object.fromEntries((['centroid', 'circumcentre', 'incentre', 'orthocentre'] as const).map((centre) => [centre, { picks: ['point', 'point', 'point'] as Pick[], prompts: ['Choose the first corner of the triangle', 'choose the second corner', 'choose the third corner'], noun: centre, build: (e: PnmEngine, i: number[]) => e.add_triangle_centre(i[0], i[1], i[2], centre) }])),
    infinity_point: { picks: ['curve'], prompts: ['Choose a line'], noun: 'point at infinity', build: (e, i) => e.add_point_at_infinity(i[0]) },
    harmonic: { picks: ['point', 'point', 'point'], prompts: ['Choose the first of two points', 'choose the second', 'choose a third point on their line'], noun: 'harmonic conjugate', build: (e, i) => e.add_harmonic_conjugate(i[0], i[1], i[2]) },
    quadrangle: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose four points, no three on a line', 'second', 'third', 'fourth'], noun: 'diagonal point', done: () => 'Created the complete quadrangle: six sides and three diagonal points', build: (e, i) => {
      // The six sides, then the three points where opposite sides meet (the diagonal points).
      const side = (a: number, b: number) => { const id = e.add_line(i[a], i[b]); createdByTool.push(id); return id; };
      const ab = side(0, 1), cd = side(2, 3), ac = side(0, 2), bd = side(1, 3), ad = side(0, 3), bc = side(1, 2);
      createdByTool.push(e.add_intersection(ab, cd, 0), e.add_intersection(ac, bd, 0));
      return e.add_intersection(ad, bc, 0);
    } },
    projective_map: { picks: ['point','point','point','point','point','point','point','point','point'], prompts: ['Choose the point to map', 'first of four points', 'second', 'third', 'fourth (no three on a line)', 'where the first goes', 'where the second goes', 'where the third goes', 'where the fourth goes'], noun: 'image', build: (e, i) => e.add_projective_image(i[0], i.slice(1, 5), i.slice(5, 9)) },
    perspectivity: { picks: ['point', 'point', 'curve'], prompts: ['Choose the point to project', 'choose the centre', 'choose the line to project onto'], noun: 'image', build: (e, i) => e.add_perspectivity(i[0], i[1], i[2]) },
    involution: { picks: ['point', 'point', 'curve'], prompts: ['Choose the point to map', 'choose the centre', 'choose the axis (not through the centre)'], noun: 'image', build: (e, i) => e.add_involution(i[0], i[1], i[2]) },
    measure_cross_ratio: { picks: ['point','point','point','point'], prompts: ['Choose four collinear points', 'second', 'third', 'fourth'], noun: 'measurement', build: (e, i) => e.add_measure('cross_ratio', i) },
    segment_length: { picks: ['point'], prompts: ['Choose the start of the segment'], noun: 'segment', param: 'distance', build: (e, i, p) => { const end = e.add_offset(i[0], p, 0); return e.add_segment(i[0], end); } },
    angle_size: { picks: ['point', 'point'], prompts: ['Choose a point on the first side of the angle', 'choose the vertex'], noun: 'angle', param: 'angle', build: (e, i, p) => { const side = e.add_rotation(i[0], i[1], p); return e.add_angle(i[0], i[1], side); } },
    median: { picks: ['point', 'point', 'point'], prompts: ['Choose the vertex', 'choose one end of the opposite side', 'choose the other end'], noun: 'median', build: (e, i) => { const middle = e.add_midpoint(i[1], i[2]); createdByTool.push(middle); return e.add_segment(i[0], middle); } },
    foot: { picks: ['point', 'curve'], prompts: ['Choose the point', 'choose the line, segment or ray'], noun: 'foot of the perpendicular', build: (e, i) => { const drop = e.add_perpendicular(i[0], i[1]); createdByTool.push(drop); e.set_hidden(drop, true); return e.add_intersection(drop, i[1], 0); } },
    common_perpendicular: { picks: ['curve', 'curve'], prompts: ['Choose the first line', 'choose the second line (they must not meet)'], noun: 'common perpendicular', build: (e, i) => e.add_common_perpendicular(i[0], i[1]) },
    horocycle: { picks: ['point', 'point'], prompts: ['Choose a point on the boundary circle', 'choose a point the horocycle passes through'], noun: 'horocycle', build: (e, i) => e.add_horocycle(i[0], i[1]) },
    hypercycle: { picks: ['curve', 'point'], prompts: ['Choose a line, segment or ray', 'choose a point the hypercycle passes through'], noun: 'hypercycle', build: (e, i) => e.add_hypercycle(i[0], i[1]) },
    measure_parallel_angle: { picks: ['point', 'curve'], prompts: ['Choose a point off the line', 'choose the line, segment or ray'], noun: 'measurement', build: (e, i) => e.add_measure('parallel_angle', i) },
    limiting_parallel: { picks: ['point', 'curve'], prompts: ['Choose a point off the line', 'choose the line, segment or ray'], noun: 'limiting parallels', build: (e, i) => { const first = e.add_limiting_parallel(i[0], i[1], 0); try { return e.add_limiting_parallel(i[0], i[1], 1); } catch { return first; } } },
    tangent: { picks: ['point', 'curve'], prompts: ['Choose a point outside a circle', 'choose the circle'], noun: 'tangent', build: (e, i) => { const first = e.add_tangent(i[0], i[1], 0); try { return e.add_tangent(i[0], i[1], 1); } catch { return first; } } },
    constrain_fixed: { picks: ['point'], prompts: ['Choose a free point to pin where it is'], noun: 'constraint', constraint: 'fixed', build: () => -1 },
    constrain_horizontal: { picks: ['point', 'point'], prompts: ['Choose two free points', 'choose the second point'], noun: 'constraint', constraint: 'horizontal', build: () => -1 },
    constrain_vertical: { picks: ['point', 'point'], prompts: ['Choose two free points', 'choose the second point'], noun: 'constraint', constraint: 'vertical', build: () => -1 },
    constrain_distance: { picks: ['point', 'point'], prompts: ['Choose two free points', 'choose the second point'], noun: 'constraint', constraint: 'distance', param: 'distance', build: () => -1 },
    constrain_parallel: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the first segment: start', 'its end', 'second segment: start', 'its end'], noun: 'constraint', constraint: 'parallel', build: () => -1 },
    constrain_perpendicular: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the first segment: start', 'its end', 'second segment: start', 'its end'], noun: 'constraint', constraint: 'perpendicular', build: () => -1 },
    constrain_equal: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the first segment: start', 'its end', 'second segment: start', 'its end'], noun: 'constraint', constraint: 'equal_length', build: () => -1 },
    arc: { picks: ['point', 'point', 'point'], prompts: ['Choose the centre', 'choose the start point (sets the radius)', 'choose the end point (sets the direction)'], noun: 'arc', build: (e, i) => e.add_arc(i[0], i[1], i[2]) },
    sector: { picks: ['point', 'point', 'point'], prompts: ['Choose the centre', 'choose the start point (sets the radius)', 'choose the end point (sets the direction)'], noun: 'sector', build: (e, i) => e.add_sector(i[0], i[1], i[2]) },
    semicircle: { picks: ['point', 'point'], prompts: ['Choose the first end of the diameter', 'choose the other end'], noun: 'semicircle', build: (e, i) => e.add_semicircle(i[0], i[1]) },
    ellipse: { picks: ['point', 'point', 'point'], prompts: ['Choose the first focus', 'choose the second focus', 'choose a point on the ellipse'], noun: 'ellipse', build: (e, i) => e.add_ellipse(i[0], i[1], i[2]) },
    hyperbola: { picks: ['point', 'point', 'point'], prompts: ['Choose the first focus', 'choose the second focus', 'choose a point on the hyperbola'], noun: 'hyperbola', build: (e, i) => e.add_hyperbola(i[0], i[1], i[2]) },
    parabola: { picks: ['point', 'curve'], prompts: ['Choose the focus', 'choose the directrix (a line)'], noun: 'parabola', build: (e, i) => e.add_parabola(i[0], i[1]) },
    conic_five: { picks: ['point', 'point', 'point', 'point', 'point'], prompts: ['Choose the first point', 'second point', 'third point', 'fourth point', 'fifth point'], noun: 'conic', build: (e, i) => e.add_conic_five(i) },
    vector: { picks: ['point', 'point'], prompts: ['Choose the start of the vector', 'choose its end'], noun: 'vector', build: (e, i) => e.add_vector(i[0], i[1]) },
    angle_lines: { picks: ['curve', 'curve'], prompts: ['Choose the first line, ray or segment', 'choose the second one (measured anticlockwise from the first)'], noun: 'angle', build: (e, i) => e.add_line_angle(i[0], i[1]) },
    angle: { picks: ['point', 'point', 'point'], prompts: ['Choose a point on the first side', 'choose the vertex', 'choose a point on the second side (measured anticlockwise)'], noun: 'angle', build: (e, i) => e.add_angle(i[0], i[1], i[2]) },
    locus: { picks: ['point', 'point'], prompts: ['Choose the point that leaves the trace', 'choose the point that moves along a curve'], noun: 'locus', build: (e, i) => e.add_locus(i[0], i[1]) },
    envelope: { picks: ['curve', 'point'], prompts: ['Choose the line or circle that sweeps', 'choose the point that moves along a curve'], noun: 'envelope', build: (e, i) => e.add_envelope(i[0], i[1]) },
    tangent_at: { picks: ['point'], prompts: ['Click a circle or conic (or a point on one)'], noun: 'tangent', build: (e, i) => e.add_tangent_at(i[0]) },
    measure_distance: { picks: ['point', 'point'], prompts: ['Choose two points', 'choose the second point'], noun: 'measurement', build: (e, i) => e.add_measure('distance', i) },
    measure_length: { picks: ['curve'], prompts: ['Choose a segment, an arc or a circle'], noun: 'measurement', build: (e, i) => e.add_measure('length', i) },
    measure_perimeter: { picks: ['curve'], prompts: ['Choose a polygon'], noun: 'measurement', build: (e, i) => e.add_measure('perimeter', i) },
    measure_area: { picks: ['curve'], prompts: ['Choose a polygon, a circle or a sector'], noun: 'measurement', build: (e, i) => e.add_measure('area', i) },
    measure_radius: { picks: ['curve'], prompts: ['Choose a circle'], noun: 'measurement', build: (e, i) => e.add_measure('radius', i) },
    measure_slope: { picks: ['curve'], prompts: ['Choose a line, a segment or a ray'], noun: 'measurement', build: (e, i) => e.add_measure('slope', i) },
    constrain_on_conic: { picks: ['point', 'point', 'point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the conic', 'first of the five points', 'second', 'third', 'fourth', 'fifth'], noun: 'constraint', constraint: 'on_conic5', build: () => -1 },
    constrain_on_ellipse: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the ellipse', 'first focus', 'second focus', 'a point the ellipse passes through'], noun: 'constraint', constraint: 'on_ellipse', build: () => -1 },
    constrain_on_hyperbola: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the hyperbola', 'first focus', 'second focus', 'a point the hyperbola passes through'], noun: 'constraint', constraint: 'on_hyperbola', build: () => -1 },
    constrain_on_parabola: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the parabola', 'the focus', 'directrix: first point', 'directrix: second point'], noun: 'constraint', constraint: 'on_parabola', build: () => -1 },
    dilate: { picks: ['any', 'point'], prompts: ['Choose the point or figure to scale', 'choose the centre of the dilation'], noun: 'dilation', param: 'factor', build: (e, i, p) => carryOver(e, i[0], (q) => e.add_dilation(q, i[1], p), p) },
    regular_polygon_center: { picks: ['point', 'point'], prompts: ['Choose the centre of the polygon', 'choose one corner'], noun: 'regular polygon', param: 'sides', build: (e, i, p) => { const n = Math.round(p); if (!(n >= 3 && n <= 64)) throw new Error('A polygon has 3 to 64 sides'); const corners = [i[1]]; for (let k = 1; k < n; k++) { const corner = e.add_rotation(i[1], i[0], (360 * k) / n); createdByTool.push(corner); corners.push(corner); } return e.add_polygon(corners); } },
  };
  // --- 3D view ---
  let mode: '2d' | '3d' = '2d';
  let space3d: Space3D | undefined;
  let spaceItems = 0;
  let zoom3d = 1;
  let plane3d: SpaceItem[] = [];
  let shadows3d: { x: number; y: number; z: number; label?: string }[] = [];
  let perspective3d = true;
  let showHidden3d = false;
  let technical3d = true;
  let workZ3d = 0;

  /** The 2D construction as flat items on the Oxy plane, so the 3D view shows (and follows) what was drawn in 2D, as in GeoGebra. */
  function planeItems(): SpaceItem[] {
    // A spherical document is drawn on the globe by the engine; its plane view is a projection, not a floor.
    if (round) return [];
    // In 3D the engine speaks the coordinates the document is kept in, so the floor of the ball is the
    // Poincaré disk whichever model the flat view shows.
    return floorItems(positions, straights, circles, conics);
  }

  function floorItems(positions: PointPositions, straights: StraightGeometries, circles: ReturnType<typeof readCircles>, conics: ReturnType<typeof readConics>): SpaceItem[] {
    const flat = (p: { x: number; y: number }) => ({ x: p.x, y: p.y, z: 0 });
    const clamp = (v: number) => Math.max(-1e5, Math.min(1e5, v));
    const out: SpaceItem[] = [];
    const pinned = fixedPoints(snapshot.constraints);
    const base = (o: GeometryObject) => ({ color: o.style?.color ?? toneOf(o, pinned), opacity: 1 });
    // In hyperbolic geometry the drawn curves of the disk are arcs: the engine gives them as polylines.
    const arcs3d = hyper && engine ? readHyperbolicCurves(engine.hyperbolic_curves(500, .25)) : null;
    for (const object of snapshot.objects) {
      if (object.hidden) continue;
      const look = base(object);
      const bent = arcs3d?.get(object.id);
      if (bent) {
        const run = Array.from({ length: bent.length / 2 }, (_, i) => flat({ x: bent[2 * i], y: bent[2 * i + 1] }));
        out.push({ ...look, id: -(object.id + 1), kind: { type: 'polyline', data: { runs: [run] } } });
        continue;
      }
      const at = positions.get(object.id);
      const line = straights.get(object.id);
      const circle = circles.get(object.id);
      const curve = conics.get(object.id);
      if (isPointObject(object) && at) out.push({ ...look, id: -(object.id + 1), label: object.label, kind: { type: 'point', data: { position: flat(at) } } });
      else if (line) {
        const lo = clamp(line.min), hi = clamp(line.max);
        const run = [lo, hi].map((t) => flat({ x: line.origin.x + line.direction.x * t, y: line.origin.y + line.direction.y * t }));
        out.push({ ...look, id: -(object.id + 1), kind: { type: 'polyline', data: { runs: [run] } } });
      } else if (circle) {
        const run = Array.from({ length: 97 }, (_, i) => { const a = (i / 96) * Math.PI * 2; return flat({ x: circle.center.x + circle.radius * Math.cos(a), y: circle.center.y + circle.radius * Math.sin(a) }); });
        out.push({ ...look, id: -(object.id + 1), kind: { type: 'polyline', data: { runs: [run] } } });
      } else if (curve && curve.length > 1) {
        out.push({ ...look, id: -(object.id + 1), kind: { type: 'polyline', data: { runs: [curve.filter((p) => Number.isFinite(p.x) && Number.isFinite(p.y)).map(flat)] } } });
      } else if (object.kind.type === 'polygon') {
        const ring = (object.kind.data as { vertices: number[] }).vertices.map((v) => positions.get(v)).filter((p): p is { x: number; y: number } => !!p).map(flat);
        if (ring.length > 2) out.push({ ...look, id: -(object.id + 1), opacity: .35, kind: { type: 'polygon', data: { ring } } });
      }
    }
    return out;
  }

  /** Dragging a 2D point in the 3D view slides it in the Oxy plane; `first` opens one undo step. */
  let planeGrab: { anchor: { x: number; y: number }; starts: Map<number, { x: number; y: number }> } | null = null;

  /** The free points an object is built from (itself, if it is one), found through the ids in its definition. */
  function freeParents(id: number, seen = new Set<number>()): number[] {
    if (seen.has(id)) return [];
    seen.add(id);
    const object = snapshot.objects.find((o) => o.id === id);
    if (!object) return [];
    if (object.kind.type === 'point') return [id];
    const refs = Object.values(object.kind.data as Record<string, unknown>).flat().filter((v): v is number => typeof v === 'number');
    return refs.flatMap((ref) => freeParents(ref, seen));
  }

  /** A point the pointer can take hold of: a free one, or one at a given distance, which turns about its start. */
  const draggable = (object: { kind: { type: string } }): boolean => object.kind.type === 'point' || object.kind.type === 'offset';

  function movePlanePoint(id: number, x: number, y: number, first: boolean): void {
    if (!engine) return;
    try {
      if (first) {
        engine.begin_action();
        const parents = [...new Set(freeParents(id))];
        planeGrab = { anchor: { x, y }, starts: new Map(parents.flatMap((p) => { const at = positions.get(p); return at ? [[p, { ...at }] as const] : []; })) };
      }
      const grab = planeGrab;
      const held = snapshot.objects.find((o) => o.id === id);
      const direct = !!held && draggable(held);
      if (direct) engine.move_point(id, x, y);
      else if (grab) for (const [p, start] of grab.starts) engine.move_point(p, start.x + x - grab.anchor.x, start.y + y - grab.anchor.y);
      if (snapshot.constraints?.length) engine.live_solve();
      refreshGeometry();
      plane3d = planeItems();
      space3d?.sync(false);
      spaceItems = engine.space_item_count() + plane3d.length;
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  function planePointDone(id: number): void {
    if (!engine) return;
    const grab = planeGrab;
    planeGrab = null;
    for (const p of grab?.starts.keys() ?? []) { const at = positions.get(p); if (at) engine.end_live_solve(p, at.x, at.y); }
    refresh();
    plane3d = planeItems();
    space3d?.sync(false);
  }

  /** Points of the 3D view, seen from above, so 2D shows where they stand. */
  function readShadows(): void {
    // The globe's points are the document's own points, already drawn in the plane: they have no shadow.
    if (!engine || round || traits.sheet) { shadows3d = []; return; }
    const data = JSON.parse(engine.space_json()) as SpaceData;
    shadows3d = data.items.filter((i) => i.id !== undefined && !i.hidden && i.kind.type === 'point').map((i) => {
      const p = (i.kind as { data: { position: { x: number; y: number; z: number } } }).data.position;
      return { x: p.x, y: p.y, z: p.z, label: i.label };
    });
    kick();
  }

  function refreshSpace(animate = true): void {
    if (!engine) return;
    plane3d = planeItems();
    spaceItems = engine.space_item_count() + plane3d.length;
    space3d?.sync(animate);
  }

  /** A free point of the projective disk must stay a little inside its rim, the line at infinity, where a point has no place in the chart. */
  const PROJECTIVE_EDGE = 0.999;
  $: DISK_HINT = traits.glued ? 'Click inside the rectangle: it is the whole surface' : traits.edge(model) === 'horizon' ? 'Click inside the disk: its edge is the line at infinity, and a point there comes from a construction' : traits.edge(model) === 'rim' ? 'Click inside the disk: opposite points of its rim are one' : model === 'upper_half_plane' ? 'Click above the line, or on it for a point at infinity' : 'Click inside the disk, or on its edge for a point at infinity';
  /** The model whose rules a placed point follows, and the scale its snapping is judged at: in 3D positions are the disk's. */
  const placing = () => (mode === '3d' ? 'poincare_disk' : model);
  const placingScale = () => (mode === '3d' ? 300 : WORLD_SCALE * view.zoom);
  /** The radius on screen of what the disk rules below call the unit circle: a bent plane is drawn as large as
   * its curvature makes it. */
  const rimRadius = () => (mode === '2d' ? engine?.curvature_rim() ?? 1 : 1);
  const outsideDisk = (world: Vec2) => {
    if (traits.glued) {
      // Only the rectangle is shown: a click beyond it is on nothing, though a point may be dragged over its sides.
      const [wide, high] = engine?.glued_domain() ?? [0, 0];
      const slack = OUTSIDE_DISK_PX / 2 / placingScale();
      return Math.abs(world.x) > wide / 2 + slack || Math.abs(world.y) > high / 2 + slack;
    }
    const edge = traits.edge(placing()), rim = rimRadius();
    if (edge === 'ideal') return placeInPlane(placing(), world.x / rim, world.y / rim, placingScale() * rim) === null;
    if (edge === 'horizon') return Math.hypot(world.x, world.y) >= PROJECTIVE_EDGE;
    // A click past the rim would come in on the other side, which is not where it was made; a drag may.
    return edge === 'rim' && Math.hypot(world.x, world.y) > rim + OUTSIDE_DISK_PX / 2 / placingScale();
  };

  // --- Geometry (curvature) ---
  let surfaceOpen = false;
  let lastFamily = 'euclidean';

  /** Bends the plane into the chosen branch; any other geometry starts a new, empty construction, and the
   * current one is kept unless the person agrees to replace it. */
  function chooseGeometry(next: GeometryId): void {
    const target = geometryOf(next);
    if (!engine || !target.available) return;
    if (next === family) return;
    if (snapshot.objects.length && !window.confirm(`Switching to ${target.name} geometry starts a new empty construction. Replace the current one?`)) return;
    const chosen = next === 'spherical' && elliptic ? 'elliptic' : next;
    crossfade();
    engine.new_document(chosen);
    selectedId = null;
    anchorId = null;
    draggingId = null;
    filename = 'untitled.pnm.json';
    if (mode === '3d') { settleSurface(); mode = '2d'; useStored(false); }
    setTool('select');
    status = traitsOf(chosen).welcome;
    refresh();
    space3d?.reloaded();
  }

  // --- The curvature slider ---
  let bendFrame = 0;
  /** The curvature the plane is on its way to, while it is. */
  let bendGoal: number | null = null;
  /** The bend under way was asked for by name, not by dragging the slider: the slider then travels with the plane. */
  let bendNamed = false;
  let bendSlider: HTMLInputElement | null = null;
  /** Which of the two planes of positive curvature the switch is on. */
  let elliptic = false;
  /** While the engine bends, the camera is not moved for it: the figure stays, the plane moves round it. */
  let bending = false;
  /** While an undone or redone bend is played; nothing of it is saved. */
  let previewing = false;
  /** What stopped the last change short, and what was asked for: a curvature, or another flat plane. */
  let blocked: { k: number; elliptic: boolean; plane: PlaneId | null; names: string; ids: number[] } | null = null;
  /** Which of the two lists of flat planes is open. */
  let planeOpen: 'geometry' | 'shape' | null = null;
  /** The camera of the flat plane, and the one it was moved to so that a bent one could be seen whole. */
  let flatView: { was: CanvasView; framed: CanvasView } | null = null;
  let afterimage: HTMLCanvasElement | null = null;

  const eased = (t: number) => t * t * (3 - 2 * t);
  /** Nearly flat is flat. */
  const snapK = (k: number) => (Math.abs(k) <= .04 ? 0 : k);

  function clearBlocked(): void {
    if (blocked && marqueeIds === blocked.ids) marqueeIds = [];
    blocked = null;
  }

  function stopBend(): void {
    if (bendFrame) cancelAnimationFrame(bendFrame);
    bendFrame = 0;
    bendGoal = null;
    bendNamed = false;
  }

  /** Any other input finishes a bend that is still under way. */
  function settleBend(): void {
    if (previewing) endPreview();
    else if (bendGoal !== null) {
      const goal = bendGoal;
      stopBend();
      bend(goal);
    }
  }

  /** Lets what is about to change at once be seen to fade into what comes. */
  function crossfade(): void {
    if (!canvas || !afterimage) return;
    afterimage.width = canvas.width;
    afterimage.height = canvas.height;
    afterimage.getContext('2d')?.drawImage(canvas, 0, 0);
    const timing = { duration: 420, easing: 'ease' };
    afterimage.animate([{ opacity: 1 }, { opacity: 0 }], timing);
    canvas.animate([{ opacity: 0 }, { opacity: 1 }], timing);
  }

  /** Points that stop being anywhere fade out, and those that come back are marked. */
  function animatePresence(before: GeometryObject[], were: PointPositions): void {
    const stay = new Set(snapshot.objects.map((object) => object.id));
    captureGhostFrom(before.filter((object) => !stay.has(object.id) || (isPointObject(object) && were.has(object.id) && !positions.has(object.id))));
    for (const object of snapshot.objects) {
      if (isPointObject(object) && positions.has(object.id) && !were.has(object.id)) pulseAt(positions.get(object.id));
    }
  }

  /** Bends to curvature `k`, stopping short of what has no meaning there, or deleting it when `remove`. */
  function bend(k: number, asElliptic = elliptic, remove = false): void {
    if (!engine || !bendable) return;
    // A Cayley–Klein plane bends by its first number, keeping its lengths like the curved plane.
    if (family === 'cayley_klein') { steer(k, documentT); return; }
    const before = family, objects = snapshot.objects, shown = positions;
    settleModel();
    resetPicks();
    bending = true;
    try {
      const { blockers, loosened } = engine.bend(k, asElliptic, remove);
      refresh(true);
      clearBlocked();
      animatePresence(objects, shown);
      if (!reportBlockers(blockers, { k, elliptic: asElliptic, plane: null })) {
        if (loosened) status = `${loosened} length${loosened === 1 ? '' : 's'} could not be kept: this plane has no room for all of them`;
        else if (family !== before) status = traits.welcome;
      }
      if (!toolAvailable(family, tool)) setTool('select');
      kick();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    } finally {
      bending = false;
    }
  }

  /** Names what stands in the way, lights it up and offers to delete it; false when nothing does. */
  function reportBlockers(blockers: BendReport['blockers'], asked: { k: number; elliptic: boolean; plane: PlaneId | null }): boolean {
    const names = [
      ...snapshot.objects.filter((object) => blockers.objects.includes(object.id)).map(objectTitle),
      ...(blockers.constraints.length ? [`${blockers.constraints.length} constraint${blockers.constraints.length === 1 ? '' : 's'}`] : []),
      ...(blockers.solids.length || blockers.scene ? ['the 3D objects'] : []),
    ];
    if (!names.length) return false;
    const ids = [...blockers.objects];
    blocked = { ...asked, ids, names: names.length > 4 ? `${names.slice(0, 4).join(', ')} and ${names.length - 4} more` : names.join(', ') };
    selectedId = null;
    marqueeIds = ids;
    status = asked.plane ? 'Something here has no meaning on that plane' : 'Something here has no meaning at that curvature';
    return true;
  }

  /** Takes the flat plane to another metric or other sides, deleting what stands in the way when `remove`. */
  function switchPlane(target: PlaneId, remove = false): void {
    if (!engine || !bendable) return;
    settleBend();
    settleModel();
    planeOpen = null;
    const before = family, objects = snapshot.objects, shown = positions;
    anchorId = null;
    draggingId = null;
    resetPicks();
    crossfade();
    try {
      const { blockers } = engine.switch_plane(target, remove);
      refresh();
      clearBlocked();
      animatePresence(objects, shown);
      if (!reportBlockers(blockers, { k: 0, elliptic, plane: target }) && family !== before) status = traits.welcome;
      if (!toolAvailable(family, tool)) setTool('select');
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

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
    if (bendSlider) bendSlider.value = String(documentK);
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

  /** The camera for a named curvature: the whole plane comes into view, and the flat one comes back as it was. */
  function frameBend(target: number): void {
    const near = (a: CanvasView, b: CanvasView) => Math.abs(a.x - b.x) < 1 && Math.abs(a.y - b.y) < 1 && Math.abs(a.zoom - b.zoom) < .002;
    if (target === 0) {
      if (flatView && near(viewTarget ?? view, flatView.framed)) glideTo(flatView.was);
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
    if (size <= .43 * room && size >= .2 * room) return;
    const framed = { x: 0, y: 0, zoom: (.4 * room) / (WORLD_SCALE * radius) };
    flatView = { was: flatView?.was ?? now, framed };
    glideTo(framed);
  }

  /** Bends the plane smoothly to a named curvature, deleting what stands in the way when `remove`. */
  function bendTo(target: number, remove = false): void {
    const kept = flatView;
    beginBend();
    flatView = kept;
    const from = documentK;
    if (from === target && !remove) return;
    const started = performance.now();
    let framed = false;
    bendGoal = target;
    bendNamed = true;
    const step = (now: number): void => {
      const t = Math.max(0, Math.min(1, (now - started) / 900));
      bend(t < 1 ? from + (target - from) * eased(t) : target, elliptic, remove);
      // The size of the boundary is known once the plane is curved.
      if (!framed && (target === 0 || documentK !== 0)) { framed = true; frameBend(target); }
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

  // --- The Cayley–Klein table, the time slider and the folded panel ---
  /** Whether the curvature panel is open or folded into its pill; remembered between visits. */
  let bendOpen = true;
  /** The height of the panel at the bottom, which the Cancel chip of a construction stands above. */
  let bendHeight = 0;
  /** The panel opened by itself to show what stands in the way, and folds again once that is settled. */
  let bendAutoOpened = false;
  let geometryButton: HTMLButtonElement | null = null;
  /** Whether the absolute of a Cayley–Klein plane is drawn, and how far it has faded in. */
  let showAbsolute = false;
  let absoluteP = 0;
  let absoluteCache: { key: string; run: Float64Array } | null = null;
  let timeFrame = 0;
  /** The kind of angle the plane is on its way to, while it is; `timeNamed` when the slider travels with it. */
  let timeGoal: number | null = null;
  let timeNamed = false;
  /** A cell of the table that a switch on the way to it could not reach yet. */
  let pendingCell: CkCell | null = null;
  let cellBusy = false;
  let enteringCk = false;
  let lightCone: LightCone | null = null;
  /** Nearly Newtonian is Newtonian. */
  const snapT = (t: number) => (Math.abs(t) <= .04 ? 0 : t);
  function timeOf(of: string, k2: number | undefined): number {
    return of === 'cayley_klein' ? k2 ?? 1 : of === 'minkowski' ? -1 : 1;
  }
  /** The cell of the table the document is in; none for a glued surface. */
  function currentCell(of: string, k: number, t: number): CkCell | null {
    if (of === 'cayley_klein') return cellOf(k, t);
    if (of === 'minkowski') return cellOf(0, -1);
    return bends(of) ? cellOf(k, 1) : null;
  }
  function planeName(of: string, k: number, t: number, kept = snapshot.geometry): string {
    if (of === 'cayley_klein') return cellOf(k, t).name;
    if (of === 'normed') return gaugeName(kept?.gauge);
    if (of === 'hilbert') return `${kept?.domain?.funk ? 'Funk' : 'Hilbert'} · ${(DOMAINS.find((d) => d.kind === kept?.domain?.kind)?.name ?? 'Triangle').replace('Selected polygon', 'polygon').toLowerCase()}`;
    if (of === 'elliptic') return 'Elliptic';
    if (of === 'spherical') return 'Spherical';
    if (bends(of) || of === 'minkowski') return currentCell(of, k, t)!.name;
    return geometryOf(of).name;
  }
  $: nowCell = currentCell(family, documentK, documentT);
  $: nowName = planeName(family, documentK, documentT, snapshot.geometry);
  $: if (blocked && !bendOpen) { bendOpen = true; bendAutoOpened = true; }
  $: if (!blocked && bendAutoOpened) { bendAutoOpened = false; bendOpen = false; }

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
  function setGauge(kind: 'lp' | 'hexagon' | 'polygon', q: number, polygon?: number): boolean {
    if (!engine || family !== 'normed') return false;
    try {
      const loosened = engine.set_gauge(kind, q, polygon);
      refresh();
      status = loosened ? `${loosened} length${loosened === 1 ? '' : 's'} could not be kept with this norm` : `${gaugeName(snapshot.geometry?.gauge)} — a circle is a copy of its unit circle`;
      redraw();
      return true;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      return false;
    }
  }
  /** Glides the p slider to `q`, the circles changing shape on the way; one undo step. */
  function gaugeTo(q: number): void {
    const from = snapshot.geometry?.gauge?.kind === 'lp' ? snapshot.geometry.gauge.q ?? 0 : null;
    beginGauge();
    if (from === null) { crossfade(); setGauge('lp', q); return; }
    const t0 = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - t0) / 420), e = t < .5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
      gaugeGoal = from + (q - from) * e;
      if (!setGauge('lp', t >= 1 ? q : gaugeGoal) || t >= 1) { gaugeGoal = null; return; }
      gaugeFrame = requestAnimationFrame(step);
    };
    gaugeFrame = requestAnimationFrame(step);
  }
  /** The polygon that is selected, for a drawn unit circle or domain. */
  const selectedPolygon = (): number | undefined => (selectedId !== null && snapshot.objects.find((o) => o.id === selectedId)?.kind.type === 'polygon' ? selectedId : undefined);
  /** Takes the flat plane to a normed one, through K = 0, and gives it the norm. */
  async function chooseNorm(kind: 'lp' | 'hexagon' | 'polygon', q: number): Promise<void> {
    if (!engine) return;
    const polygon = selectedPolygon();
    if (kind === 'polygon' && polygon === undefined) { status = 'Select a polygon first: its shape becomes the unit circle'; return; }
    planeOpen = null;
    if (family !== 'normed') {
      if (!bendable) { chooseGeometry('normed'); if (family !== 'normed') return; }
      else {
        if (bends(family) && documentK !== 0) { bendTo(0); await settled(); if (blocked || documentK !== 0) return; }
        // A Cayley–Klein cell flattens to the Euclidean one first, the way it goes to the Euclidean plane.
        if (family === 'cayley_klein' && (documentK !== 0 || documentT !== 1)) { await glideSignature(0, 1); if (family !== 'cayley_klein' || documentK !== 0) return; }
        switchPlane('normed');
        if (family !== 'normed') return;
      }
    } else if (kind === 'lp' && (snapshot.geometry?.gauge?.kind ?? 'lp') === 'lp') return;
    if (kind === 'lp') { gaugeTo(q); return; }
    const objects = snapshot.objects, shown = positions;
    beginGauge();
    crossfade();
    if (setGauge(kind, q, polygon)) animatePresence(objects, shown);
  }
  /** Gives a Hilbert geometry another domain, or Funk's distance; the figure stays where it is. */
  function setDomain(kind: 'triangle' | 'square' | 'hexagon' | 'disk' | 'polygon', funk: boolean): void {
    if (!engine || family !== 'hilbert') return;
    const polygon = selectedPolygon();
    if (kind === 'polygon' && polygon === undefined) { status = 'Select a convex polygon first: it becomes the domain'; return; }
    crossfade();
    try {
      engine.set_domain(kind, funk, polygon);
      refresh();
      status = `${planeName(family, 0, 1)} — the edge is infinitely far away`;
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function toggleBend(): void {
    const wasOpen = bendOpen;
    bendOpen = !bendOpen;
    bendAutoOpened = false;
    if (!bendOpen) planeOpen = null;
    try { window.localStorage.setItem('pnm-bend-open', String(bendOpen)); } catch { /* Storage may be unavailable. */ }
    // Focus stays with the control that stands where the other one was.
    void tick().then(() => document.querySelector<HTMLElement>(wasOpen ? '.curv-toggle' : '.bend-fold')?.focus());
  }

  function toggleAbsolute(): void {
    showAbsolute = !showAbsolute;
    try { window.localStorage.setItem('pnm-show-absolute', String(showAbsolute)); } catch { /* Storage may be unavailable. */ }
    kick();
  }

  /** The absolute of the plane as it is now: drawn thin, following both sliders. */
  function absoluteRun(): Float64Array | null {
    if (!engine || family !== 'cayley_klein' || absoluteP <= 0) return null;
    const key = `${documentK} ${documentT}`;
    if (absoluteCache?.key !== key) absoluteCache = { key, run: engine.ck_absolute() };
    return absoluteCache.run;
  }

  /** The light cone of the chosen event in a spacetime: it comes in when a point is chosen and goes when none is. */
  function followCone(): void {
    const at = engine && family === 'cayley_klein' && documentT < 0 && selectedId !== null ? positions.get(selectedId) : undefined;
    const now = performance.now();
    const light = at ? engine!.ck_light(at.x, at.y) : null;
    if (at && light && light.length === 4) {
      lightCone = lightCone?.show ? { ...lightCone, x: at.x, y: at.y, light } : { x: at.x, y: at.y, light, t0: now, show: true };
      if (now - lightCone.t0 < 300) kick();
    } else if (lightCone?.show) {
      lightCone = { ...lightCone, show: false, t0: now };
      kick();
    } else if (lightCone && !coneMoving(now)) lightCone = null;
    setLightCone(lightCone);
  }

  /** Moves a Cayley–Klein plane to the signature `(k1, k2)`; what changes is named once a cell is left. */
  function steer(k1: number, k2: number): void {
    if (!engine || family !== 'cayley_klein') return;
    const was = cellOf(documentK, documentT), objects = snapshot.objects, shown = positions;
    try {
      const loosened = engine.set_signature(snapK(k1), snapT(k2));
      refresh(true);
      animatePresence(objects, shown);
      const now = cellOf(documentK, documentT);
      if (loosened) status = `${loosened} length${loosened === 1 ? '' : 's'} could not be kept: this plane has no room for all of them`;
      else if (now !== was) status = `${now.name} (${now.tag}) — ${now.says}`;
      if (!toolAvailable(family, tool)) setTool('select');
      kick();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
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
    engine?.begin_action();
  }

  /** Waits for a bend under way to end. */
  const settled = () => new Promise<void>((done) => { const wait = () => (bendFrame ? requestAnimationFrame(wait) : done()); requestAnimationFrame(wait); });

  /** Takes the plane into the Cayley–Klein geometry, through the flat plane; false when something stood in the way. */
  async function enterCk(): Promise<boolean> {
    if (family === 'cayley_klein') return true;
    if (enteringCk) return false;
    enteringCk = true;
    try {
      if (bends(family) && documentK !== 0) {
        bendTo(0);
        await settled();
        if (blocked || documentK !== 0) return false;
      }
      switchPlane('cayley_klein');
      return family === 'cayley_klein';
    } finally {
      enteringCk = false;
    }
  }

  /** The plane follows the time slider smoothly, however far it is asked to go at once. */
  async function easeTime(goal: number): Promise<void> {
    timeGoal = goal;
    timeNamed = false;
    if (timeFrame || enteringCk) return;
    if (family !== 'cayley_klein') {
      if (!(await enterCk())) { stopTime(); return; }
      engine?.begin_action();
    }
    let at = documentT, last = performance.now();
    const step = (now: number): void => {
      if (timeGoal === null) return;
      at += (timeGoal - at) * (1 - Math.exp(-Math.max(0, Math.min(48, now - last)) / 80));
      last = now;
      if (Math.abs(timeGoal - at) < .006) at = timeGoal;
      const target = timeGoal;
      steer(documentK, at);
      if (family !== 'cayley_klein' || at === target) { stopTime(); return; }
      timeFrame = requestAnimationFrame(step);
    };
    timeFrame = requestAnimationFrame(step);
  }

  /** Both numbers travel together to `(k1, k2)`, the sliders with them; one undo step. */
  function glideSignature(k1: number, k2: number, ms = 900): Promise<void> {
    return new Promise((done) => {
      stopTime();
      stopBend();
      if (!engine || family !== 'cayley_klein' || (documentK === k1 && documentT === k2)) { done(); return; }
      engine.begin_action();
      const [fromK, fromT] = [documentK, documentT], started = performance.now();
      timeGoal = k2;
      timeNamed = true;
      const step = (now: number): void => {
        const t = Math.max(0, Math.min(1, (now - started) / ms)), e = eased(t);
        steer(fromK + (k1 - fromK) * e, fromT + (k2 - fromT) * e);
        if (family !== 'cayley_klein' || t >= 1) { stopTime(); done(); return; }
        timeFrame = requestAnimationFrame(step);
      };
      timeFrame = requestAnimationFrame(step);
    });
  }

  /** The time slider's named stops. */
  async function timeTo(target: number): Promise<void> {
    if (!(await enterCk())) return;
    await glideSignature(documentK, target);
  }

  /** Goes to a cell of the table: K and time slide there together, and through the flat plane between two
   * geometries, so that nothing changes at once. The cells that were geometries before keep being those. */
  async function pickCell(cell: CkCell): Promise<void> {
    if (!engine || cellBusy) return;
    // From projective geometry a cell starts a new plane, as switching geometry always does.
    if (family === 'projective') { chooseGeometry('euclidean'); if (family === 'projective') return; }
    cellBusy = true;
    pendingCell = cell;
    try {
      if (cell.plane === 'hyperbolic' || cell.plane === 'euclidean' || cell.plane === 'spherical') {
        if (family === 'cayley_klein') {
          await glideSignature(0, 1);
          if (family !== 'cayley_klein' || documentK !== 0) return;
          switchPlane('euclidean');
        } else if (!bends(family)) switchPlane('euclidean');
        if (blocked || !bends(family)) return;
        if (cell.k1 !== documentK) { bendTo(cell.k1); await settled(); }
        return;
      }
      if (!(await enterCk()) || blocked) return;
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
    const { k, elliptic: asElliptic, plane } = blocked;
    if (plane) {
      switchPlane(plane, true);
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

  /** Plays the way from the curvature `from` to the one the document has just come back to. */
  function playBend(from: number): void {
    const to = documentK, asElliptic = elliptic;
    const started = performance.now();
    previewing = true;
    const step = (now: number): void => {
      const t = Math.max(0, Math.min(1, (now - started) / 650));
      if (t >= 1) { endPreview(); return; }
      bending = true;
      try {
        engine!.bend_preview(from + (to - from) * eased(t), asElliptic);
        refresh();
      } finally {
        bending = false;
      }
      bendFrame = requestAnimationFrame(step);
    };
    step(started);
  }

  function endPreview(): void {
    if (!engine || !previewing) return;
    stopBend();
    const objects = snapshot.objects, shown = positions;
    bending = true;
    try {
      engine.end_turn();
      previewing = false;
      refresh();
      animatePresence(objects, shown);
    } finally {
      bending = false;
    }
  }

  /** Shows how an undo or a redo changed the document. */
  function animateHistory(before: GeometryObject[], k: number, was: string): void {
    // A Cayley–Klein plane keeps its points where they are: what its signature changed fades across.
    if (isChart(family) || isChart(was)) { crossfade(); animateDiff(before); return; }
    if (bendable && documentK !== k) { playBend(k); return; }
    if (family !== was) crossfade();
    animateDiff(before);
  }

  /** The view that shows the whole of a model, or the middle of one that has no end. */
  function frameOf(name: string): CanvasView {
    const rect = canvas.getBoundingClientRect();
    const frame = modelFrame(name);
    // A bent plane is drawn as large as the unit and the curvature make it.
    const larger = engine?.curvature_rim() ?? 1;
    const zoom = (frame.share * Math.min(rect.width, rect.height)) / (WORLD_SCALE * larger);
    return { x: -frame.x * larger * zoom * WORLD_SCALE, y: frame.y * larger * zoom * WORLD_SCALE, zoom };
  }

  /** Brings the model into view whenever the document's geometry changes. */
  function followGeometry(): void {
    if (family === lastFamily) return;
    const previous = lastFamily;
    lastFamily = family;
    // While the plane bends, the camera is moved by the bend or not at all.
    if (!canvas || bending) return;
    // Another metric is the same plane: the figure stays where it is.
    const open = (of: string) => of === 'euclidean' || of === 'minkowski' || of === 'cayley_klein' || of === 'normed';
    if (snapshot.objects.length && open(previous) && open(family)) return;
    glideTo(curved && !open(family) ? frameOf(model) : { x: 0, y: 0, zoom: 1 });
  }

  // Changing model: the figure is seen to turn from one picture into the other, and any input finishes it at once.
  let turning: { frame: number } | null = null;

  function switchModel(next: string): void {
    settleModel();
    if (!engine || !MODELS[geometryOf(family).id] || next === model) return;
    const from = model;
    engine.set_model(next);
    anchorId = null;
    resetPicks();
    engine.model_frame(from, 0);
    turning = { frame: 0 };
    refresh();
    const started = performance.now();
    const step = (now: number): void => {
      if (!turning || !engine) return;
      const t = Math.min(1, (now - started) / 700);
      if (t >= 1) { settleModel(); return; }
      engine.model_frame(from, t * t * (3 - 2 * t));
      refreshGeometry();
      redraw();
      turning.frame = requestAnimationFrame(step);
    };
    turning = { frame: requestAnimationFrame(step) };
    status = `${modelOf(next).name} model · ${modelOf(next).note}`;
    // Some models stand elsewhere or need more room than others, so the view travels with the figure.
    const [before, after] = [modelFrame(from), modelFrame(next)];
    if (before.share !== after.share || before.y !== after.y) glideTo(frameOf(next));
  }

  function settleModel(): void {
    if (!turning || !engine) return;
    cancelAnimationFrame(turning.frame);
    turning = null;
    engine.end_model_frame();
    refresh();
  }

  /** Switches a projective document between its disk and its affine chart: the same document, drawn differently. */
  function toggleProjectiveView(): void {
    if (!engine || !proj) return;
    const toDisk = !projDisk;
    engine.set_model(toDisk ? 'projective_disk' : 'projective_homogeneous');
    anchorId = null;
    resetPicks();
    refresh();
    const rect = canvas.getBoundingClientRect();
    glideTo(toDisk ? { x: 0, y: 0, zoom: (0.42 * Math.min(rect.width, rect.height)) / WORLD_SCALE } : { x: 0, y: 0, zoom: 1 });
    status = toDisk ? 'Disk view · the rim is the line at infinity and opposite rim points are one point' : 'Chart view · points at infinity sit on the rim of the screen';
  }

  /** The 3D views work in the coordinates the document is kept in, the flat view in those of its model. */
  function useStored(stored: boolean): void {
    if (!engine) return;
    engine.show_stored(stored);
    const shown = stored && hyper ? surface : 'ball';
    engine.set_surface(shown, shown, 1);
    onSurface = shown !== 'ball';
    round = traits.globe || onSurface || (stored && !!traits.sheet);
    refreshGeometry();
  }

  /** What is said on arriving at a surface. */
  function surfaceStatus(): string {
    const hidden = engine?.surface_hidden_points() ?? 0;
    const about = surface === 'hyperboloid' ? 'The hyperboloid · the plane as a sheet of space-time, lines cut by planes through the point below'
      : surface === 'pseudosphere' ? 'The pseudosphere · a strip of the plane rolled into a horn, lines wind round it'
      : 'The hemisphere · lines are upright half circles, seen from above they are the Klein chords';
    return `${about}${hidden ? ` · ${hidden} ${hidden === 1 ? 'point lies' : 'points lie'} beyond the part shown` : ' · build and move points on it · drag to orbit'}`;
  }

  /** How far the view looks down into the hyperboloid: past its walls, which rise at about 40° to the rim. */
  const BOWL_PITCH = 0.85;

  // Changing surface: the plane is seen to rise or fall from the one shape into the other.
  let rising: { frame: number } | null = null;

  function switchSurface(next: SurfaceId): void {
    surfaceOpen = false;
    settleSurface();
    if (!engine || !hyper || mode !== '3d' || next === surface) return;
    const from = surface;
    surface = next;
    setTool('select');
    selectedId = null;
    marqueeIds = [];
    onSurface = true;
    round = true;
    plane3d = [];
    // The zoom goes evenly from the one surface's to the other's: what passes between them is not fitted.
    const fitFrom = space3d?.fitted() ?? 3;
    engine.set_surface(next, next, 1);
    const fitTo = space3d?.fitFor(next) ?? fitFrom;
    space3d?.holdFit(fitFrom);
    engine.set_surface(from, next, 0);
    space3d?.sync(false);
    const started = performance.now();
    // Between the pseudosphere and a surface other than the hemisphere the plane goes by way of it.
    const long = (from === 'pseudosphere' && next !== 'hemisphere') || (next === 'pseudosphere' && from !== 'hemisphere');
    const duration = long ? 1800 : 1200;
    // The hyperboloid is a deep, solid bowl: the view rises to look into it, and comes down again after it.
    const orbit = space3d?.getOrbit();
    const pitchTo = next === 'hyperboloid' ? Math.max(orbit?.pitch ?? 0, BOWL_PITCH) : from === 'hyperboloid' ? Math.min(orbit?.pitch ?? 0, 0.45) : orbit?.pitch ?? 0;
    const step = (now: number): void => {
      if (!rising || !engine) return;
      const t = Math.min(1, Math.max(0, (now - started) / duration));
      const eased = t * t * (3 - 2 * t);
      if (orbit) space3d?.setOrbit(orbit.yaw, orbit.pitch + (pitchTo - orbit.pitch) * eased, orbit.zoom);
      if (t >= 1) { settleSurface(); return; }
      engine.set_surface(from, next, eased);
      space3d?.holdFit(fitFrom + (fitTo - fitFrom) * eased);
      space3d?.sync(false);
      rising.frame = requestAnimationFrame(step);
    };
    rising = { frame: requestAnimationFrame(step) };
    status = `${surfaceOf(next).name} · ${surfaceOf(next).note}`;
  }

  function settleSurface(): void {
    if (!rising || !engine) return;
    cancelAnimationFrame(rising.frame);
    rising = null;
    space3d?.holdFit(null);
    engine.set_surface(surface, surface, 1);
    onSurface = surface !== 'ball';
    round = traits.globe || onSurface;
    // The same figure as the last frame of the turn: nothing is to draw itself in or fade out.
    refreshSpace(false);
    status = surfaceStatus();
    space3d?.announce(status);
  }

  function setMode(next: '2d' | '3d'): void {
    if (next === '3d' && traitsOf(family).space === false) { status = 'This plane has no 3D view'; return; }
    settleSurface();
    if (next === '3d') {
      mode = '3d';
      useStored(true);
      setTool('select');
      refreshSpace();
      status = hyper ? surfaceStatus() : traits.globe || traits.sheet ? traits.inSpace : spaceItems ? 'Drag to orbit · scroll to zoom · pick a tool on the left to build in 3D' : 'Empty 3D space — pick a tool on the left and click to place points';
    } else {
      mode = '2d';
      useStored(false);
      readShadows();
      setTool('select');
      status = 'Back to the 2D construction';
      kick();
    }
  }

  // --- Parameters (sliders) ---
  interface ParameterInfo { name: string; value: number; min: number; max: number; }
  let parameters: ParameterInfo[] = [];

  function readParameters(): void {
    if (!engine) return;
    try { parameters = JSON.parse(engine.parameters_json()); } catch { parameters = []; }
  }

  function changeParameter(parameter: ParameterInfo, value: number): void {
    if (!engine || !Number.isFinite(value)) return;
    try {
      engine.set_parameter(parameter.name, value, Math.min(parameter.min, value), Math.max(parameter.max, value));
      readParameters();
      invalidateImplicit();
      scheduleSave();
      kick();
      if (mode === '3d') space3d?.sync(false);
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  // --- Keyboard shortcuts ---
  let keysOpen = false;
  const KEYS: [string, string][] = [
    ['Space + drag', 'Pan (also middle or right drag)'], ['Scroll, + , −', 'Zoom'], ['0', 'Fit to the construction'],
    ['Ctrl K', 'Command palette'], ['Right click', 'Actions on an object'], ['Ctrl D', 'Duplicate the selection'],
    ['Ctrl Z', 'Undo'], ['Ctrl Y', 'Redo'], ['Ctrl S', 'Save'], ['Ctrl A', 'Select all'], ['Delete', 'Delete the selection'],
    ['Esc', 'Cancel'], ['Enter', 'Finish a polygon'], ['⇧ drag', 'Select an area'], ['G', 'Snap to grid'], ['O', 'Snap to objects'],
    ['⇧ G', 'Grid'], ['⇧ A', 'Axes'], ['⇧ K', 'Open or fold the curvature panel'], ['?', 'This list'],
  ];
  const TOOL_KEYS = TOOL_META.filter((item) => item.shortcut);

  // --- Reference of the formula language ---
  interface DocEntry { name: string; aliases: string[]; signature: string; doc: string; }
  let referenceOpen = false;
  let reference: { functions: DocEntry[]; constants: [string, string, string][] } | null = null;
  let referenceFilter = '';
  function openReference(): void {
    if (engine && !reference) {
      try { reference = JSON.parse(engine.function_reference()); } catch { reference = null; }
    }
    referenceOpen = true;
  }
  $: referenceRows = (reference?.functions ?? []).filter((f) => {
    const q = referenceFilter.trim().toLowerCase();
    return !q || f.name.includes(q) || f.aliases.some((a) => a.includes(q)) || f.doc.toLowerCase().includes(q);
  });

  // --- Function graphs ---
  interface Suggestion { name: string; kind: string; signature: string; doc: string; insert: string; }
  let suggestions: Suggestion[] = [];
  let suggestIndex = 0;
  let formulaError = '';
  let formulaInput: HTMLInputElement;

  function currentWord(): { word: string; start: number } {
    const caret = formulaInput?.selectionStart ?? formula.length;
    const match = /[A-Za-zα-ωΑ-Ω_][A-Za-z0-9_α-ωΑ-Ω]*$/.exec(formula.slice(0, caret));
    return match ? { word: match[0], start: caret - match[0].length } : { word: '', start: caret };
  }

  function updateSuggestions(): void {
    if (!engine) return;
    const { word } = currentWord();
    try {
      suggestions = word ? JSON.parse(engine.suggest(word, 7)) : [];
      suggestIndex = 0;
      const check = JSON.parse(engine.check_expression(formula));
      formulaError = check.ok || !formula.trim() ? '' : `${check.message}${check.suggestion ? ` — did you mean ${check.suggestion}?` : ''}`;
    } catch { suggestions = []; }
  }

  function acceptSuggestion(item: Suggestion): void {
    const { start } = currentWord();
    const caret = formulaInput?.selectionStart ?? formula.length;
    formula = formula.slice(0, start) + item.insert + formula.slice(caret);
    suggestions = [];
    const at = start + item.insert.length;
    queueMicrotask(() => { formulaInput?.focus(); formulaInput?.setSelectionRange(at, at); updateSuggestions(); });
  }

  function formulaKey(event: KeyboardEvent): void {
    if (suggestions.length) {
      if (event.key === 'ArrowDown') { event.preventDefault(); suggestIndex = (suggestIndex + 1) % suggestions.length; return; }
      if (event.key === 'ArrowUp') { event.preventDefault(); suggestIndex = (suggestIndex + suggestions.length - 1) % suggestions.length; return; }
      if (event.key === 'Tab' || (event.key === 'Enter' && currentWord().word !== suggestions[suggestIndex].name)) { event.preventDefault(); acceptSuggestion(suggestions[suggestIndex]); return; }
      if (event.key === 'Escape') { suggestions = []; return; }
    }
    if (event.key === 'Enter') addFunction();
  }

  let formula = 'sin(x)';
  function addFunction(): void {
    if (!engine) return;
    try {
      selectedId = engine.add_formula(formula);
      suggestions = [];
      formulaError = '';
      status = formula.includes('=') && !/^\s*(y|\w+\(x\))\s*=/.test(formula) ? `Curve ${formula}` : `Graph of ${formula}`;
      refresh();
      startReveal(selectedId);
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  // --- Presentation timeline (deterministic: the frame is a pure function of the time) ---
  type Easing = 'smooth' | 'linear' | 'in' | 'out';
  interface TimelineStep { action: 'show' | 'hide' | 'highlight' | 'draw' | 'indicate' | 'camera' | 'orbit' | 'wait' | 'param'; targets?: number[]; duration_ms: number; camera?: { x: number; y: number; zoom: number }; orbit?: { yaw: number; pitch: number; zoom: number }; caption?: string; param?: string; from?: number; to?: number; easing?: Easing }
  let presenting = false;
  let playing = false;
  let timelineSteps: TimelineStep[] = [];
  let presentTime = 0;
  let presentTotal = 0;
  let presentCaption = '';
  let timelineAlpha: Map<number, number> | null = null;
  let timelineHighlight: number[] = [];
  let timelineDraw: Map<number, number> | null = null;
  let timelineIndicate: Map<number, number> | null = null;
  let baseView: CanvasView = { x: 0, y: 0, zoom: 1 };
  let baseOrbit = { yaw: 0.9, pitch: 0.45, zoom: 1 };
  let playStart = 0;
  let playHandle = 0;

  function syncTimeline(): void {
    if (!engine) return;
    try { engine.set_timeline(JSON.stringify(timelineSteps)); timelineSteps = JSON.parse(engine.timeline_json()); scheduleSave(); }
    catch (error) {
      status = error instanceof Error ? error.message : String(error);
      // Show what the engine kept, not the rejected edit.
      try { timelineSteps = JSON.parse(engine.timeline_json()); } catch { /* keep what is shown */ }
    }
    presentTotal = timelineSteps.reduce((sum, step) => sum + step.duration_ms, 0);
    if (presenting) showFrame(Math.min(presentTime, presentTotal));
  }

  function addStep(action: TimelineStep['action']): void {
    const step: TimelineStep = { action, duration_ms: action === 'camera' ? 1200 : action === 'wait' ? 800 : action === 'draw' ? 1500 : action === 'indicate' ? 900 : 700 };
    if (action === 'camera') step.camera = { x: view.x, y: view.y, zoom: view.zoom };
    if (action === 'show' || action === 'hide' || action === 'highlight' || action === 'draw' || action === 'indicate') {
      if (selectedId === null) { status = 'Select an object first'; return; }
      step.targets = [selectedId];
    }
    timelineSteps = [...timelineSteps, step];
    syncTimeline();
  }

  /** A 3D step: turn the view to where it is now, or spin once around from where the last orbit step (or the view) left it. */
  function addOrbitStep(spin: boolean): void {
    const last = [...timelineSteps].reverse().find((step) => step.action === 'orbit' && step.orbit)?.orbit;
    const now = last ?? space3d?.getOrbit() ?? baseOrbit;
    const orbit = spin ? { ...now, yaw: now.yaw + Math.PI * 2 } : space3d?.getOrbit() ?? now;
    timelineSteps = [...timelineSteps, { action: 'orbit', orbit, easing: spin ? 'linear' : 'smooth', duration_ms: spin ? 6000 : 1500 }];
    syncTimeline();
  }

  /** A camera step that centres the selected object (all its defining points) at the current zoom. */
  function addFocusStep(): void {
    const object = snapshot.objects.find((o) => o.id === selectedId);
    if (!object) { status = 'Select an object first'; return; }
    const ids = isPointObject(object) ? [object.id] : Object.values(object.kind.data as Record<string, unknown>).flat().filter((v): v is number => typeof v === 'number');
    const spots = ids.map((id) => positions.get(id)).filter((p): p is Vec2 => !!p);
    if (!spots.length) { status = 'Nothing to focus on'; return; }
    const cx = spots.reduce((a, p) => a + p.x, 0) / spots.length;
    const cy = spots.reduce((a, p) => a + p.y, 0) / spots.length;
    timelineSteps = [...timelineSteps, { action: 'camera', duration_ms: 1200, camera: { x: -cx * 52 * view.zoom, y: cy * 52 * view.zoom, zoom: view.zoom }, caption: undefined }];
    syncTimeline();
  }

  // A slider run from one value to another over time (the "animate a value" step).
  let animName = '';
  let animFrom = 0;
  let animTo = 1;
  let animSeconds = 2;
  let animEasing: Easing = 'smooth';
  $: if (parameters.length && !parameters.some((p) => p.name === animName)) { animName = parameters[0].name; animFrom = parameters[0].min; animTo = parameters[0].max; }

  function addParamStep(): void {
    if (!animName || !Number.isFinite(animFrom) || !Number.isFinite(animTo)) { status = 'Choose a slider and two numbers'; return; }
    const step: TimelineStep = { action: 'param', param: animName, from: animFrom, to: animTo, easing: animEasing, duration_ms: Math.round(Math.min(60, Math.max(.05, animSeconds || 2)) * 1000) };
    timelineSteps = [...timelineSteps, step];
    syncTimeline();
  }

  function describeStep(step: TimelineStep): string {
    if (step.action === 'param') return `${step.param}: ${step.from} → ${step.to} (${step.easing ?? 'smooth'})`;
    if (step.action === 'orbit' && step.orbit) return `orbit: yaw ${Math.round(step.orbit.yaw * 180 / Math.PI)}°, pitch ${Math.round(step.orbit.pitch * 180 / Math.PI)}°, ×${step.orbit.zoom.toFixed(2)}`;
    return `${step.action}${step.targets ? ` #${step.targets.join(', #')}` : ''}`;
  }

  /** The sliders as they were before presenting, so leaving the presentation puts them back. */
  let baseParameters: ParameterInfo[] = [];

  function removeStep(index: number): void { timelineSteps = timelineSteps.filter((_, i) => i !== index); syncTimeline(); }

  function showFrame(time: number): void {
    if (!engine) return;
    const frameData = JSON.parse(engine.timeline_frame(Math.round(time), baseView.x, baseView.y, baseView.zoom, baseOrbit.yaw, baseOrbit.pitch, baseOrbit.zoom));
    presentTime = frameData.time_ms;
    timelineAlpha = new Map(Object.entries(frameData.alpha as Record<string, number>).map(([id, a]) => [Number(id), a]));
    timelineDraw = new Map(Object.entries((frameData.draw ?? {}) as Record<string, number>).map(([id, k]) => [Number(id), k]));
    timelineIndicate = new Map(Object.entries((frameData.indicate ?? {}) as Record<string, number>).map(([id, k]) => [Number(id), k]));
    // An indicated object is also lit, so it takes the accent colour while it flashes.
    timelineHighlight = [...frameData.highlight, ...timelineIndicate.keys()];
    presentCaption = frameData.caption ?? '';
    const driven = Object.entries((frameData.params ?? {}) as Record<string, number>).filter(([name]) => parameters.some((p) => p.name === name));
    if (driven.length) {
      for (const [name, value] of driven) {
        const p = parameters.find((q) => q.name === name)!;
        try { engine.set_parameter(name, value, Math.min(p.min, value), Math.max(p.max, value)); } catch { /* a slider that no longer exists */ }
      }
      readParameters();
      invalidateImplicit();
      if (mode === '3d') space3d?.sync(false);
    }
    if (frameData.orbit && mode === '3d') space3d?.setOrbit(frameData.orbit.yaw, frameData.orbit.pitch, frameData.orbit.zoom);
    if (frameData.camera) { view = { ...frameData.camera }; viewTarget = null; }
    kick();
  }

  /** Plays the whole timeline from the start while the canvases are recorded, then saves the video. */
  let recording: Recording | null = null;
  async function recordVideo(): Promise<void> {
    if (recording) { await endRecording(false); return; }
    if (!presentTotal) { status = 'Add a step to the timeline first'; return; }
    try {
      recording = startRecording({
        layers: () => [cosmosCanvas, mode === '3d' ? document.querySelector<HTMLCanvasElement>('canvas.space3d') : canvas],
        caption: () => presentCaption,
        background: getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() || '#000000',
      });
    } catch (error) { status = error instanceof Error ? error.message : String(error); return; }
    cancelAnimationFrame(playHandle);
    playing = false;
    showFrame(0);
    togglePlay();
    status = 'Recording the presentation…';
  }

  /** Stops recording; the video is saved unless it was cancelled. */
  async function endRecording(save: boolean): Promise<void> {
    const active = recording;
    if (!active) return;
    recording = null;
    const { blob, extension } = await active.stop();
    if (save && !blob.size) { status = 'The browser produced no video: try a longer presentation'; return; }
    if (save) downloadFile(blob, blob.type, `${filename.replace(/\.(pnm\.json|json|ggb)$/i, '') || 'presentation'}.${extension}`);
    status = save ? `Video saved · ${(blob.size / 1_048_576).toFixed(1)} MB` : 'Recording cancelled';
  }

  function startPresenting(): void {
    presenting = true;
    baseView = { ...view };
    baseParameters = parameters.map((p) => ({ ...p }));
    baseOrbit = space3d?.getOrbit() ?? baseOrbit;
    if (engine) timelineSteps = JSON.parse(engine.timeline_json());
    syncTimeline();
    showFrame(0);
  }

  function stopPresenting(): void {
    void endRecording(false);
    cancelAnimationFrame(playHandle);
    playing = false;
    presenting = false;
    timelineAlpha = null;
    timelineHighlight = [];
    timelineDraw = null;
    timelineIndicate = null;
    presentCaption = '';
    view = { ...baseView };
    viewTarget = null;
    if (mode === '3d') space3d?.setOrbit(baseOrbit.yaw, baseOrbit.pitch, baseOrbit.zoom);
    if (engine && baseParameters.length) {
      for (const p of baseParameters) { try { engine.set_parameter(p.name, p.value, p.min, p.max); } catch { /* removed meanwhile */ } }
      readParameters();
      invalidateImplicit();
      if (mode === '3d') space3d?.sync(false);
    }
    kick();
  }

  function togglePlay(): void {
    if (playing) { cancelAnimationFrame(playHandle); playing = false; void endRecording(false); return; }
    playing = true;
    const from = presentTime >= presentTotal ? 0 : presentTime;
    playStart = performance.now() - from;
    const tick = (now: number) => {
      const t = now - playStart;
      showFrame(Math.min(t, presentTotal));
      if (t >= presentTotal) {
        playing = false;
        // A moment on the last frame, so its animations finish in the video.
        if (recording) { const active = recording; setTimeout(() => { if (recording === active) void endRecording(true); }, 600); }
        return;
      }
      playHandle = requestAnimationFrame(tick);
    };
    playHandle = requestAnimationFrame(tick);
  }

  function scrub(value: number): void { void endRecording(false); cancelAnimationFrame(playHandle); playing = false; showFrame(value); }

  let lastDrag: { x: number; y: number } | null = null;
  let picked: number[] = [];
  let createdByTool: number[] = [];
  let angleDegrees = 90;
  let rapidityValue = 0.5;
  let dilationFactor = 2;
  let radiusValue = 2;
  let sidesValue = 5;
  let distanceValue = 3;
  let solveReport: SolveReport | null = null;
  // In 3D the three tools that need a number take it from the same boxes.
  const PARAM_3D: Partial<Record<Tool, 'angle' | 'factor' | 'radius'>> = { rotate: 'angle', dilate: 'factor', circle_radius: 'radius' };
  $: multi = mode === '3d' && !round ? (PARAM_3D[tool] ? ({ param: PARAM_3D[tool] } as unknown as MultiTool) : null) : (MULTI_TOOLS[tool] ?? null);
  const pickCount = (spec: MultiTool) => (spec.picks.length ? spec.picks.length : Infinity);

  function resetPicks(): void { picked = []; createdByTool = []; anchorId = null; }

  function applyMulti(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    if (!engine) return;
    const spec = MULTI_TOOLS[tool];
    if (tool === 'tangent_at') { tangentAtClick(position, pointId); return; }
    const expected = spec.picks[picked.length] ?? 'point';
    const hitCurve = () => curveAt(position);
    let target = expected === 'point' ? pointId : expected === 'any' ? (pointId ?? hitCurve()) : hitCurve();
    try {
      // A polygon is closed by clicking its first vertex again.
      if (tool === 'polygon' && target !== null && target === picked[0] && picked.length >= 3) { finishMulti(); return; }
      if (target === null && expected !== 'curve') {
        if (outsideDisk(position.world)) { status = DISK_HINT; return; }
        const [x, y] = snapWorld(position.world.x, position.world.y, null);
        target = engine.add_point(x, y);
        createdByTool.push(target);
        refresh();
        pulseAt({ x, y });
      }
      if (target === null) { status = spec.noun === 'measurement' ? spec.prompts[Math.min(picked.length, spec.prompts.length - 1)] : 'Click a line, segment or ray'; return; }
      if (picked.includes(target)) { status = 'Choose a different object'; return; }
      picked = [...picked, target];
      selectedId = target;
      anchorId = target;
      if (picked.length >= pickCount(spec)) { finishMulti(); return; }
      status = `#${target} chosen · ${spec.prompts[Math.min(picked.length, spec.prompts.length - 1)]}`;
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      resetPicks();
    }
  }

  /**
   * A point, or a whole figure, carried over by a transformation: each defining point is moved with `move`
   * and the figure is rebuilt on the images, so it follows when the original is dragged.
   * `scale` is the factor of a dilation (a circle given by its radius scales with it).
   */
  function carryOver(e: PnmEngine, id: number, move: (point: number) => number, scale?: number): number {
    const object = snapshot.objects.find((o) => o.id === id);
    if (!object || isPointObject(object)) return move(id);
    const images = new Map<number, number>();
    const image = (point: number) => {
      let made = images.get(point);
      if (made === undefined) { made = move(point); images.set(point, made); createdByTool.push(made); }
      return made;
    };
    const k = object.kind;
    switch (k.type) {
      case 'segment': return e.add_segment(image(k.data.start), image(k.data.end));
      case 'line': return e.add_line(image(k.data.start), image(k.data.end));
      case 'ray': return e.add_ray(image(k.data.start), image(k.data.through));
      case 'polygon': return e.add_polygon(k.data.vertices.map(image));
      case 'circle': return e.add_circle(image(k.data.center), image(k.data.through));
      case 'circle_radius': return e.add_circle_radius(image(k.data.center), k.data.radius * (scale ?? 1));
      default: throw new Error('Only points, segments, lines, rays, polygons and circles can be transformed as a whole');
    }
  }

  /** Tangent at a point of a curve: click a point that is attached to a circle or conic, or click the curve itself and a point is put there. */
  function tangentAtClick(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    if (!engine) return;
    const attached = pointId !== null && snapshot.objects.some((o) => o.id === pointId && o.kind.type === 'point_on');
    if (attached) { picked = [pointId!]; finishMulti(); return; }
    const host = curveAt(position);
    if (host === null) { status = 'Click a circle or conic, or a point on one'; return; }
    // A free point that sits on the curve is where the tangent goes; otherwise the click itself.
    const near = (pointId !== null && positions.get(pointId)) || position.world;
    try {
      const made = engine.add_point_on(host, near.x, near.y);
      createdByTool.push(made);
      picked = [made];
      finishMulti();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      resetPicks();
    }
  }

  // The sphere turning to bring a point to the centre: frames are shown first, then the turn is made as
  // one undo step. Any input in between finishes it at once.
  let turn: { on: number; frame: number } | null = null;

  function turnSphere(on: number): void {
    settleTurn();
    settleModel();
    if (!engine) return;
    engine.turn_sphere_frame(on, 0); // refuses here when the turn cannot be made
    const started = performance.now();
    const step = (now: number): void => {
      if (!turn || !engine) return;
      const t = Math.min(1, (now - started) / 700);
      if (t >= 1) { settleTurn(); return; }
      engine.turn_sphere_frame(on, t * t * (3 - 2 * t));
      refresh();
      turn.frame = requestAnimationFrame(step);
    };
    turn = { on, frame: requestAnimationFrame(step) };
  }

  function settleTurn(): void {
    if (!turn || !engine) return;
    const { on, frame } = turn;
    turn = null;
    cancelAnimationFrame(frame);
    try { engine.recentre_sphere(on); } catch (error) { engine.end_turn(); status = error instanceof Error ? error.message : String(error); }
    refresh();
  }

  function finishMulti(): void {
    if (!engine) return;
    const spec = MULTI_TOOLS[tool];
    try {
      const param = spec.param === 'angle' ? angleDegrees : spec.param === 'factor' ? dilationFactor : spec.param === 'radius' ? radiusValue : spec.param === 'distance' ? distanceValue : spec.param === 'sides' ? sidesValue : spec.param === 'rapidity' ? rapidityValue : 0;
      if (spec.constraint) {
        const report = JSON.parse(engine.add_constraint(spec.constraint, picked, param)) as SolveReport;
        solveReport = report;
        status = report.applied ? report.message : `Not added — ${report.message}`;
        resetPicks();
        refresh();
        return;
      }
      const used = [...picked];
      selectedId = spec.build(engine, picked, param);
      status = spec.done ? spec.done(used) : `Created ${spec.noun} #${selectedId}`;
      resetPicks();
      cursorWorld = null;
      refresh();
      const created = snapshot.objects.find((object) => object.id === selectedId);
      if (created && !isPointObject(created)) startReveal(selectedId);
      else pulseAt(selectedId === null ? undefined : positions.get(selectedId));
      if (isTransform(created)) startMorph(selectedId);
    } catch (error) {
      // Do not leave points the tool created itself behind when the construction is impossible.
      const uneven = (tool === 'ellipse' || tool === 'hyperbola') && documentT <= 0;
      for (const id of createdByTool.reverse()) { try { engine.delete_object(id); } catch { /* already gone */ } }
      status = uneven && documentT !== 0 ? `No ${spec.noun} there: its point must be time-like from both foci, or space-like from both`
        : uneven ? `No ${spec.noun} there: only times count here, so its point must be ${tool === 'ellipse' ? 'before or after both foci' : 'between the two foci'} in time`
        : error instanceof Error ? error.message : String(error);
      resetPicks();
      refresh();
    }
  }

  let rapidityCache: { snapshot: Construction; positions: PointPositions; angles: ReturnType<typeof readHyperbolicAngles> } | null = null;
  let gridCache: { key: string; grid: Float64Array; polar: Float64Array } | null = null;

  /** The grid of the curved plane out to the far corner of the screen, and its rim. */
  function bentPlane(): BentPlane {
    const rect = canvas.getBoundingClientRect();
    const scale = WORLD_SCALE * view.zoom;
    const extent = Math.ceil(Math.hypot(rect.width / 2 + Math.abs(view.x), rect.height / 2 + Math.abs(view.y)) / scale);
    // Both grids are kept while one gives way to the other; only the one in use is made otherwise.
    const key = `${documentK} ${engine!.curvature_rim()} ${extent} ${view.zoom} ${polarP > 0} ${polarP < 1}`;
    if (gridCache?.key !== key) gridCache = { key, grid: polarP < 1 ? engine!.curvature_grid(extent, scale) : new Float64Array(0), polar: polarP > 0 ? engine!.curvature_polar_grid(extent, scale) : new Float64Array(0) };
    return { grid: gridCache.grid, polar: gridCache.polar, polarMix: polarP, rim: (documentK < 0 ? -1 : 1) * (engine!.curvature_rim() ?? 0), k: documentK, closed: family === 'elliptic' };
  }

  /** The rectangle of a glued surface and the copies of it that reach the screen. */
  function gluedView(): GluedView {
    const [width, height, twisted, strip] = engine!.glued_domain();
    return { width, height, twisted: !!twisted, strip: !!strip };
  }

  let mcCache: { snapshot: Construction; positions: PointPositions; zoom: number } | null = null;
  let hcCache: { snapshot: Construction; positions: PointPositions; zoom: number; runs: Map<number, Float64Array> } | null = null;
  /** The curves of a Cayley–Klein chart cut to the view, cut again only when the view moves. */
  let clipCache: { runs: Map<number, Float64Array>; key: string; clipped: Map<number, Float64Array> } | null = null;
  // What the model shown needs said about it: its boundary, which points are at infinity, what it leaves out.
  let modelBoundary: 'circle' | 'axis' | Float64Array = 'circle';
  let idealPoints = new Set<number>();
  let modelNote = '';

  function redraw(): void {
    // Behind the landing page the canvas is invisible: drawing a large draft there only kept the display busy
    // for seconds, and the click on the origin waited for it. Entering the canvas draws it.
    if (!canvas || !engine || landing) return;
    let preview: Preview | null = null;
    const anchor = anchorId === null ? null : positions.get(anchorId);
    if (anchor && cursorWorld && (tool === 'line' || tool === 'segment' || tool === 'ray' || tool === 'circle')) {
      preview = { kind: tool, from: anchor, to: (hoverId !== null && positions.get(hoverId)) || cursorWorld };
      if (traits.glued) {
        // The engine takes the short way round and cuts the guide at the sides of the rectangle.
        const [wide, high] = engine.glued_domain();
        const within = (value: number, size: number) => Math.max(-size / 2, Math.min(size / 2, value));
        const [tx, ty] = snapWorld(within(preview.to.x, wide), within(preview.to.y, high), null);
        const run = engine.glued_preview(tool, anchor.x, anchor.y, tx, ty);
        preview = run.length ? { ...preview, to: { x: tx, y: ty }, geodesic: run } : null;
      } else if (curved && !chart && (tool === 'line' || tool === 'segment' || tool === 'ray')) {
        // The rubber band of a hyperbolic line is a geodesic, not a straight stroke; near the edge the cursor
        // lands on the boundary circle, where the line would end at infinity.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const to = { x: tx, y: ty };
        preview = { ...preview, to, geodesic: engine.hyperbolic_preview([anchor.x, anchor.y, to.x, to.y], tool, WORLD_SCALE * view.zoom, 0.25) };
      }
      if (preview && family === 'cayley_klein' && tool === 'circle') {
        // A circle of a Cayley–Klein plane is a conic of the chart, or two lines of simultaneous events.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.ck_circle_preview(anchor.x, anchor.y, tx, ty);
        preview = run.length ? { ...preview, geodesic: run } : null;
      } else if (preview && (normed || hilbert) && tool === 'circle') {
        // A circle of a normed plane is a copy of its unit circle; one of a Hilbert geometry stays inside the domain.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.metric_circle_preview(anchor.x, anchor.y, tx, ty, WORLD_SCALE * view.zoom);
        preview = run.length ? { ...preview, geodesic: run } : null;
      } else if (preview && curved && !traits.glued && tool === 'circle') {
        // The circle about the first point through the cursor is a smaller Euclidean circle in the disk; it exists only when it fits.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const ring = engine.hyperbolic_circle_preview([anchor.x, anchor.y, tx, ty], WORLD_SCALE * view.zoom);
        // Where the model draws a circle as something else, the outline comes as a polyline.
        preview = ring.length === 3 ? { ...preview, ring: { center: { x: ring[0], y: ring[1] }, radius: ring[2] } } : ring.length > 3 ? { ...preview, geodesic: ring } : null;
      }
    }
    // A bent plane in its own disk or sphere draws its grid and boundary from its curvature.
    const plain = mode === '2d' && !turning && isPlain(family, model);
    const latitude = traits.grid === 'latitude' && !plain;
    setSphericalView(latitude, latitude ? engine.spherical_latitude() : []);
    setProjectiveDisk(projDisk);
    setEllipticDisk(family === 'elliptic');
    setBentPlane(plain ? bentPlane() : null);
    setGlued(traits.glued ? gluedView() : null);
    // A Cayley–Klein plane whose angles are boosts or shears is a spacetime too.
    const ckTime = family === 'cayley_klein' && documentT <= 0;
    if (family !== 'minkowski' && !ckTime) { setSpacetime(null); rapidityCache = null; }
    else {
      if (rapidityCache?.snapshot !== snapshot || rapidityCache.positions !== positions) rapidityCache = { snapshot, positions, angles: readHyperbolicAngles(snapshot.objects.some((o) => o.kind.type === 'angle' || o.kind.type === 'line_angle') ? engine.hyperbolic_angles() : []) };
      setSpacetime(rapidityCache.angles, ckTime ? Math.sqrt(-documentT) : 1);
      // A circle of spacetime is a hyperbola: the rubber band comes from the engine.
      if (preview?.kind === 'circle' && family === 'minkowski') {
        const run = engine.minkowski_circle_preview(preview.from.x, preview.from.y, preview.to.x, preview.to.y);
        preview = run.length ? { ...preview, geodesic: run } : null;
      }
    }
    if (!curved) { setHyperbolicCurves(null); hcCache = null; clipCache = null; modelBoundary = 'circle'; idealPoints = new Set(); modelNote = ''; }
    else if (!hcCache || hcCache.snapshot !== snapshot || hcCache.positions !== positions || hcCache.zoom !== view.zoom) {
      // Tessellation depends only on the construction and the zoom, so panning and hovering reuse it.
      hcCache = { snapshot, positions, zoom: view.zoom, runs: readHyperbolicCurves(engine.hyperbolic_curves(WORLD_SCALE * view.zoom, 0.25)) };
      modelBoundary = hilbert ? engine.metric_boundary() : (!turning && isPlain(family, model)) || traits.glued || chart ? new Float64Array() : model === 'upper_half_plane' && !turning ? 'axis' : engine.model_boundary(WORLD_SCALE * view.zoom) ?? 'circle';
      // A point that was at infinity stays hollow while it fades away after being deleted.
      const present = new Set(snapshot.objects.map((o) => o.id));
      if (family === 'cayley_klein') {
        // Outside the absolute a point has no metric: drawn hollow, and said.
        const outside = engine.ck_outside();
        idealPoints = new Set(outside);
        modelNote = outside.length ? `${outside.length} ${outside.length === 1 ? 'point is' : 'points are'} outside the absolute: no distance or angle there` : '';
      } else if (normed || hilbert) {
        // Outside the domain of a Hilbert geometry there is nothing: such a point is drawn hollow, and said.
        const outside = hilbert ? engine.metric_outside() : [];
        idealPoints = new Set(outside);
        modelNote = outside.length ? `${outside.length} ${outside.length === 1 ? 'point is' : 'points are'} outside the domain: no distance there` : '';
      } else {
        idealPoints = new Set([...engine.ideal_points(), ...[...idealPoints].filter((id) => !present.has(id))]);
        const hidden = engine.hidden_points();
        const where = hyper ? 'past the boundary' : 'on the far hemisphere';
        modelNote = hidden ? `${hidden} ${hidden === 1 ? 'point is' : 'points are'} ${where} and not shown` : '';
      }
      setHyperbolicAngles(readHyperbolicAngles(snapshot.objects.some((o) => o.kind.type === 'angle' || o.kind.type === 'line_angle' || (o.kind.type === 'measure' && o.kind.data.quantity === 'parallel_angle')) ? engine.hyperbolic_angles() : []));
    }
    if (hcCache) {
      // A Cayley–Klein chart sends its circles of simultaneous events as lines far longer than any screen: they
      // are cut to the view, again whenever the view moves.
      if (!chart) setHyperbolicCurves(hcCache.runs);
      else {
        const width = canvas.clientWidth, height = canvas.clientHeight, key = `${view.x}|${view.y}|${view.zoom}|${width}|${height}`;
        if (clipCache?.runs !== hcCache.runs || clipCache.key !== key) clipCache = { runs: hcCache.runs, key, clipped: clipRunsToView(hcCache.runs, view, width, height) };
        setHyperbolicCurves(clipCache.clipped);
      }
    }
    setModelView(modelBoundary, idealPoints, modelNote);
    setAbsolute(absoluteRun(), absoluteP);
    followCone();
    if (!mcCache || mcCache.snapshot !== snapshot || mcCache.positions !== positions || mcCache.zoom !== view.zoom) {
      // Values change only with the construction; panning, zooming and hovering reuse them.
      mcCache = { snapshot, positions, zoom: view.zoom };
      setMeasurements(snapshot.objects.some((o) => o.kind.type === 'measure') ? readMeasurements(engine.measurements(WORLD_SCALE * view.zoom)) : new Map());
    }
    setCircleGeometries(circles);
    setArcGeometries(arcs);
    setConicGeometries(conics);
    setFunctionSampler((id, a, b, n) => { try { return engine?.function_samples(id, a, b, n) ?? null; } catch { return null; } });
    setImplicitSampler((id, x0, y0, x1, y1, cols, rows) => engine?.implicit_segments(id, x0, y0, x1, y1, cols, rows) ?? null);
    drawConstruction(canvas, snapshot, morphedPositions(performance.now()), straights, selectedId, { showGrid: gridP > 0 && !noGrid, showAxes: axesP > 0, gridProgress: gridP, axesProgress: axesP }, view, new Set([...marqueeIds, ...timelineHighlight]), { hoverId, preview, pulses, reveals, sweeps, fades, ghosts, pins: pins.draw(performance.now()), shadows: shadows3d, timeline: timelineAlpha ?? undefined, draw: timelineDraw ?? undefined, indicate: timelineIndicate ?? undefined, levels: litLevels(performance.now()), now: performance.now() });
  }

  const pins = new Pins();

  /** One animation loop for everything that moves: camera glides and creation pulses. It sleeps when idle. */
  function kick(): void {
    if (!raf) raf = requestAnimationFrame(frame);
  }

  /** After a stretch of reduced-quality frames, draws one complete frame once the motion has stopped. */
  function frame(now: number): void {
    raf = 0;
    noteFrame(now);
    const dt = Math.min(48, lastFrame ? now - lastFrame : 16);
    lastFrame = now;
    let busy = false;
    if (viewTarget) {
      const a = 1 - Math.exp(-dt / 90);
      const next = { x: view.x + (viewTarget.x - view.x) * a, y: view.y + (viewTarget.y - view.y) * a, zoom: view.zoom + (viewTarget.zoom - view.zoom) * a };
      const settled = Math.abs(viewTarget.x - next.x) < .25 && Math.abs(viewTarget.y - next.y) < .25 && Math.abs(viewTarget.zoom - next.zoom) < .0008;
      view = settled ? viewTarget : next;
      if (settled) viewTarget = null; else busy = true;
    }
    const gridTarget = showGrid && !landing && !noGrid ? 1 : 0, axesTarget = showAxes && !landing && !gridless ? 1 : 0, step = dt / 800;
    if (gridP !== gridTarget) { gridP = gridTarget > gridP ? Math.min(1, gridP + step) : Math.max(0, gridP - step); busy = true; }
    const polarTarget = documentK > 0 ? 1 : 0;
    if (polarP !== polarTarget) { polarP = polarTarget > polarP ? Math.min(1, polarP + dt / 900) : Math.max(0, polarP - dt / 900); busy = true; }
    const absoluteTarget = showAbsolute && family === 'cayley_klein' && mode === '2d' ? 1 : 0;
    if (absoluteP !== absoluteTarget) { absoluteP = absoluteTarget > absoluteP ? Math.min(1, absoluteP + dt / 260) : Math.max(0, absoluteP - dt / 170); busy = true; }
    if (coneMoving(now)) busy = true;
    if (axesP !== axesTarget) { axesP = axesTarget > axesP ? Math.min(1, axesP + step) : Math.max(0, axesP - step * .7); busy = true; }
    pulses = pulses.filter((pulse) => now - pulse.t0 < 1100);
    if (pulses.length) busy = true;
    for (const [id, start] of reveals) if (now - start > REVEAL_MS) reveals.delete(id);
    if (reveals.size) busy = true;
    for (const [id, start] of sweeps) if (now - start > SWEEP_MS) sweeps.delete(id);
    if (litFades.size) busy = true;
    if (sweeps.size) busy = true;
    for (const [id, start] of morphs) if (now - start > MORPH_MS) morphs.delete(id);
    if (morphs.size) busy = true;
    for (const [id, fade] of fades) if (now - fade.t0 > FADE_MS) fades.delete(id);
    if (fades.size) busy = true;
    ghosts = ghosts.filter((ghost) => now - ghost.t0 < GHOST_MS);
    if (ghosts.length) busy = true;
    if (pins.step(now, dt, hoverId)) busy = true;
    if (glowMoving()) busy = true;
    redraw();
    if (busy) kick(); else lastFrame = 0;
  }

  /** Remembers what is about to disappear so it can fade out instead of vanishing. */
  let texts = new Map<number, Vec2>();
  function readTexts(): void {
    const flat = engine!.text_positions();
    texts = new Map();
    for (let i = 0; i + 2 < flat.length; i += 3) texts.set(flat[i], { x: flat[i + 1], y: flat[i + 2] });
    setTextPositions(texts);
  }
  /** Where the pointer took hold of the text being dragged, from its corner. */
  let textGrab: Vec2 | null = null;

  function captureGhost(ids: Iterable<number>): void {
    const wanted = new Set(ids);
    const objects = snapshot.objects.filter((object) => wanted.has(object.id));
    if (!objects.length) return;
    ghosts = [...ghosts, { t0: performance.now(), objects, positions, straights, circles, texts, shapes: curveShapes() }];
    kick();
  }

  /** Ids that deleting `roots` will remove: the roots and everything built from them. */
  function withDescendants(roots: number[]): number[] {
    const all = new Set(roots);
    for (const id of roots) for (const child of engine?.descendants_of(id) ?? []) all.add(child);
    return [...all];
  }

  /** Compares the object lists around an undo/redo so what appears fades in and what leaves fades out. */
  function animateDiff(before: GeometryObject[]): void {
    const was = new Set(before.map((object) => object.id));
    const now = new Set(snapshot.objects.map((object) => object.id));
    captureGhostFrom(before.filter((object) => !now.has(object.id)));
    for (const object of snapshot.objects) {
      if (was.has(object.id)) continue;
      if (isPointObject(object)) pulseAt(positions.get(object.id)); else startReveal(object.id);
    }
  }

  function captureGhostFrom(objects: GeometryObject[]): void {
    if (!objects.length) return;
    ghosts = [...ghosts, { t0: performance.now(), objects, positions: oldMaps.positions, straights: oldMaps.straights, circles: oldMaps.circles, texts: oldMaps.texts, shapes: oldMaps.shapes }];
    kick();
  }
  let oldMaps = { positions: positions, straights: straights, circles: circles, texts: new Map<number, Vec2>(), shapes: curveShapes() };

  /** Shows or hides objects with a cross-fade. */
  function setVisible(ids: number[], visible: boolean): void {
    if (!engine || !ids.length) return;
    try {
      const now = performance.now();
      engine.set_hidden(ids[0], !visible);
      for (const id of ids.slice(1)) engine.set_hidden(id, !visible);
      for (const id of ids) fades.set(id, { t0: now, show: visible });
      status = visible ? 'Shown' : 'Hidden';
      refresh();
      kick();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  const DASH_LABELS: [DashKind, string][] = [['solid', 'Solid'], ['dashed', 'Dashed'], ['dotted', 'Dotted'], ['dash_dot', 'Dash-dot']];
  const SWATCHES = ['#ffffff', '#ff6b6b', '#ffa94d', '#ffe066', '#69db7c', '#4dd4e0', '#74a7ff', '#c792ff', '#ff8ad8'];
  $: styleTargets = marqueeIds.length ? marqueeIds : selectedId !== null ? [selectedId] : [];
  $: currentStyle = (snapshot.objects.find((object) => object.id === styleTargets[0])?.style ?? {}) as ObjectStyle;

  /** Applies a partial style to the selection (one undo step per object). */
  function applyStyle(patch: Partial<ObjectStyle> | null): void {
    if (!engine || !styleTargets.length) return;
    try {
      const next = patch === null ? null : { ...currentStyle, ...patch };
      engine.set_style(styleTargets, next ? JSON.stringify(next) : 'null');
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Transformed points travel from their source to their image: a turn, a stretch, a flip or a slide. */
  const MORPH_MS = 1100;
  let morphs = new Map<number, number>();

  const isTransform = (object: GeometryObject | undefined) => !!object && ['reflect', 'rotate', 'boost', 'dilate', 'translate', 'projective_image', 'inversion', 'perspectivity', 'involution'].includes(object.kind.type);

  function startMorph(id: number | null): void {
    if (id === null) return;
    morphs.set(id, performance.now());
    kick();
  }

  /** Where the image of a transformation is partway (`e` from 0 at the source to 1 at the image). */
  function morphPosition(object: GeometryObject, e: number): Vec2 | null {
    const kind = object.kind as { type: string; data: Record<string, number> };
    const d = kind.data;
    const src = positions.get(d.point);
    if (!src) return null;
    if (kind.type === 'projective_image' || kind.type === 'inversion' || kind.type === 'perspectivity' || kind.type === 'involution' || family === 'cayley_klein') {
      // The image slides from its source straight to where the projectivity puts it; one that lands at infinity just appears.
      // A reflection of a Cayley–Klein chart keeps every line through the pole of its mirror, so its point slides along one.
      const to = positions.get(object.id);
      return to && Math.max(Math.abs(to.x), Math.abs(to.y)) < 1e7 ? { x: src.x + (to.x - src.x) * e, y: src.y + (to.y - src.y) * e } : null;
    }
    if (traits.glued && engine) {
      const to = positions.get(object.id);
      if (!to) return null;
      let at: Vec2;
      if (kind.type === 'rotate') {
        const centre = positions.get(d.center);
        if (!centre) return null;
        const [cx, cy] = engine.glued_nearest(src.x, src.y, centre.x, centre.y);
        const angle = (d.degrees * Math.PI / 180) * e, dx = src.x - cx, dy = src.y - cy;
        at = { x: cx + dx * Math.cos(angle) - dy * Math.sin(angle), y: cy + dx * Math.sin(angle) + dy * Math.cos(angle) };
      } else {
        const [tx, ty] = engine.glued_nearest(src.x, src.y, to.x, to.y);
        at = { x: src.x + (tx - src.x) * e, y: src.y + (ty - src.y) * e };
      }
      const on = engine.glued_wrap(at.x, at.y);
      return on.length ? { x: on[0], y: on[1] } : null;
    }
    if (kind.type === 'translate') {
      const a = positions.get(d.from), b = positions.get(d.to);
      return a && b ? { x: src.x + (b.x - a.x) * e, y: src.y + (b.y - a.y) * e } : null;
    }
    if (kind.type === 'reflect') {
      const line = straights.get(d.mirror);
      let foot = positions.get(d.mirror) ?? null;
      if (line) {
        const len = line.direction.x ** 2 + line.direction.y ** 2;
        const t = len ? ((src.x - line.origin.x) * line.direction.x + (src.y - line.origin.y) * line.direction.y) / len : 0;
        foot = { x: line.origin.x + line.direction.x * t, y: line.origin.y + line.direction.y * t };
      }
      return foot ? { x: foot.x + (src.x - foot.x) * (1 - 2 * e), y: foot.y + (src.y - foot.y) * (1 - 2 * e) } : null;
    }
    const c = positions.get(d.center);
    if (!c) return null;
    if (kind.type === 'dilate') {
      const k = 1 + (d.factor - 1) * e;
      return { x: c.x + (src.x - c.x) * k, y: c.y + (src.y - c.y) * k };
    }
    if (kind.type === 'boost') {
      const phi = d.rapidity * e, dx = src.x - c.x, dy = src.y - c.y;
      return { x: c.x + dx * Math.cosh(phi) + dy * Math.sinh(phi), y: c.y + dx * Math.sinh(phi) + dy * Math.cosh(phi) };
    }
    const angle = (d.degrees * Math.PI / 180) * e;
    const dx = src.x - c.x, dy = src.y - c.y;
    return { x: c.x + dx * Math.cos(angle) - dy * Math.sin(angle), y: c.y + dx * Math.sin(angle) + dy * Math.cos(angle) };
  }

  /** The point positions to draw this frame: the real ones, with transformed points mid-flight. */
  function morphedPositions(now: number): PointPositions {
    if (!morphs.size) return positions;
    const out = new Map(positions);
    for (const [id, start] of morphs) {
      const object = snapshot.objects.find((o) => o.id === id);
      const t = Math.min(1, (now - start) / MORPH_MS);
      // A transform moves on Manim's own rate function in the Manim theme.
      const e = look === 'manim' ? smooth(t) : t * t * (3 - 2 * t);
      const at = object && t < 1 ? morphPosition(object, e) : null;
      if (at) out.set(id, at);
    }
    return out;
  }

  /** Manim theme: an object turns to its picked or hovered look, and back, over this long on Manim's smooth rate. */
  const LIT_MS = 450;
  const litFades = new Map<number, { from: number; to: number; t0: number }>();
  let litBefore = new Set<number>();
  const litLevel = (id: number, now: number): number | undefined => {
    const fade = litFades.get(id);
    return fade && fade.from + (fade.to - fade.from) * smooth(Math.min(1, (now - fade.t0) / LIT_MS));
  };
  /** The objects whose look is still turning, with how far (0..1); finished ones are let go. */
  function litLevels(now: number): Map<number, number> | undefined {
    if (look !== 'manim') { litFades.clear(); litBefore = new Set(); return undefined; }
    const lit = new Set<number>([...marqueeIds, ...(selectedId === null ? [] : [selectedId]), ...(hoverId === null ? [] : [hoverId])]);
    // A change seen while drawing starts the frames that carry it through.
    const turn = (id: number, to: number) => { litFades.set(id, { from: litLevel(id, now) ?? 1 - to, to, t0: now }); kick(); };
    for (const id of lit) if (!litBefore.has(id)) turn(id, 1);
    for (const id of litBefore) if (!lit.has(id)) turn(id, 0);
    litBefore = lit;
    const out = new Map<number, number>();
    for (const [id, fade] of litFades) {
      if (now - fade.t0 >= LIT_MS) litFades.delete(id);
      else out.set(id, litLevel(id, now)!);
    }
    return out;
  }

  function startSweep(id: number | null): void {
    // No running light on a glued surface: a line there is many strokes, and it is the owner's choice.
    // The Manim theme has no running light at all: its picked objects turn yellow instead (litLevels).
    if (id === null || traits.glued || look === 'manim') return;
    const object = snapshot.objects.find((o) => o.id === id);
    if (!object || isPointObject(object)) return;
    const now = performance.now();
    if (now - (sweepLast.get(id) ?? -1e9) < 3000) return;
    sweepLast.set(id, now);
    sweeps.set(id, now);
    kick();
  }
  $: startSweep(selectedId);

  function startReveal(id: number | null): void {
    if (id === null) return;
    reveals.set(id, performance.now());
    kick();
  }

  /** New objects: a line draws itself in, a point pulses. A whole file at once comes with the cross-fade instead. */
  const ARRIVALS_DRAWN = 64;
  function arrive(objects: GeometryObject[]): void {
    if (!objects.length || objects.length > ARRIVALS_DRAWN) return;
    for (const object of objects) {
      // In the Manim theme a point grows in (its Create) instead of sending out rings.
      if (isPointObject(object) && look === 'space') pulseAt(positions.get(object.id));
      else if (!reveals.has(object.id)) startReveal(object.id);
    }
  }

  function pulseAt(point: Vec2 | undefined): void {
    if (!point) return;
    const now = performance.now();
    // One point is announced once, however many places ask for it.
    const near = 2 / (WORLD_SCALE * view.zoom);
    if (pulses.some((p) => Math.abs(p.x - point.x) < near && Math.abs(p.y - point.y) < near && now - p.t0 < 120)) return;
    pulses = [...pulses, { x: point.x, y: point.y, t0: now }];
    kick();
  }

  /** Dock click: tools switch tool, Pan switches to hand mode. */
  function activate(item: DockItem): void {
    setTool(item);
  }

  let pressTimer: ReturnType<typeof setTimeout> | undefined;
  let longPressed = false;
  /** A finger held on a grouped tool opens its flyout, since touch has no right click. */
  function dockDown(group: { id: string; tools: DockItem[] }, event: PointerEvent): void {
    longPressed = false;
    if (event.pointerType !== 'touch' || group.tools.length < 2) return;
    pressTimer = setTimeout(() => { longPressed = true; openGroup = group.id; }, 450);
  }
  function dockRelease(): void { clearTimeout(pressTimer); }

  function cancelPicks(): void { resetPicks(); cursorWorld = null; status = 'Cancelled'; redraw(); }

  function dockClick(group: { id: string; tools: DockItem[] }): void {
    if (longPressed) { longPressed = false; return; }
    // The tool the button shows, which is not the remembered one when this view or geometry does not offer it.
    const current = shownTool(group, groupTool);
    if (isActive(current) && group.tools.length > 1) openGroup = openGroup === group.id ? null : group.id;
    else activate(current);
  }

  function setTool(next: Tool): void {
    if (mode === '3d' && !round) {
      tool = next;
      groupTool = { ...groupTool, [groupOf(next).id]: next };
      openGroup = null;
      status = space3d?.useTool(next) ?? '';
      return;
    }
    tool = next;
    groupTool = { ...groupTool, [groupOf(next).id]: next };
    openGroup = null;
    boxSelect = false;
    resetPicks();
    cursorWorld = null;
    status = next === 'select'
      ? 'Drag a point, or drag the canvas to move it'
      : next === 'point'
        ? 'Click the canvas to create a point'
        : next === 'function'
          ? 'Type a formula in x and press Enter'
          : next === 'text' ? 'Click to place a text' : MULTI_TOOLS[next]?.prompts[0] ?? TWO_STEP_TOOLS[next].first;
  }

  function pointerPosition(event: PointerEvent): { x: number; y: number; world: Vec2 } | null {
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;
    return {
      x,
      y,
      world: {
        x: (x - rect.width / 2 - view.x) / (WORLD_SCALE * view.zoom),
        y: (rect.height / 2 + view.y - y) / (WORLD_SCALE * view.zoom),
      },
    };
  }

  /** Light follows the cursor; objects under it brighten; two-click tools show a rubber band. */
  function trackCursor(event: PointerEvent): void {
    const position = pointerPosition(event);
    if (!position) return;
    if (aura) aura.style.transform = `translate3d(${position.x}px, ${position.y}px, 0)`;
    if (panStart || marquee || draggingId !== null || pendingDrag || !engine) return;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    const hit = hitTestPoint(snapshot, positions, position.x, position.y, w, h, 12, view) ?? hitTestCurve(snapshot, positions, straights, position.x, position.y, w, h, 8, view);
    const changed = hit !== hoverId;
    hoverId = hit;
    if (changed) startSweep(hit);
    if (anchorId !== null) { cursorWorld = position.world; kick(); } else if (changed) kick();
  }

  function handlePointerDown(event: PointerEvent): void {
    settleTurn();
    settleModel();
    settleBend();
    if (!engine || !ready) return;
    if (event.button === 2) return; // the context menu's
    const position = pointerPosition(event);
    if (!position) return;
    if (event.pointerType === 'touch') {
      touches.set(event.pointerId, { x: event.clientX, y: event.clientY });
      if (touches.size >= 2) {
        // A second finger turns the press into a view gesture: drop whatever the first one began.
        pendingDrag = null;
        marquee = null;
        panStart = null;
        finishPointer();
        const [a, b] = [...touches.values()];
        gesture = { dist: Math.hypot(a.x - b.x, a.y - b.y) || 1, x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
        return;
      }
    }
    if (spacePressed || event.button === 1) {
      viewTarget = null;
      panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
      canvas.setPointerCapture(event.pointerId);
      canvas.classList.add('is-panning');
      event.preventDefault();
      return;
    }
    const finger = event.pointerType === 'touch';
    const pointId = hitTestPoint(snapshot, positions, position.x, position.y, canvas.clientWidth, canvas.clientHeight, finger ? 22 : 12, view);

    if (tool === 'select') {
      textGrab = null;
      const hit = pointId ?? hitTestText(snapshot, position.x, position.y, canvas.clientWidth, canvas.clientHeight, view) ?? hitTestMeasure(snapshot, position.x, position.y, canvas.clientWidth, canvas.clientHeight, view) ?? hitTestCurve(snapshot, positions, straights, position.x, position.y, canvas.clientWidth, canvas.clientHeight, finger ? 16 : 8, view);
      const hitObject = hit === null ? null : snapshot.objects.find((object) => object.id === hit) ?? null;
      if (hitObject && draggable(hitObject) && layerBit(lockedLayers, hitObject.layer)) {
        selectedId = hit;
        draggingId = null;
        status = `Point #${hit} is on a locked layer`;
      } else if (hitObject && draggable(hitObject)) {
        selectedId = hit;
        engine.begin_action();
        draggingId = hit;
        canvas.setPointerCapture(event.pointerId);
        status = `Moving point #${hit}`;
      } else if (hitObject && hitObject.kind.type === 'text' && !layerBit(lockedLayers, hitObject.layer)) {
        const corner = textPosition(hitObject.id);
        selectedId = hit;
        engine.begin_action();
        draggingId = hit;
        textGrab = corner ? { x: corner.x - position.world.x, y: corner.y - position.world.y } : null;
        canvas.setPointerCapture(event.pointerId);
        status = 'Moving the text';
      } else if (hitObject) {
        selectedId = hit;
        draggingId = null;
        status = isPointObject(hitObject) ? `Point #${hit} is derived and moves with its parents` : `Selected ${objectTitle(hitObject)}`;
      } else {
        selectedId = null;
        draggingId = null;
        marqueeIds = [];
        canvas.setPointerCapture(event.pointerId);
        if (boxSelect || event.shiftKey) {
          marquee = { x0: position.x, y0: position.y, x1: position.x, y1: position.y };
          status = 'Drag to select several objects';
        } else {
          viewTarget = null;
          panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
          canvas.classList.add('is-panning');
          status = 'Drag to move the canvas';
        }
      }
      if (hitObject) marqueeIds = [];
      redraw();
      return;
    }

    // Pressing a free point with a construction tool: wait to see whether it is a drag or a click.
    const pressed = pointId === null ? null : snapshot.objects.find((object) => object.id === pointId);
    if (pressed && draggable(pressed) && !layerBit(lockedLayers, pressed.layer)) {
      pendingDrag = { id: pressed.id, x: position.x, y: position.y, world: position.world };
      canvas.setPointerCapture(event.pointerId);
      return;
    }
    // The text tool moves focus to its words; the press must not take it away again.
    if (tool === 'text') event.preventDefault();
    applyTool(position, pointId);
  }

  /** On the globe the curve under the pointer comes from the 3D view; in the plane it is hit-tested on the canvas. */
  let globeHit: GlobeHit | null = null;
  function curveAt(position: { x: number; y: number }, tolerance = 8): number | null {
    if (globeHit) return globeHit.curve;
    return hitTestCurve(snapshot, positions, straights, position.x, position.y, canvas.clientWidth, canvas.clientHeight, tolerance, view);
  }

  /**
   * The pointer on the globe drives the same tools as the plane: the spot under it is turned into a plane position
   * by the engine, and a point or curve under it is the one the 3D view found. Returns true when it took the press.
   */
  let globePress: { id: number; x: number; y: number; world: Vec2 | null } | null = null;
  function globeEvent(phase: 'down' | 'move' | 'up' | 'click', hit: GlobeHit): boolean {
    if (!engine || !ready) return false;
    if (phase === 'down' || phase === 'click') settleSurface();
    if (phase === 'down') {
      const object = hit.point === null ? null : snapshot.objects.find((o) => o.id === hit.point) ?? null;
      if (!object || object.kind.type !== 'point') return false;
      if (tool === 'select') {
        selectedId = object.id;
        engine.begin_action();
        draggingId = object.id;
        status = `Moving point #${object.id}`;
        redraw();
        return true;
      }
      // A construction tool: a press that stays put picks the point, one that moves drags it, as in the plane.
      globePress = { id: object.id, x: hit.x, y: hit.y, world: hit.world };
      return true;
    }
    if (phase === 'move') {
      if (globePress && Math.hypot(hit.x - globePress.x, hit.y - globePress.y) >= 5) {
        engine.begin_action();
        draggingId = selectedId = globePress.id;
        anchorId = null;
        globePress = null;
      }
      if (draggingId === null || !hit.world) return true;
      try {
        engine.move_point(draggingId, hit.world.x, hit.world.y);
        lastDrag = { x: hit.world.x, y: hit.world.y };
        if (snapshot.constraints?.length) engine.live_solve();
        status = `Point #${draggingId}`;
        refreshGeometry();
      } catch (error) {
        status = error instanceof Error ? error.message : String(error);
      }
      return true;
    }
    if (phase === 'up') {
      const press = globePress;
      globePress = null;
      if (press) { runOnGlobe({ x: press.x, y: press.y, point: press.id, curve: null, world: press.world }); return true; }
      finishPointer();
      return true;
    }
    // A click on the globe.
    if (tool === 'select') {
      const id = hit.point ?? hit.curve;
      const object = id === null ? null : snapshot.objects.find((o) => o.id === id) ?? null;
      selectedId = id;
      status = object ? (isPointObject(object) && object.kind.type !== 'point' ? `Point #${id} is derived and moves with its parents` : `Selected ${objectTitle(object)}`) : onSurface ? 'Drag to turn the view' : 'Drag to turn the globe';
      redraw();
      space3d?.select(id);
      return false;
    }
    runOnGlobe(hit);
    return false;
  }

  function runOnGlobe(hit: GlobeHit): void {
    if (!hit.world) { status = onSurface ? 'Click on the surface' : 'Click on the near side of the globe'; return; }
    globeHit = hit;
    try { applyTool({ x: hit.x, y: hit.y, world: hit.world }, hit.point); } finally { globeHit = null; }
    space3d?.sync();
  }

  function applyTool(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    if (!engine) return;
    try {
      if (tool === 'point') {
        // Clicking a line, circle, arc... (not an existing point) puts a point on it that slides along it.
        const onCurve = pointId === null ? curveAt(position) : null;
        const host = onCurve === null ? undefined : snapshot.objects.find((o) => o.id === onCurve);
        // The elliptic plane also puts points on arcs and the arcs of sectors.
        const unheld = elliptic ? ['polygon', 'semicircle', 'function', 'parametric', 'text'] : ['polygon', 'sector', 'arc', 'semicircle', 'function', 'parametric', 'text'];
        if (host && !unheld.includes(host.kind.type)) {
          selectedId = engine.add_point_on(host.id, position.world.x, position.world.y);
          status = `Created point #${selectedId} on #${host.id}`;
          refresh();
          pulseAt(positions.get(selectedId) ?? position.world);
          return;
        }
        if (outsideDisk(position.world)) { status = DISK_HINT; return; }
        const [x, y] = snapWorld(position.world.x, position.world.y, null);
        selectedId = engine.add_point(x, y);
        status = `Created point #${selectedId}`;
        refresh();
        pulseAt({ x, y });
        return;
      }

      if (tool === 'text') {
        // On a point the text follows it; elsewhere it stands where it was put.
        selectedId = engine.add_text('Text', position.world.x, position.world.y);
        refresh();
        startReveal(selectedId);
        status = 'Created a text · write its words in Properties';
        void editText(selectedId);
        return;
      }

      if (MULTI_TOOLS[tool]) { applyMulti(position, pointId); return; }
      if (tool === 'function') return;
      const step = TWO_STEP_TOOLS[tool];
      const expected = step.picks[anchorId === null ? 0 : 1];
      let targetId = expected === 'point'
        ? pointId
        : curveAt(position);
      let madePoint = false;
      if (targetId === null && expected === 'point') {
        // Empty space: the tool makes the point itself.
        if (outsideDisk(position.world)) { status = DISK_HINT; return; }
        const [x, y] = snapWorld(position.world.x, position.world.y, null);
        targetId = engine.add_point(x, y);
        madePoint = true;
        refresh();
        pulseAt({ x, y });
      }
      if (targetId === null) {
        status = 'Click a line, segment, ray or circle';
        return;
      }

      if (anchorId === null) {
        anchorId = targetId;
        selectedId = targetId;
        status = `#${targetId} ${madePoint ? 'created' : 'selected'} · ${step.second}`;
        redraw();
        return;
      }

      if (anchorId === targetId) {
        status = 'Choose a different second object';
        return;
      }

      try {
        if (tool === 'intersection') {
          selectedId = createIntersections(anchorId, targetId, position.world);
        } else {
          selectedId = tool === 'line'
            ? engine.add_line(anchorId, targetId)
            : tool === 'circle'
              ? engine.add_circle(anchorId, targetId)
              : tool === 'segment'
                ? engine.add_segment(anchorId, targetId)
                : tool === 'ray'
                  ? engine.add_ray(anchorId, targetId)
                  : tool === 'perpendicular'
                    ? engine.add_perpendicular(anchorId, targetId)
                    : tool === 'parallel'
                      ? engine.add_parallel(anchorId, targetId)
                      : engine.add_midpoint(anchorId, targetId);
          status = `Created ${step.noun} #${selectedId}`;
        }
      } catch (error) {
        if (madePoint) { engine.delete_object(targetId); refresh(); } // do not leave a stray point behind
        throw error;
      }
      anchorId = null;
      cursorWorld = null;
      refresh();
      const created = snapshot.objects.find((object) => object.id === selectedId);
      if (created && !isPointObject(created)) startReveal(selectedId);
      else pulseAt(selectedId === null ? undefined : positions.get(selectedId));
      if (proj && !projDisk && created?.kind.type === 'line' && !straights.has(created.id)) status = `Created line #${created.id}, the line at infinity: the chart has no picture of it`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      anchorId = null;
    }
  }

  /** Creates every intersection point the two curves currently have (up to eight, for conics on the sphere). */
  function createIntersections(first: number, second: number, near: Vec2): number {
    if (!engine) throw new Error('The geometry engine is not ready');
    if (traits.glued) {
      // Curves that wind round the surface meet many times: the one by the second click is made.
      const id = engine.add_intersection_near(first, second, near.x, near.y);
      status = `Created intersection #${id} · where they cross again, click near it to add it`;
      return id;
    }
    const created: number[] = [];
    let lastError = 'These objects do not intersect';
    for (const index of [0, 1, 2, 3, 4, 5, 6, 7]) {
      try {
        created.push(engine.add_intersection(first, second, index));
      } catch (error) {
        if (index === 0) lastError = error instanceof Error ? error.message : String(error);
        else if (created.length === 0 && index === 1) lastError = error instanceof Error ? error.message : String(error);
      }
    }
    if (created.length === 0) throw new Error(lastError);
    status = created.length === 1 ? `Created intersection #${created[0]}` : `Created ${created.length} intersections: ${created.map((id) => `#${id}`).join(', ')}`;
    return created[created.length - 1];
  }

  function toggleBoxSelect(): void {
    const next = !boxSelect;
    if (tool !== 'select') setTool('select');
    boxSelect = next;
    status = next ? 'Drag on the canvas to select several objects' : '';
  }

  /** Two fingers: the midpoint pans, the spread zooms about it. */
  function moveGesture(event: PointerEvent): void {
    const held = touches.get(event.pointerId);
    if (!held || !gesture) return;
    held.x = event.clientX;
    held.y = event.clientY;
    const [a, b] = [...touches.values()];
    if (!b) return;
    const dist = Math.hypot(a.x - b.x, a.y - b.y) || 1;
    const mx = (a.x + b.x) / 2;
    const my = (a.y + b.y) / 2;
    const rect = canvas.getBoundingClientRect();
    const zoom = Math.min(4, Math.max(0.25, view.zoom * (dist / gesture.dist)));
    const f = zoom / view.zoom;
    const px = mx - rect.left - rect.width / 2;
    const py = my - rect.top - rect.height / 2;
    viewTarget = null;
    view = { x: px - (px - view.x) * f + (mx - gesture.x), y: py - (py - view.y) * f + (my - gesture.y), zoom };
    gesture = { dist, x: mx, y: my };
    kick();
  }

  function handlePointerMove(event: PointerEvent): void {
    if (touches.size >= 2) { moveGesture(event); return; }
    trackCursor(event);
    if (pendingDrag && engine) {
      if (Math.hypot(event.clientX - canvas.getBoundingClientRect().left - pendingDrag.x, event.clientY - canvas.getBoundingClientRect().top - pendingDrag.y) < 5) return;
      engine.begin_action();
      draggingId = pendingDrag.id;
      selectedId = pendingDrag.id;
      anchorId = null;
      pendingDrag = null;
    }
    if (panStart) {
      view = { ...view, x: panStart.viewX + event.clientX - panStart.x, y: panStart.viewY + event.clientY - panStart.y };
      kick();
      return;
    }
    if (marquee) {
      const position = pointerPosition(event);
      if (position) marquee = { ...marquee, x1: position.x, y1: position.y };
      return;
    }
    if (!engine || draggingId === null) return;
    const position = pointerPosition(event);
    if (!position) return;
    try {
      const [x, y] = textGrab ? [position.world.x + textGrab.x, position.world.y + textGrab.y] : snapWorld(position.world.x, position.world.y, draggingId);
      engine.move_point(draggingId, x, y);
      lastDrag = { x, y };
      if (snapshot.constraints?.length) engine.live_solve();
      refreshGeometry();
      // A point dragged over the elliptic rim is not where the pointer is.
      const at = ((traits.edge(model) === 'rim' || traits.glued) && !textGrab && positions.get(draggingId)) || { x, y };
      status = `${textGrab ? 'Text' : `Point #${draggingId}`} · (${at.x.toFixed(2)}, ${at.y.toFixed(2)})`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Objects whose defining points all lie inside the dragged rectangle. */
  function objectsInMarquee(box: { x0: number; y0: number; x1: number; y1: number }): number[] {
    const rect = canvas.getBoundingClientRect();
    const scale = WORLD_SCALE * view.zoom;
    const toWorld = (x: number, y: number) => ({ x: (x - rect.width / 2 - view.x) / scale, y: (rect.height / 2 + view.y - y) / scale });
    const a = toWorld(Math.min(box.x0, box.x1), Math.max(box.y0, box.y1));
    const b = toWorld(Math.max(box.x0, box.x1), Math.min(box.y0, box.y1));
    const inside = (id: number): boolean => {
      const p = positions.get(id);
      return !!p && p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y;
    };
    const pointIds = new Set(snapshot.objects.filter(isPointObject).map((object) => object.id));
    const picked: number[] = [];
    for (const object of snapshot.objects) {
      if (isPointObject(object)) {
        if (inside(object.id)) picked.push(object.id);
        continue;
      }
      const parents = Object.entries(object.kind.data as Record<string, unknown>)
        .filter(([key, value]) => key !== 'index' && typeof value === 'number' && pointIds.has(value))
        .map(([, value]) => value as number);
      if (parents.length > 0 && parents.every(inside)) picked.push(object.id);
    }
    return picked;
  }

  function endPointer(event: PointerEvent): void {
    touches.delete(event.pointerId);
    if (gesture) { if (touches.size < 2) gesture = null; return; }
    finishPointer();
  }

  function finishPointer(): void {
    if (pendingDrag) {
      const click = pendingDrag;
      pendingDrag = null;
      applyTool({ x: click.x, y: click.y, world: click.world }, click.id);
    }
    if (marquee) {
      const box = marquee;
      marquee = null;
      if (Math.abs(box.x1 - box.x0) > 4 || Math.abs(box.y1 - box.y0) > 4) {
        marqueeIds = objectsInMarquee(box);
        status = marqueeIds.length === 0 ? 'No objects in the selection area' : `Selected ${marqueeIds.length} object${marqueeIds.length === 1 ? '' : 's'}`;
      } else {
        status = 'Nothing at this location';
      }
      boxSelect = false;
      redraw();
    }
    const wasDragging = draggingId !== null;
    const draggedBefore = draggingId;
    draggingId = null;
    panStart = null;
    canvas?.classList.remove('is-panning');
    if (wasDragging && engine && lastDrag && draggedBefore !== null) engine.end_live_solve(draggedBefore, lastDrag.x, lastDrag.y);
    if (wasDragging && engine && snapshot.constraints?.length) {
      try { solveReport = JSON.parse(engine.solve_constraints()) as SolveReport; status = solveReport.message; } catch { /* keep the dragged position */ }
    }
    if (wasDragging) refresh(); // full snapshot once, when the gesture ends
  }

  function handleWheel(event: WheelEvent): void {
    event.preventDefault();
    const rect = canvas.getBoundingClientRect();
    zoomAt(event.clientX - rect.left, event.clientY - rect.top, Math.exp(-event.deltaY * 0.0014));
  }

  /** Zooms about a screen point, gliding there; repeated wheel ticks accumulate on the pending target. */
  function zoomAt(px: number, py: number, factor: number): void {
    const rect = canvas.getBoundingClientRect();
    const base = viewTarget ?? view;
    const zoom = Math.min(4, Math.max(0.25, base.zoom * factor));
    const f = zoom / base.zoom;
    viewTarget = { x: px - rect.width / 2 - (px - rect.width / 2 - base.x) * f, y: py - rect.height / 2 - (py - rect.height / 2 - base.y) * f, zoom };
    kick();
  }

  function zoomBy(factor: number): void {
    if (mode === '3d') { space3d?.zoomBy(factor); return; }
    const rect = canvas.getBoundingClientRect();
    zoomAt(rect.width / 2, rect.height / 2, factor);
  }

  function glideTo(target: CanvasView): void { viewTarget = target; kick(); }

  function resetView(): void { glideTo({ x: 0, y: 0, zoom: 1 }); }

  /** Frames every defined point; an empty construction returns to the origin. */
  function fitView(): void {
    if (mode === '3d') { space3d?.fit(); return; }
    const rect = canvas.getBoundingClientRect();
    if (curved && family !== 'cayley_klein' && !normed) { glideTo(frameOf(model)); status = traits.framed(model); return; }
    const points = [...positions.values()];
    if (points.length === 0) { resetView(); status = 'View reset'; return; }
    const minX = Math.min(...points.map((p) => p.x)); const maxX = Math.max(...points.map((p) => p.x));
    const minY = Math.min(...points.map((p) => p.y)); const maxY = Math.max(...points.map((p) => p.y));
    const spanX = Math.max(maxX - minX, 2); const spanY = Math.max(maxY - minY, 2);
    const zoom = Math.min(2.5, Math.max(0.25, Math.min(rect.width / (spanX * WORLD_SCALE * 1.5), rect.height / (spanY * WORLD_SCALE * 1.5))));
    const scale = WORLD_SCALE * zoom;
    glideTo({ x: -((minX + maxX) / 2) * scale, y: ((minY + maxY) / 2) * scale, zoom });
    status = 'Fitted to construction';
  }

  /** Everything on the canvas: what is shown and not on a locked layer. In flat space, the 3D objects. */
  function selectAll(): void {
    if (mode === '3d' && !round) { space3d?.selectAll(); return; }
    const ids = snapshot.objects
      .filter((object) => !object.hidden && !layerBit(hiddenLayers, object.layer) && !layerBit(lockedLayers, object.layer))
      .map((object) => object.id);
    if (!ids.length) return;
    selectedId = null;
    marqueeIds = ids;
    status = `Selected ${marqueeIds.length} object${marqueeIds.length === 1 ? '' : 's'}`;
    redraw();
  }

  /** Applies grid snapping (when enabled) to a world position. */
  function snapWorld(x: number, y: number, excludeId: number | null): [number, number] {
    if (!engine) return [x, y];
    if (projDisk) {
      // A point dragged to or beyond the rim stays just inside it.
      const r = Math.hypot(x, y);
      return r > PROJECTIVE_EDGE ? [(x * PROJECTIVE_EDGE) / r, (y * PROJECTIVE_EDGE) / r] : [x, y];
    }
    if (traits.glued) {
      // Dragged past an edge of the strip, a point stays on it; past a glued side it comes in on the other.
      const [, high, , strip] = engine.glued_domain();
      if (strip) y = Math.max(-high / 2, Math.min(high / 2, y));
    }
    // On a sphere every position is one, and the engine brings what is past the elliptic rim in from the other side.
    if (traits.globe) return [x, y];
    if (hyper) {
      // The disk has no grid. A point near the boundary circle snaps onto it (a point at infinity); one dragged
      // beyond it stays on it.
      const rim = rimRadius();
      const placed = placeInPlane(placing(), x / rim, y / rim, placingScale() * rim);
      if (placed) return [placed.x * rim, placed.y * rim];
      if (placing() === 'upper_half_plane') return [x, 0];
      const r = Math.hypot(x, y);
      return [(x * rim) / r, (y * rim) / r];
    }
    // Snapping to an object wins over the grid.
    if (objectSnap) {
      const hit = engine.snap_to_object(x, y, 8 / (WORLD_SCALE * view.zoom), excludeId ?? undefined);
      if (hit.length === 2) return [hit[0], hit[1]];
    }
    if (!gridSnap) return [x, y];
    const [sx, sy] = engine.snap_to_grid(x, y, GRID_STEP);
    return [sx, sy];
  }

  function toggleObjectSnap(): void {
    objectSnap = !objectSnap;
    status = objectSnap ? 'Object snap on' : 'Object snap off';
    try { window.localStorage.setItem('pnm-object-snap', String(objectSnap)); } catch {}
  }

  function toggleGridSnap(): void {
    gridSnap = !gridSnap;
    status = gridSnap ? `Grid snap on (step ${GRID_STEP})` : 'Grid snap off';
    try { window.localStorage.setItem('pnm-grid-snap', String(gridSnap)); } catch {}
  }

  // One undo timeline for 2D and 3D: the order in which the two engines' stacks grew.
  let order: ('2d' | '3d')[] = [];
  let redoOrder: ('2d' | '3d')[] = [];
  let lastDepths = [0, 0];

  function trackHistory(): void {
    if (!engine) return;
    const now = Array.from(engine.history_depths());
    if (now[0] < lastDepths[0] || now[1] < lastDepths[1]) order = []; // a document was loaded or a stack was capped
    else {
      const grew2 = now[0] - lastDepths[0], grew3 = now[1] - lastDepths[1];
      if (grew2 + grew3 > 0) redoOrder = [];
      for (let i = 0; i < grew2; i++) order.push('2d');
      for (let i = 0; i < grew3; i++) order.push('3d');
    }
    lastDepths = now;
    canUndo = order.length > 0;
    canRedo = redoOrder.length > 0;
  }

  /** After a step of history in the 3D view: the Klein bottle it may have come back to has none. */
  function leaveSpaceless(): void {
    if (mode !== '3d') return;
    if (traits.space === false) setMode('2d');
    else refreshSpace();
  }

  function undo(): void {
    settleTurn();
    settleModel();
    trackHistory();
    const side = order[order.length - 1];
    if (!side || !engine) return;
    lastDepths[side === '2d' ? 0 : 1] -= 1; // expected, so the refresh inside does not read it as a reset
    if (side === '3d') {
      space3d?.undo();
      order.pop(); redoOrder.push('3d');
    } else {
      const before = snapshot.objects, k = documentK, was = family;
      if (!engine.undo()) { lastDepths[0] += 1; return; }
      order.pop(); redoOrder.push('2d');
      selectedId = null;
      anchorId = null;
      status = 'Undo completed';
      refresh();
      animateHistory(before, k, was);
      leaveSpaceless();
    }
    lastDepths = Array.from(engine.history_depths());
    canUndo = order.length > 0;
    canRedo = redoOrder.length > 0;
  }

  function redo(): void {
    settleTurn();
    settleModel();
    trackHistory();
    const side = redoOrder[redoOrder.length - 1];
    if (!side || !engine) return;
    lastDepths[side === '2d' ? 0 : 1] += 1;
    if (side === '3d') {
      space3d?.redo();
      redoOrder.pop(); order.push('3d');
    } else {
      const before = snapshot.objects, k = documentK, was = family;
      if (!engine.redo()) { lastDepths[0] -= 1; return; }
      redoOrder.pop(); order.push('2d');
      selectedId = null;
      anchorId = null;
      status = 'Redo completed';
      refresh();
      animateHistory(before, k, was);
      leaveSpaceless();
    }
    lastDepths = Array.from(engine.history_depths());
    canUndo = order.length > 0;
    canRedo = redoOrder.length > 0;
  }

  function deleteSelected(): void {
    if (engine && selectedId === null && marqueeIds.length > 0) {
      const count = marqueeIds.length;
      try {
        captureGhost(withDescendants(marqueeIds));
        engine.delete_objects(marqueeIds);
        status = `Deleted ${count} selected object${count === 1 ? '' : 's'} and their dependants`;
      } catch (error) {
        status = error instanceof Error ? error.message : String(error);
      }
      refresh();
      return;
    }
    if (!engine || selectedId === null) return;
    try {
      const id = selectedId;
      captureGhost(withDescendants([id]));
      engine.delete_object(id);
      selectedId = null;
      status = `Deleted object #${id} and its dependants`;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** A new canvas: nothing of the old one stays, neither its drawing, its view nor what was being done to it. */
  function newProject(): void {
    if (!engine) return;
    settleBend();
    settleModel();
    settleSurface();
    if (presenting) stopPresenting();
    crossfade();
    engine.reset();
    mode = '2d';
    useStored(false);
    surface = 'hemisphere';
    onSurface = false;
    space3d?.fit();
    zoom3d = 1;
    view = { x: 0, y: 0, zoom: 1 };
    viewTarget = null;
    flatView = null;
    elliptic = false;
    lastFamily = 'euclidean';
    clearBlocked();
    planeOpen = null;
    surfaceOpen = false;
    selectedId = null;
    anchorId = null;
    draggingId = null;
    hoverId = null;
    marqueeIds = [];
    marquee = null;
    pendingDrag = null;
    lastDrag = null;
    importReport = null;
    solveReport = null;
    formula = 'sin(x)';
    formulaError = '';
    suggestions = [];
    animName = '';
    order = [];
    redoOrder = [];
    lastDepths = [0, 0];
    filename = 'untitled.pnm.json';
    setTool('select');
    refresh();
    // The old figure fades with the picture of it: nothing of it is drawn again on the new canvas.
    ghosts = [];
    pulses = [];
    reveals = new Map();
    sweeps = new Map();
    fades = new Map();
    morphs = new Map();
    // Written at once, so that closing the page right now does not bring the old drawing back.
    saveDraft();
    space3d?.reloaded();
    status = 'New empty construction';
    kick();
  }

  function downloadFile(content: string | Uint8Array | Blob, mime: string, name: string): void {
    const blob = new Blob([content as BlobPart], { type: mime });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = name;
    link.click();
    URL.revokeObjectURL(url);
  }

  function saveProject(): void {
    if (!engine) return;
    try {
      downloadFile(documentJson(), 'application/json;charset=utf-8', filename);
      status = `Saved ${filename}`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  // Publication presets: what a finished figure should look like for its destination.
  const PRESETS = {
    paper: { label: 'Paper figure', theme: 'print', grid: false, axes: false, labels: true },
    worksheet: { label: 'Worksheet', theme: 'print', grid: true, axes: true, labels: true },
    slide: { label: 'Slide (flat dark)', theme: 'universe', grid: false, axes: false, labels: true },
    manim: { label: 'Manim scene', theme: 'manim', grid: true, axes: true, labels: true },
  } as const;
  type PresetId = keyof typeof PRESETS;
  let exportPreset: PresetId = 'paper';

  function cyclePreset(): void {
    const ids = Object.keys(PRESETS) as PresetId[];
    exportPreset = ids[(ids.indexOf(exportPreset) + 1) % ids.length];
  }

  /** Font for PDF labels: a built-in face, or a TrueType file the user picked (embedded in the PDF). */
  type PdfFace = 'helvetica' | 'times' | 'courier' | 'custom';
  let pdfFace: PdfFace = 'helvetica';
  let customFont: Uint8Array | null = null;
  let customFontName = '';
  let fontInput: HTMLInputElement | undefined;

  function cycleFace(): void {
    const order: PdfFace[] = customFont ? ['helvetica', 'times', 'courier', 'custom'] : ['helvetica', 'times', 'courier'];
    pdfFace = order[(order.indexOf(pdfFace) + 1) % order.length];
  }

  async function handleFontFile(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (file.size > 8 * 1024 * 1024) { status = 'That font file is too large to embed (8 MB at most)'; return; }
    customFont = new Uint8Array(await file.arrayBuffer());
    customFontName = file.name;
    pdfFace = 'custom';
    status = `PDF labels will use ${file.name}`;
  }

  async function exportAs(format: ExportFormat): Promise<void> {
    if (!engine) return;
    if (mode === '3d') {
      if (format === 'svg') space3d?.exportSvg();
      else if (format === 'png') void space3d?.exportPng();
      else status = 'PDF and TikZ export are for the 2D view';
      return;
    }
    try {
      const name = filename.replace(/\.pnm\.json$/i, '').replace(/\.json$/i, '') || 'construction';
      const { theme, grid, axes, labels } = PRESETS[exportPreset];
      // While presenting, exports are still frames of the current timeline position.
      engine.set_export_time(presenting ? presentTime : -1);
      if (format === 'pdf') {
        const bytes = pdfFace === 'custom' && customFont ? engine.export_pdf_with_font(theme, grid, axes, labels, customFont) : engine.export_pdf(theme, grid, axes, labels, pdfFace === 'custom' ? 'helvetica' : pdfFace);
        downloadFile(bytes, 'application/pdf', `${name}.pdf`);
      } else if (format === 'png') {
        downloadFile(await pngFromSvg(engine.export_text('svg', theme, grid, axes, labels), 2), 'image/png', `${name}.png`);
      } else {
        const text = engine.export_text(format, theme, grid, axes, labels);
        downloadFile(text, format === 'svg' ? 'image/svg+xml;charset=utf-8' : 'text/x-tex;charset=utf-8', `${name}.${format === 'svg' ? 'svg' : 'tex'}`);
      }
      status = `${format.toUpperCase()} exported · ${PRESETS[exportPreset].label}${presenting ? ` · frame at ${(presentTime / 1000).toFixed(1)} s` : ''}`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Saves the construction as a GeoGebra `.ggb` file and says what could not be written. */
  function exportGeogebra(): void {
    if (!engine) return;
    try {
      const { xml, skipped } = JSON.parse(engine.export_geogebra()) as { xml: string; skipped: string[] };
      const name = filename.replace(/\.pnm\.json$/i, '').replace(/\.json$/i, '') || 'construction';
      downloadFile(writeGgb(xml), 'application/vnd.geogebra.file', `${name}.ggb`);
      status = skipped.length ? `GeoGebra file saved · ${skipped.length} item${skipped.length === 1 ? '' : 's'} could not be written (${skipped[0]})` : 'GeoGebra file saved';
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function openProject(): void {
    fileInput?.click();
  }

  let importReport: ImportReport | null = null;
  let dragOver = false;

  async function handleFileOpen(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (file) await openFile(file);
  }

  /** After a whole document was replaced: reset the selection and show it in the view that has something to show. */
  /** A document that opens bent shows the grid of its curvature as it is, without cross-fading from the square one. */
  function settleGrid(): void { polarP = documentK > 0 ? 1 : 0; }

  function finishOpen(): void {
    selectedId = null;
    resetPicks();
    refresh();
    settleGrid();
    fitView();
    if (spaceItems > 0 && snapshot.objects.length === 0) setMode('3d');
    else if (mode === '3d') { if (spaceItems === 0 && snapshot.objects.length > 0) { mode = '2d'; useStored(false); kick(); } else space3d?.reloaded(); }
  }

  function openExample(example: Example): void {
    if (!engine) return;
    try {
      engine.reset();
      example.build(engine);
      importReport = null;
      filename = `${example.id}.pnm.json`;
      status = `Opened the example “${example.title}”`;
      finishOpen();
    } catch (error) {
      status = `Could not build the example: ${error instanceof Error ? error.message : String(error)}`;
    }
  }

  /** What the landing page offers: the draft from last time if there is one, otherwise a blank canvas. */
  $: draftObjects = snapshot.objects.length + spaceItems;

  /** The title is drawn in light points; two lines on narrow screens. */
  function title(node: HTMLCanvasElement) {
    const mark = startWordmark(node, (width) => (width < 620 ? [[{ text: 'Punctum' }], [{ text: 'et ', accent: true }, { text: 'Motus' }]] : [[{ text: 'Punctum ' }, { text: 'et ', accent: true }, { text: 'Motus' }]]));
    return { destroy: () => mark.stop() };
  }

  /** The origin was clicked: a ring spreads from it, the page lets go, and the grid and axes grow out from the same point. */
  function enterCanvas(fresh = false): void {
    if (!ready || entering) return;
    entering = true;
    if (fresh) newProject();
    setTimeout(() => {
      landing = false;
      if (!fresh && draftObjects > 0) { fitView(); status = 'Restored your latest local draft'; }
      kick();
    }, 380);
  }

  /** Opens a PnM project (.json) or imports a GeoGebra file (.ggb). */
  async function openFile(file: File): Promise<void> {
    if (!engine) return;
    if (file.size > MAX_IMPORT_BYTES) {
      status = `File is too large (maximum ${MAX_IMPORT_BYTES / (1024 * 1024)} MiB)`;
      return;
    }
    try {
      const isGgb = /\.ggb$/i.test(file.name);
      if (isGgb) {
        const xml = await readGeogebraXml(await file.arrayBuffer());
        importReport = JSON.parse(engine.import_geogebra(xml, file.name)) as ImportReport;
        filename = `${file.name.replace(/\.ggb$/i, '')}.pnm.json`;
        status = importReport.skipped === 0
          ? `Imported ${importReport.imported} objects from ${file.name}`
          : `Imported ${importReport.imported} of ${importReport.total} objects — ${importReport.skipped} not supported`;
      } else {
        engine.load_json(await file.text());
        importReport = null;
        filename = file.name.endsWith('.pnm.json') ? file.name : `${file.name.replace(/\.json$/i, '')}.pnm.json`;
        status = `Opened ${file.name}`;
      }
      finishOpen();
    } catch (error) {
      status = `Could not open ${file.name}: ${error instanceof Error ? error.message : String(error)}`;
    }
  }

  function handleDrop(event: DragEvent): void {
    event.preventDefault();
    dragOver = false;
    const file = event.dataTransfer?.files?.[0];
    if (file) void openFile(file);
  }

  /** The look: Space (the sky, glass and light) or Manim (see lib/theme.ts). */
  let look: Theme = theme();
  const LOOKS: { id: Theme; label: string; short: string }[] = [{ id: 'space', label: 'Space theme', short: 'Space' }, { id: 'manim', label: 'Manim theme', short: 'Manim' }];

  /** Grid and axes are kept for each look: on in Space, off in Manim (a Manim video has neither) unless turned on there. */
  const guideKey = (what: 'grid' | 'axes') => `pnm-show-${what}${look === 'manim' ? '-manim' : ''}`;
  function readGuide(what: 'grid' | 'axes'): boolean {
    try {
      const saved = window.localStorage.getItem(guideKey(what));
      return saved === null ? look !== 'manim' : saved !== 'false';
    } catch { return look !== 'manim'; }
  }
  function readGuides(): void {
    showGrid = readGuide('grid');
    showAxes = readGuide('axes');
    if (look === 'manim') { globeGrid = false; globeAxes = false; }
  }

  /** Manim, in 3D on the globe or a hyperbolic model: the grid button shows the grid on the model itself. */
  $: modelGrid = look === 'manim' && mode === '3d' && (round || hyper) && !traits.sheet;
  function toggleGrid(): void {
    if (modelGrid || (onGlobe && !traits.sheet)) { globeGrid = !globeGrid; kick(); return; }
    showGrid = !showGrid;
    try { window.localStorage.setItem(guideKey('grid'), String(showGrid)); } catch {}
    kick();
  }

  function toggleAxes(): void {
    if (onGlobe && !traits.sheet) { globeAxes = !globeAxes; kick(); return; }
    showAxes = !showAxes;
    try { window.localStorage.setItem(guideKey('axes'), String(showAxes)); } catch {}
    kick();
  }

  function toggleInspector(): void {
    showInspector = !showInspector;
  }

  // --- Objects list: grouping modes and the function list ---
  function savedGroupMode(): GroupMode {
    try {
      const saved = window.localStorage.getItem('pnm-object-group');
      return GROUP_MODES.some((m) => m.id === saved) ? (saved as GroupMode) : 'type';
    } catch { return 'type'; }
  }
  let groupMode: GroupMode = savedGroupMode();
  let collapsedGroups = new Set<string>();
  let functionDockHeight = 0;
  let paramsHeight = 0;
  function setGroupMode(mode: GroupMode): void {
    groupMode = mode;
    try { window.localStorage.setItem('pnm-object-group', mode); } catch { /* Storage may be unavailable. */ }
  }
  function toggleGroup(key: string): void {
    const next = new Set(collapsedGroups);
    if (next.has(key)) next.delete(key); else next.add(key);
    collapsedGroups = next;
  }
  function parentsFor(_snapshot: unknown, mode: GroupMode): Map<number, number[]> {
    return mode === 'dependency' && engine ? parentMap(engine.dependency_pairs()) : new Map<number, number[]>();
  }
  function formulaOf(object: GeometryObject): string {
    if (object.kind.type === 'function') return `y = ${object.kind.data.expression}`;
    return object.kind.type === 'implicit' ? object.kind.data.expression : '';
  }
  $: pinnedPoints = fixedPoints(snapshot.constraints);
  $: globeTones = new Map(snapshot.objects.flatMap((o) => { const color = toneOf(o, pinnedPoints); return color ? [[o.id, color] as const] : []; }));
  $: objectParents = parentsFor(snapshot, groupMode);
  /** The Objects tab's search box: matches a row's name, description, kind and number. */
  let objectFilter = '';
  $: needle = objectFilter.trim().toLowerCase();
  $: shownObjects = needle ? snapshot.objects.filter((o) => `${objectTitle(o)} ${objectDetails(o)} ${o.kind.type.replaceAll('_', ' ')} #${o.id}`.toLowerCase().includes(needle)) : snapshot.objects;
  /** The rows of the list. They wait while the panel is closed: every change would measure each row for a move nobody sees. */
  let objectGroups: ReturnType<typeof groupObjects> = [];
  $: if (showInspector) objectGroups = groupObjects(shownObjects, groupMode, objectParents);
  /** A long group puts its rows on the page a step at a time, as the list is scrolled to its end: ten thousand rows,
   *  each gliding in, held up the opening of a large drawing for seconds. */
  const ROW_STEP = 200;
  let rowLimits: Record<string, number> = {};
  function moreRows(key: string): void { rowLimits = { ...rowLimits, [key]: (rowLimits[key] ?? ROW_STEP) + ROW_STEP }; }
  /** Calls `more` when the element comes near the visible part of the inspector. It is watched afresh after every
   *  step, so a marker still in sight brings the next one. */
  function whenSeen(node: HTMLElement, options: { shown: number; more: () => void }) {
    let more = options.more;
    const observer = new IntersectionObserver((entries) => { if (entries.some((entry) => entry.isIntersecting)) more(); }, { root: node.closest('.inspector'), rootMargin: '300px' });
    observer.observe(node);
    return {
      update(next: { shown: number; more: () => void }) { more = next.more; observer.unobserve(node); observer.observe(node); },
      destroy() { observer.disconnect(); },
    };
  }
  $: functionObjects = snapshot.objects.filter(isFunctionObject);
  // --- Duplicate, the context menu, layers and the command palette ---
  let contextMenu: { x: number; y: number; title: string; items: MenuItem[] } | null = null;
  let paletteOpen = false;

  $: hiddenLayers = snapshot.hidden_layers ?? 0;
  $: lockedLayers = snapshot.locked_layers ?? 0;
  const layerBit = (mask: number, layer: number | undefined) => (mask & (1 << (layer ?? 0))) !== 0;

  const selection = (): number[] => (selectedId !== null ? [selectedId] : marqueeIds);

  /** Copies the objects (with what they are built from) a little to the side, and selects the copies. */
  function duplicate(ids: number[] = selection()): void {
    if (solids3d) { space3d?.duplicate(); return; }
    if (!engine || !ids.length) { status = 'Select something to duplicate'; return; }
    // A step of about 24 pixels; the curved planes measure in their own units.
    const step = traits.step ?? 24 / (WORLD_SCALE * view.zoom);
    try {
      const before = snapshot.objects;
      const copies = Array.from(engine.duplicate(Uint32Array.from(ids), step, -step));
      refresh();
      animateDiff(before);
      selectedId = copies.length === 1 ? copies[0] : null;
      marqueeIds = copies.length === 1 ? [] : copies;
      status = `Duplicated ${copies.length} object${copies.length === 1 ? '' : 's'}`;
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function deleteObjects(ids: number[]): void {
    if (ids.length === 1) { deleteById(ids[0]); return; }
    selectedId = null;
    marqueeIds = ids;
    deleteSelected();
  }

  function setLayer(ids: number[], layerOf: (now: number) => number): void {
    if (!engine) return;
    try {
      for (const id of ids) {
        const now = snapshot.objects.find((o) => o.id === id)?.layer ?? 0;
        engine.set_layer(id, Math.max(0, Math.min(9, layerOf(now))));
      }
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function setLayerState(layer: number, hidden: boolean, locked: boolean): void {
    if (!engine) return;
    try {
      const now = performance.now();
      if (hidden !== layerBit(hiddenLayers, layer)) for (const o of snapshot.objects) if ((o.layer ?? 0) === layer) fades.set(o.id, { t0: now, show: !hidden });
      engine.set_layer_state(layer, hidden, locked);
      // Nothing hidden stays selected (its highlight would float in empty space).
      if (hidden && snapshot.objects.some((o) => o.id === selectedId && (o.layer ?? 0) === layer)) selectedId = null;
      status = `Layer ${layer}: ${hidden ? 'hidden' : 'shown'}, ${locked ? 'locked' : 'unlocked'}`;
      refresh();
      kick();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  async function renameObject(id: number): Promise<void> {
    selectedId = id;
    marqueeIds = [];
    if (!showInspector) toggleInspector();
    redraw();
    await tick();
    document.querySelector<HTMLInputElement>('input[aria-label="Object name"]')?.focus();
  }

  async function editText(id: number): Promise<void> {
    selectedId = id;
    marqueeIds = [];
    if (!showInspector) toggleInspector();
    redraw();
    await tick();
    const box = document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Words of the text"]');
    box?.focus();
    box?.select();
  }

  function openObjectMenu(ids: number[], x: number, y: number): void {
    const objects = snapshot.objects.filter((o) => ids.includes(o.id));
    if (!objects.length) return;
    const first = objects[0];
    const layer = first.layer ?? 0;
    const hidden = objects.every((o) => o.hidden);
    const locked = layerBit(lockedLayers, layer);
    const layerHidden = layerBit(hiddenLayers, layer);
    const layers = objects.map((o) => o.layer ?? 0);
    const items: MenuItem[] = [
      { label: 'Duplicate', keys: 'Ctrl D', run: () => duplicate(ids) },
      { label: hidden ? 'Show' : 'Hide', run: () => setVisible(ids, hidden), disabled: layerHidden },
      ...(objects.length === 1 ? [{ label: 'Rename…', run: () => void renameObject(first.id) }] : []),
      ...(objects.length === 1 && first.kind.type === 'text' ? [{ label: 'Edit the words…', run: () => void editText(first.id) }] : []),
      { label: 'Bring forward', separated: true, run: () => setLayer(ids, (now) => now + 1), disabled: layers.every((l) => l === 9) },
      { label: 'Send backward', run: () => setLayer(ids, (now) => now - 1), disabled: layers.every((l) => l === 0) },
      { label: locked ? `Unlock layer ${layer}` : `Lock layer ${layer}`, run: () => setLayerState(layer, layerHidden, !locked) },
      { label: layerHidden ? `Show layer ${layer}` : `Hide layer ${layer}`, run: () => setLayerState(layer, !layerHidden, locked) },
      { label: 'Delete', keys: 'Del', danger: true, separated: true, run: () => deleteObjects(ids), disabled: objects.some((o) => layerBit(lockedLayers, o.layer)) },
    ];
    contextMenu = { x, y, title: objects.length === 1 ? objectTitle(first) : `${objects.length} objects`, items };
  }

  /** A right click in the 3D view: on an object of space, on the plane's figure (a globe or a surface), or on nothing. */
  function openSpaceMenu(x: number, y: number, ids: number[], figure: boolean): void {
    if (!ids.length) { openCanvasMenu(x, y); return; }
    if (figure) { selectedId = ids[0]; marqueeIds = []; redraw(); openObjectMenu(ids, x, y); return; }
    if (!space3d) return;
    const view = space3d;
    const hidden = ids.every((id) => view.isHidden(id));
    const items: MenuItem[] = [
      { label: 'Duplicate', keys: 'Ctrl D', run: () => view.duplicate(ids) },
      { label: hidden ? 'Show' : 'Hide', run: () => view.setHidden(ids, !hidden) },
      { label: 'Delete', keys: 'Del', danger: true, separated: true, run: () => view.remove(ids) },
    ];
    contextMenu = { x, y, title: ids.length === 1 ? view.titleOf(ids[0]) : `${ids.length} objects`, items };
  }

  function openCanvasMenu(x: number, y: number): void {
    const concealed = hiddenLayers;
    const items: MenuItem[] = [
      { label: 'Select all', keys: 'Ctrl A', run: selectAll, disabled: !snapshot.objects.length },
      { label: 'Fit to view', keys: 'F', run: fitView },
      { label: 'Grid', keys: 'Shift G', separated: true, run: toggleGrid },
      { label: 'Axes', keys: 'Shift A', run: toggleAxes },
      ...(concealed ? [{ label: 'Show all layers', run: () => { for (let l = 0; l <= 9; l++) if (layerBit(concealed, l)) setLayerState(l, false, layerBit(lockedLayers, l)); } }] : []),
      { label: 'Command palette…', keys: 'Ctrl K', separated: true, run: () => (paletteOpen = true) },
    ];
    contextMenu = { x, y, title: '', items };
  }

  function handleContextMenu(event: MouseEvent): void {
    event.preventDefault();
    if (!engine || !ready || landing || mode === '3d') return;
    // A long press with a construction tool has already used the press.
    if ((event as PointerEvent).pointerType === 'touch' && tool !== 'select') return;
    const at = pointerPosition(event as PointerEvent);
    if (!at) return;
    const hit = hitTestPoint(snapshot, positions, at.x, at.y, canvas.clientWidth, canvas.clientHeight, 12, view)
      ?? hitTestText(snapshot, at.x, at.y, canvas.clientWidth, canvas.clientHeight, view)
      ?? hitTestMeasure(snapshot, at.x, at.y, canvas.clientWidth, canvas.clientHeight, view)
      ?? hitTestCurve(snapshot, positions, straights, at.x, at.y, canvas.clientWidth, canvas.clientHeight, 8, view);
    finishPointer();
    if (hit === null) { openCanvasMenu(event.clientX, event.clientY); return; }
    if (!marqueeIds.includes(hit)) { marqueeIds = []; selectedId = hit; redraw(); }
    openObjectMenu(marqueeIds.length ? marqueeIds : [hit], event.clientX, event.clientY);
  }

  /** Every action and every tool available now, for the command palette. */
  function commandList(): Command[] {
    const action = (id: string, label: string, run: () => void, keys?: string, group = 'Action'): Command => ({ id, label, run, keys, group });
    const tools = groups.flatMap((group) => group.tools.map((id) => action(`tool-${id}`, labelOf(id, mode), () => setTool(id as Tool), TOOL_META.find((t) => t.id === id)?.shortcut || undefined, group.label)));
    const flat = mode !== '3d';
    return [
      action('new', 'New construction', newProject),
      action('open', 'Open a file…', openProject),
      action('save', 'Save', saveProject, 'Ctrl S'),
      action('undo', 'Undo', undo, 'Ctrl Z'),
      action('redo', 'Redo', redo, 'Ctrl Y'),
      ...(flat ? [
        action('duplicate', 'Duplicate the selection', () => duplicate(), 'Ctrl D'),
        action('delete', 'Delete the selection', deleteSelected, 'Del'),
        action('select-all', 'Select all', selectAll, 'Ctrl A'),
      ] : []),
      action('fit', 'Fit to view', flat ? fitView : () => space3d?.fit(), 'F', 'View'),
      action('grid', 'Toggle the grid', toggleGrid, 'Shift G', 'View'),
      action('axes', 'Toggle the axes', toggleAxes, 'Shift A', 'View'),
      ...(flat && bendable ? [action('curvature-panel', bendOpen ? 'Fold the curvature panel' : 'Open the curvature panel', toggleBend, 'Shift K', 'View')] : []),
      action('theme', look === 'space' ? 'Switch to the Manim theme' : 'Switch to the Space theme', () => setTheme(look === 'space' ? 'manim' : 'space'), undefined, 'View'),
      action('objects', 'Show or hide the Objects panel', toggleInspector, undefined, 'View'),
      action('dimension', flat ? 'Switch to 3D' : 'Switch to 2D', () => setMode(flat ? '3d' : '2d'), undefined, 'View'),
      action('keys', 'Keyboard shortcuts', () => (keysOpen = true), '?', 'Help'),
      action('toolbar', 'Customize the toolbar', () => (toolbarOpen = true), undefined, 'View'),
      action('formulas', 'Functions and equations', openReference, undefined, 'Help'),
      ...(['svg', 'pdf', 'tikz', 'png'] as const).map((format) => action(`export-${format}`, `Export ${format === 'tikz' ? 'TikZ' : format.toUpperCase()}`, () => void exportAs(format), undefined, 'Export')),
      ...tools,
    ];
  }

  function deleteById(id: number): void {
    if (!engine) return;
    try {
      captureGhost(withDescendants([id]));
      engine.delete_object(id);
      if (selectedId === id) selectedId = null;
      status = `Deleted object #${id} and its dependants`;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function objectTitle(object: GeometryObject): string {
    if (object.label) return object.label;
    switch (object.kind.type) {
      case 'point': return `Point P${object.id}`;
      case 'midpoint': return `Midpoint P${object.id}`;
      case 'center': return `Centre P${object.id}`;
      case 'antipode': return `Antipode P${object.id}`;
      case 'pole': return `Pole P${object.id}`;
      case 'polar': return `Polar ${object.id}`;
      case 'conic_polar': return `Polar ${object.id}`;
      case 'conic_pole': return `Pole P${object.id}`;
      case 'perspectivity': case 'involution': return `Image P${object.id}`;
      case 'inversion': return `Inverse point P${object.id}`;
      case 'triangle_centre': return `${object.kind.data.centre[0].toUpperCase()}${object.kind.data.centre.slice(1)} P${object.id}`;
      case 'point_at_infinity': return `Point at infinity P${object.id}`;
      case 'harmonic_conjugate': return `Harmonic conjugate P${object.id}`;
      case 'projective_image': return `Image P${object.id}`;
      case 'offset': return `Point P${object.id}`;
      case 'intersection': return `Intersection P${object.id}`;
      case 'line': return `Line ${object.id}`;
      case 'segment': return `Segment ${object.id}`;
      case 'ray': return `Ray ${object.id}`;
      case 'perpendicular': return `Perpendicular ${object.id}`;
      case 'parallel': return `Parallel ${object.id}`;
      case 'limiting_parallel': return `Limiting parallel ${object.id}`;
      case 'horocycle': return `Horocycle ${object.id}`;
      case 'hypercycle': return `Hypercycle ${object.id}`;
      case 'common_perpendicular': return `Common perpendicular ${object.id}`;
      case 'perpendicular_bisector': return `Perpendicular bisector ${object.id}`;
      case 'angle_bisector': return `Angle bisector ${object.id}`;
      case 'circle_through_three': return `Circle ${object.id}`;
      case 'polygon': return `Polygon ${object.id}`;
      case 'circle_radius': return `Circle ${object.id}`;
      case 'tangent': return `Tangent ${object.id}`;
      case 'point_on': return `Point P${object.id} on #${object.kind.data.curve}`;
      case 'arc': return `Arc ${object.id}`;
      case 'sector': return `Sector ${object.id}`;
      case 'semicircle': return `Semicircle ${object.id}`;
      case 'function': return `y = ${object.kind.data.expression}`;
      case 'implicit': return object.kind.data.expression;
      case 'ellipse': return `Ellipse ${object.id}`;
      case 'hyperbola': return `Hyperbola ${object.id}`;
      case 'parabola': return `Parabola ${object.id}`;
      case 'tangent_at': return `Tangent ${object.id}`;
      case 'angle': case 'line_angle': return `Angle ${object.id}`;
      case 'measure': return `Measurement ${object.id}`;
      case 'text': return `Text ${object.id}`;
      case 'parametric': return `Curve ${object.id}`;
      case 'locus': return `Locus ${object.id}`;
      case 'envelope': return `Envelope ${object.id}`;
      case 'conic_five': case 'conic_matrix': return `Conic ${object.id}`;
      case 'circle_compass': return `Circle ${object.id}`;
      case 'reflect': return `Reflection P${object.id}`;
      case 'rotate': return `Rotated point P${object.id}`;
      case 'boost': return `Boosted point P${object.id}`;
      case 'null_line': return `Light line ${object.id}`;
      case 'translate': return `Translated point P${object.id}`;
      case 'dilate': return `Dilated point P${object.id}`;
      default: return `Circle ${object.id}`;
    }
  }

  function objectSymbol(object: GeometryObject): string {
    switch (object.kind.type) {
      case 'point': return '•';
      case 'midpoint': return '◦';
      case 'center': return '◦';
      case 'antipode': return '⊗';
      case 'pole': return '⊙';
      case 'polar': return '／';
      case 'conic_polar': return '／';
      case 'conic_pole': return '⊙';
      case 'inversion': case 'triangle_centre': case 'perspectivity': case 'involution': return '◦';
      case 'point_at_infinity': return '∞';
      case 'harmonic_conjugate': return '◦';
      case 'projective_image': return '◦';
      case 'offset': return '◦';
      case 'intersection': return '×';
      case 'line': return '／';
      case 'segment': return '⎯';
      case 'ray': return '↗';
      case 'perpendicular': return '⊥';
      case 'parallel': return '∥';
      case 'limiting_parallel': return '∥';
      case 'horocycle': case 'hypercycle': return '○';
      case 'common_perpendicular': return '⊥';
      case 'perpendicular_bisector': return '⊥';
      case 'angle_bisector': return '∠';
      case 'polygon': return '▱';
      case 'reflect': case 'rotate': case 'boost': case 'translate': case 'dilate': return '◦';
      default: return '◯';
    }
  }

  function objectDetails(object: GeometryObject): string {
    switch (object.kind.type) {
      case 'point': {
        // In another model of the plane a point is where that model shows it.
        const at = movesPoints(model) || bendable ? positions.get(object.id) : object.kind.data.position;
        return at ? `x ${at.x.toFixed(3)} · y ${at.y.toFixed(3)}` : 'On the far hemisphere';
      }
      case 'midpoint': return `Midpoint of P${object.kind.data.a} and P${object.kind.data.b}`;
      case 'center': return `Centre of #${object.kind.data.of}`;
      case 'antipode': return `Opposite P${object.kind.data.of}`;
      case 'pole': return `Pole of #${object.kind.data.of}`;
      case 'polar': return `Polar of P${object.kind.data.of}`;
      case 'conic_polar': return `Polar of P${object.kind.data.point} for #${object.kind.data.conic}`;
      case 'conic_pole': return `Pole of #${object.kind.data.line} for #${object.kind.data.conic}`;
      case 'inversion': return `P${object.kind.data.point} inverted in #${object.kind.data.circle}`;
      case 'perspectivity': return `P${object.kind.data.point} from P${object.kind.data.center} onto #${object.kind.data.line}`;
      case 'involution': return `P${object.kind.data.point}, centre P${object.kind.data.center}, axis #${object.kind.data.axis}`;
      case 'triangle_centre': return `Of the triangle P${object.kind.data.a}, P${object.kind.data.b}, P${object.kind.data.c}`;
      case 'point_at_infinity': return `Direction of #${object.kind.data.of}`;
      case 'harmonic_conjugate': return `Conjugate of P${object.kind.data.c} for P${object.kind.data.a}, P${object.kind.data.b}`;
      case 'projective_image': return `Image of P${object.kind.data.point} under P${object.kind.data.from.join(' P')} → P${object.kind.data.to.join(' P')}`;
      case 'offset': return `${object.kind.data.length} from P${object.kind.data.from} at ${+object.kind.data.degrees.toFixed(2)}°`;
      case 'intersection': return `Intersection of #${object.kind.data.first} and #${object.kind.data.second}`;
      case 'line': return `Through P${object.kind.data.start} and P${object.kind.data.end}`;
      case 'segment': return `From P${object.kind.data.start} to P${object.kind.data.end}`;
      case 'ray': return `From P${object.kind.data.start} through P${object.kind.data.through}`;
      case 'perpendicular': return `Through P${object.kind.data.through}, perpendicular to #${object.kind.data.reference}`;
      case 'parallel': return `Through P${object.kind.data.through}, parallel to #${object.kind.data.reference}`;
      case 'limiting_parallel': return `Through P${object.kind.data.through}, limiting parallel to #${object.kind.data.reference}`;
      case 'horocycle': return `About P${object.kind.data.center}, through P${object.kind.data.through}`;
      case 'hypercycle': return `Of #${object.kind.data.line}, through P${object.kind.data.through}`;
      case 'common_perpendicular': return `Perpendicular to #${object.kind.data.first} and #${object.kind.data.second}`;
      case 'perpendicular_bisector': return `Bisects P${object.kind.data.a}–P${object.kind.data.b}`;
      case 'angle_bisector': return `Angle P${object.kind.data.a} P${object.kind.data.vertex} P${object.kind.data.b}`;
      case 'circle_through_three': return `Through P${object.kind.data.a}, P${object.kind.data.b}, P${object.kind.data.c}`;
      case 'circle_radius': return `Centre P${object.kind.data.center} · radius ${object.kind.data.radius}`;
      case 'point_on': return `On #${object.kind.data.curve}`;
      case 'arc': case 'sector': return `Centre P${object.kind.data.center} from P${object.kind.data.start} to P${object.kind.data.end}`;
      case 'semicircle': return `Diameter P${object.kind.data.a}–P${object.kind.data.b}`;
      case 'function': return `f(x) = ${object.kind.data.expression}`;
      case 'implicit': return `Curve ${object.kind.data.expression}`;
      case 'ellipse': case 'hyperbola': return `Foci P${object.kind.data.f1}, P${object.kind.data.f2} · through P${object.kind.data.through}`;
      case 'parabola': return `Focus P${object.kind.data.focus} · directrix #${object.kind.data.directrix}`;
      case 'tangent_at': return `At P${object.kind.data.point}`;
      case 'line_angle': return `#${object.kind.data.first}, #${object.kind.data.second}`;
      case 'angle': return `P${object.kind.data.a}, P${object.kind.data.vertex}, P${object.kind.data.b}`;
      case 'text': return object.kind.data.content.replaceAll('\n', ' ').slice(0, 48);
      case 'parametric': return `(${object.kind.data.x}, ${object.kind.data.y}) for ${object.kind.data.parameter} from ${object.kind.data.from.toFixed(2)} to ${object.kind.data.to.toFixed(2)}`;
      case 'measure': return `${object.kind.data.quantity} of ${object.kind.data.targets.map((id) => `#${id}`).join(' ')}`;
      case 'locus': return `P${object.kind.data.tracer} as P${object.kind.data.mover} moves`;
      case 'envelope': return `#${object.kind.data.path} as P${object.kind.data.mover} moves`;
      case 'conic_five': return `Through ${object.kind.data.points.map((id) => `P${id}`).join(' ')}`;
      case 'conic_matrix': return 'Given by its equation';
      case 'circle_compass': return `Centre P${object.kind.data.center} · radius |P${object.kind.data.a}P${object.kind.data.b}|`;
      case 'tangent': return `From P${object.kind.data.point} to circle #${object.kind.data.circle}`;
      case 'polygon': return `Vertices ${object.kind.data.vertices.map((id) => `P${id}`).join(' ')}`;
      case 'reflect': return `P${object.kind.data.point} mirrored in #${object.kind.data.mirror}`;
      case 'rotate': return `P${object.kind.data.point} turned ${object.kind.data.degrees}° about P${object.kind.data.center}`;
      case 'boost': return `P${object.kind.data.point} boosted by ${object.kind.data.rapidity} about P${object.kind.data.center}`;
      case 'null_line': return `Light through P${object.kind.data.through}, ${object.kind.data.index ? 'to the left' : 'to the right'}`;
      case 'translate': return `P${object.kind.data.point} moved by P${object.kind.data.from}→P${object.kind.data.to}`;
      case 'dilate': return `P${object.kind.data.point} scaled ×${object.kind.data.factor} from P${object.kind.data.center}`;
      default: return `Centre P${object.kind.data.center} · through P${object.kind.data.through}`;
    }
  }
</script>

<svelte:head>
  <title>PnM — Punctum et Motus</title>
  <meta name="description" content="A lightweight geometry workspace for points, lines and motion." />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <meta name="theme-color" content="#000000" />
</svelte:head>

<div class="app-shell" class:landing class:mode-3d={mode === '3d'} class:stack-dock={stackDock} style:--pm-h={parameters.length ? `${paramsHeight + 10}px` : '0px'}>
  <!-- The sky and the construction fill the whole window; everything else floats on top. -->
  <main class="stage" class:drag-over={dragOver} ondragover={(event) => { event.preventDefault(); dragOver = true; }} ondragleave={() => dragOver = false} ondrop={handleDrop}>
    <canvas bind:this={cosmosCanvas} class="cosmos" class:faded={lagging || look === 'manim'} data-paused={skyStopped} aria-hidden="true" ontransitionend={() => (skyStopped = lagging || look === 'manim')}></canvas>
    <canvas bind:this={afterimage} class="afterimage" aria-hidden="true"></canvas>
    <canvas
      bind:this={canvas}
      class:hovering={hoverId !== null && tool === 'select'}
      class="geometry-canvas"
      aria-label="Geometry construction canvas"
      onpointerdown={handlePointerDown}
      oncontextmenu={handleContextMenu}
      onpointermove={handlePointerMove}
      onpointerup={endPointer}
      onpointercancel={endPointer}
      onpointerleave={() => { if (hoverId !== null || cursorWorld) { hoverId = null; cursorWorld = null; redraw(); kick(); } }}
      onwheel={handleWheel}
      onlostpointercapture={(event) => { if (!touches.has(event.pointerId)) finishPointer(); }}
    ></canvas>
    <Space3D bind:this={space3d} {engine} globe={round} ball={hyper && !round} surface={hyper && onSurface ? surface : traits.sheet ? 'sheet' : ''} onspot={(id) => positions.get(id)} tones={globeTones} onglobe={globeEvent} angle={angleDegrees} factor={dilationFactor} radius={radiusValue} plane={plane3d} onplanemove={movePlanePoint} onplanedone={planePointDone} visible={mode === '3d'} {filename} mesh={modelGrid && globeGrid} grid={(round ? globeGrid : showGrid) && !landing && !hyper && !modelGrid} axes={(round ? globeAxes : showAxes) && !landing && !hyper} bind:perspective={perspective3d} bind:showHidden={showHidden3d} bind:technical={technical3d} bind:workZ={workZ3d} bind:count={spaceItems} onmenu={openSpaceMenu} onzoom={(z) => (zoom3d = z)} onstatus={(text) => (status = text)} onchange={() => { scheduleSave(); spaceItems = engine ? engine.space_item_count() + plane3d.length : 0; }} />
    <div bind:this={aura} class="aura" aria-hidden="true"></div>
    {#if marquee}
      <div class="marquee-box" style="left:{Math.min(marquee.x0, marquee.x1)}px;top:{Math.min(marquee.y0, marquee.y1)}px;width:{Math.abs(marquee.x1 - marquee.x0)}px;height:{Math.abs(marquee.y1 - marquee.y0)}px"></div>
    {/if}
    {#if !ready && !landing}
      <div class="canvas-overlay" out:glide={{ y: 0, duration: 300 }}>
        {#if engineError}
          <strong>Geometry engine unavailable</strong>
          <span>{engineError}</span>
          <small>Run the WebAssembly build command, then restart the development server.</small>
        {:else}
          <span class="loading-orb"></span>
        {/if}
      </div>
    {/if}
  </main>


  {#if bendShown}
    <div id="bend-panel" bind:offsetHeight={bendHeight} class="glass bend-panel" class:moving={bendGoal !== null || timeGoal !== null} role="group" aria-label="Curvature of the plane" in:grow={{ duration: 260 }} out:grow={{ duration: 170 }}>
      {#if blocked}
        <div class="bend-blocked" role="alert" transition:slide={{ duration: 260 }}>
          <p>No meaning there: {blocked.names}</p>
          <div>
            <button onclick={removeBlockers}>Delete and switch</button>
            <button onclick={() => { clearBlocked(); pendingCell = null; redraw(); }}>Keep</button>
          </div>
        </div>
      {/if}
      <div class="bend-head">
        {#if proj}<strong>Projective · no K</strong>{:else if normed}<strong><MathText text={pText(snapshot.geometry?.gauge)} /></strong>{:else if hilbert}<strong>{snapshot.geometry?.domain?.funk ? 'Funk' : 'Hilbert'}</strong>{:else}<strong><MathText text={`$K = ${formatK(Number(documentK.toFixed(2))).replace('−', '-')}$`} /></strong>{/if}
        {#if documentK > 0 && family !== 'cayley_klein'}
          <button class="bend-switch" role="switch" aria-checked={family === 'elliptic'} aria-label="Elliptic plane" onclick={toggleElliptic} transition:glide={{ y: 0, duration: 240 }}><span class:on={family !== 'elliptic'}>Sphere</span><i class:on={family === 'elliptic'}></i><span class:on={family === 'elliptic'}>Elliptic</span></button>
        {/if}
        {#if documentK === 0 || family === 'cayley_klein'}
          <div class="plane-wrap" transition:unfold|global={{ gap: 14 }}>
            <button bind:this={geometryButton} class="plane-pick" aria-haspopup="dialog" aria-expanded={planeOpen === 'geometry'} aria-controls="ck-table" aria-label="Geometry" onclick={() => (planeOpen = planeOpen === 'geometry' ? null : 'geometry')}><small>Geometry</small>{#key nowName}<span><MathText text={nowName} /></span>{/key}<i class:up={planeOpen === 'geometry'}></i></button>
            {#if planeOpen === 'geometry'}
              <div id="ck-table" class="menu plane-menu ck-menu" role="dialog" aria-label="The nine Cayley–Klein planes" in:glide={{ y: 8, duration: 260 }} out:glide={{ y: 8, duration: 170 }}>
                <p class="curv-group">Geometry · Cayley–Klein</p>
                <!-- svelte-ignore a11y_interactive_supports_focus -->
                <div class="ck-grid" role="radiogroup" aria-label="Distances (columns) and angles (rows)" onkeydown={tableKeys}>
                  <span></span>
                  {#each [-1, 0, 1] as k (k)}<span class="ck-col">{k < 0 ? 'K < 0' : k > 0 ? 'K > 0' : 'K = 0'}</span>{/each}
                  {#each CK_ROWS as row (row.k2)}
                    <span class="ck-row">{row.name}</span>
                    {#each CK_CELLS.filter((c) => c.k2 === row.k2) as cell (cell.name)}
                      {@const on = nowCell === cell}
                      <button role="radio" aria-checked={on} tabindex={on || (!nowCell && cell.k1 === 0 && cell.k2 === 1) ? 0 : -1} class="ck-cell" class:current={on} onclick={() => void pickCell(cell)} aria-label="{cell.name}, {cell.tag}" data-tip={cell.tag}>
                        <svg viewBox="-12 -12 24 24" aria-hidden="true">{@html absoluteIcon(cell)}</svg>
                        <b>{cell.name}</b>
                        {#if on}<span class="ck-check" aria-hidden="true" transition:glide={{ y: 0, duration: 200 }}></span>{/if}
                      </button>
                    {/each}
                  {/each}
                </div>
                <div class="ck-side">
                <button class="bend-switch ck-absolute" role="switch" aria-checked={showAbsolute} disabled={family !== 'cayley_klein'} data-tip={family !== 'cayley_klein' ? 'Drawn in the five new cells, where it is not the edge of the picture' : undefined} onclick={toggleAbsolute}><span class:on={showAbsolute}>Absolute</span><i class:on={showAbsolute}></i></button>
                <p class="curv-group">Other geometries</p>
                {#each MENU as info (info.id)}
                  <button role="radio" aria-checked={info.id === family} class:current={info.id === family} onclick={() => { planeOpen = null; chooseGeometry(info.id); }}>{info.name}<em>{info.model}</em></button>
                {/each}
                <p class="curv-group">Normed planes</p>
                {#each NORMED as entry (entry.name)}
                  {@const on = normed && (snapshot.geometry?.gauge?.kind ?? 'lp') === entry.kind}
                  <button role="radio" aria-checked={on} class:current={on} onclick={() => void chooseNorm(entry.kind, entry.q ?? 0)}><MathText text={entry.name} /><em><MathText text={entry.tag} /></em></button>
                {/each}
                </div>
              </div>
            {/if}
          </div>
        {/if}
        {#if documentK === 0 && family !== 'cayley_klein' && !proj && !normed && !hilbert}
          <div class="plane-wrap" transition:unfold|global={{ gap: 14 }}>
            <button class="plane-pick" aria-haspopup="menu" aria-expanded={planeOpen === 'shape'} aria-label="Shape" onclick={() => (planeOpen = planeOpen === 'shape' ? null : 'shape')}><small>Shape</small>{#key family}<span>{SHAPES.find((entry) => entry.id === (traits.glued ? family : 'euclidean'))?.name}</span>{/key}<i class:up={planeOpen === 'shape'}></i></button>
            {#if planeOpen === 'shape'}
              <div class="menu plane-menu" role="menu" aria-label="Shape" transition:glide={{ y: 8, duration: 200 }}>
                <p class="curv-group">Shape</p>
                {#each SHAPES as entry (entry.name)}
                  {@const now = traits.glued ? family : 'euclidean'}
                  <button role="menuitemradio" aria-checked={entry.id === now} class:current={entry.id === now} onclick={() => { planeOpen = null; if (entry.id !== now) switchPlane(entry.id); }}>{entry.name}</button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
        <button class="bend-fold" aria-expanded="true" aria-controls="bend-panel" aria-label="Fold the curvature panel" data-tip="Fold · ⇧ K" onclick={toggleBend}><i></i></button>
      </div>
      {#if normed}
        {@const gauge = snapshot.geometry?.gauge}
        {#if (gauge?.kind ?? 'lp') === 'lp'}
          <input type="range" min="0" max="1" step="0.005" value={1 - (gaugeGoal ?? gauge?.q ?? 0)} aria-label="p: the norm, from taxicab (1) through Euclid (2) to Chebyshev (∞)" onpointerdown={beginGauge} onpointerup={(e) => e.currentTarget.blur()} onkeydown={(e) => { if (!e.repeat && (e.key.startsWith('Arrow') || e.key.startsWith('Page') || e.key === 'Home' || e.key === 'End')) beginGauge(); }} oninput={(e) => setGauge('lp', snapQ(1 - Number(e.currentTarget.value)))} />
          <div class="bend-marks">
            <button onclick={() => gaugeTo(1)}>1 taxicab</button>
            <button onclick={() => gaugeTo(.5)}>2 Euclid</button>
            <button onclick={() => gaugeTo(0)}>∞ Chebyshev</button>
          </div>
        {:else}
          <p class="bend-note" transition:slide={{ duration: 240 }}>{gauge?.kind === 'hexagon' ? 'The unit circle is a regular hexagon: the plane of a hexagonal grid, where Birkhoff perpendicularity goes both ways.' : 'The unit circle is the polygon that was selected, mirrored through its centre and scaled to the area of a circle.'}</p>
        {/if}
      {:else if hilbert}
        <div class="domain-row" role="radiogroup" aria-label="Domain">
          {#each DOMAINS as entry (entry.kind)}
            {@const on = (snapshot.geometry?.domain?.kind ?? 'triangle') === entry.kind}
            <button role="radio" aria-checked={on} class:current={on} onclick={() => setDomain(entry.kind, !!snapshot.geometry?.domain?.funk)}>{entry.name}</button>
          {/each}
          <button class="bend-switch" role="switch" aria-checked={!!snapshot.geometry?.domain?.funk} aria-label="Funk distance" data-tip="Funk's distance is not symmetric: Hilbert's is the mean of the two ways" onclick={() => setDomain(snapshot.geometry?.domain?.kind ?? 'triangle', !snapshot.geometry?.domain?.funk)}><span class:on={!snapshot.geometry?.domain?.funk}>Hilbert</span><i class:on={!!snapshot.geometry?.domain?.funk}></i><span class:on={!!snapshot.geometry?.domain?.funk}>Funk</span></button>
        </div>
      {:else if !proj}
      <input bind:this={bendSlider} type="range" min="-1" max="1" step="0.01" value={bendGoal !== null && !bendNamed ? bendGoal : documentK} aria-label="Curvature K" onpointerdown={beginBend} onpointerup={(e) => e.currentTarget.blur()} onkeydown={(e) => { if (!e.repeat && (e.key.startsWith('Arrow') || e.key.startsWith('Page') || e.key === 'Home' || e.key === 'End')) beginBend(); }} oninput={(e) => easeBend(snapK(Number(e.currentTarget.value)))} />
      <div class="bend-marks">
        {#each kMarks as name, index (index)}
          <button onclick={() => bendTo(index - 1)}>{['−1', '0', '+1'][index]} {#key name}<span in:glide={{ y: 0, duration: 220 }}>{name}</span>{/key}</button>
        {/each}
      </div>
      {#if family === 'cayley_klein'}
        <div class="time-row" transition:slide={{ duration: 320 }}>
          <div class="time-slider">
            <span class="time-name">Time <b>{formatK(Number(documentT.toFixed(2)))}</b></span>
            <input type="range" min="-1" max="1" step="0.01" value={timeGoal !== null && !timeNamed ? timeGoal : documentT} aria-label="Time: the kind of angle, from a Lorentz boost (−1) through a Galilean shear (0) to a turn (+1)" onpointerdown={beginTime} onpointerup={(e) => e.currentTarget.blur()} onkeydown={(e) => { if (!e.repeat && (e.key.startsWith('Arrow') || e.key.startsWith('Page') || e.key === 'Home' || e.key === 'End')) beginTime(); }} oninput={(e) => void easeTime(snapT(Number(e.currentTarget.value)))} />
            <div class="bend-marks">
              <button onclick={() => void timeTo(-1)}>−1 relativistic</button>
              <button onclick={() => void timeTo(0)}>0 Newtonian</button>
              <button onclick={() => void timeTo(1)}>+1 rotation</button>
            </div>
          </div>
        </div>
      {/if}
    {/if}
    </div>
  {/if}

  <div class="hud hud-left">
    <div class="menu-wrap">
      <button class:active={menuOpen} class="glass-button" aria-label="Menu" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => menuOpen = !menuOpen}>
        <svg viewBox="0 0 24 24">{@html ICONS.menu}</svg>
      </button>
      {#if menuOpen}
        <div class="menu" role="menu" use:dragScroll out:glide={{ y: -6, duration: 170 }}>
          <button role="menuitem" onclick={() => { menuOpen = false; newProject(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.file}</svg>New</button>
          <button role="menuitem" onclick={() => { menuOpen = false; openProject(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.open}</svg>Open… <small>.json · .ggb</small></button>
          <button role="menuitem" onclick={() => { menuOpen = false; saveProject(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.save}</svg>Save<kbd>Ctrl S</kbd></button>
          <button role="menuitem" onclick={() => { menuOpen = false; exportAs('svg'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export SVG</button>
          <button role="menuitem" onclick={() => { menuOpen = false; exportAs('pdf'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export PDF</button>
          <button role="menuitem" onclick={() => { menuOpen = false; exportAs('tikz'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export TikZ</button>
          <button role="menuitem" onclick={() => { menuOpen = false; exportAs('png'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export PNG</button>
          <button role="menuitem" onclick={() => { menuOpen = false; exportGeogebra(); }} disabled={!ready || mode === '3d' || family !== 'euclidean'} data-tip={family !== 'euclidean' ? 'GeoGebra has only the Euclidean plane' : undefined}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export GeoGebra (.ggb)</button>
          <button role="menuitem" onclick={cycleFace}><svg viewBox="0 0 24 24">{@html ICONS.check}</svg>PDF font: {pdfFace === 'custom' ? customFontName : pdfFace[0].toUpperCase() + pdfFace.slice(1)}</button>
          <button role="menuitem" onclick={() => fontInput?.click()}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Choose PDF font file (.ttf)…</button>
          <button role="menuitem" onclick={() => { menuOpen = false; openReference(); }}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Functions &amp; equations…</button>
          <button role="menuitem" onclick={() => { menuOpen = false; paletteOpen = true; }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Command palette<kbd>Ctrl K</kbd></button>
          <button role="menuitem" onclick={() => { menuOpen = false; keysOpen = true; }}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Keyboard shortcuts<kbd>?</kbd></button>
          <button role="menuitem" onclick={() => { menuOpen = false; toolbarOpen = true; }}><svg viewBox="0 0 24 24">{@html ICONS.panel}</svg>Customize toolbar…</button>
          <button role="menuitem" onclick={cyclePreset}><svg viewBox="0 0 24 24">{@html ICONS.check}</svg>Preset: {PRESETS[exportPreset].label}</button>
          <hr />
          <p class="menu-label">Examples</p>
          {#each EXAMPLES as example}
            <button role="menuitem" onclick={() => { menuOpen = false; openExample(example); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.file}</svg>{example.title}<small>{example.kind}</small></button>
          {/each}
          <hr />
          {#if mode === '3d'}
            <button role="menuitemcheckbox" aria-checked={perspective3d} onclick={() => (perspective3d = !perspective3d)}><svg viewBox="0 0 24 24">{@html ICONS.fit}</svg>Perspective view<i class:on={perspective3d}></i></button>
            <button role="menuitemcheckbox" aria-checked={showHidden3d} onclick={() => (showHidden3d = !showHidden3d)}><svg viewBox="0 0 24 24">{@html ICONS.hide}</svg>Show hidden objects<i class:on={showHidden3d}></i></button>
            <button role="menuitemcheckbox" aria-checked={technical3d} onclick={() => (technical3d = !technical3d)}><svg viewBox="0 0 24 24">{@html ICONS.cube}</svg>Hidden edges dashed<i class:on={technical3d}></i></button>
            <hr />
          {/if}
          <div class="theme-row" role="group" aria-label="Theme">
            <svg viewBox="0 0 24 24">{@html ICONS.sun}</svg>Theme
            <span class="theme-pick" class:second={look === LOOKS[1].id}>
              {#each LOOKS as option}
                <button role="menuitemradio" aria-checked={look === option.id} aria-label={option.label} class:on={look === option.id} onclick={() => setTheme(option.id)}>{option.short}</button>
              {/each}
            </span>
          </div>
          <button role="menuitemcheckbox" aria-checked={gridSnap} onclick={toggleGridSnap}><svg viewBox="0 0 24 24">{@html ICONS.magnet}</svg>Snap to grid<kbd>G</kbd><i class:on={gridSnap}></i></button>
          <button role="menuitemcheckbox" aria-checked={objectSnap} onclick={toggleObjectSnap}><svg viewBox="0 0 24 24">{@html ICONS.magnet}</svg>Snap to objects<kbd>O</kbd><i class:on={objectSnap}></i></button>
          <hr />
          <p class="menu-keys"><kbd>Space</kbd> drag to pan · <kbd>Scroll</kbd> zoom · <kbd>0</kbd> fit · <kbd>Ctrl A</kbd> select all · <kbd>Esc</kbd> cancel</p>
        </div>
      {/if}
    </div>
    <span class="file-name">{filename.replace(/\.pnm\.json$/i, '')}</span>
    {#if mode === '3d'}
      <span class="file-name tag3d">{round ? snapshot.objects.length : spaceItems} {(round ? snapshot.objects.length : spaceItems) === 1 ? 'object' : 'objects'}</span>
      {#if !round}<label class="zchip" data-tip="Height of the plane new points are placed on">z <input type="number" step="0.5" bind:value={workZ3d} aria-label="Work plane height" /></label>{/if}
    {/if}
    <input bind:this={fontInput} class="visually-hidden" type="file" accept=".ttf,font/ttf" onchange={handleFontFile} />
    <input bind:this={fileInput} class="visually-hidden" type="file" accept=".json,.pnm.json,.ggb,application/json" onchange={handleFileOpen} />
  </div>

  <div class="hud hud-right">
    <button class="glass-button" aria-label="Undo" data-tip="Undo · Ctrl Z" onclick={undo} disabled={!canUndo}><svg viewBox="0 0 24 24">{@html ICONS.undo}</svg></button>
    <button class="glass-button" aria-label="Redo" data-tip="Redo · Ctrl Y" onclick={redo} disabled={!canRedo}><svg viewBox="0 0 24 24">{@html ICONS.redo}</svg></button>
    <button class:active={bendOpen && mode === '2d'} class="glass-button curv-toggle" aria-label={`Geometry: ${plainText(geometryName)}`} aria-expanded={mode === '2d' && bendOpen} aria-controls="bend-panel" disabled={mode === '3d'} data-tip={mode === '3d' ? 'Back to 2D to change the geometry' : `${geometryName}${curvatureText ? ' · ' + curvatureText : ''} · ⇧ K`} onclick={toggleBend}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">{@html geometry.icon}</svg>
      {#key geometryName}<span in:glide={{ y: 4, duration: 220 }}><MathText text={geometryName} /></span>{/key}
    </button>
    {#if hyper && mode === '3d'}
      <div class="curv-wrap surface-wrap" class:open={surfaceOpen}>
        <button class:active={surfaceOpen} class="glass-button mode-toggle view-toggle" aria-label={`Model: ${surfaceOf(surface).name}`} aria-haspopup="menu" aria-expanded={surfaceOpen} data-tip={surfaceOpen ? undefined : `${surfaceOf(surface).name} · ${surfaceOf(surface).note}`} onclick={() => (surfaceOpen = !surfaceOpen)}>{surfaceOf(surface).name}</button>
        {#if surfaceOpen}
          <div class="menu curv-menu" role="menu" aria-label="Model" transition:glide>
            <p class="menu-keys curv-title">Model</p>
            {#each SURFACES as info (info.id)}
              <button role="menuitemradio" aria-checked={info.id === surface} class:current={info.id === surface} onclick={() => switchSurface(info.id)}>
                <span>{info.name}<small>{info.note}</small></span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
    {#if MODELS[geometry.id] && mode === '2d'}<button class="glass-button mode-toggle view-toggle" aria-label={`${modelOf(model).name} model · switch to the ${nextModel(family, model).name} model`} data-tip={`${modelOf(model).note} · click for ${nextModel(family, model).name}`} onclick={() => switchModel(nextModel(family, model).id)}>{modelOf(model).name}</button>{/if}
    {#if proj && mode === '2d'}<button class="glass-button mode-toggle view-toggle" aria-label={projDisk ? 'Disk view · switch to the affine chart' : 'Chart view · switch to the disk'} data-tip={projDisk ? 'The whole plane · click for the affine chart' : 'The plane z = 1 · click for the disk'} onclick={toggleProjectiveView}>{projDisk ? 'Disk' : 'Chart'}</button>{/if}
    {#if traits.space !== false}<button class:active={mode === '3d'} class="glass-button mode-toggle" aria-label={mode === '3d' ? 'Switch to 2D' : 'Switch to 3D'} data-tip={mode === '3d' ? 'Click for 2D' : hyper ? 'Click for the plane on a surface' : proj ? 'Click for the sphere model' : traits.globe ? 'Click for the sphere' : 'Click for the 3D view'} onclick={() => setMode(mode === '3d' ? '2d' : '3d')}>{mode === '3d' ? '3D' : '2D'}</button>{/if}
    <button class:active={showInspector} class="glass-button" aria-label="Objects and properties" aria-expanded={showInspector} data-tip="Objects" onclick={toggleInspector}><svg viewBox="0 0 24 24">{@html ICONS.panel}</svg></button>
  </div>

  <div class="zoom-pill glass" aria-label="View controls" style:bottom={tool === 'function' ? `calc(var(--fd-bottom) + ${functionDockHeight + 14}px + var(--pm-mobile))` : null}>
    <button aria-label="Zoom out" onclick={() => zoomBy(1 / 1.25)}><svg viewBox="0 0 24 24"><path d="M6 12h12"/></svg></button>
    <span>{Math.round((mode === '3d' ? zoom3d : view.zoom) * 100)}%</span>
    <button aria-label="Zoom in" onclick={() => zoomBy(1.25)}><svg viewBox="0 0 24 24"><path d="M6 12h12M12 6v12"/></svg></button>
    <i></i>
    {#if mode === '2d'}<button class:on={boxSelect} class="icon" aria-label="Select area" aria-pressed={boxSelect} data-tip="Select area · ⇧drag" onclick={toggleBoxSelect}><svg viewBox="0 0 24 24">{@html ICONS.boxselect}</svg></button>{/if}
    <button class="icon" aria-label="Fit to construction" data-tip="Fit · 0" onclick={fitView}><svg viewBox="0 0 24 24">{@html ICONS.fit}</svg></button>
    <button class:on={modelGrid ? globeGrid : onGlobe && !hyper && !traits.sheet ? globeGrid : showGrid && !noGrid} disabled={!modelGrid && noGrid && (!onGlobe || hyper)} class="icon" aria-label="Toggle grid" aria-pressed={modelGrid || onGlobe ? globeGrid : showGrid} data-tip="Grid · ⇧G" onclick={toggleGrid}><svg viewBox="0 0 24 24">{@html ICONS.grid}</svg></button>
    <button class:on={onGlobe && !hyper && !traits.sheet ? globeAxes : showAxes && !gridless} disabled={gridless && (!onGlobe || hyper || !!traits.sheet)} class="icon" aria-label="Toggle axes" aria-pressed={onGlobe ? globeAxes : showAxes} data-tip="Axes · ⇧A" onclick={toggleAxes}><svg viewBox="0 0 24 24">{@html ICONS.axes}</svg></button>
    <button class:on={presenting} class="icon" aria-label="Presentation mode" aria-pressed={presenting} data-tip="Present" onclick={() => (presenting ? stopPresenting() : startPresenting())}><svg viewBox="0 0 24 24">{@html ICONS.present}</svg></button>
  </div>


  {#if parameters.length}
    <aside class="params glass" aria-label="Parameters" bind:offsetHeight={paramsHeight} style:--fd-up={tool === 'function' ? `${functionDockHeight + 14}px` : null} transition:glide>
      {#each parameters as parameter (parameter.name)}
        <label>
          <b>{parameter.name}</b>
          <input type="range" min={parameter.min} max={parameter.max} step={(parameter.max - parameter.min) / 200 || 0.01} value={parameter.value} oninput={(e) => changeParameter(parameter, Number(e.currentTarget.value))} aria-label={`Parameter ${parameter.name}`} />
          <input class="num" type="number" step="any" value={parameter.value} onchange={(e) => changeParameter(parameter, Number(e.currentTarget.value))} aria-label={`Value of ${parameter.name}`} />
        </label>
      {/each}
    </aside>
  {/if}

  {#if contextMenu}
    {#key contextMenu}
      <ContextMenu {...contextMenu} onclose={() => (contextMenu = null)} />
    {/key}
  {/if}
  {#if paletteOpen}
    <CommandPalette commands={commandList()} onclose={() => (paletteOpen = false)} />
  {/if}

  {#if keysOpen}
    <aside class="reference glass" aria-label="Keyboard shortcuts" out:glide={{ y: -8, duration: 200 }}>
      <header>
        <strong class="ref-title">Keyboard shortcuts</strong>
        <button class="report-close" aria-label="Close" onclick={() => (keysOpen = false)}>×</button>
      </header>
      <dl class="key-list">
        {#each KEYS as [keys, what] (keys)}<dt><kbd>{keys}</kbd></dt><dd>{what}</dd>{/each}
      </dl>
      <p class="menu-label">Tools</p>
      <dl class="key-list">
        {#each TOOL_KEYS as item (item.id)}<dt><kbd>{item.shortcut}</kbd></dt><dd>{item.label}{SPACE_ONLY.includes(item.id) ? ' (3D)' : ''}</dd>{/each}
      </dl>
    </aside>
  {/if}

  {#if toolbarOpen}
    <aside class="reference glass toolbar-editor" aria-label="Customize toolbar" out:glide={{ y: -8, duration: 200 }}>
      <header>
        <strong class="ref-title"><svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS.panel}</svg>Customize toolbar</strong>
        <span class="toolbar-editor-actions">
          <button class="dash-chip" disabled={toolbarPrefs === DEFAULT_TOOLBAR || (!toolbarPrefs.hidden.length && !Object.keys(toolbarPrefs.order).length)} onclick={() => arrangeToolbar(DEFAULT_TOOLBAR)}>Reset</button>
          <button class="report-close" aria-label="Close" onclick={() => (toolbarOpen = false)}>×</button>
        </span>
      </header>
      <p class="toolbar-editor-note">Untick a tool to take it off the toolbar; its shortcut and the command palette still reach it. The arrows move it within its family. Saved on this device.</p>
      {#each TOOL_GROUPS as group (group.id)}
        {@const list = ordered(group.id, group.tools, toolbarPrefs)}
        <p class="menu-label">{group.label}</p>
        <ul class="toolbar-editor-list">
          {#each list as id, at (id)}
            <li class:off={toolbarPrefs.hidden.includes(id)} class:elsewhere={!offeredHere.has(id)} animate:flip={{ duration: 220 }}>
              <label>
                <input type="checkbox" checked={id === ALWAYS_SHOWN || !toolbarPrefs.hidden.includes(id)} disabled={id === ALWAYS_SHOWN} onchange={() => arrangeToolbar(toggled(toolbarPrefs, id))} />
                <svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS[id] ?? ''}</svg>
                <span>{toolMeta(id).label}</span>
              </label>
              <button aria-label="Move {toolMeta(id).label} up" disabled={at === 0} onclick={() => arrangeToolbar(moved(toolbarPrefs, group.id, group.tools, id, -1))}>↑</button>
              <button aria-label="Move {toolMeta(id).label} down" disabled={at === list.length - 1} onclick={() => arrangeToolbar(moved(toolbarPrefs, group.id, group.tools, id, 1))}>↓</button>
            </li>
          {/each}
        </ul>
      {/each}
    </aside>
  {/if}

  {#if referenceOpen}
    <aside class="reference glass" aria-label="Functions and equations" out:glide={{ y: -8, duration: 200 }}>
      <header>
        <strong class="ref-title"><svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS.docs}</svg>Functions &amp; equations</strong>
        <button class="report-close" aria-label="Close" onclick={() => (referenceOpen = false)}>×</button>
      </header>
      <section class="ref-intro">
        <p>Pick <b>Function graph</b> and type a formula. Write <code>sin(x)</code> or <code>y = x^2</code> for a graph, or an equation in <code>x</code> and <code>y</code> for any curve:</p>
        <ul>
          <li><code>x^2 + y^2 = 1</code> circle · <code>x^2/4 + y^2 = 1</code> ellipse · <code>x*y = 1</code> hyperbola</li>
          <li><code>y^2 = x^3</code>, <code>sin(x) = y^2</code>, <code>x = 2</code> (vertical line)</li>
          <li>Names of sliders can be used too: <code>(x - a)^2 + y^2 = r^2</code>.</li>
        </ul>
        <p>Operators: <code>+ − * / ^</code>, <code>x²</code>, <code>2x</code>, <code>|x|</code>, <code>x!</code>, <code>30°</code>, comparisons <code>&lt; ≤ == ≠ &amp;&amp; ||</code>, <code>if(cond, a, b)</code>. Equations take <code>y</code> only on a curve; inequalities are not drawn.</p>
      </section>
      {#if reference}
        <input type="search" class="ref-search" placeholder="Search functions" bind:value={referenceFilter} aria-label="Search functions" />
        <ul class="ref-list">
          {#each referenceRows as f (f.name)}
            <li><b>{f.signature}</b>{#if f.aliases.length}<small> also {f.aliases.join(', ')}</small>{/if}<span>{f.doc}</span></li>
          {/each}
          {#if !referenceRows.length}<li><span>Nothing matches.</span></li>{/if}
        </ul>
        <p class="ref-consts"><b>Constants:</b> {#each reference.constants as c}<code>{c[0]}</code> {c[2]}; {/each}<code>π</code>, <code>ℯ</code></p>
      {/if}
    </aside>
  {/if}

  {#if presenting}
    <aside class="present glass" aria-label="Presentation timeline" transition:glide>
      <header>
        <strong>Presentation</strong>
        <button class="pbtn" onclick={togglePlay}>{playing ? 'Pause' : 'Play'}</button>
        <input type="range" min="0" max={Math.max(1, presentTotal)} value={presentTime} aria-label="Timeline position" oninput={(e) => scrub(Number(e.currentTarget.value))} />
        <button class="pbtn" class:on={recording !== null} onclick={() => void recordVideo()}>{recording ? 'Stop recording' : 'Record video'}</button>
        <button class="pbtn" onclick={stopPresenting}>Exit</button>
      </header>
      <div class="steps">
        {#if mode === '2d'}
          <button class="pbtn" onclick={() => addStep('show')}>+ Show selected</button>
          <button class="pbtn" onclick={() => addStep('draw')}>+ Draw selected</button>
          <button class="pbtn" onclick={() => addStep('indicate')}>+ Indicate selected</button>
          <button class="pbtn" onclick={() => addStep('hide')}>+ Hide selected</button>
          <button class="pbtn" onclick={() => addStep('highlight')}>+ Highlight selected</button>
          <button class="pbtn" onclick={() => addStep('camera')}>+ Camera here</button>
          <button class="pbtn" onclick={addFocusStep}>+ Focus selected</button>
        {/if}
        {#if mode === '3d'}
          <button class="pbtn" onclick={() => addOrbitStep(false)}>+ Camera here</button>
          <button class="pbtn" onclick={() => addOrbitStep(true)}>+ Spin 360°</button>
        {/if}
        <button class="pbtn" onclick={() => addStep('wait')}>+ Pause</button>
      </div>
      {#if parameters.length}
        <div class="param-step" aria-label="Animate a slider">
          <select bind:value={animName} onchange={() => { const p = parameters.find((q) => q.name === animName); if (p) { animFrom = p.min; animTo = p.max; } }} aria-label="Slider">
            {#each parameters as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
          </select>
          <input type="number" step="any" bind:value={animFrom} aria-label="From" />
          <span>→</span>
          <input type="number" step="any" bind:value={animTo} aria-label="To" />
          <input type="number" min="0.05" max="60" step="0.5" bind:value={animSeconds} aria-label="Seconds" /><span>s</span>
          <select bind:value={animEasing} aria-label="Easing">
            <option value="smooth">smooth</option><option value="linear">linear</option><option value="in">ease in</option><option value="out">ease out</option>
          </select>
          <button class="pbtn" onclick={addParamStep}>+ Animate slider</button>
        </div>
      {/if}
      <ol>
        {#each timelineSteps as step, index}
          <li>
            <span>{describeStep(step)} · {step.duration_ms} ms</span>
            <input type="text" maxlength="200" placeholder="caption" bind:value={step.caption} onchange={syncTimeline} aria-label="Step caption" />
            <button class="pbtn" aria-label="Remove step" onclick={() => removeStep(index)}>✕</button>
            <div class="step-edit">
              <label>seconds <input type="number" min="0.05" max="60" step="0.1" value={step.duration_ms / 1000} onchange={(e) => { step.duration_ms = Math.round(Math.min(60, Math.max(.05, Number(e.currentTarget.value) || 1)) * 1000); syncTimeline(); }} aria-label="Step duration in seconds" /></label>
              {#if step.action === 'param'}
                <label>from <input type="number" step="any" bind:value={step.from} onchange={syncTimeline} aria-label="Start value" /></label>
                <label>to <input type="number" step="any" bind:value={step.to} onchange={syncTimeline} aria-label="End value" /></label>
              {/if}
            </div>
          </li>
        {/each}
      </ol>
    </aside>
    {#if presentCaption}
      <p class="caption" transition:glide={{ y: 0, duration: 220 }}>
        <!-- The words write themselves in one after another; a new caption starts over. -->
        {#key presentCaption}{#each presentCaption.split(' ') as word, index}<span class="word" style:--i={Math.min(index, 24)}>{word}</span>{' '}{/each}{/key}
      </p>
    {/if}
  {/if}

  {#if landing}
    <section class="landing" class:entering aria-label="Welcome" out:glide={{ y: 0, duration: 700 }}>
      <h1 class="visually-hidden">Punctum et Motus</h1>
      <div class="axis axis-x" aria-hidden="true"></div>
      <div class="axis axis-y" aria-hidden="true"></div>
      <div class="landing-copy landing-top"><span>A geometry workspace</span></div>
      <canvas class="landing-title" aria-hidden="true" use:title></canvas>
      <button class="origin" onclick={() => enterCanvas()} disabled={!ready} aria-label={draftObjects > 0 ? 'Continue your canvas' : 'Begin a new canvas'}>
        <span class="origin-dot"></span><i class="origin-label" aria-hidden="true">O</i>
      </button>
      <span class="burst" aria-hidden="true"></span>
      <div class="landing-copy landing-hint">
        <p>
          {#if engineError}Geometry engine unavailable: {engineError}
          {:else if !ready}Loading the geometry engine…
          {:else if draftObjects > 0}Continue your canvas · {draftObjects} object{draftObjects === 1 ? '' : 's'}{/if}
        </p>
        {#if ready && draftObjects > 0}<button class="landing-new" onclick={() => enterCanvas(true)}>New canvas</button>{/if}
      </div>
      <p class="landing-copy landing-foot">Local-first · nothing leaves your device</p>
    </section>
  {/if}

  {#if mode === '2d' && tool !== 'select' && (anchorId !== null || picked.length > 0)}
    <div class="finish-chip glass" style:bottom={bendShown ? `calc(var(--bend-bottom) + ${bendHeight + 12}px)` : null} transition:glide={{ y: 0, duration: 200 }}>
      {#if tool === 'polygon' && picked.length >= 3}<button onclick={finishMulti}>Done</button>{/if}
      <button onclick={cancelPicks}>Cancel</button>
    </div>
  {/if}

  <KnowledgeGuide {family} hidden={landing || family === 'euclidean'} />

  <div class="hint" aria-live="polite">
    {#key statusKey}<span in:glide={{ y: 5, duration: 220 }}><MathText text={status} /></span>{/key}
    {#if tool === 'function'}
      <span class="formula" transition:glide={{ y: 0, duration: 200 }}>
        <label class="param">y = / equation <input bind:this={formulaInput} placeholder="sin(x)   or   x^2 + y^2 = 1" type="text" maxlength="512" autocomplete="off" spellcheck="false" bind:value={formula} oninput={updateSuggestions} onkeydown={formulaKey} onfocus={updateSuggestions} aria-label="Function formula" /></label>
        <button class="param-go" onclick={addFunction}>Plot</button>
        {#if formulaError}<span class="formula-error" transition:glide={{ y: 0, duration: 160 }}>{formulaError}</span>{/if}
        {#if suggestions.length}
          <ul class="suggest glass" role="listbox" aria-label="Suggestions" transition:glide={{ y: -6, duration: 150 }}>
            {#each suggestions as item, index}
              <li role="option" aria-selected={index === suggestIndex} class:on={index === suggestIndex}>
                <button type="button" onmousedown={(e) => { e.preventDefault(); acceptSuggestion(item); }}>
                  <b>{item.signature}</b><small>{item.kind} · {item.doc}</small>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </span>
    {/if}
    {#if multi?.param === 'rapidity'}
      <label class="param" transition:glide={{ y: 0, duration: 180 }}>rapidity <input type="number" step="0.1" bind:value={rapidityValue} aria-label="Rapidity of the boost" /></label>
    {:else if multi?.param === 'angle'}
      <label class="param" transition:glide={{ y: 0, duration: 180 }}>angle <input type="number" step="any" bind:value={angleDegrees} aria-label="Rotation angle in degrees" />°</label>
    {:else if multi?.param === 'radius'}
      <label class="param" transition:glide={{ y: 0, duration: 180 }}>radius <input type="number" min="0" step="any" bind:value={radiusValue} aria-label="Circle radius" /></label>
    {:else if multi?.param === 'distance'}
      <label class="param" transition:glide={{ y: 0, duration: 180 }}>distance <input type="number" min="0" step="any" bind:value={distanceValue} aria-label="Distance" /></label>
    {:else if multi?.param === 'sides'}
      <label class="param" transition:glide={{ y: 0, duration: 180 }}>sides <input type="number" min="3" max="64" step="1" bind:value={sidesValue} aria-label="Number of sides" /></label>
    {:else if multi?.param === 'factor'}
      <label class="param" transition:glide={{ y: 0, duration: 180 }}>factor <input type="number" step="any" bind:value={dilationFactor} aria-label="Dilation factor" /></label>
    {/if}
  </div>

  {#if importReport}
    <aside class="report glass" aria-label="Import report" out:glide={{ y: 10, duration: 200 }}>
      <header>
        <strong>{importReport.format} import</strong>
        <button class="report-close" aria-label="Close report" onclick={() => importReport = null}>×</button>
      </header>
      <p class="report-summary">
        <b>{importReport.imported}</b> of {importReport.total} objects are editable here{#if importReport.skipped}, <b>{importReport.skipped}</b> could not be imported{/if}.
      </p>
      {#if importReport.diagnostics.length}
        <ul>
          {#each importReport.diagnostics as item}
            <li class={item.severity}><span class="tag">{item.severity === 'unsupported' ? 'skipped' : item.severity}</span>{#if item.label}<b>{item.label}</b> {/if}{item.message}</li>
          {/each}
        </ul>
      {:else}
        <p class="report-summary">Nothing was lost.</p>
      {/if}
      <p class="report-note">Skipped content is kept in the saved file under metadata, not discarded.</p>
    </aside>
  {/if}

  <nav class="dock glass" aria-label="Construction tools">
    {#each groups as group (group.id)}
      {@const current = toolMeta(shownTool(group, groupTool))}
      <div class="tool-group" class:open={openGroup === group.id} class:multi={group.tools.length > 1} transition:unfold={{ gap: 4 }}>
        <button
          class:active={activeGroupId === group.id}
          class="dock-button"
          aria-label={labelOf(current.id, dockView)}
          aria-pressed={activeGroupId === group.id}
          data-tip={current.shortcut ? `${labelOf(current.id, dockView)} · ${current.shortcut}` : labelOf(current.id, dockView)}
          onpointerdown={(event) => dockDown(group, event)}
          onpointerup={dockRelease}
          onpointercancel={dockRelease}
          onpointerleave={dockRelease}
          onclick={() => dockClick(group)}
          oncontextmenu={(event) => { if (group.tools.length > 1) { event.preventDefault(); openGroup = openGroup === group.id ? null : group.id; } }}
        >
          {#key current.id}<svg class="swap" viewBox="0 0 24 24">{@html iconOf(current.id, dockView)}</svg>{/key}
        </button>
        {#if openGroup === group.id}
          <div class="flyout glass" role="menu" aria-label={group.label} use:dragScroll out:glide={{ y: 8, duration: 150 }}>
            {#each group.tools as id (id)}
              {@const item = toolMeta(id)}
              <button role="menuitem" class:active={isActive(id)} class="flyout-item" onclick={() => activate(id)}>
                <svg viewBox="0 0 24 24">{@html iconOf(id, dockView)}</svg><span>{labelOf(id, dockView)}</span>{#if item.shortcut}<kbd>{item.shortcut}</kbd>{/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
    {#if selectedId !== null || marqueeIds.length > 0}
      <span class="dock-divider" out:glide={{ y: 0, duration: 150 }}></span>
      <button class="dock-button danger" aria-label="Delete selection" out:glide={{ y: 0, from: .6, duration: 150 }} data-tip="Delete · ⌫" onclick={deleteSelected}><svg viewBox="0 0 24 24">{@html ICONS.trash}</svg></button>
    {/if}
  </nav>

  {#if tool === 'function'}
    <aside class="function-dock glass" aria-label="Functions" bind:offsetHeight={functionDockHeight} transition:glide={{ y: 14, duration: 240 }}>
      <header><strong class="ref-title"><svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS.docs}</svg>Functions</strong><span class="count-pill">{functionObjects.length}</span></header>
      {#if functionObjects.length === 0}
        <p class="function-empty">Type a formula in the bar and press Enter.</p>
      {:else}
        <ul>
          {#each functionObjects as object (object.id)}
            <li class:selected={selectedId === object.id} class:dim={object.hidden} animate:flip={{ duration: 220 }} in:glide={{ y: 6, duration: 200 }} out:glide={{ y: 0, duration: 150 }}>
              <button class="function-pick" onclick={() => { selectedId = object.id; redraw(); }}>
                <i style:background={object.style?.color ?? toneOf(object, pinnedPoints) ?? '#fff'}></i>
                <span><b>{object.label ?? `#${object.id}`}</b><small>{formulaOf(object)}</small></span>
              </button>
              <button class="row-action" aria-label={object.hidden ? 'Show' : 'Hide'} aria-pressed={!object.hidden} data-tip={object.hidden ? 'Show' : 'Hide'} onclick={() => setVisible([object.id], !!object.hidden)}><svg viewBox="0 0 24 24">{@html object.hidden ? ICONS.eyeOff : ICONS.eye}</svg></button>
              <button class="row-action danger" aria-label="Delete" data-tip="Delete" onclick={() => deleteById(object.id)}><svg viewBox="0 0 24 24">{@html ICONS.trash}</svg></button>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/if}

  <aside class:inspector-open={showInspector} class="inspector glass" aria-hidden={!showInspector}>
    {#if tool !== 'function'}
    <section class="inspector-section" transition:glide={{ y: 6, duration: 200 }}>
      <div class="panel-heading"><strong>Objects</strong><span class="count-pill">{needle ? `${shownObjects.length} / ` : ''}{snapshot.objects.length}</span></div>
      {#if snapshot.objects.length > 8 || objectFilter}
        <input type="search" class="object-search" placeholder="Search objects" bind:value={objectFilter} onkeydown={(e) => { if (e.key === 'Escape') objectFilter = ''; }} aria-label="Search objects" transition:glide={{ y: -4, duration: 160 }} />
      {/if}
      <div class="group-switch" role="tablist" aria-label="Group objects by">
        {#each GROUP_MODES as mode (mode.id)}
          <button role="tab" class:on={groupMode === mode.id} aria-selected={groupMode === mode.id} data-tip={mode.hint} onclick={() => setGroupMode(mode.id)}>{mode.label}</button>
        {/each}
      </div>
      <div class="object-list">
        {#if snapshot.objects.length === 0}
          <div class="empty-list">Nothing yet — press <kbd>P</kbd> and click the canvas.</div>
        {:else if shownObjects.length === 0}
          <div class="empty-list">Nothing matches.</div>
        {:else}
          {#each objectGroups as group (group.key)}
            {@const limit = rowLimits[group.key] ?? ROW_STEP}
            <div class="object-group">
              {#if group.title}
                <button class="group-head" class:closed={!needle && collapsedGroups.has(group.key)} aria-expanded={!!needle || !collapsedGroups.has(group.key)} onclick={() => toggleGroup(group.key)}>
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
                  <span>{group.title}</span><em>{group.rows.length}</em>
                </button>
                {#if groupMode === 'layer'}
                  {@const layer = Number(group.key.slice('layer-'.length))}
                  {@const concealed = layerBit(hiddenLayers, layer)}
                  {@const locked = layerBit(lockedLayers, layer)}
                  <div class="layer-tools">
                    <button class="mini-toggle" aria-pressed={concealed} onclick={() => setLayerState(layer, !concealed, locked)}><svg viewBox="0 0 24 24">{@html concealed ? ICONS.eyeOff : ICONS.eye}</svg>{concealed ? 'Hidden' : 'Shown'}</button>
                    <button class="mini-toggle" aria-pressed={locked} onclick={() => setLayerState(layer, concealed, !locked)}><svg viewBox="0 0 24 24">{@html locked ? ICONS.lock : ICONS.unlock}</svg>{locked ? 'Locked' : 'Unlocked'}</button>
                  </div>
                {/if}
              {/if}
              <div class="group-body" class:closed={!needle && collapsedGroups.has(group.key)}>
                <div class="group-inner">
                  {#each group.rows.slice(0, limit) as row (row.object.id)}
                    <div class="object-row" class:selected={selectedId === row.object.id} class:dim={row.object.hidden} role="button" tabindex="0" style:padding-left="{9 + row.depth * 14}px" animate:flip={{ duration: 220 }} in:glide={{ y: 4, duration: 180 }} out:glide={{ y: 0, duration: 140 }}
                      onclick={() => { selectedId = row.object.id; redraw(); }} oncontextmenu={(e) => { e.preventDefault(); selectedId = row.object.id; marqueeIds = []; redraw(); openObjectMenu([row.object.id], e.clientX, e.clientY); }} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); selectedId = row.object.id; redraw(); } }}>
                      <span class="object-dot" style:color={row.object.style?.color ?? toneOf(row.object, pinnedPoints)}>{objectSymbol(row.object)}</span>
                      <span class="object-text"><span class="object-label">{objectTitle(row.object)}</span><small>{objectDetails(row.object)}</small></span>
                      <button class="row-action" aria-label={row.object.hidden ? 'Show object' : 'Hide object'} aria-pressed={!row.object.hidden} data-tip={row.object.hidden ? 'Show' : 'Hide'} onclick={(e) => { e.stopPropagation(); setVisible([row.object.id], !!row.object.hidden); }}><svg viewBox="0 0 24 24">{@html row.object.hidden ? ICONS.eyeOff : ICONS.eye}</svg></button>
                      <button class="row-action danger" aria-label="Delete object" data-tip="Delete" onclick={(e) => { e.stopPropagation(); deleteById(row.object.id); }}><svg viewBox="0 0 24 24">{@html ICONS.trash}</svg></button>
                    </div>
                  {/each}
                  {#if group.rows.length > limit}
                    <div class="more-rows" out:glide={{ y: 0, duration: 140 }} use:whenSeen={{ shown: limit, more: () => moreRows(group.key) }}>{group.rows.length - limit} more…</div>
                  {/if}
                </div>
              </div>
            </div>
          {/each}
        {/if}
      </div>
    </section>
    {/if}

    {#if snapshot.constraints?.length || solveReport}
      <section class="inspector-section" transition:glide={{ y: 6, duration: 200 }}>
        <div class="panel-heading"><strong>Constraints</strong><span class="count-pill">{snapshot.constraints?.length ?? 0}</span></div>
        {#if solveReport}
          <p class="solve-note {solveReport.status}">{solveReport.message}</p>
        {/if}
        <div class="object-list">
          {#each snapshot.constraints ?? [] as constraint, index}
            <div class="object-row constraint-row">
              <span class="object-label">{constraint.type.replace('_', ' ')} · {Object.values(constraint.data).map((v) => (Number.isInteger(v) ? `P${v}` : v.toFixed(2))).join(' ')}</span>
              <button class="mini-toggle" aria-label="Remove constraint" onclick={() => { try { engine?.remove_constraint(index); solveReport = null; refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>×</button>
            </div>
          {/each}
        </div>
        {#if snapshot.constraints?.length}
          <button class="mini-toggle wide" onclick={() => { try { solveReport = JSON.parse(engine!.solve_constraints()); status = solveReport!.message; refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>Solve again</button>
        {/if}
      </section>
    {/if}

    <section class="inspector-section properties-section">
      <div class="panel-heading"><strong>Properties</strong></div>
      {#if selectedObject}
        <div class="property-card" transition:glide={{ y: 6, duration: 180 }}>
          <div class="property-type">{objectTitle(selectedObject)}</div>
          <div class="property-row"><span>Object ID</span><strong>#{selectedObject.id}</strong></div>
          <div class="property-row"><span>Layer</span><select class="name-input" aria-label="Drawing layer" value={String(selectedObject.layer ?? 0)} onchange={(event) => { try { engine?.set_layer(selectedObject!.id, Number(event.currentTarget.value)); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>{#each [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] as n}<option value={String(n)}>{n}</option>{/each}</select></div>
          <div class="property-row"><span>Name</span><input class="name-input" type="text" maxlength="64" placeholder="P{selectedObject.id}" value={selectedObject.label ?? ''} aria-label="Object name" onchange={(event) => { try { engine?.set_label(selectedObject!.id, event.currentTarget.value); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }} /></div>
          {#if selectedObject.kind.type === 'text'}
            <textarea class="name-input text-content" rows="3" maxlength="2000" aria-label="Words of the text" value={selectedObject.kind.data.content} onchange={(event) => { try { engine?.set_text(selectedObject!.id, event.currentTarget.value); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}></textarea>
          {/if}
          <div class="property-row"><span>Visible</span><button class="mini-toggle" aria-pressed={!selectedObject.hidden} onclick={() => setVisible([selectedObject!.id], !!selectedObject!.hidden)}>{selectedObject.hidden ? 'hidden' : 'shown'}</button></div>
          {#if selectedObject.kind.type === 'point'}
            {@const shownPosition = movesPoints(model) || bendable ? positions.get(selectedObject.id) : selectedObject.kind.data.position}
            <div class="property-row"><span>x coordinate</span><strong>{shownPosition ? shownPosition.x.toFixed(3) : '—'}</strong></div>
            <div class="property-row"><span>y coordinate</span><strong>{shownPosition ? shownPosition.y.toFixed(3) : '—'}</strong></div>
          {:else if isPointObject(selectedObject)}
            {@const derivedPosition = positions.get(selectedObject.id)}
            {#if derivedPosition}
              <div class="property-row"><span>x coordinate</span><strong>{derivedPosition.x.toFixed(3)}</strong></div>
              <div class="property-row"><span>y coordinate</span><strong>{derivedPosition.y.toFixed(3)}</strong></div>
            {:else}
              <div class="property-row"><span>Position</span><strong>undefined</strong></div>
            {/if}
            <div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>
          {:else}
            <div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>
          {/if}
          <div class="style-box">
            <div class="style-title">Style{#if styleTargets.length > 1} · {styleTargets.length} objects{/if}</div>
            <div class="dash-row" role="group" aria-label="Line style">
              {#each DASH_LABELS as [kind, label]}
                <button class="dash-chip" class:on={(currentStyle.dash ?? 'solid') === kind} aria-label={label} data-tip={label} onclick={() => applyStyle({ dash: kind })}>
                  <svg viewBox="0 0 36 8"><line x1="2" y1="4" x2="34" y2="4" stroke-dasharray={kind === 'solid' ? '' : kind === 'dashed' ? '6 4' : kind === 'dotted' ? '0.1 4.5' : '6 3 0.1 3'} /></svg>
                </button>
              {/each}
            </div>
            <label class="slider-row"><span>Thickness</span><input type="range" min="0.5" max="8" step="0.1" value={currentStyle.width ?? 1.7} oninput={(event) => applyStyle({ width: Number(event.currentTarget.value) })} /></label>
            <label class="slider-row"><span>Opacity</span><input type="range" min="0.1" max="1" step="0.05" value={currentStyle.opacity ?? 1} oninput={(event) => applyStyle({ opacity: Number(event.currentTarget.value) })} /></label>
            {#if isTransform(selectedObject)}
              <button class="mini-toggle" onclick={() => startMorph(selectedObject!.id)}>Replay the transformation</button>
            {/if}
            {#if selectedObject.kind.type === 'measure'}
              <label class="slider-row"><span>Text size</span><input type="range" min="8" max="40" step="1" value={currentStyle.text_size ?? 12} oninput={(event) => applyStyle({ text_size: Number(event.currentTarget.value) })} /></label>
            {/if}
            {#if isPointObject(selectedObject)}
              <label class="slider-row"><span>Point size</span><input type="range" min="2" max="12" step="0.5" value={currentStyle.point_size ?? 4.4} oninput={(event) => applyStyle({ point_size: Number(event.currentTarget.value) })} /></label>
            {/if}
            <div class="swatch-row" role="group" aria-label="Colour">
              {#each SWATCHES as swatch}
                <button class="swatch" class:on={currentStyle.color === swatch} style="--c: {swatch}" aria-label="Colour {swatch}" onclick={() => applyStyle({ color: swatch })}></button>
              {/each}
              <input class="swatch-custom" type="color" value={currentStyle.color ?? '#ffffff'} aria-label="Custom colour" oninput={(event) => applyStyle({ color: event.currentTarget.value })} />
            </div>
            <button class="mini-toggle wide" onclick={() => applyStyle(null)}>Reset style</button>
          </div>
          <div class="property-row detail-row dependency-row">
            <span>Built from</span>
            <span class="dependency-chips">
              {#each selectedParents as parentId (parentId)}
                <button class="dependency-chip" onclick={() => { selectedId = parentId; redraw(); }}>#{parentId}</button>
              {:else}
                <em>nothing (free object)</em>
              {/each}
            </span>
          </div>
          <div class="property-row detail-row dependency-row">
            <span>Used by</span>
            <span class="dependency-chips">
              {#each selectedChildren as childId (childId)}
                <button class="dependency-chip" onclick={() => { selectedId = childId; redraw(); }}>#{childId}</button>
              {:else}
                <em>nothing</em>
              {/each}
            </span>
          </div>
          <button class="delete-property" onclick={deleteSelected}>{selectedDescendantCount === 0 ? 'Delete object' : `Delete object and ${selectedDescendantCount} dependant${selectedDescendantCount === 1 ? '' : 's'}`}</button>
        </div>
      {:else}
        <div class="inspector-empty"><strong>Nothing selected</strong><span>Pick an object on the canvas or in the list.</span></div>
      {/if}
    </section>
  </aside>
</div>
