<script lang="ts">
  import { CROSSFADE_MS, eased, glide, grow, unfold } from './lib/motion';
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { paintArrow, paintPlace } from './lib/drawnCrease';
  import { EDGE } from './lib/edgeFade';
  import { arrowColor, fixedPoints, toneOf } from './lib/palette';
  import { Pins } from './lib/pins';
  import { isOwn, isSpacetime, OWN_TOOLS, ownSettings } from './lib/planes';
  import { drawFrame, ShapeHandles } from './lib/shapeHandles';
  import ContextMenu, { type MenuItem } from './ContextMenu.svelte';
  import CommandPalette, { type Command } from './CommandPalette.svelte';
  import { readDraft } from './lib/draftStore';
  import { Draft, downloadFile, MAX_IMPORT_BYTES, PRESETS, readFile, saveFigure, saveFold, saveGeogebra, type PdfFace, type PresetId } from './lib/files';
  import { isFunctionObject } from './lib/objectGroups';
  import { graphFormula, isTransform, layerBit, objectTitle, setPaperFacts, setStrings } from './lib/objects';
  import { onMount, tick } from 'svelte';
  import Space3D from './Space3D.svelte';
  import FoldTool from './FoldTool.svelte';
  import CutTool from './CutTool.svelte';
  import MarkTool from './MarkTool.svelte';
  import { creaseAngle, isCrease, isSheet, joined, Marks, PAPERS, paperInk, paperOnWhite, readFolded, VERDICTS, WAY_NAMES, type CornerCheck, type Way } from './lib/paper';
  import GeometryPanel, { type Blocked } from './GeometryPanel.svelte';
  import Inspector from './Inspector.svelte';
  import KnowledgeGuide from './KnowledgeGuide.svelte';
  import Presentation from './Presentation.svelte';
  import MathText from './lib/MathText.svelte';
  import Slider from './Slider.svelte';
  import { scrolls } from './lib/scroll';
  import { plainText } from './lib/math';
  import type { GlobeHit } from './lib/viewer3d';
  import { EXCHANGE, risen, type SpaceData, type SpaceItem, type TableView } from './lib/viewer3d';
  import { TRAITS, DOMAINS, NEW_MASS, NEW_PART, MOST_PARTS, placeOf, type PlaceKind, type SurfaceKind, surfaceNamed, entryOf, spaceOf, SOLIDS, gaugeName, isChart, isExtra, cellOf, type CkCell, bends, isPlane, type PlaneId, geometryOf, curvatureLabel, snapK, snapT, toolAvailable, placeInPlane, modelFrame, modelOf, nextModel, traitsOf, movesPoints, MODELS, OUTSIDE_DISK_PX, surfaceOf, SURFACES, SPHERES, type SphereId, type GeometryId, type SurfaceId } from './lib/geometries';
  import { measureNumber, readCarried, readMeasurements, readNearest, setMeasurePrime, type MeasureValue, type Quantity } from './lib/measure';
  import type { BendReport, BuiltKind, BuiltObject, PaperConfig, PaperKind, PolyhedronKind, PolyhedronNet } from './lib/types';
  import type { BentPlane, GluedView, SpaceGround } from './lib/renderer';
  import { COPY_NUMBERS, FINEST, FRONT_BAND, LEAST_COPY, MOST_COPIES, type Kaleidoscope } from './lib/copies';
  import { paperMoving, setPaper, type PaperNow, GRID_MS, gridTurning, keepGrid, accent, drawConstruction, hitTestArea, setAreaSampler, namesToPlace, setCurveNames, marksToPlace, setLineMarks, nameAxes, textFrames, formulaProblem, formulasDrawn, isAtInfinity, onLayerLost, setHyperbolicCurves, setNearest, setSphericalView, setProjectiveDisk, setEllipticDisk, setBentPlane, setLightGrid, setDistanceShape, type DistanceShape, gridStep, setHoles, setKaleidoscope, readPacked, type HoleShape, setNeck, setTint, type Tint, setSpacetime, setAbsolute, setAxisWays, drawSides, drawEdges, setDual, type DualFigure, setAxisEnds, clipToView, setLightCone, coneMoving, type LightCone, setGlued, setLattice, setNet, hitTestCut, netMoving, setModelView, readHyperbolicCurves, clipRunsToView, curveShapes, setHyperbolicAngles, readHyperbolicAngles, setMeasurements, setCarried, setCircleGeometries, setArcGeometries, setConicGeometries, setFunctionSampler, setImplicitSampler, setRegionSampler, setSilentCurves, invalidateImplicit, type ArcShape, FADE_MS, SWEEP_MS, ROUND_MS, GHOST_MS, type Fade, type Ghost, hitTestCurve, hitTestPoint, hitTestText, hitTestMeasure, hitTestName, followNames, namesMoving, setTextPositions, setLiveText, textPosition, type CanvasView, type Preview, type Pulse, REVEAL_MS } from './lib/renderer';
  import { startCosmos, type Lens } from './lib/cosmos';
  import { PLACES } from './lib/kin';
  import { EXAMPLE_FOLDERS, EXAMPLES, exampleFolder, type Example } from './lib/examples';
  import { startWordmark } from './lib/landing';
  import { ICONS, ICONS3D } from './lib/icons';
  import { runBenchmark } from './lib/bench';
  import { Stack } from './lib/layers';
  import { CHOOSING, Lattice, type LatticeFigure } from './lib/lattice';
  import { ARROWS, KeyMoves, KeyRing, type Held } from './lib/keyMoves';
  import { noteFrame, glowMoving, onLag } from './lib/quality';
  import { formulasReady, onFormulas, setFormulaTexts, setPlainReader } from './lib/formula';
  import { asked, embedCode, embedded, forgetLink, linked, linkedFigure, scrollsPage } from './lib/embed';
  import { theme, setTheme, onTheme, isManim, smooth, type Theme } from './lib/theme';
  import { loadToolbar, saveToolbar, arrange, ordered, toggled, moved, ALWAYS_SHOWN, DEFAULT_TOOLBAR, type ToolbarPrefs } from './lib/toolbar';
  import { NAME_REACH, isInequality, isNamedCurve, isPointObject, isStraight, isVector, likeKind, type CircleGeometries, type ExportFormat, type ImportReport, type SolveReport, type Construction, type KeptPaper, type GeometryObject, type InversiveObject, type ParameterInfo, type PnmEngine, type PnmWasmModule, type PointPositions, type StraightGeometries, type Tool, type Vec2 } from './lib/types';

  const EMPTY_CONSTRUCTION: Construction = { schema_version: 2, next_id: 1, objects: [] };
  const WORLD_SCALE = 52;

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
    { id: 'nearest_regions', label: 'Regions nearest to each point (Voronoi)', shortcut: '' },
    { id: 'neighbours', label: 'Triangles between neighbours (Delaunay)', shortcut: '' },
    { id: 'quadrangle', label: 'Complete quadrangle of four points', shortcut: '' },
    { id: 'projective_map', label: 'Projective map from four pairs of points', shortcut: '' },
    { id: 'text', label: 'Text', shortcut: '' },
    { id: 'measure_cross_ratio', label: 'Cross-ratio of four collinear points', shortcut: '' },
    { id: 'measure_quadrance', label: 'Quadrance between two points', shortcut: '' },
    { id: 'tropical_conic', label: 'Tropical conic', shortcut: '' },
    { id: 'tropical_cubic', label: 'Tropical cubic', shortcut: '' },
    { id: 'padic_triangle', label: 'Triangle with its two squares', shortcut: '' },
    { id: 'measure_ratio', label: 'Ratio in which a point parts two others', shortcut: '' },
    { id: 'measure_compare', label: 'Ratio of two parallel segments or two polygons', shortcut: '' },
    { id: 'affine_map', label: 'Affine map from three pairs of points', shortcut: '' },
    { id: 'steiner_ellipse', label: 'Ellipse touching a triangle at its midpoints', shortcut: '' },
    { id: 'turn_round', label: 'Turn the direction of a circle or line round', shortcut: '' },
    { id: 'touching_circle', label: 'Circle touching three lines', shortcut: '' },
    { id: 'common_tangents', label: 'Common tangents of two circles or points', shortcut: '' },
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
    { id: 'fold', label: 'O1 · Through two points', shortcut: 'F' },
    { id: 'fold_2', label: 'O2 · Point onto point', shortcut: '2' },
    { id: 'fold_3', label: 'O3 · Line onto line', shortcut: '3' },
    { id: 'fold_4', label: 'O4 · Through a point, square to a line', shortcut: '4' },
    { id: 'fold_5', label: 'O5 · Point onto line, through a point', shortcut: '5' },
    { id: 'fold_6', label: 'O6 · Two points onto two lines', shortcut: '6' },
    { id: 'fold_7', label: 'O7 · Point onto line, square to a line', shortcut: '7' },
    { id: 'lands', label: 'Where it lands', shortcut: 'E' },
    { id: 'mark', label: 'Mountain / valley', shortcut: 'N' },
    { id: 'vertex_check', label: 'Vertex check: does it fold flat here', shortcut: 'A' },
    { id: 'repeat', label: 'Repeat a cell of creases', shortcut: 'W' },
    { id: 'cut', label: 'Cut', shortcut: 'B' },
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
    { id: 'graph_area', label: 'Region under a graph: integral, area, sums', shortcut: '' },
    { id: 'region_corners', label: 'Corners of a region of inequalities', shortcut: '' },
    { id: 'ellipse', label: 'Ellipse (2 foci, point)', shortcut: '' },
    { id: 'hyperbola', label: 'Hyperbola (2 foci, point)', shortcut: 'I' },
    { id: 'parabola', label: 'Parabola (focus, directrix)', shortcut: '' },
    { id: 'conic_five', label: 'Conic through 5 points', shortcut: '' },
    { id: 'conic_tangents', label: 'Conic touching 5 lines', shortcut: '' },
    { id: 'tangent_at', label: 'Tangent at a point on a curve', shortcut: 'Z' },
    { id: 'vector', label: 'Vector (two points)', shortcut: '' },
    { id: 'vector_sum', label: 'Sum of two vectors (parallelogram)', shortcut: '' },
    { id: 'vector_chain', label: 'Sum of two vectors (tip to tail)', shortcut: '' },
    { id: 'vector_multiple', label: 'Vector times a number', shortcut: '' },
    { id: 'vector_projection', label: 'Projection of a vector onto another', shortcut: '' },
    { id: 'measure_dot', label: 'Dot product of two vectors', shortcut: '' },
    { id: 'boost', label: 'Boost about a point', shortcut: '' },
    { id: 'light_cone', label: 'Light cone of a point', shortcut: '' },
    { id: 'car', label: 'Car at a point', shortcut: '' },
    { id: 'drive', label: 'Shortest way from one car to another', shortcut: '' },
    { id: 'in_reach', label: 'In reach: where a car can be after a drive', shortcut: '' },
    { id: 'galaxy', label: 'Galaxy through an event', shortcut: '' },
    { id: 'faller', label: 'Falling body through an event', shortcut: '' },
    { id: 'hovering', label: 'Hovering clock at a distance', shortcut: '' },
    { id: 'signals', label: 'Signals from one clock to another', shortcut: '' },
    { id: 'particle_horizon', label: 'Particle horizon: how far one sees', shortcut: '' },
    { id: 'event_horizon', label: 'Cosmic event horizon: what one will ever see', shortcut: '' },
    { id: 'angle', label: 'Angle (point, vertex, point)', shortcut: '' },
    { id: 'angle_lines', label: 'Angle between two lines', shortcut: '' },
    { id: 'measure_distance', label: 'Distance between two points', shortcut: '' },
    { id: 'measure_length', label: 'Length of a segment, arc or circle', shortcut: '' },
    { id: 'measure_perimeter', label: 'Perimeter of a polygon', shortcut: '' },
    { id: 'measure_area', label: 'Area of a polygon, circle or sector', shortcut: '' },
    { id: 'measure_turn', label: 'Carry an arrow round a polygon', shortcut: '' },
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
    { id: 'hole', label: 'Black hole', shortcut: '' },
    { id: 'string', label: 'Cosmic string', shortcut: '' },
    { id: 'beam', label: 'Light fan (source, towards)', shortcut: '' },
    { id: 'infinity', label: 'Point at infinity', shortcut: '' },
    { id: 'orthogonal', label: 'Circle at right angles to three circles or points', shortcut: '' },
    { id: 'apollonius', label: 'Circles touching three circles or points', shortcut: '' },
    { id: 'steiner', label: 'Chain of circles between two', shortcut: '' },
    { id: 'gasket', label: 'Circles packed between three', shortcut: '' },
    { id: 'limit_set', label: 'Limit set of mirrors', shortcut: '' },
    { id: 'cross_ratio', label: 'Cross-ratio of four points', shortcut: '' },
    { id: 'invert', label: 'Invert a point or figure in a circle', shortcut: '' },
    { id: 'mobius_map', label: 'Möbius map from three pairs of points', shortcut: '' },
    { id: 'flow', label: 'Flow from one point to another', shortcut: '' },
    // 3D only
    { id: 'plane', label: 'Plane through 3 points', shortcut: '=' },
    { id: 'perp_plane', label: 'Plane perpendicular to a direction', shortcut: ',' },
    { id: 'parallel_plane', label: 'Plane parallel to a plane', shortcut: '.' },
    { id: 'cube', label: 'Cube', shortcut: '/' },
    { id: 'tetrahedron', label: 'Tetrahedron', shortcut: '' },
    { id: 'octahedron', label: 'Octahedron', shortcut: '' },
    { id: 'dodecahedron', label: 'Dodecahedron', shortcut: '' },
    { id: 'icosahedron', label: 'Icosahedron', shortcut: '' },
    { id: 'cuboctahedron', label: 'Cuboctahedron', shortcut: '' },
    { id: 'truncated_octahedron', label: 'Truncated octahedron', shortcut: '' },
    { id: 'hull', label: 'Polyhedron on chosen points', shortcut: '' },
    { id: 'tangent_line', label: 'Tangent lines to a sphere', shortcut: '' },
    { id: 'pyramid', label: 'Pyramid', shortcut: ';' },
    { id: 'prism', label: 'Prism', shortcut: "'" },
    { id: 'cone', label: 'Cone of two nappes', shortcut: '' },
    { id: 'tilted_plane', label: 'Plane tilted on a cone', shortcut: '' },
    { id: 'dandelin', label: 'Dandelin spheres (cone, plane)', shortcut: '' },
    { id: 'cylinder', label: 'Cylinder', shortcut: '' },
    { id: 'solid_cone', label: 'Cone with a base', shortcut: '' },
    { id: 'frustum', label: 'Frustum of a cone', shortcut: '' },
    { id: 'revolution', label: 'Solid of revolution about Ox', shortcut: '' },
  ];
  /** What hyperbolic space (the ball) leaves out: planes are not parallel in one way there, and nothing keeps its shape when it is moved along itself or scaled. */
  const FLAT_3D_ONLY = new Set<DockItem>(['function', 'parallel_plane', 'tetrahedron', 'octahedron', 'dodecahedron', 'icosahedron', 'cuboctahedron', 'truncated_octahedron', 'hull', 'prism', 'vector', 'dilate', 'cylinder', 'solid_cone', 'frustum', 'revolution', 'cone', 'tilted_plane', 'dandelin']);
  /** What the closed space leaves out as well: no two lines are parallel there, and a ray comes back to where it began. */
  const NOT_CLOSED = new Set<DockItem>(['parallel', 'ray']);
  const LABELS_CURVED: Record<string, Record<string, string>> = {
    ball: { parallel: 'Limiting parallels to a line', cube: 'Cube (its angles are below 90°)' },
    closed: { cube: 'Cube (its angles are above 90°)' },
  };
  const LABELS_3D: Record<string, string> = {
    intersection: 'Intersect (line, plane, sphere, cone)', perpendicular: 'Line perpendicular to a plane', parallel: 'Line parallel to a line',
    vector: 'Vector', tangent: 'Tangent plane to a sphere', perpendicular_bisector: 'Bisector plane of a segment', angle_bisector: 'Angle bisector (line)', angle: 'Angle between three points', reflect: 'Reflect in plane', rotate: 'Rotate about a line', circle_radius: 'Sphere with radius',
    circle: 'Sphere (centre, point)', circle_three: 'Circle through 3 points', polygon: 'Polygon', select: 'Select / move point',
  };
  // GeoGebra-style families: one dock button per family, the others live in its flyout. In every geometry this is the rail of
  // the Euclidean plane, less what has no meaning there; what only some geometries have stands last in its family, and a family
  // of its own at the end of the rail.
  const TOOL_GROUPS: { id: string; label: string; tools: DockItem[] }[] = [
    { id: 'move', label: 'Move', tools: ['select'] },
    { id: 'points', label: 'Points', tools: ['point', 'car', 'midpoint', 'center', 'foot', 'intersection', 'conic_pole', 'centroid', 'circumcentre', 'incentre', 'orthocentre', 'antipode', 'pole', 'infinity_point', 'infinity', 'harmonic', 'lands'] },
    { id: 'fold', label: 'Fold', tools: ['fold', 'fold_2', 'fold_3', 'fold_4', 'fold_5', 'fold_6', 'fold_7'] },
    { id: 'pattern', label: 'Crease pattern', tools: ['mark', 'vertex_check', 'repeat', 'cut'] },
    { id: 'lines', label: 'Lines', tools: ['line', 'segment', 'segment_length', 'ray', 'median', 'drive', 'galaxy', 'faller', 'hovering', 'light_cone'] },
    { id: 'vectors', label: 'Vectors', tools: ['vector', 'vector_sum', 'vector_chain', 'vector_multiple', 'vector_projection', 'measure_dot'] },
    { id: 'relations', label: 'Relations', tools: ['perpendicular', 'parallel', 'conic_polar', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'angle_size', 'limiting_parallel', 'common_perpendicular', 'polar', 'common_tangents'] },
    { id: 'circles', label: 'Circle', tools: ['circle', 'circle_three', 'circle_radius', 'compass', 'semicircle', 'arc', 'sector', 'horocycle', 'hypercycle', 'orthogonal', 'apollonius', 'steiner', 'gasket', 'limit_set', 'touching_circle', 'in_reach'] },
    { id: 'conics', label: 'Conic', tools: ['ellipse', 'hyperbola', 'parabola', 'conic_five', 'tangent_at', 'locus', 'envelope', 'conic_tangents', 'steiner_ellipse', 'tropical_conic', 'tropical_cubic'] },
    { id: 'polygons', label: 'Polygon', tools: ['polygon', 'regular_polygon', 'regular_polygon_center', 'quadrangle', 'padic_triangle', 'nearest_regions', 'neighbours'] },
    { id: 'measure', label: 'Measure', tools: ['measure_distance', 'angle', 'angle_lines', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius', 'measure_slope', 'text', 'measure_turn', 'measure_cross_ratio', 'cross_ratio', 'measure_parallel_angle', 'measure_quadrance', 'measure_ratio', 'measure_compare'] },
    { id: 'transforms', label: 'Transform', tools: ['reflect', 'reflect_point', 'rotate', 'translate', 'dilate', 'inversion', 'boost', 'invert', 'mobius_map', 'flow', 'centre_on', 'affine_map', 'projective_map', 'perspectivity', 'involution', 'turn_round'] },
    { id: 'constraints', label: 'Constraints', tools: ['constrain_fixed', 'constrain_horizontal', 'constrain_vertical', 'constrain_distance', 'constrain_parallel', 'constrain_perpendicular', 'constrain_equal', 'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola', 'constrain_on_conic'] },
    { id: 'functions', label: 'Function', tools: ['function', 'graph_area', 'region_corners'] },
    { id: 'light', label: 'Light', tools: ['hole', 'string', 'beam', 'signals', 'particle_horizon', 'event_horizon'] },
  ];
  /** The families in space, by what a tool makes there: a bisector of a segment is a plane, a circle by its centre a sphere. */
  const GROUPS_3D: typeof TOOL_GROUPS = [
    { id: 'move', label: 'Move', tools: ['select'] },
    { id: 'points', label: 'Points', tools: ['point', 'midpoint', 'intersection'] },
    { id: 'lines', label: 'Lines', tools: ['line', 'segment', 'ray', 'vector', 'perpendicular', 'parallel', 'angle_bisector', 'tangent_line'] },
    { id: 'planes', label: 'Planes', tools: ['plane', 'perp_plane', 'parallel_plane', 'perpendicular_bisector', 'tangent'] },
    { id: 'circles', label: 'Circle', tools: ['circle_three', 'semicircle', 'arc', 'sector'] },
    { id: 'polygons', label: 'Polygon', tools: ['polygon'] },
    { id: 'space', label: 'Polyhedra', tools: ['cube', 'prism', 'pyramid', 'hull', 'tetrahedron', 'octahedron', 'dodecahedron', 'icosahedron', 'cuboctahedron', 'truncated_octahedron'] },
    { id: 'round', label: 'Round solids', tools: ['circle', 'circle_radius', 'cylinder', 'solid_cone', 'frustum', 'revolution'] },
    { id: 'conics', label: 'Cone and its sections', tools: ['cone', 'tilted_plane', 'dandelin'] },
    { id: 'measure', label: 'Measure', tools: ['measure_distance', 'angle', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_volume', 'measure_radius'] },
    { id: 'transforms', label: 'Transform', tools: ['reflect', 'rotate', 'translate', 'dilate'] },
    { id: 'functions', label: 'Function', tools: ['function'] },
  ];
  const IN_3D = new Set<DockItem>(GROUPS_3D.flatMap((group) => group.tools));
  /** The tools that exist only in space. */
  const SPACE_ONLY = [...IN_3D].filter((id) => !TOOL_GROUPS.some((group) => group.tools.includes(id)));
  /** The solids are offered on the surfaces of the hyperbolic plane too: they lead into the space. */
  const TO_SPACE: typeof TOOL_GROUPS = [{ id: 'space', label: 'Polyhedra', tools: ['cube', 'pyramid'] }];
  let groupTool: Record<string, DockItem> = { move: 'select', points: 'point', fold: 'fold', pattern: 'mark', lines: 'line', vectors: 'vector', light: 'hole', relations: 'perpendicular', circles: 'circle', polygons: 'polygon', functions: 'function', conics: 'ellipse', planes: 'plane', space: 'cube', round: 'circle', transforms: 'reflect', constraints: 'constrain_horizontal', measure: 'measure_distance' };
  let openGroup: string | null = null;
  let menuOpen = false;
  /** Folded again each time the menu opens. */
  let examplesOpen = false;
  /** The folder of examples that is unfolded, at first that of the geometry one is in. */
  let exampleShelf: string | null = null;
  const toolMeta = (id: DockItem) => TOOL_META.find((item) => item.id === id)!;
  /** The dock for the current view: 3D hides what has no 3D behaviour, 2D hides the solids. */
  $: family = (snapshot.geometry?.family ?? 'euclidean') as string;
  $: hyper = family === 'hyperbolic';
  /** Whether the 3D view of a spherical document is space, the 3-sphere, rather than the globe. */
  $: closed = family === 'spherical' && !!snapshot.geometry?.space;
  $: proj = family === 'projective';
  /** Straight lines of the picture with a metric of their own: a Cayley–Klein chart, a normed plane or a Hilbert geometry. */
  $: chart = isChart(family);
  /** A Cayley–Klein plane drawn so that its angles are true, or on its way there or back: its lines bend, except at K = 0, where that is the chart. */
  $: conformal = family === 'cayley_klein' && documentK !== 0 && (model === 'cayley_klein_conformal' || !!turning);
  $: normed = family === 'normed';
  $: hilbert = family === 'hilbert';
  $: riemann = family === 'riemannian';
  $: inversive = family === 'inversive';
  /** Which curved surface the Riemannian plane is; `null` for the plane of the black holes. */
  $: surfaceKind = snapshot.geometry?.surface?.kind ?? null;
  /** Which of the places of the Riemannian plane this is; `null` for the plane of the black holes. */
  $: place = placeOf(snapshot.geometry);
  /** What a finite plane counts by; 0 in every other. */
  $: prime = snapshot.geometry?.finite?.p ?? 0;
  /** What is particular to the geometry: see the table in `geometries.ts`. */
  $: traits = traitsOf(family, place);
  /** Which model of its geometry the document is drawn in. */
  $: model = snapshot.geometry?.model ?? 'cartesian';
  /** The two pictures of the hyperbolic plane inside the same circle. */
  const isDisk = (drawn: string): boolean => drawn === 'poincare_disk' || drawn === 'klein_disk';
  /** Whether this is a bent plane drawn in its own disk or sphere. */
  function isPlain(of: string, drawn: string): boolean {
    return bends(of) && of !== 'euclidean' && drawn === MODELS[geometryOf(of).id]?.[0].id;
  }
  /** A projective document drawn as the unit disk (opposite rim points are one point) rather than in its affine chart. */
  $: projDisk = proj && model === 'projective_disk';
  /** Non-Euclidean documents: their curves come from the engine as polylines. */
  $: curved = traits.curved(model);
  $: setMeasurePrime(family === 'padic' ? ownSettings(snapshot.geometry)?.p ?? 0 : 0);
  /** No axes: a curved space has none (a plane bent from flat loses them as it bends), and a projective plane has no distance to measure them by. */
  $: gridless = !traits.axes;
  $: noGrid = traits.grid === null;
  /** Whether this view has a grid or axes to turn on, and squares to snap to. What it has not is not offered anywhere: not as a
   * button, in a menu, in the palette or by its key. */
  // The squares of the p-adic plane are the plane itself, and always there.
  $: canGrid = family !== 'padic' && !((closed || traits.paper) && mode === '3d') && (modelGrid || !noGrid || (onGlobe && !hyper));
  $: canAxes = !((closed || traits.paper) && mode === '3d') && (!gridless || (onGlobe && !hyper && !traits.sheet));
  $: canSnapGrid = mode === '2d' && (traits.grid === 'square' || !!slant);
  /** The documents shown in 3D as a sphere with the figure on it, not as a room of solids. */
  $: round = (traits.globe && !(closed && mode === '3d')) || (mode === '3d' && (!!traits.sheet || (hyper && onSurface)));
  // What the 3D view of a hyperbolic document shows: the space, or the plane on a surface, which is built on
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
  $: space = spaceOf(family, place);
  $: geometryName = chart ? nowName : entry?.name ?? geometry.name;
  $: entry = entryOf(snapshot.geometry);

  /** Whether the panel at the bottom is on screen. */
  /** The surfaces of Riemann's entry are chosen and changed in space too; the other planes are bent in the flat view. */
  $: bendHere = mode === '2d' || closed || !!surfaceKind || !!traits.glued || !!traits.net || !!traits.finite || !!traits.paper || inversive || proj || isOwn(family);
  /** In space the others have nothing to set, and the panel is there only while a geometry is chosen. */
  /** Embedded, the panel is there when the address asks for it, and for paper that has a crease. */
  $: framed = embedded && original !== null && (asked.controls ?? !!traits.paper);
  $: bendShown = (bendable || proj || hilbert) && !landing && (!embedded || (framed && (!traits.paper || marked || loners.length > 0))) && (bendHere ? bendOpen && !bendAside : planeOpen === 'geometry');
  /** On a phone, upright or on its side, the panel makes way for the other sheets that stand at the bottom. */
  $: bendAside = phone && (showInspector || presenting || tool === 'function');
  const narrow = window.matchMedia('(max-width: 760px), (max-height: 520px)');
  let phone = narrow.matches;
  narrow.onchange = () => { phone = narrow.matches; };
  /** A window as low as a phone held sideways: there the panel stands at the right, and the figure beside it. */
  const sideways = window.matchMedia('(min-width: 561px) and (max-height: 520px)');
  let low = !embedded && sideways.matches;
  /** So low that the bar of a fold takes the place of the zoom, or there would be no room for the paper. */
  const lowest = window.matchMedia('(max-height: 360px)');
  let scant = lowest.matches;
  lowest.onchange = () => { scant = lowest.matches; };
  sideways.onchange = () => { low = !embedded && sideways.matches; };
  /** Whether the curvature is chosen with the slider. */
  $: bendable = isPlane(family);
  $: inRoom = mode === '3d' && !round;
  $: families = inRoom ? GROUPS_3D : hyper && mode === '3d' ? [...TOOL_GROUPS, ...TO_SPACE] : TOOL_GROUPS;
  $: offered = families
    .map((group) => ({ ...group, tools: group.tools.filter((id) => (SPACE_ONLY.includes(id) || inRoom) && (hyper || closed) ? !FLAT_3D_ONLY.has(id) && !(closed && NOT_CLOSED.has(id)) : toolAvailable(family, id, place)) }))
    .filter((group) => group.tools.length > 0);
  /** The toolbar as the user arranged it (Customize toolbar): hidden tools left out, the rest in their order. */
  let toolbarPrefs: ToolbarPrefs = embedded ? DEFAULT_TOOLBAR : loadToolbar();
  let toolbarOpen = false;
  $: groups = arrange(offered, toolbarPrefs);
  $: offeredHere = new Set(offered.flatMap((group) => group.tools));
  function arrangeToolbar(next: ToolbarPrefs): void {
    toolbarPrefs = next;
    saveToolbar(next);
  }
  // Takes the map as an argument so the template re-runs when it changes.
  const shownTool = (group: { id: string; tools: DockItem[] }, chosen: Record<string, DockItem>) => (group.tools.includes(chosen[group.id]) ? chosen[group.id] : group.tools[0]);
  // The solids beside a surface of the hyperbolic plane are those of its space.
  /** On a sheet of paper there are no graphs, and what sweeps out a curve is a crease. */
  const ON_PAPER: Partial<Record<DockItem, string>> = { envelope: 'Envelope (crease, moving point)' };
  const labelOf = (id: DockItem, view: string) => (traits.paper ? ON_PAPER[id] : undefined) ?? (view === '2d' && !SPACE_ONLY.includes(id) ? undefined : LABELS_CURVED[view === '2d' ? 'ball' : view]?.[id] ?? LABELS_3D[id]) ?? toolMeta(id).label;
  const iconOf = (id: DockItem, view: string) => ((view !== '2d' || SPACE_ONLY.includes(id)) && ICONS3D[id] ? ICONS3D[id] : ICONS[id]);
  const groupOf = (id: DockItem, among = families) => among.find((group) => group.tools.includes(id));
  const isActive = (id: DockItem) => tool === id;
  $: activeGroupId = groupOf(tool, families)?.id;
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
  $: dockView = mode !== '3d' || round ? '2d' : hyper ? 'ball' : closed ? 'closed' : '3d';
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
  /** Arrows on their way round a polygon, by their measurement, with when they set out. */
  let rounds = new Map<number, number>();
  const isCarried = ({ kind }: GeometryObject): boolean => kind.type === 'measure' && kind.data.quantity === 'turn';
  const NO_ARROWS: ReadonlyMap<number, Float64Array> = new Map();
  /** Sends the arrow of that measurement round its polygon, unless it is on its way. */
  function carryRound(id: number | null): void {
    if (id === null || rounds.has(id) || !snapshot.objects.some((o) => o.id === id && isCarried(o))) return;
    rounds.set(id, performance.now());
    kick();
  }
  const sweepLast = new Map<number, number>();
  let fades = new Map<number, Fade>();
  let ghosts: Ghost[] = [];
  let raf = 0;
  let lagging = false;
  let skyStopped = false; // the faded sky is not painted at all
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
  /** A press on the selection: a drag moves all of it, a click picks the object pressed. */
  let groupPress: { hit: number; x: number; y: number; world: Vec2 } | null = null;
  /** The selection being moved. `grip` is where it was taken hold of: the point pressed, or the place on a curve. */
  let group: { ids: number[]; grip: Vec2; onPoint: boolean; by: Vec2; note: string } | null = null;
  /** The name of a point being put somewhere else: where the press was, and where the name stood. */
  let nameGrab: { id: number; x: number; y: number; from: [number, number]; axes: [Vec2, Vec2]; moved: boolean } | null = null;
  let pendingDrag: { id: number; x: number; y: number; world: Vec2; /** Where the pointer went down. */ from: { x: number; y: number } } | null = null;
  let panStart: { x: number; y: number; viewX: number; viewY: number } | null = null;
  let view: CanvasView = { x: 0, y: 0, zoom: 1 };
  let showInspector = false;
  let ready = false;
  /** The landing page: shows on every visit (not while benchmarking, nor for a link to a figure) until the origin is clicked. */
  let landing = !linked && !(Number(new URLSearchParams(window.location.search).get('bench')) > 0);
  let entering = false;
  /** The circle of index.html is being swept. The landing page grows out of the origin once it has closed. */
  let loading = 'loading' in document.documentElement.dataset;
  /** What the status line says without the count it opens with: a number that runs while a slider moves changes in
   *  place, where a new line gliding in at every step would never be read. */
  $: statusKey = status.replace(/^\d+ lengths?/, 'lengths');
  let status = 'Loading geometry engine…';
  let filename = 'untitled.pnm.json';
  let engineError = '';
  /** Why the figure of the link could not be opened. */
  let openError = '';
  /** The document as the link gave it, until it is changed and becomes the draft. Embedded, Reset goes back to it. */
  let original: string | null = null, openedIn: '2d' | '3d' = '2d';
  onMount(() => {
    let observer: ResizeObserver | undefined;
    let active = true;
    const stopCosmos = cosmosCanvas && !embedded ? startCosmos(cosmosCanvas, () => view, lenses) : () => {};
    // While the machine lags the sky behind the drawing fades away; it fades back once that is over.
    const stopLag = onLag((now) => { lagging = now; if (!now) skyStopped = false; kick(); });
    onLayerLost(kick);
    // The Manim look has no sky; the drawing is redrawn in the new look as soon as it changes.
    // Default colours depend on the look, so everything that shows them is worked out again.
    // A new look brings its own grid and axes; they fold away or spread out as they do when toggled.
    const stopFormulas = onFormulas(() => { if (engine) { readTexts(); kick(); space3d?.redraw(); } });
    const stopTheme = onTheme((next) => { const changed = next !== look; look = next; if (changed) { readGuides(); if (!showGrid) gridP = 0; } snapshot = snapshot; if (next === 'space') skyStopped = false; kick(); });

    const start = async () => {
      try {
        const { href } = document.getElementById('engine') as HTMLLinkElement;
        const wasmModule = (await import(/* @vite-ignore */ href)) as PnmWasmModule;
        await wasmModule.default({ module_or_path: window.pnmLoad.code });
        if (!active) return;
        engine = new wasmModule.PnmEngine();
        setPlainReader((text) => engine!.plain_text(text));
        if (import.meta.env.DEV) (window as unknown as { __pnmEngine?: PnmEngine }).__pnmEngine = engine; // for trying things from the console
        try {
          readGuides();
          if (asked.grid !== null) showGrid = globeGrid = asked.grid;
          if (asked.axes !== null) showAxes = globeAxes = asked.axes;
          gridP = showGrid ? 1 : 0; // start in the saved state; only later toggles animate
          axesP = showAxes ? 1 : 0;
          if (landing) { gridP = 0; axesP = 0; } // they spread out from the origin once it is entered
          if (!embedded) {
            gridSnap = window.localStorage.getItem('pnm-grid-snap') === 'true';
            objectSnap = window.localStorage.getItem('pnm-object-snap') !== 'false';
            bendOpen = window.localStorage.getItem('pnm-bend-open') !== 'false';
            showAbsolute = window.localStorage.getItem('pnm-show-absolute') === 'true';
            tinted = window.localStorage.getItem('pnm-curvature-colour') !== 'false';
            showWhy = window.localStorage.getItem('pnm-show-why') === 'true';
            twoColours = window.localStorage.getItem('pnm-two-colours') === 'true';
            showArrows = window.localStorage.getItem('pnm-fold-arrows') === 'true';
            twoP = twoColours ? 1 : 0;
            engine.set_dual((showDual = window.localStorage.getItem('pnm-show-dual') === 'true'));
          }
        } catch { /* Storage may be unavailable. */ }
        try {
          if (linked) await openLinked();
          else {
            const draft = await readDraft();
            if (!active) return;
            if (draft) { engine.load_json(draft); status = 'Restored your latest local draft'; }
            else status = 'Ready · create a point to begin';
          }
        } catch { status = 'Ready · create a point to begin'; }
        ready = true;
        if (loading) void window.pnmLoad.close().then(() => { loading = false; });
        refresh();
        settleGrid();
        settleSpace();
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
          // A frame that is hidden as it loads has no size to fit the figure in until it is shown.
          let unseen = embedded && !canvas.clientWidth;
          observer = new ResizeObserver(() => {
            if (unseen && canvas.clientWidth) { unseen = false; fitView(); }
            redraw();
          });
          observer.observe(canvas);
          // A finger going up or down scrolls the page, unless it holds something or a second one is down.
          if (embedded) canvas.addEventListener('touchstart', (event) => { if (draggingId !== null || nameGrab || groupPress || shapeGrab || curveGrab || touches.size >= 2) event.preventDefault(); }, { passive: false });
        }
      } catch (error) {
        engineError = error instanceof Error ? error.message : String(error);
        status = 'Could not load the Rust geometry engine';
        loading = false;
        document.getElementById('loading')?.classList.add('failed');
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
      if (presenting && STEP_KEYS[event.key]) { event.preventDefault(); presentation.goStep(STEP_KEYS[event.key]); return; }
      if (mode === '3d' && !round) {
        if (key === 'escape') { openGroup = null; menuOpen = false; keysOpen = false; toolbarOpen = false; return; }
        if (key === '?') { keysOpen = !keysOpen; return; }
        if (key === '0') { fitView(); return; }
        const item = traits.paper ? keyed(key) : TOOL_META.find((entry) => entry.shortcut.toLowerCase() === key);
        if (item && !event.shiftKey && (traits.paper || IN_3D.has(item.id)) && item.id !== 'function') { event.preventDefault(); setTool(item.id as Tool); }
        return;
      }
      if (key === 'escape' && planeOpen) { planeOpen = null; geometryButton?.focus(); return; }
      if (key === 'escape' && bendOpen && target?.closest('.bend-panel')) { toggleBend(); return; }
      if (key === 'escape') {
        openGroup = null; menuOpen = false; keysOpen = false;
        if (anchorId !== null || picked.length || mapPoints) { resetPicks(); cursorWorld = null; status = 'Cancelled'; redraw(); }
        else if (isFold(tool) && foldTool?.pending()) { foldTool.clear(); status = foldTool.hint(); }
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
      else if (key === 'enter' && enough) finishMulti();
      else if (key === '?') keysOpen = !keysOpen;
      // The space tools' keys belong to the 3D view; here "=" zooms in.
      else if (!event.shiftKey && keyed(key)) activate(keyed(key)!.id);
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
      if (planeOpen && !el?.closest(bendHere ? '.plane-wrap' : '.plane-wrap, .curv-toggle')) planeOpen = null;
    };
    const handleKeyUp = (event: KeyboardEvent) => { if (event.key === ' ') spacePressed = false; };
    // Whatever is done next finds what the arrows were moving at its place.
    const restKeys = (event: Event) => { if (!(event instanceof KeyboardEvent && (ARROWS[event.key] || event.key === 'Shift'))) keys.settle(); };
    const releaseKey = (event: KeyboardEvent) => { if (ARROWS[event.key]) keys.release(event.key); };
    // While the view changes it is only looked at. The keys of the browser itself still work.
    const lookOn = (event: Event) => {
      if (!passing) return;
      event.stopImmediatePropagation();
      if (!embedded && event.cancelable && !(event instanceof KeyboardEvent && (event.ctrlKey || event.metaKey || event.altKey || /^F\d/.test(event.key)))) event.preventDefault();
    };
    const HANDS = ['pointerdown', 'pointermove', 'mousedown', 'click', 'dblclick', 'contextmenu', 'wheel', 'keydown', 'touchstart', 'touchmove'];
    for (const kind of HANDS) window.addEventListener(kind, lookOn, { capture: true, passive: false });
    for (const kind of ['pointerdown', 'keydown', 'blur']) window.addEventListener(kind, restKeys, true);
    window.addEventListener('keydown', canvasKey);
    window.addEventListener('keyup', releaseKey);
    for (const kind of ['pointerdown', 'keydown']) window.addEventListener(kind, settleGrowing, true);
    const AT_FOOT = ['pointermove', 'pointerdown', 'pointerup', 'pointerleave'] as const;
    if (embedded) for (const kind of AT_FOOT) document.documentElement.addEventListener(kind, reach, true);
    // Embedded there is nothing to undo, delete or pick a tool for.
    if (!embedded) {
      window.addEventListener('keydown', handleKey);
      window.addEventListener('keyup', handleKeyUp);
    }
    window.addEventListener('pointerdown', handleDocumentPointer);
    // The first quiet moment goes to what space needs of the graphics card. A page may hold more frames of PnM than a browser gives layers.
    const STIRS = ['pointermove', 'pointerdown', 'wheel', 'keydown'];
    let quiet: ReturnType<typeof setTimeout> | undefined;
    const rest = () => { clearTimeout(quiet); quiet = setTimeout(() => { if (raf || presenting || mode === '3d') rest(); else { stopResting(); space3d?.warm(); } }, 1500); };
    const stopResting = () => { clearTimeout(quiet); for (const kind of STIRS) window.removeEventListener(kind, rest, true); };
    if (!embedded) { for (const kind of STIRS) window.addEventListener(kind, rest, true); rest(); }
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
    window.addEventListener('pagehide', draft.flush);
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
      stopFormulas();
      cancelAnimationFrame(raf);
      draft.cancel();
      window.removeEventListener('pagehide', draft.flush);
      cancelAnimationFrame(growing?.frame ?? 0);
      for (const kind of HANDS) window.removeEventListener(kind, lookOn, true);
      for (const kind of ['pointerdown', 'keydown']) window.removeEventListener(kind, settleGrowing, true);
      window.removeEventListener('keydown', handleKey);
      window.removeEventListener('keyup', handleKeyUp);
      for (const kind of ['pointerdown', 'keydown', 'blur']) window.removeEventListener(kind, restKeys, true);
      window.removeEventListener('keydown', canvasKey);
      window.removeEventListener('keyup', releaseKey);
      window.removeEventListener('pointerdown', handleDocumentPointer);
      stopResting();
      for (const kind of AT_FOOT) document.documentElement.removeEventListener(kind, reach, true);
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
      const old = snapshot.objects;
      snapshot = engine.snapshot();
      followNames(old, snapshot.objects);
      pins.update(fixedPoints(snapshot.constraints), (id) => before.has(id), performance.now());
      kick();
      readTexts();
      positions = readPositions(engine.point_positions());
      followEquations(oldMaps.positions, (id) => !before.has(id));
      straights = readStraights(engine.straight_geometries());
      circles = readCircles(engine.circle_geometries());
      arcs = readArcs(engine.arc_geometries());
      conics = readConics(engine.conic_geometries());
      readFacts();
      readCreases();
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
      riemann = family === 'riemannian';
      normed = family === 'normed';
      hilbert = family === 'hilbert';
      inversive = family === 'inversive';
      surfaceKind = snapshot.geometry?.surface?.kind ?? null;
      place = placeOf(snapshot.geometry);
      setStrings(place === 'strings');
      prime = snapshot.geometry?.finite?.p ?? 0;
      traits = traitsOf(family, place);
      model = snapshot.geometry?.model ?? 'cartesian';
      projDisk = proj && model === 'projective_disk';
      curved = traits.curved(model);
      gridless = !traits.axes;
      conformal = family === 'cayley_klein' && documentK !== 0 && (model === 'cayley_klein_conformal' || !!turning);
      noGrid = traits.grid === null;
      closed = family === 'spherical' && !!snapshot.geometry?.space;
      round = (traits.globe && !(closed && mode === '3d')) || (mode === '3d' && (!!traits.sheet || (hyper && onSurface)));
      followGeometry();
      if (!sliding) redraw();
      if (onGlobe && wheel.of !== wheelOf()) {
        // In 3D the copies fade away while others spread.
        wheel.spread = 0;
        engine.set_symmetry_front(0);
        kick();
      }
      // The 3D view reads the figure again by itself, as the colours it is given go with the snapshot.
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** The document as saved: while presenting, sliders the timeline is driving are written with the values they had before it started. */
  function documentJson(): string {
    if (!engine) return '';
    if (!presenting || !baseParameters.length) return engine.to_json();
    const current = parameters.map((p) => ({ ...p }));
    const put = (list: ParameterInfo[]) => { for (const p of list) { try { engine!.set_parameter(p.name, p.value, p.min, p.max, p.step); } catch { /* removed meanwhile */ } } };
    put(baseParameters);
    try { return engine.to_json(); } finally { put(current); }
  }

  const draft = new Draft(() => {
    if (!engine || !ready) return null;
    const text = documentJson();
    // A figure that was only looked at does not take the place of the draft from last time.
    if (text === original) return null;
    original = null;
    return text;
  }, () => (status = 'The local draft could not be saved in this browser · press Ctrl S to keep a file'), forgetLink);

  /** Autosave is debounced: serialising the whole construction on every drag event is wasteful. */
  function scheduleSave(): void {
    trackHistory();
    if (benchmarking || embedded) return;
    draft.later();
  }

  /** Where everything stands now: after a drag, or when a slider has moved something. */
  function readGeometry(): void {
    if (!engine) return;
    const was = positions;
    positions = readPositions(engine.point_positions());
    followEquations(was);
    readTexts();
    straights = readStraights(engine.straight_geometries());
    circles = readCircles(engine.circle_geometries());
    arcs = readArcs(engine.arc_geometries());
    conics = readConics(engine.conic_geometries());
    readFacts();
    readCreases();
  }
  /** The names of creases and the places of points on the sides of a sheet, before the panels ask for them. */
  function readFacts(): void {
    setPaperFacts(snapshot.geometry?.family === 'origami' ? JSON.parse(engine!.paper_facts()) : null, snapshot.objects);
  }

  let silent = new Set<number>();
  /** The curves of equations that name points follow them. Such a curve, a point on the curve of an equation and a meeting of graphs fade out where they are not defined, and come back when they are. */
  function followEquations(was: PointPositions, isNew = (_id: number) => false): void {
    if (snapshot.objects.some((o) => (o.kind.type === 'implicit' || o.kind.type === 'graph_area') && o.kind.data.refs)) invalidateImplicit();
    const at = performance.now(), before = silent;
    silent = new Set(engine!.undefined_equations());
    setSilentCurves(silent);
    const turned = (id: number, show: boolean) => { fades.set(id, { t0: at, show }); kick(); };
    const lost: GeometryObject[] = [];
    const graphs = new Set(snapshot.objects.filter((o) => o.kind.type === 'function').map((o) => o.id));
    const comes = ({ kind }: GeometryObject) => (kind.type === 'point_on' && !!kind.data.near) || (kind.type === 'intersection' && (graphs.has(kind.data.first) || graphs.has(kind.data.second)));
    for (const o of snapshot.objects) {
      if (o.hidden || isNew(o.id)) continue;
      if (silent.has(o.id) !== before.has(o.id)) turned(o.id, !silent.has(o.id));
      if (!comes(o) || was.has(o.id) === positions.has(o.id)) continue;
      if (positions.has(o.id)) turned(o.id, true); else lost.push(o);
    }
    if (lost.length) ghosts = [...ghosts, { t0: at, objects: lost, positions: was, straights, circles, texts, shapes: curveShapes() }];
  }

  /** Cheap refresh for drags: only positions change, so skip the full snapshot until the gesture ends. */
  function refreshGeometry(): void {
    if (!engine) return;
    readGeometry();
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
  type Pick = 'point' | 'curve' | 'line' | 'vector' | 'any';
  const TWO_STEP_TOOLS: Record<string, { picks: [Pick, Pick]; first: string; second: string; noun: string }> = {
    line: { picks: ['point', 'point'], first: 'Choose two points to create a line', second: 'choose the second point', noun: 'line' },
    circle: { picks: ['point', 'point'], first: 'Choose a centre and a point on the circle', second: 'choose a point on the circle', noun: 'circle' },
    segment: { picks: ['point', 'point'], first: 'Choose two end points for the segment', second: 'choose the second end point', noun: 'segment' },
    ray: { picks: ['point', 'point'], first: 'Choose the ray start, then a point it passes through', second: 'choose a point the ray passes through', noun: 'ray' },
    midpoint: { picks: ['point', 'point'], first: 'Choose two points to find their midpoint', second: 'choose the second point', noun: 'midpoint' },
    perpendicular: { picks: ['point', 'curve'], first: 'Choose a point, then a line, segment or ray to be perpendicular to', second: 'choose the line, segment or ray', noun: 'perpendicular line' },
    parallel: { picks: ['point', 'curve'], first: 'Choose a point, then a line, segment or ray to be parallel to', second: 'choose the line, segment or ray', noun: 'parallel line' },
    intersection: { picks: ['curve', 'curve'], first: 'Choose two lines, circles or graphs', second: 'choose the second curve', noun: 'intersection' },
  };

  // Tools with more steps or a numeric parameter. `picks` lists what each click chooses, in order.
  interface MultiTool { picks: Pick[]; prompts: string[]; noun: string; param?: 'angle' | 'factor' | 'radius' | 'distance' | 'sides' | 'rapidity' | 'half' | 'tilt'; constraint?: string; /** What the status says when the tool changes the figure without making an object. */ done?: (ids: number[]) => string; build: (e: PnmEngine, ids: number[], param: number) => number; }
  /** How many circles the tool found last. */
  let touching = 0;
  const MANY_POINTS = ['Choose the points', 'choose another point', 'choose another point, or press Enter when they are all'];
  /** Tools that take as many points as there are. */
  const ofMany = (tool: Tool): boolean => tool === 'nearest_regions' || tool === 'neighbours';
  const MULTI_TOOLS: Record<string, MultiTool> = {
    perpendicular_bisector: { picks: ['point', 'point'], prompts: ['Choose two points', 'choose the second point'], noun: 'perpendicular bisector', build: (e, i) => e.add_perpendicular_bisector(i[0], i[1]) },
    angle_bisector: { picks: ['point', 'point', 'point'], prompts: ['Choose a point on the first side of the angle', 'choose the vertex', 'choose a point on the second side'], noun: 'angle bisector', build: (e, i) => e.add_angle_bisector(i[0], i[1], i[2]) },
    circle_three: { picks: ['point', 'point', 'point'], prompts: ['Choose three points on the circle', 'choose the second point', 'choose the third point'], noun: 'circle', build: (e, i) => e.add_circle_three(i[0], i[1], i[2]) },
    polygon: { picks: [], prompts: ['Choose the first vertex', 'choose the next vertex', 'choose the next vertex, or click the first vertex / press Enter to close'], noun: 'polygon', build: (e, i) => e.add_polygon(i) },
    reflect: { picks: ['any', 'curve'], prompts: ['Choose the point or figure to reflect', 'choose the mirror line, segment or ray'], noun: 'reflection', build: (e, i) => carryOver(e, i[0], (p) => e.add_reflection(p, i[1])) },
    vertex_check: { picks: ['point'], prompts: ['Choose a point where creases meet'], noun: 'vertex check', done: (i) => verdictOn(i[0]), build: (e, i) => cornerOf(i[0])?.id ?? e.add_measure('corner', i) },
    repeat: { picks: ['point', 'point', 'point'], prompts: ['Choose a corner of the cell whose creases are to be repeated', 'choose the next corner of the cell, along a row', 'choose the corner on its other side, up a column'], noun: 'repeated cell', done: () => 'Repeated over the paper · the Inspector says how many columns and rows', build: (e, i) => e.add_repeat(i[0], i[1], i[2]) },
    lands: { picks: ['any', 'curve'], prompts: ['Choose the point, side or segment to carry over', 'choose the crease it is folded along'], noun: 'image', build: (e, i) => carryOver(e, i[0], (p) => e.add_reflection(p, i[1])) },
    reflect_point: { picks: ['any', 'point'], prompts: ['Choose the point or figure to reflect', 'choose the centre of the half-turn'], noun: 'reflection', build: (e, i) => carryOver(e, i[0], (p) => (family === 'minkowski' || normed ? e.add_dilation(p, i[1], -1) : e.add_rotation(p, i[1], 180))) },
    boost: { picks: ['any', 'point'], prompts: ['Choose the point or figure to boost', 'choose the centre of the boost'], noun: 'boost', param: 'rapidity', build: (e, i, p) => carryOver(e, i[0], (q) => e.add_boost(q, i[1], p)) },
    light_cone: { picks: ['point'], prompts: ['Choose an event to draw its light cone'], noun: 'light cone', build: (e, i) => { createdByTool.push(e.add_null_line(i[0], 0)); return e.add_null_line(i[0], 1); } },
    rotate: { picks: ['any', 'point'], prompts: ['Choose the point or figure to rotate', 'choose the centre of rotation'], noun: 'rotation', param: 'angle', build: (e, i, p) => carryOver(e, i[0], (q) => e.add_rotation(q, i[1], p)) },
    translate: { picks: ['any', 'point', 'point'], prompts: ['Choose the point or figure to move', 'choose the start of the vector', 'choose the end of the vector'], noun: 'translation', build: (e, i) => carryOver(e, i[0], (p) => e.add_translation(p, i[1], i[2])) },
    compass: { picks: ['point', 'point', 'point'], prompts: ['Choose two points that give the radius', 'choose the second point', 'choose the centre of the circle'], noun: 'circle', build: (e, i) => e.add_compass(i[2], i[0], i[1]) },
    nearest_regions: { picks: [], prompts: MANY_POINTS, noun: 'regions', done: () => 'Each region is nearest to its own point · drag a point', build: (e, i) => e.add_nearest(i, false) },
    neighbours: { picks: [], prompts: MANY_POINTS, noun: 'neighbours', done: () => 'Joined the points whose regions touch · drag a point', build: (e, i) => e.add_nearest(i, true) },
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
    angle_size: { picks: ['point', 'point'], prompts: ['Choose a point on the first side of the angle', 'choose the vertex'], noun: 'angle', param: 'angle', build: (e, i, p) => { const side = e.add_rotation(i[0], i[1], p); return e.add_angle(i[0], i[1], side, p >= 0 && p <= 180); } },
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
    conic_tangents: { picks: ['curve', 'curve', 'curve', 'curve', 'curve'], prompts: ['Choose the first line it touches', 'second line', 'third line', 'fourth line', 'fifth line'], noun: 'conic', build: (e, i) => e.add_conic_tangents(i) },
    hole: { picks: ['point'], prompts: ['Click where the black hole is to stand, or choose a free point'], noun: 'black hole', build: (e, i) => { const id = e.place_hole(i[0], 0, 0); growHole(id); return id; } },
    string: { picks: ['point'], prompts: ['Click where the cosmic string is to stand, or choose a free point'], noun: 'cosmic string', build: (e, i) => {
      const missing = snapshot.objects.reduce((sum, o) => sum + (o.kind.type === 'hole' ? o.kind.data.mass : 0), 0);
      if (missing > MOST_PARTS - .01) throw new Error('Nearly a whole turn is missing already: make one of the strings weaker first');
      const id = e.place_hole(i[0], 0, 0);
      growHole(id);
      return id;
    } },
    beam: { picks: ['point', 'point'], prompts: ['Choose where the light comes from', 'choose where the middle ray goes'], noun: 'light fan', build: (e, i) => e.add_beam(i[0], i[1]) },
    orthogonal: { picks: ['any', 'any', 'any'], prompts: ['Choose three circles, lines or points', 'choose the second', 'choose the third'], noun: 'orthogonal circle', build: (e, i) => addInversive(e, { type: 'orthogonal', data: { to: i } }) },
    apollonius: { picks: ['any', 'any', 'any'], prompts: ['Choose three circles, lines or points to touch', 'choose the second', 'choose the third'], noun: 'touching circle', done: () => (touching === 1 ? 'One circle touches all three' : `${touching} circles touch all three`), build: (e, i) => {
      const found = [...e.touching_circles(i)];
      if (!found.length) throw new Error('No circle touches all three');
      touching = found.length;
      return addInversive(e, ...found.map((index) => ({ type: 'apollonius' as const, data: { to: i, index } })));
    } },
    steiner: { picks: ['curve', 'point'], prompts: ['Choose the circle round the chain', 'choose the point its inner circle is about'], noun: 'chain', done: () => 'Created a chain of circles · the sliders below set how many and where it starts', build: (e, i) => addInversive(e, { type: 'steiner_chain', data: { circle: i[0], point: i[1], count: 6, turn: 0 } }) },
    gasket: { picks: ['point', 'point', 'point'], prompts: ['Choose three points where circles are to touch one another', 'choose the second point', 'choose the third point'], noun: 'packing', done: () => 'Created a packing of circles · the slider below sets how deep it goes', build: (e, i) => addInversive(e, { type: 'gasket', data: { a: i[0], b: i[1], c: i[2], depth: 5 } }) },
    limit_set: { picks: [], prompts: ['Choose the circles and lines that are mirrors', 'choose another mirror', 'choose another mirror, or press Enter when they are all'], noun: 'limit set', done: () => 'Created a limit set: where the images pile up · the slider below sets how many steps are drawn', build: (e, i) => { const mirrors = i.slice(0, mirrorCount ?? i.length), figure = i.slice(mirrors.length); return addInversive(e, { type: 'limit_set', data: { mirrors, maps, figure: figure.length ? figure : mirrors, depth: 3 } }); } },
    cross_ratio: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose four points: the number is real when they lie on one circle', 'second', 'third', 'fourth'], noun: 'cross-ratio', build: (e, i) => e.add_measure('cross_ratio', i) },
    invert: { picks: ['any', 'curve'], prompts: ['Choose the point or figure to invert', 'choose the circle or line'], noun: 'inverse', build: (e, i) => (positions.has(i[0]) ? e.add_inversion(i[0], i[1]) : addInversive(e, { type: 'curve_inversion', data: { curve: i[0], circle: i[1] } })) },
    mobius_map: { picks: ['any', 'point', 'point', 'point', 'point', 'point', 'point'], prompts: ['Choose the point or figure to map', 'first of three points', 'second', 'third', 'where the first goes', 'where the second goes', 'where the third goes'], noun: 'image', build: (e, i) => {
      const [from, to] = [i.slice(1, 4), i.slice(4, 7)];
      return addInversive(e, positions.has(i[0]) ? { type: 'mobius_image', data: { point: i[0], from, to } } : { type: 'mobius_curve', data: { curve: i[0], from, to } });
    } },
    flow: { picks: ['point', 'point'], prompts: ['Choose the point the plane flows from', 'choose the point it flows to'], noun: 'flow', done: () => 'Created the flow · slide Flow below to carry the plane along it', build: (e, i) => addInversive(e, { type: 'flow', data: { from: i[0], to: i[1] } }) },
    vector: { picks: ['point', 'point'], prompts: ['Choose the start of the vector', 'choose its end'], noun: 'vector', build: (e, i) => e.add_vector(i[0], i[1]) },
    vector_sum: { picks: ['vector', 'vector'], prompts: ['Choose the first vector', 'choose the second vector'], noun: 'sum', build: (e, i) => e.add_vector_sum(i[0], i[1], true) },
    vector_chain: { picks: ['vector', 'vector'], prompts: ['Choose the first vector', 'choose the vector to put at its tip'], noun: 'sum', build: (e, i) => e.add_vector_sum(i[0], i[1], false) },
    vector_multiple: { picks: ['vector', 'point'], prompts: ['Choose the vector', 'choose where the result starts'], noun: 'vector', param: 'factor', build: (e, i) => e.add_vector_multiple(i[0], i[1], dilationFactor) },
    vector_projection: { picks: ['vector', 'vector'], prompts: ['Choose the vector to project', 'choose the vector to project it onto'], noun: 'projection', build: (e, i) => e.add_vector_projection(i[0], i[1]) },
    padic_triangle: { picks: ['point', 'point', 'point'], prompts: ['Choose the first corner', 'choose the second corner', 'choose the third corner'], noun: 'triangle', build: (e, i) => e.add_built(JSON.stringify([{ type: 'built', data: { what: 'padic_triangle', of: i, numbers: [] } }]))[0] },
    turn_round: { picks: ['curve'], prompts: ['Choose a circle or a line to turn round'], noun: 'turn', done: ([id]) => `#${id} goes the other way now`, build: (e, [id]) => turnRound(e, id) },
    touching_circle: { picks: ['line', 'line', 'line'], prompts: ['Choose three lines that are to be touched', 'choose the second line', 'choose the third line'], noun: 'circle', done: () => 'The one circle that goes along all three lines', build: (e, i) => {
      try { return addOwn(e, 'touching_circle', i); } catch { throw new Error('No circle touches all three: two of the lines go in the same direction'); }
    } },
    common_tangents: { picks: ['any', 'any'], prompts: ['Choose two circles or points', 'choose the second'], noun: 'common tangent', build: (e, i) => {
      if (i.some((id) => !positions.has(id) && isStraight(snapshot.objects.find((o) => o.id === id)!))) throw new Error('Choose two circles or points, not a line');
      let first: number;
      try { first = addOwn(e, 'common_tangent', i, [0]); } catch { throw new Error('No line touches both: they are closer to each other than their radii differ, counted with their directions'); }
      createdByTool.push(first);
      try { return addOwn(e, 'common_tangent', i, [1]); } catch { return first; }
    } },
    car: { picks: ['point'], prompts: ['Click where the car is to stand, or choose a point'], noun: 'car', done: () => 'Pull its front to turn it, and its point to move it', build: (e, i) => asCar(e, i[0]) },
    drive: { picks: ['point', 'point'], prompts: ['Choose the car that drives, or where it is to stand', 'choose the car it is to end as, or where that is to stand'], noun: 'way', done: () => 'The shortest way there is · turn or move a car, and it becomes another one', build: (e, i) => withMeasure(e, 'length', addOwn(e, 'drive', i.map((point) => asCar(e, point)))) },
    in_reach: { picks: ['point'], prompts: ['Choose a car, or where it is to stand'], noun: 'region', done: () => 'Where it can be after a drive of at most this length · pull the border for a longer one', build: (e, i) => withMeasure(e, 'length', addOwn(e, 'in_reach', [asCar(e, i[0])], [2.5])) },
    faller: { picks: ['point'], prompts: ['Choose an event on its way'], noun: 'falling body', done: ([event]) => fallsFor(event), build: (e, i) => addOwn(e, 'faller', i) },
    hovering: { picks: ['point'], prompts: ['Choose an event at the distance it keeps'], noun: 'clock', done: () => 'It stays there, and needs a rocket for that', build: (e, i) => {
      const at = positions.get(i[0]);
      if (at && distanceInside(e, at)) throw new Error('Nothing stays where it is there: even light goes inwards · choose an event outside the horizon');
      return addOwn(e, 'hovering', i);
    } },
    galaxy: { picks: ['point'], prompts: ['Choose an event in the galaxy'], noun: 'galaxy', build: (e, i) => addOwn(e, 'galaxy', i) },
    // Each of them comes with what it is there to show.
    signals: { picks: ['curve', 'curve'], prompts: ['Choose the clock or line that sends', 'choose the one that receives'], noun: 'signals', done: () => (family === 'horizon' ? 'How much longer the time between two signals is when they arrive · what is sent from inside the horizon ends in the middle · pull one to send them more often' : 'Five signals, and how much longer the time between two is when they arrive · pull one to send them more often'), build: (e, i) => withMeasure(e, 'redshift', addOwn(e, 'signals', i, [1, 5])) },
    particle_horizon: { picks: ['point'], prompts: ['Choose an event to look back from'], noun: 'horizon', done: () => 'What is farther than this has not been seen yet: no light has had the time to come', build: (e, i) => withMeasure(e, 'radius', addOwn(e, 'particle_horizon', i)) },
    event_horizon: { picks: ['point'], prompts: ['Choose an event to look out from'], noun: 'horizon', done: () => 'What happens farther away than this will never be seen: space grows faster than light comes nearer', build: (e, i) => {
      const at = positions.get(i[0]);
      if (at && Number.isNaN(e.ask_plane('horizons', new Float64Array([at.x, at.y]))[1])) throw new Error('There is no such horizon while growth slows down: all light arrives some day · choose Faster below');
      return withMeasure(e, 'radius', addOwn(e, 'event_horizon', i));
    } },
    measure_ratio: { picks: ['point', 'point', 'point'], prompts: ['Choose two points', 'the second of the two', 'choose a point on their line'], noun: 'measurement', build: (e, i) => e.add_measure('ratio', i) },
    measure_compare: { picks: ['curve', 'curve'], prompts: ['Choose a segment or a polygon', 'choose a parallel segment, or another polygon'], noun: 'measurement', build: (e, i) => e.add_measure('ratio', i) },
    affine_map: { picks: ['any', 'point', 'point', 'point', 'point', 'point', 'point'], prompts: ['Choose the point or figure to map', 'first of three points', 'second', 'third (not on one line)', 'where the first goes', 'where the second goes', 'where the third goes'], noun: 'image', build: (e, i) => carryOver(e, i[0], (p) => e.add_built(JSON.stringify([{ type: 'built', data: { what: 'affine_image', of: [p, ...i.slice(1)] } }]))[0]) },
    steiner_ellipse: { picks: ['point', 'point', 'point'], prompts: ['Choose the first corner of the triangle', 'choose the second corner', 'choose the third corner'], noun: 'ellipse', build: (e, [a, b, c]) => {
      // It touches the sides at their midpoints, and the centroid is its centre: two of those points turned about it make five.
      const touches = [e.add_midpoint(a, b), e.add_midpoint(b, c), e.add_midpoint(c, a)], centre = e.add_triangle_centre(a, b, c, 'centroid');
      const turned = touches.slice(0, 2).map((point) => e.add_rotation(point, centre, 180));
      for (const id of [centre, ...turned]) e.set_hidden(id, true);
      createdByTool.push(...touches, centre, ...turned);
      return e.add_conic_five([...touches, ...turned]);
    } },
    measure_quadrance: { picks: ['point', 'point'], prompts: ['Choose the first point', 'choose the second point'], noun: 'measurement', build: (e, i) => e.add_measure('quadrance', i) },
    measure_dot: { picks: ['vector', 'vector'], prompts: ['Choose the first vector', 'choose the second vector'], noun: 'measurement', build: (e, i) => e.add_measure('dot', i) },
    angle_lines: { picks: ['curve', 'curve'], prompts: ['Choose the first line, ray or segment', 'choose the second one (measured anticlockwise from the first)'], noun: 'angle', build: (e, i) => e.add_line_angle(i[0], i[1]) },
    angle: { picks: ['point', 'point', 'point'], prompts: ['Choose a point on the first side', 'choose the vertex', 'choose a point on the second side'], noun: 'angle', build: (e, i) => e.add_angle(i[0], i[1], i[2], true) },
    locus: { picks: ['point', 'point'], prompts: ['Choose the point that leaves the trace', 'choose the point that moves along a curve'], noun: 'locus', build: (e, i) => e.add_locus(i[0], i[1]) },
    envelope: { picks: ['curve', 'point'], prompts: ['Choose the line or circle that sweeps', 'choose the point that moves along a curve'], noun: 'envelope', build: (e, i) => e.add_envelope(i[0], i[1]) },
    tangent_at: { picks: ['point'], prompts: ['Click a circle or conic (or a point on one)'], noun: 'tangent', build: (e, i) => e.add_tangent_at(i[0]) },
    measure_distance: { picks: ['point', 'point'], prompts: ['Choose two points', 'choose the second point'], noun: 'measurement', build: (e, i) => e.add_measure('distance', i) },
    measure_length: { picks: ['curve'], prompts: ['Choose a segment, an arc or a circle'], noun: 'measurement', build: (e, i) => e.add_measure('length', i) },
    measure_perimeter: { picks: ['curve'], prompts: ['Choose a polygon'], noun: 'measurement', build: (e, i) => e.add_measure('perimeter', i) },
    measure_area: { picks: ['curve'], prompts: ['Choose a polygon, a circle or a sector'], noun: 'measurement', build: (e, i) => e.add_measure('area', i) },
    measure_turn: { picks: ['curve'], prompts: ['Choose a polygon to carry an arrow round'], noun: 'carried arrow', build: (e, i) => e.add_measure('turn', i) },
    measure_radius: { picks: ['curve'], prompts: ['Choose a circle'], noun: 'measurement', build: (e, i) => e.add_measure('radius', i) },
    measure_slope: { picks: ['curve'], prompts: ['Choose a line, a segment or a ray'], noun: 'measurement', build: (e, i) => e.add_measure('slope', i) },
    constrain_on_conic: { picks: ['point', 'point', 'point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the conic', 'first of the five points', 'second', 'third', 'fourth', 'fifth'], noun: 'constraint', constraint: 'on_conic5', build: () => -1 },
    constrain_on_ellipse: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the ellipse', 'first focus', 'second focus', 'a point the ellipse passes through'], noun: 'constraint', constraint: 'on_ellipse', build: () => -1 },
    constrain_on_hyperbola: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the hyperbola', 'first focus', 'second focus', 'a point the hyperbola passes through'], noun: 'constraint', constraint: 'on_hyperbola', build: () => -1 },
    constrain_on_parabola: { picks: ['point', 'point', 'point', 'point'], prompts: ['Choose the free point to keep on the parabola', 'the focus', 'directrix: first point', 'directrix: second point'], noun: 'constraint', constraint: 'on_parabola', build: () => -1 },
    dilate: { picks: ['any', 'point'], prompts: ['Choose the point or figure to scale', 'choose the centre of the dilation'], noun: 'dilation', param: 'factor', build: (e, i) => carryOver(e, i[0], (q) => e.add_dilation_by(q, i[1], dilationFactor), dilationFactor) },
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
    if (traits.globe || round) return [];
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
      if (isPointObject(object) && at) out.push({ ...look, id: -(object.id + 1), label: object.style?.name_hidden ? undefined : object.label, kind: { type: 'point', data: { position: flat(at) } } });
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

  /** A point the pointer can take hold of: a free one, one on a curve, which slides along it, or one at a given distance, which turns about its start. */
  const draggable = (object: { kind: { type: string } }): boolean => ['point', 'point_on', 'offset'].includes(object.kind.type) || (object.kind.type === 'paper_corner' && snapshot.geometry?.paper?.kind === 'drawn');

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
  $: DISK_HINT = traits.paper ? 'Click on the paper' : traits.finite ? 'Click inside the square: it is the whole plane' : traits.glued ? 'Click inside the rectangle: it is the whole surface' : traits.net ? 'Click inside the net: it is the whole surface' : traits.edge(model) === 'horizon' ? 'Click inside the disk: its edge is the line at infinity, and a point there comes from a construction' : traits.edge(model) === 'rim' ? 'Click inside the disk: opposite points of its rim are one' : model === 'upper_half_plane' ? 'Click above the line, or on it for a point at infinity' : 'Click inside the disk, or on its edge for a point at infinity';
  /** The model whose rules a placed point follows, and the scale its snapping is judged at: in 3D positions are the disk's. */
  const placing = () => (mode === '3d' ? 'poincare_disk' : model);
  const placingScale = () => (mode === '3d' ? 300 : WORLD_SCALE * view.zoom);
  /** The radius on screen of what the disk rules below call the unit circle: a bent plane is drawn as large as
   * its curvature makes it. */
  const rimRadius = () => (mode === '2d' ? engine?.curvature_rim() ?? 1 : 1);
  /** How far a place is from the sheet of paper. */
  const offPaper = (world: Vec2): number => { const [x, y] = engine!.paper_place(world.x, world.y); return Math.hypot(x - world.x, y - world.y); };
  const outsideDisk = (world: Vec2) => {
    if (traits.glued) {
      // Only the rectangle is shown: a click beyond it is on nothing, though a point may be dragged over its sides.
      const [wide, high] = engine?.glued_domain() ?? [0, 0];
      const slack = OUTSIDE_DISK_PX / 2 / placingScale();
      return Math.abs(world.x) > wide / 2 + slack || Math.abs(world.y) > high / 2 + slack;
    }
    if (traits.net) return (engine?.polyhedron_place(world.x, world.y)[2] ?? 0) > OUTSIDE_DISK_PX / 2 / placingScale();
    if (traits.paper) return offPaper(world) > OUTSIDE_DISK_PX / 2 / placingScale();
    if (traits.finite) return Math.max(Math.abs(world.x), Math.abs(world.y)) > prime / 2 + OUTSIDE_DISK_PX / 2 / placingScale();
    const edge = traits.edge(placing()), rim = rimRadius();
    if (edge === 'ideal') return placeInPlane(placing(), world.x / rim, world.y / rim, placingScale() * rim) === null;
    if (edge === 'horizon') return Math.hypot(world.x, world.y) >= PROJECTIVE_EDGE;
    // A click past the rim would come in on the other side, which is not where it was made; a drag may.
    return edge === 'rim' && Math.hypot(world.x, world.y) > rim + OUTSIDE_DISK_PX / 2 / placingScale();
  };

  // --- Geometry (curvature) ---
  let surfaceOpen = false;
  /** What the 3D view can show of a document that has more than one picture there. */
  $: models3d = hyper ? SURFACES : family === 'spherical' ? SPHERES : null;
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
    order = [];
    redoOrder = [];
    selectedId = null;
    anchorId = null;
    draggingId = null;
    filename = 'untitled.pnm.json';
    settleSurface();
    if (mode === '3d') { mode = '2d'; useStored(false); }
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
  /** Which of the two planes of positive curvature the switch is on. */
  let elliptic = false;
  /** While the engine bends, the camera is not moved for it: the figure stays, the plane moves round it. */
  let bending = false;
  /** While an undone or redone bend is played; nothing of it is saved. */
  let previewing = false;
  /** What stopped the last change short, and what was asked for: a curvature, or another flat plane. */
  let blocked: Blocked | null = null;
  /** Which of the two lists of flat planes is open. */
  let planeOpen: 'geometry' | null = null;
  /** The camera of the flat plane, and the one it was moved to so that a bent one could be seen whole. */
  let flatView: { was: CanvasView; framed: CanvasView } | null = null;
  let afterimage: HTMLCanvasElement | null = null;
  /** What holds the canvas and the layers under it. */
  let figure: HTMLDivElement;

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
    if (mode === '3d' && (traits.sheet || traits.paper)) { space3d?.crossfade(); return; }
    if (!canvas || !afterimage || flatAsleep) return;
    afterimage.width = canvas.width;
    afterimage.height = canvas.height;
    const context = afterimage.getContext('2d');
    for (const layer of Stack.of(canvas).picture()) context?.drawImage(layer, 0, 0);
    const timing = { duration: CROSSFADE_MS, easing: 'ease' };
    afterimage.animate([{ opacity: 1 }, { opacity: 0 }], timing);
    figure.animate([{ opacity: 0 }, { opacity: 1 }], timing);
  }

  /** Points that stop being anywhere fade out, and those that come back are marked. */
  function animatePresence(before: GeometryObject[], were: PointPositions): void {
    const stay = new Set(snapshot.objects.map((object) => object.id));
    captureGhostFrom(before.filter((object) => !stay.has(object.id) || (isPointObject(object) && were.has(object.id) && !positions.has(object.id))));
    for (const object of snapshot.objects) {
      if (isPointObject(object) && positions.has(object.id) && !were.has(object.id)) pulseAt(positions.get(object.id));
    }
  }

  /** How far up the middle of the plane is drawn. */
  const middleOf = (): number => (model === 'upper_half_plane' ? engine?.curvature_rim() ?? 0 : 0);
  /**
   * Makes a `change` to the curvature with the middle of the picture kept in its place and at its size. The boundary of the
   * half plane moves away from it as the plane gets flatter; and a flat plane is like the middle of a disk that keeps angles,
   * which the other models draw twice as large.
   */
  function holdMiddle(change: () => void): void {
    const was = model, height = middleOf(), k = Math.abs(documentK);
    change();
    const other = movesPoints(was) !== movesPoints(model);
    if (other && Math.min(k, Math.abs(documentK)) > .1) { leapFrom(was); return; }
    // The half plane is turned a quarter from the disk.
    if (other && (was === 'upper_half_plane' || model === 'upper_half_plane')) crossfade();
    const larger = !other ? 1 : movesPoints(was) ? 2 : .5, now = middleOf();
    if (now === height && larger === 1) return;
    const held = (at: CanvasView): CanvasView => ({ x: at.x, y: at.y + (now * larger - height) * WORLD_SCALE * at.zoom, zoom: at.zoom * larger });
    view = held(view);
    if (!viewTarget) return;
    viewTarget = held(viewTarget);
    if (journey) journey = { ...journey, from: held(journey.from), to: viewTarget };
  }

  /** From the model `was` to one that is not like it, as none are in a plane that is far from flat: the pictures fade into each other. */
  function leapFrom(was: string): void {
    crossfade();
    if (was !== 'upper_half_plane' && model !== 'upper_half_plane') return;
    view = frameOf(model);
  }

  /** The middle of a half plane flies away as it gets flat, so it closes into the disk before: how long that takes. */
  function closeHalfPlane(): number {
    if (model !== 'upper_half_plane') return 0;
    switchModel('poincare_disk');
    return TURN_MS;
  }

  /** Bends to curvature `k`, stopping short of what has no meaning there, or deleting it when `remove`. */
  function bend(k: number, asElliptic = elliptic, remove = false): void {
    if (!engine || !bendable) return;
    // At the end of the Time slider the ordinary plane bends, and spacetime bends as one of the nine planes.
    if (family === 'minkowski' && k !== 0 && !crossTime(documentT)) return;
    if (family === 'cayley_klein' && documentT === 1) { if (!crossTime()) return; engine.begin_action(); }
    // A Cayley–Klein plane bends by its first number, keeping its lengths like the curved plane.
    if (family === 'cayley_klein') { steer(k, documentT); return; }
    const before = family, objects = snapshot.objects, shown = positions;
    settleModel();
    resetPicks();
    bending = true;
    try {
      let report!: BendReport;
      holdMiddle(() => { report = engine!.bend(k, asElliptic, remove); refresh(true); });
      const { blockers, loosened } = report;
      clearBlocked();
      animatePresence(objects, shown);
      if (!reportBlockers(blockers, { k, elliptic: asElliptic, plane: null })) {
        if (loosened) status = `${loosened} length${loosened === 1 ? '' : 's'} could not be kept: this plane has no room for all of them`;
        else if (family !== before) status = traits.welcome;
      }
      if (!toolAvailable(family, tool, place)) setTool('select');
      kick();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    } finally {
      bending = false;
    }
  }

  /** Names what stands in the way, lights it up and offers to delete it; false when nothing does. */
  function reportBlockers(blockers: BendReport['blockers'], asked: { k: number; elliptic: boolean; plane: PlaneId | null; surface?: PlaceKind | null; solid?: PolyhedronKind; paper?: { kind: PaperKind; ratio?: number }; time?: number; globe?: boolean }): boolean {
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
    status = asked.globe ? 'What is built in space has no place on the globe' : asked.plane || asked.time !== undefined ? 'Something here has no meaning on that plane' : 'Something here has no meaning at that curvature';
    return true;
  }

  /** Takes the flat plane to another metric or other sides, deleting what stands in the way when `remove`. */
  function switchPlane(target: Exclude<PlaneId, 'polyhedral' | 'origami'>, remove = false): void {
    if (!engine || !bendable) return;
    settleBend();
    settleModel();
    settleGrowing();
    planeOpen = null;
    const before = family, objects = snapshot.objects, shown = positions;
    anchorId = null;
    draggingId = null;
    resetPicks();
    crossfade();
    try {
      const { blockers } = engine.switch_plane(target, remove);
      refresh();
      leaveSpaceless();
      clearBlocked();
      animatePresence(objects, shown);
      if (!reportBlockers(blockers, { k: 0, elliptic, plane: target }) && family !== before) status = traits.welcome;
      if (!toolAvailable(family, tool, place)) setTool('select');
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  // --- Black holes and curved surfaces ---
  /** The plane on its way to another shape: how to show it any part of the way there, from 0 to 1. */
  let growing: { frame: number; to: (part: number) => void } | null = null;
  /** Bends the plane smoothly; what is set belongs to the undo step that is open. */
  function growTo(to: (part: number) => void, ms: number): void {
    if (growing) cancelAnimationFrame(growing.frame);
    const started = performance.now();
    const step = (now: number): void => {
      growing = null;
      if (!engine || !(riemann || inversive || traits.net)) return;
      const t = Math.max(0, Math.min(1, (now - started) / ms));
      try { to(t * t * (3 - 2 * t)); } catch { return; } // what grew was deleted meanwhile
      refresh(t < 1);
      if (t < 1) growing = { frame: requestAnimationFrame(step), to };
    };
    growing = { frame: requestAnimationFrame(step), to };
  }
  /** Whatever is done next finds the plane as it is going to be. */
  function settleGrowing(): void {
    if (!growing) return;
    cancelAnimationFrame(growing.frame);
    const { to } = growing;
    growing = null;
    try { to(1); refresh(); } catch { /* It was deleted meanwhile. */ }
  }
  /** Gives holes a mass smoothly from the ones they have. */
  function growMasses(goals: Map<number, number>, ms = 900): void {
    const from = new Map(snapshot.objects.flatMap((o) => (o.kind.type === 'hole' ? [[o.id, o.kind.data.mass] as const] : [])));
    growTo((part) => { for (const [id, goal] of goals) engine!.set_masses([id], (from.get(id) ?? 0) + (goal - (from.get(id) ?? 0)) * part); }, ms);
  }
  function growSurface(goal: number, ms = 900): void {
    const from = snapshot.geometry?.surface?.size ?? goal;
    growTo((part) => sizeSurface(from + (goal - from) * part), ms);
  }
  /** Gives the surface another size. The rectangle of a ring grows taller, and stays in view if it was. */
  function sizeSurface(size: number): void {
    const framed = mode === '2d' && !!traits.glued && (viewTarget ?? view).zoom <= frameOf(model).zoom * 1.02;
    engine!.set_surface_size(size);
    if (framed) glideToFrame();
  }
  /** Gives the potter's wheel one of the outlines to begin with: it is rolled out flat, and turned up again as the other one. */
  function turnOutline(name: string): void {
    if (!engine) return;
    settleGrowing();
    if (engine.outline_name() === name) return;
    engine.begin_action();
    const { size } = snapshot.geometry!.surface!, down = .4 * size;
    let turned = false;
    growTo((part) => {
      if (part >= down && !turned) { turned = true; engine!.set_surface_size(0); engine!.set_outline(name); }
      sizeSurface(part < down ? size * (1 - part / down) : (part - down) / (1 - down));
    }, 1300);
    status = `A ${name}: ${{ cone: 'flat like paper but for its round tip', bowl: 'curved like a ball all over, and less and less farther out', bell: 'curved like a ball at the top and like a saddle at its rim', vase: 'a belly where lines come together, and a neck where they drift apart', horn: 'nearly all of it is curved like a saddle' }[name]}`;
  }
  /** What the surface is just now, for what is kept of its picture. */
  const surfaceKey = () => { const s = snapshot.geometry?.surface; return s ? `${s.size}|${s.outline?.map((p) => `${p.x} ${p.y}`)}` : ''; };
  /** How far the wormhole of the 3D view is twisted open. */
  let twist = 0;
  function setTwist(next: number): void {
    twist = next;
    engine?.set_twist(next);
    space3d?.sync(false);
  }
  const growHole = (id: number) => growMasses(new Map([[id, place === 'strings' ? NEW_PART : NEW_MASS]]));

  /** Takes the flat plane among black holes. Without one it is still flat, so one is put in the middle of the view and grows. */
  function enterRiemann(remove = false): void {
    switchPlane('riemannian', remove);
    firstHole();
  }
  function firstHole(): void {
    if (!engine || !riemann || snapshot.objects.some((o) => o.kind.type === 'hole')) return;
    const id = engine.place_hole(undefined, -view.x / (WORLD_SCALE * view.zoom), view.y / (WORLD_SCALE * view.zoom));
    refresh();
    growHole(id);
  }

  // --- Inversive geometry ---
  /** Adds infinity to the plane, with something to see at once: a flow across the middle of the view. */
  function enterInversive(remove = false): void {
    switchPlane('inversive', remove);
    if (!engine || !inversive || snapshot.objects.some((o) => o.kind.type === 'flow')) return;
    const scale = WORLD_SCALE * view.zoom, x = -view.x / scale, y = view.y / scale;
    const reach = Math.round(Math.min(5, .3 * canvas.clientWidth / scale));
    engine.place_flow(x - reach, y, x + reach, y);
    refresh();
  }
  /** Shows the picture as the document has it again, from wherever the flow and the ball have carried it. */
  function settleMotion(ms = 900): void {
    growTo((part) => engine!.settle_motion(part), ms);
  }
  let motionCache: { key: string; grid: Float64Array } | null = null;
  /** The grid of the plane, moved as the picture is. */
  function inversiveGridNow(): Float64Array {
    const scale = WORLD_SCALE * view.zoom, shown = visibleWorld();
    const poles = snapshot.objects.flatMap((o) => (o.kind.type === 'flow' ? [positions.get(o.kind.data.from), positions.get(o.kind.data.to)] : []));
    const key = JSON.stringify([shown, snapshot.geometry?.motion, poles]);
    if (motionCache?.key !== key) motionCache = { key, grid: engine!.inversive_grid(shown, gridStep(scale).step, scale) };
    return motionCache.grid;
  }
  /** The points at infinity as they are marked on the edge of the picture, with where they are if that is somewhere. */
  let rim = new Map<number, Vec2 | undefined>();
  let rimOf: { positions: PointPositions; key: string } | null = null;
  function markInfinity(): void {
    const scale = WORLD_SCALE * view.zoom;
    const [x0, y0, x1, y1] = visibleWorld();
    // Clear of the tools above and of the panel below or beside.
    const top = 128, bottom = bendReach + (bendReach ? 44 : 64), side = 34;
    const key = [x0, y0, x1, y1, bottom, bendSide, inversive, mode].join();
    if (rimOf?.positions === positions && rimOf.key === key) return;
    if (rimOf?.positions === positions) for (const [id, was] of rim) if (was) positions.set(id, was); else positions.delete(id);
    rim = new Map();
    rimOf = { positions, key };
    if (!engine || !inversive || mode === '3d') return;
    for (const [id, [x, y]] of readRim(engine.rim_points([x0 + side / scale, y0 + bottom / scale, x1 - (side + bendSide) / scale, y1 - top / scale]))) {
      rim.set(id, positions.get(id));
      positions.set(id, { x, y });
    }
  }
  const readRim = (flat: Float64Array): [number, [number, number]][] => Array.from({ length: flat.length / 3 }, (_, i) => [flat[3 * i], [flat[3 * i + 1], flat[3 * i + 2]]]);
  /** There is one point at infinity: the tool puts it on the picture, or chooses it when it is there. */
  function addInfinity(): void {
    if (!engine) return;
    try {
      const there = snapshot.objects.find((o) => o.kind.type === 'infinity');
      const id = there?.id ?? addInversive(engine, { type: 'infinity' });
      if (there?.hidden) setVisible([id], true);
      refresh();
      setTool('select');
      selectedId = id;
      status = 'The point at infinity, marked at the edge of the picture · choose it wherever a tool asks for a point';
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  const addOwn = (e: PnmEngine, what: BuiltKind, of: number[], numbers: number[] = []): number => e.add_built(JSON.stringify([{ type: 'built', data: { what, of, numbers } }]))[0];
  /** What has a direction of its own, and not that of something it touches. */
  const canTurn = (object: GeometryObject): boolean => ['line', 'circle'].includes(likeKind(object));
  /** Turns a circle or line round. What depends on it fades out where it was while it comes where it is now. */
  function turnRound(e: PnmEngine, id: number): number {
    e.turn_round(id);
    const all = withDescendants([id]), t0 = performance.now();
    captureGhost(all);
    for (const object of snapshot.objects) if (object.id !== id && !object.hidden && all.includes(object.id)) fades.set(object.id, { t0, show: true });
    return id;
  }
  /** The car that stands on a point, or a new one there that looks to the right. */
  function asCar(e: PnmEngine, point: number): number {
    const there = snapshot.objects.find((o) => isCar(o) && o.kind.data.of[0] === point);
    if (there) return there.id;
    const id = addOwn(e, 'car', [point], [0]);
    createdByTool.push(id);
    return id;
  }
  const isCar = (o: GeometryObject | undefined): o is BuiltObject => o?.kind.type === 'built' && o.kind.data.what === 'car';
  /** A car goes with the point that only it stands on. */
  function wholeCar(id: number): number {
    const car = snapshot.objects.find((o) => o.id === id), at = isCar(car) ? car.kind.data.of[0] : id;
    return snapshot.objects.some((o) => o.id === at && o.kind.type === 'point') ? at : id;
  }
  /** Whether an event is on the horizon of a black hole or inside. */
  const distanceInside = (e: PnmEngine, at: Vec2): boolean => e.ask_plane('left', new Float64Array([at.x, at.y]))[2] === 1;
  /** What is said of a body that falls through an event: how much time it still has. */
  function fallsFor(event: number): string {
    const at = positions.get(event), [, time, inside] = at ? engine!.ask_plane('left', new Float64Array([at.x, at.y])) : [];
    if (!Number.isFinite(time)) return 'Without a hole it stays where it is';
    return `It was at rest far away · from here it reaches the middle in ${measureNumber(time)} of its own time${inside ? '' : `, and from the horizon in 4M/3 = ${measureNumber(4 * hole!.mass / 3)}`}`;
  }
  function withMeasure(e: PnmEngine, quantity: Quantity, id: number): number {
    createdByTool.push(e.add_measure(quantity, [id]));
    return id;
  }
  /** Adds a curve of the tropical plane by the numbers of its terms. */
  function addTropical(numbers: number[]): void {
    if (!engine) return;
    try {
      const [id] = engine.add_built(JSON.stringify([{ type: 'built', data: { what: 'tropical_curve', of: [], numbers } }]));
      refresh();
      setTool('select');
      selectedId = id;
      status = numbers.length === 6 ? 'A conic: two lines meet it twice each' : 'A cubic with a region in its middle: a tropical elliptic curve';
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  /** Takes the plane to a curved surface, which grows from the flat plane where it can, to the cosmic strings, or back to the black holes. */
  function enterSurface(next: PlaceKind | null, remove = false): void {
    if (!engine || !bendable || (riemann && next === place)) return;
    settleBend();
    settleModel();
    settleGrowing();
    const objects = snapshot.objects, shown = positions;
    anchorId = null;
    draggingId = null;
    resetPicks();
    // There is no picture of black holes or strings in space.
    const surface = next && next !== 'strings' ? surfaceNamed(next) : null;
    if (!surface && mode === '3d') setMode('2d');
    crossfade();
    try {
      const { blockers } = engine.enter_surface(next ?? 'holes', surface ? surface.min && surface.start : 0, remove);
      refresh();
      clearBlocked();
      animatePresence(objects, shown);
      if (reportBlockers(blockers, { k: 0, elliptic, plane: 'riemannian', surface: next })) return;
      if (!toolAvailable(family, tool, place)) setTool('select');
      if (surface && surface.min === 0) growSurface(surface.start, 1100);
      if (!surface) firstHole();
      if (mode === '3d') space3d?.fit();
      status = mode === '3d' ? traits.inSpace : traits.welcome;
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Takes the plane to the surface of a solid, laid flat as its net. */
  function enterSolid(kind: PolyhedronKind, remove = false): void {
    if (!engine || !bendable || snapshot.geometry?.polyhedron?.kind === kind) return;
    settleBend();
    settleModel();
    settleGrowing();
    const objects = snapshot.objects, shown = positions, there = !!traits.net;
    anchorId = null;
    draggingId = null;
    resetPicks();
    crossfade();
    try {
      const { blockers } = engine.enter_polyhedron(kind, [], remove);
      refresh();
      if (!there) foldUp();
      leaveSpaceless();
      clearBlocked();
      animatePresence(objects, shown);
      if (reportBlockers(blockers, { k: 0, elliptic, plane: 'polyhedral', solid: kind })) return;
      if (!toolAvailable(family, tool, place)) setTool('select');
      if (mode === '3d') space3d?.fit(); else if (there) glideToFrame();
      status = there ? SOLIDS.find((s) => s.kind === kind)!.says : mode === '3d' ? traits.inSpace : traits.welcome;
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Puts a sheet of paper under the figure, or another one. */
  function enterPaper(kind: PaperKind, ratio?: number, remove = false): void {
    if (!engine || !bendable) return;
    settleBend();
    settleModel();
    settleGrowing();
    const objects = snapshot.objects, shown = positions, there = !!traits.paper;
    draggingId = null;
    resetPicks();
    foldTool?.reset();
    crossfade();
    try {
      const { blockers } = engine.enter_paper(kind, ratio, remove);
      refresh();
      leaveSpaceless();
      clearBlocked();
      animatePresence(objects, shown);
      if (reportBlockers(blockers, { k: 0, elliptic, plane: 'origami', paper: { kind, ratio } })) return;
      if (!there) setTool('fold');
      if (mode === '3d') space3d?.fit(); else glideToFrame();
      status = there ? PAPERS.find((p) => p.kind === kind && (!p.ratio || p.ratio === ratio))?.says.replaceAll('$', '').replaceAll('\\sqrt2', '√2') ?? '' : mode === '3d' ? traits.inSpace : traits.welcome;
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }
  function setPaperTo(paper: PaperConfig): void {
    foldTool?.reset();
    engine!.set_paper(paper);
    refresh(true);
  }

  // --- Folding ---
  let foldTool: FoldTool | undefined;
  /** The tools of the seven axioms: O1 draws a crease, the others bring things together. */
  const isFold = (id: string): boolean => id.startsWith('fold'), nthOf = (id: string): number => (isFold(id) ? Number(id.slice(5)) || 1 : 0);
  /** Whether a curve stands behind the fold that is being made or the crease that is chosen. */
  let explains = false;
  /** The folds to choose from, in the 3D view. */
  let foldLines: SpaceItem[] = [];
  let markTool: MarkTool | undefined;
  let markLines: SpaceItem[] = [];
  let cutTool: CutTool | undefined;
  let cutLines: SpaceItem[] = [];
  /** The outline of the cell that the selected object repeats, how much of it is seen, and the same in space. */
  let cellRing: Vec2[] = [], cellP = 0, cellLines: SpaceItem[] = [];
  function stepCell(dt: number): boolean {
    const chosen = paperShare === 0 && !stack && snapshot.objects.find((o) => o.id === selectedId && o.kind.type === 'repeat'), was = cellP;
    if (chosen) { const ring = engine!.repeated_cell(chosen.id); if (ring.length) cellRing = pairs(ring, 0, ring.length); }
    cellP = chosen ? Math.min(1, cellP + dt / 200) : Math.max(0, cellP - dt / 160);
    if (mode === '3d' && cellP > 0) cellLines = [{ color: `rgb(${accent()})`, opacity: cellP, size: 1.6, dashed: true, dashes: [.02, .12], kind: { type: 'polyline', data: { runs: [[...cellRing, cellRing[0]].map((p) => ({ ...p, z: .012 }))] } } }];
    else if (cellLines.length) cellLines = [];
    return cellP !== was;
  }
  function drawCell(context: CanvasRenderingContext2D): void {
    if (cellP <= 0) return;
    context.save();
    context.globalAlpha = cellP;
    context.strokeStyle = `rgb(${accent()})`;
    context.lineWidth = 1.8;
    context.lineCap = 'round';
    context.setLineDash([.1, 5]);
    context.beginPath();
    for (const p of cellRing) { const at = screenAt(p); context.lineTo(at.x, at.y); }
    context.closePath();
    context.stroke();
    context.restore();
  }
  /** Whether anything has been cut off: then the engine lays the paper out also while it is open. */
  $: isCut = !!traits.paper && snapshot.objects.some((o) => o.kind.type === 'cut' && !o.hidden);
  let cuts = '[]';
  /** Whether anything on the paper is folded for good, what comes of it (`pattern_state`), and what is said of the corners that are checked. */
  $: marked = !!traits.paper && snapshot.objects.some((o) => o.folds?.length);
  let pattern: { flat: boolean; /** Some creases stop short of half a turn. */ short: boolean; stiff: Vec2[]; loose: number } | null = null;
  let corners: CornerCheck[] = [];
  const marks = new Marks();
  function readCreases(): void {
    const paper = snapshot.geometry?.family === 'origami', state = paper && snapshot.objects.some((o) => o.folds?.length) ? engine!.pattern_state() : [];
    const was = kept, cutNow = JSON.stringify(snapshot.objects.flatMap((o) => (o.kind.type === 'cut' ? [o.hidden, o.kind.data] : [])));
    if (cutNow !== cuts && !cutTool?.falling()) crossfade();
    cuts = cutNow;
    kept = state.length && snapshot.objects.some((o) => o.kind.type === 'fold' && o.kind.data.folded?.keep) ? JSON.parse(engine!.kept_paper()) : null;
    if (was && paperShare === 1 && !foldTool?.folding()) reopen(was);
    pattern = state.length ? { flat: state[0] > 0, short: state[0] === 2, stiff: pairs(state, 2, 2 + 2 * state[1]), loose: (state.length - 2) / 2 - state[1] } : null;
    corners = paper && snapshot.objects.some((o) => o.kind.type === 'measure' && o.kind.data.quantity === 'corner') ? JSON.parse(engine!.corner_checks()) : [];
    clearTimeout(preparing);
    if (pattern && !kept) preparing = setTimeout(prepareFold, 250);
  }
  /** The paper that is kept folded, if nothing else on it is; the Fold tool goes on from it while it lies folded. */
  let kept: KeptPaper | null = null;
  $: stack = kept && paperShare === 1 ? kept : null;
  $: stackPlaces = stack && new Map(Array.from({ length: stack.points.length / 3 }, (_, i) => [stack!.points[3 * i], { x: stack!.points[3 * i + 1], y: stack!.points[3 * i + 2] }]));
  /** Folded paper opens along the fold that is gone, or shows at once what else has become of it. */
  function reopen(was: KeptPaper): void {
    const now = kept?.folds ?? [], left = was.folds.slice(0, -1), last = was.folds[left.length];
    // One more fold than before leaves the others as they are.
    if (now.slice(0, was.folds.length).join() === was.folds.join()) return;
    if (snapshot.objects.some((o) => o.id === last)) { crossfade(); putShare(0); return; }
    if (left.length && left.join() !== now.join()) { crossfade(); if (!kept) putShare(0); return; }
    if (!left.length) putShare(0);
    foldTool?.carry(was, false);
  }
  /** Whether the Fold tool takes the paper as it lies. */
  const asItLies = (): boolean => !!stack || !!foldTool?.staying();
  /** The place of the sheet that is seen at one of the folded paper, or close by; `null` beside it. */
  function sheetAt(at: Vec2, px = 7): Vec2 | null {
    const far = px / (mode === '3d' ? WORLD_SCALE : placingScale());
    for (let i = 0; i < 9; i++) {
      const turn = i * Math.PI / 4, [x, y] = engine!.paper_beneath(at.x + (i ? far * Math.cos(turn) : 0), at.y + (i ? far * Math.sin(turn) : 0));
      if (x !== undefined) return { x, y };
    }
    return null;
  }
  /** The folding is worked out a step at a time once the creases are left alone, so that the slider finds it ready. */
  let preparing: ReturnType<typeof setTimeout> | undefined;
  function prepareFold(): void {
    if (engine?.prepare_fold()) preparing = setTimeout(prepareFold, 24);
  }
  const pairs = (list: ArrayLike<number>, from: number, to: number): Vec2[] => Array.from({ length: (to - from) / 2 }, (_, i) => ({ x: list[from + 2 * i], y: list[from + 2 * i + 1] }));
  const cornerOf = (point: number) => snapshot.objects.find((o) => o.kind.type === 'measure' && o.kind.data.quantity === 'corner' && o.kind.data.targets[0] === point);
  const verdictOn = (point: number): string => { const id = cornerOf(point)?.id, check = corners.find((c) => c.id === id); return check ? VERDICTS[check.verdict] : 'Nothing to check here'; };
  /** Adds, turns or marks creases so that the paper folds flat round a point. */
  function flattenCorner(point: number): void {
    try {
      const [added, turned, changed] = engine!.flatten_corner(point);
      refresh();
      if (added) startReveal(added);
      status = added ? 'A crease was added: it stays the right one while the others move' : turned ? `Crease #${turned} was turned: it stays the right one while the others move` : `${changed === 1 ? 'One crease is' : `${changed} creases are`} folded the other way now`;
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  /** How far everything that is marked is folded, and where it is on its way to. */
  let paperShare = 0, paperGoal: { to: number; ms: number } | null = null;
  function foldPaper(to: number, ms = 80): void {
    // Another crease was chosen meanwhile: from now on the slider folds that one.
    if (to && paperShare && chosenCrease && chosenCrease !== lone) { crossfade(); putShare(0); lone = chosenCrease; }
    paperGoal = { to, ms };
    if (foldTool?.folding()) {
      // It goes on from where the tool has brought the paper.
      const at = foldTool.share();
      foldTool.reset();
      if (lone) putShare(at);
    }
    kick();
  }
  /** The slider folds the crease that is chosen. Without one it folds everything that is marked, or the last crease while nothing is.
   * It goes on with the same until the paper is open again or another crease is chosen. */
  let lone: GeometryObject | null = null, loneAt: PointPositions | null = null;
  $: loners = traits.paper && !kept ? snapshot.objects.filter((o) => o.kind.type === 'fold' && !o.hidden) : [];
  $: chosenCrease = presenting ? null : loners.find((o) => o.id === selectedId) ?? null;
  $: lone = paperShare > 0 && marked && !lone ? null : (paperShare > 0 && loners.find((o) => o.id === lone?.id)) || (chosenCrease ?? (marked ? null : loners[loners.length - 1] ?? null));
  const isMountain = ({ folds }: GeometryObject): boolean => !!folds?.length && folds.every(({ way }) => way === 'mountain');
  /** How much of half a turn one crease is folded by in the end. */
  const turnOf = (crease: GeometryObject): number => (creaseAngle(crease) ?? 180) / 180;
  function putShare(share: number): void {
    const was = loneAt;
    paperShare = share;
    loneAt = lone && share ? positions : null;
    // What is marked as a mountain goes beneath the rest.
    if (loneAt) engine!.set_folding(engine!.crease(lone!.id), foldTool!.sideFor(lone!.id), share * turnOf(lone!), isMountain(lone!) ? 1 : 0, 0, 0);
    else if (was || !marked) engine!.set_folding([], [], 0, 0, 0, 0);
    engine!.set_folded(loneAt ? 0 : share);
  }
  $: if (ready && paperShare > 0 && !marked && !lone) { paperGoal = null; putShare(0); }
  /** The paper as a presentation folds it: along one crease, or along all that are marked. */
  function presentFold(share: number, along: number | null): void {
    const was = paperShare, next = along === null ? (marked ? null : lone) : loners.find((o) => o.id === along) ?? null;
    // Played, it moves little by little; what is gone to at once fades over.
    if (Math.abs(share - was) > .3 || (next !== lone && was > .05)) crossfade();
    paperGoal = null;
    if (foldTool?.folding()) foldTool.reset();
    if (next !== lone) { if (was) putShare(0); lone = next; }
    putShare(share);
    if (mode === '3d' && paperShare !== was) space3d?.sync(false, true, true);
  }
  /** The sheet is opened out before anything is drawn on it; whether it was folded. */
  function openSheet(): boolean {
    if (!paperShare) return false;
    foldPaper(0, 150);
    status = 'The sheet is opened out to draw on it';
    return true;
  }

  /** Whether the creases are shown on the flat sheet and on folded paper, where they lie over each other, and how much of them is by now. */
  let creasesShown = { flat: true, folded: false }, creaseP = 1, folded = false, foldCount = 0;
  $: { if (folds.size > foldCount) creasesShown.flat = true; foldCount = folds.size; } // a new one is always seen
  function toggleCreases(): void {
    const at = folded ? 'folded' : 'flat';
    creasesShown[at] = !creasesShown[at];
    status = creasesShown[at] ? 'The creases are shown' : 'The creases are hidden: the paper alone';
    kick();
  }
  /** Whether a fold is shown with its arrows: its crease, and from each thing that it brings somewhere the way to there. Then the
   * crease whose arrows are there and how much of them, and how they were drawn last. */
  let showArrows = false, arrowOf: GeometryObject | null = null, arrowP = 0, arrowRuns: Float64Array = new Float64Array();
  function toggleArrows(): void {
    showArrows = !showArrows;
    if (!embedded) try { window.localStorage.setItem('pnm-fold-arrows', String(showArrows)); } catch { /* Storage may be unavailable. */ }
    status = showArrows ? 'Arrows · which way the paper goes, here and in the pictures you export' : 'The paper without arrows';
    kick();
  }
  /** Moves the arrows on: those of one crease are gone before those of another come, and all when the paper is about to land. */
  function stepArrows(dt: number): boolean {
    const on = showArrows && lone && paperShare < .9 && !foldTool?.folding() && (!presenting || paperShare > 0) ? lone : null, was = arrowP;
    if (arrowOf && arrowOf.id !== on?.id) { if (!(arrowP = Math.max(0, arrowP - dt / 180))) arrowOf = null; }
    else if ((arrowOf = on)) arrowP = Math.min(1, arrowP + dt / 420);
    // Those of a crease that is gone fade where they were.
    if (!arrowOf || snapshot.objects.some((o) => o.id === arrowOf!.id)) engine!.set_fold_arrows(arrowOf?.id, arrowOf ? foldTool!.sideFor(arrowOf.id) : [], arrowOf ? paperShare * turnOf(arrowOf) : 0, !!arrowOf && isMountain(arrowOf), eased(arrowP));
    return arrowP !== was;
  }
  function drawArrows(context: CanvasRenderingContext2D): void {
    if (!arrowOf) return;
    if (snapshot.objects.some((o) => o.id === arrowOf!.id)) arrowRuns = engine!.fold_arrows(1 / (WORLD_SCALE * view.zoom));
    const light = Math.min(1, 3 * eased(arrowP));
    for (let i = 0; i < arrowRuns.length;) {
      const [n, x, y] = arrowRuns.subarray(i, i + 3), run = pairs(arrowRuns, i + 3, i += 3 + 2 * n).map(screenAt);
      if (n) paintArrow(context, run, arrowColor(), isManim(), light, isMountain(arrowOf));
      if (!Number.isNaN(x)) paintPlace(context, screenAt({ x, y }), arrowColor(), isManim(), light);
    }
  }
  /** Whether the faces between the creases are painted in two colours, and how far they are by now. */
  let twoColours = false, twoP = 0;
  let tints: { of: PointPositions; objects: GeometryObject[]; rings: Float64Array[] } | null = null;
  function toggleTwo(): void {
    twoColours = !twoColours;
    if (!embedded) try { window.localStorage.setItem('pnm-two-colours', String(twoColours)); } catch { /* Storage may be unavailable. */ }
    status = twoColours ? 'Two colours · no two faces along a crease are alike when the paper can be folded flat: the second colour is the back of the paper' : 'The front of the paper alone';
    kick();
  }
  /** The faces of the flat sheet in the second colour. */
  function tintsNow(): Float64Array[] {
    if (tints?.of !== positions || tints.objects !== snapshot.objects) {
      const list = engine!.two_colours(), rings: Float64Array[] = [];
      for (let i = 0; i < list.length;) { const [second, n] = [list[i], list[i + 1]]; if (second) rings.push(list.slice(i + 2, i + 2 + n)); i += 2 + n; }
      tints = { of: positions, objects: snapshot.objects, rings };
    }
    return tints.rings;
  }
  /** How much of an object is seen on the sheet in space, and what a presentation showed of them when it was last drawn. */
  const shareOf = (id: number): number => (timelineAlpha?.get(id) ?? 1) * (timelineDraw?.get(id) ?? 1) * (folds.has(id) ? Math.max(eased(creaseP), arrowOf?.id === id ? eased(arrowP) : 0) : 1);
  let seenAt: Map<number, number> | null = null;
  /** Moves the paper and its colours on; whether they are still on their way. */
  function stepPaper(dt: number): boolean {
    if (!traits.paper) return false;
    const was = [paperShare, twoP, creaseP];
    if (loneAt && loneAt !== positions) putShare(paperShare); // the crease has moved
    if (paperGoal) {
      const at = paperShare + (paperGoal.to - paperShare) * (1 - Math.exp(-Math.min(48, dt) / paperGoal.ms)), done = Math.abs(paperGoal.to - at) < .002;
      putShare(done ? paperGoal.to : at);
      if (done) paperGoal = null;
    }
    // While one crease is tried the sheet has the colour of its two sides alone.
    const goal = twoColours && marked && !loneAt && (!foldTool?.folding() || foldTool.layered() !== null) ? 1 : 0;
    if (twoP !== goal) twoP = goal > twoP ? Math.min(1, twoP + dt / 260) : Math.max(0, twoP - dt / 160);
    engine!.set_faces(twoP > 0);
    // The creases are back by the time the paper has come to lie flat, and can be chosen.
    folded = paperShare > (paperGoal?.to === 0 ? .05 : 0) || (foldTool?.layered() ?? null) !== null;
    const shown = creasesShown[folded ? 'folded' : 'flat'] ? 1 : 0;
    if (creaseP !== shown) creaseP = shown > creaseP ? Math.min(1, creaseP + dt / 240) : Math.max(0, creaseP - dt / 240);
    const arrowing = stepArrows(dt), moved = was[0] !== paperShare || was[1] !== twoP || was[2] !== creaseP || arrowing;
    if ((moved || seenAt !== timelineAlpha) && mode === '3d') space3d?.sync(false, true, true);
    seenAt = timelineAlpha;
    const cutting = !!cutTool?.step(dt), framing = stepCell(dt);
    return moved || cutting || framing || !!markTool?.step(dt) || marks.moving(performance.now());
  }
  /** What of the figure lies at a place of the paper as it is opened out, whichever view shows it. */
  function probePaper(at: Vec2, finger: boolean, lines = false): { point: number | null; curve: number | null } {
    const flat = mode === '2d', [wide, high] = flat ? [canvas.clientWidth, canvas.clientHeight] : [2000, 2000], seen = flat ? view : { x: 0, y: 0, zoom: 1 };
    const scale = WORLD_SCALE * seen.zoom;
    let x = wide / 2 + seen.x + at.x * scale, y = high / 2 + seen.y - at.y * scale;
    const point = lines ? null : hitTestPoint(snapshot, stackPlaces ?? positions, x, y, wide, high, finger ? 22 : 12, seen);
    if (stack && point === null) {
      const on = sheetAt(at);
      if (!on) return { point, curve: null };
      x = wide / 2 + seen.x + on.x * scale;
      y = high / 2 + seen.y - on.y * scale;
    }
    // The last frame may have shown it folded; the next one says again what it draws.
    setHyperbolicCurves(null);
    setCircleGeometries(circles);
    setArcGeometries(arcs);
    setConicGeometries(conics);
    return { point, curve: point === null ? hitTestCurve(snapshot, positions, straights, x, y, wide, high, finger ? 16 : 9, seen) : null };
  }
  function lineEnds(id: number): number[] {
    const line = straights.get(id);
    return line ? [line.min, line.max].flatMap((t) => [line.origin.x + line.direction.x * t, line.origin.y + line.direction.y * t]) : [];
  }
  function markedNow(): void {
    refresh();
    if (mode === '3d') space3d?.sync();
  }
  /** Where the points are seen: on folded paper that is not where they are on the sheet. */
  const seenPlaces = (): PointPositions => (stack || paperShare > 0 ? readFolded(engine!.folded_view(unseen())).points : positions);
  /** The creases that folded paper hides, but for those that are pointed at or chosen, and the one that has its arrows. */
  function unseen(): Uint32Array {
    if (creaseP > 0) return new Uint32Array();
    const lit = new Set([selectedId, hoverId, arrowOf?.id, ...marqueeIds, ...timelineHighlight]);
    return new Uint32Array(snapshot.objects.flatMap((o) => (isCrease(o) && !lit.has(o.id) ? o.id : [])));
  }
  function putPoint(at: Vec2): number {
    const [sx, sy] = snapWorld(at.x, at.y, null), on = stack && (sheetAt({ x: sx, y: sy }) ?? sheetAt(at)), [x, y] = on ? [on.x, on.y] : [sx, sy], id = engine!.add_point(x, y);
    refresh();
    pulseAt(seenPlaces().get(id));
    return id;
  }
  function foldsMade(ids: number[]): void {
    refresh();
    ids.forEach(startReveal);
    selectedId = null;
    if (mode === '3d') space3d?.sync();
  }
  /** The same for the tool that folds lines for good. */
  function markInSpace(phase: 'down' | 'move' | 'hover' | 'up' | 'click', at: Vec2 | null): boolean {
    if (phase === 'down') return !!at && (openSheet() || markTool!.down(at, coarse));
    if (phase === 'up') markTool!.up();
    else if (phase === 'hover') markTool!.hover(at);
    return true;
  }
  function cutMade(id: number): void {
    refresh();
    startReveal(id);
    selectedId = null;
    if (mode === '3d') space3d?.sync();
  }
  function turnCut(id: number): void {
    engine!.turn_cut(id);
    refresh();
    if (mode === '3d') space3d?.sync();
  }
  function repeatCell(id: number, columns: number, rows: number): void {
    engine!.set_repeat(id, columns, rows);
    markedNow();
  }
  /** The same for the tool that cuts. Paper is also cut from beside it. */
  function cutInSpace(phase: 'down' | 'move' | 'hover' | 'up' | 'click', hit: GlobeHit): boolean {
    const [x, y] = phase === 'up' ? [] : engine!.kept_under(space3d!.rayAt(hit.x, hit.y), true), at = x === undefined ? null : { x, y };
    if (phase === 'down') { if (!at) return false; if (stack || !openSheet()) cutTool!.down(at, coarse); }
    else if (phase === 'move' && at) cutTool!.move(at, coarse);
    else if (phase === 'up') cutTool!.up();
    return true;
  }
  const overPaper = (context: CanvasRenderingContext2D): boolean => { foldTool?.drawOver(context, (at) => space3d!.placeOf(at)); return false; };
  /** The pointer on the sheet in space. */
  function foldInSpace(phase: 'down' | 'move' | 'hover' | 'up' | 'click', hit: GlobeHit): boolean {
    let at = hit.world;
    // A crease is also drawn from just beside the paper, and its side is meant where it was before it was lifted.
    if (phase !== 'up' && (stack || (!at && foldTool!.draws()))) { const [x, y] = engine!.kept_under(space3d!.rayAt(hit.x, hit.y), !stack || phase === 'move'); at = x === undefined ? null : { x, y }; }
    if (phase === 'down') return !!at && ((!asItLies() && openSheet()) || foldTool!.down(at, coarse));
    if (phase === 'up') foldTool!.up();
    else if (phase === 'move' && at) foldTool!.move(at, coarse);
    else if (phase === 'hover') foldTool!.hover(at);
    return true;
  }
  const coarse = window.matchMedia('(pointer: coarse)').matches;

  /** How far the solid of the 3D view is folded: 0 its net, 1 closed. */
  let fold = 1;
  function showFold(next: number): void {
    fold = next;
    if (!passing) engine?.set_fold(next); // on the way into space it takes part in that
  }
  /** In space the net folds itself up to the solid. */
  function foldUp(): void {
    if (mode !== '3d' || !traits.net) return;
    showFold(0);
    growTo(showFold, 1400);
  }
  /** Folds the solid by hand; from the flat view this leads into space. */
  function setFold(next: number): void {
    if (mode === '2d') setMode('3d');
    if (growing) { cancelAnimationFrame(growing.frame); growing = null; }
    showFold(next);
    space3d?.sync(false);
  }
  function setBox(size: [number, number, number]): void {
    engine!.set_box_size(...size);
    refresh(true);
  }
  let netCache: { net: PolyhedronNet; twins: Map<number, Vec2[]> } | null = null;
  function readNet(): typeof netCache {
    const net = engine!.polyhedron_net(), found = engine!.polyhedron_twins(), twins = new Map<number, Vec2[]>();
    for (let i = 0; i < found.length; i += 3) twins.set(found[i], [...(twins.get(found[i]) ?? []), { x: found[i + 1], y: found[i + 2] }]);
    return net ? { net, twins } : null;
  }
  /** The pair of cut edges of the net that the pointer is at. */
  let cutAt: number | null = null;

  /** Whether the plane is coloured by its curvature, and how far the colours have come. */
  let tinted = true;
  let tintP = 0;
  let tintCache: { key: string; tint: Tint } | null = null;
  function tintNow(): Tint {
    // One value for every few pixels: it changes slowly, and the picture of it is stretched smoothly.
    const columns = Math.ceil(canvas.clientWidth / 9), rows = Math.ceil(canvas.clientHeight / 9);
    const scale = WORLD_SCALE * view.zoom, size = snapshot.geometry?.surface?.size ?? 0;
    const x = (canvas.clientWidth / 2 + view.x) / scale, y = (canvas.clientHeight / 2 + view.y) / scale;
    const key = `${place}|${surfaceKey()}|${holes.map((h) => `${h.x} ${h.y} ${h.mass}`)}|${x}|${y}|${scale}|${columns}|${rows}`;
    if (tintCache?.key !== key) tintCache = { key, tint: { values: engine!.riemann_tint([-x, y - canvas.clientHeight / scale, canvas.clientWidth / scale - x, y], columns, rows), columns, rows, strength: 1 } };
    // A surface that has only begun to bend has only begun to have colours.
    return { ...tintCache.tint, strength: tintP * (surfaceKind === 'saddle' ? Math.min(1, size / .15) : surfaceKind === 'wheel' ? Math.min(1, size / .4) : 1) };
  }

  let holes: HoleShape[] = [];
  /** The holes as the sky behind the plane sees them; the 3D view and the other planes have none. */
  function lenses(): Lens[] {
    if (!riemann || place === 'strings' || !canvas || mode === '3d') return [];
    const scale = WORLD_SCALE * view.zoom;
    return holes.map((h) => ({ x: canvas.clientWidth / 2 + view.x + h.x * scale, y: canvas.clientHeight / 2 + view.y - h.y * scale, mass: h.mass * scale }));
  }

  /** Milliseconds the circles of `distanceNow` take to spread, and those before them to go. */
  const RINGS_MS = 1100, LEAVE_MS = 320;
  /** The point those circles are about (none: the middle), since when, and what is drawn of them. */
  let spread: { about: number | undefined; t0: number; key: string; rings: Float64Array; net: Float64Array } | null = null;
  let leaving: { rings: Float64Array; t0: number } | null = null;
  /** The circles at equal steps about the chosen point, or the middle, that show what distance looks like here. They spread out
   *  from it, and again from the next one that is chosen. */
  function distanceNow(now: number): DistanceShape | null {
    if (!(normed || hilbert) || !gridP) { spread = leaving = null; return null; }
    const chosen = snapshot.objects.find((o) => o.id === selectedId), about = chosen && isPointObject(chosen) && positions.has(chosen.id) ? chosen.id : undefined;
    if (!spread || spread.about !== about) {
      if (spread) leaving = { rings: spread.rings, t0: now };
      spread = { about, t0: now, key: '', rings: new Float64Array(), net: new Float64Array() };
    }
    const t = Math.min(1, (now - spread.t0) / RINGS_MS), share = 1 - (1 - t) ** 3;
    const key = `${share}|${view.x}|${view.y}|${view.zoom}|${canvas.clientWidth}|${canvas.clientHeight}`;
    if (spread.key !== key || shapeOf !== snapshot || shapeAt !== positions) {
      shapeOf = snapshot;
      shapeAt = positions;
      const seen = visibleWorld(), scale = WORLD_SCALE * view.zoom, { step, finer } = gridStep(scale / engine!.metric_density(seen), hilbert ? 0 : 1);
      Object.assign(spread, { key, rings: engine!.metric_rings(about, seen, step, finer, scale, share), net: engine!.metric_grid(seen, step, finer, scale) });
    }
    if (leaving && now - leaving.t0 >= LEAVE_MS) leaving = null;
    return { net: spread.net, rings: spread.rings, leaving: leaving?.rings ?? new Float64Array(), left: leaving ? 1 - (now - leaving.t0) / LEAVE_MS : 0 };
  }
  /** What the circles were last made from. */
  let shapeOf: Construction | null = null, shapeAt: PointPositions | null = null;

  // --- Shaping the unit circle of a normed plane, or the domain of a Hilbert geometry, on the canvas itself ---
  const shapes = new ShapeHandles();
  /** The unit circle that is marked: about the chosen point or the origin, `r` large, on its way to `goal`. */
  let shapeRing = { about: 0, x: 0, y: 0, r: 0, goal: 0 };
  /** The mark that is held, and from the pointer to it. */
  let shapeGrab: { handle: number; x: number; y: number; /** Where on the screen it was pressed, for a wind. */ from: Vec2 | null } | null = null;
  /** Where the pointer is on the canvas, and whether a mark is under it. */
  let pointerAt: Vec2 | null = null;
  let overShape = false;
  const finger = window.matchMedia('(pointer: coarse)');
  /** The two arrows of an affine plane; they are drawn and dragged as many times their length as one square of the grid is. */
  $: slant = (family === 'affine' && snapshot.geometry?.plane?.affine) || null;
  /** The coordinates of a place, or of a step from one to another: along its two arrows in an affine plane. */
  function counted(p: Vec2): Vec2 {
    if (!slant) return p;
    const [x, y] = engine!.ask_plane('numbers', new Float64Array([p.x, p.y]));
    return { x, y };
  }
  /** The place with these coordinates. */
  function placeAlong(x: number, y: number): [number, number] {
    if (!slant) return [x, y];
    const [px, py] = engine!.ask_plane('place', new Float64Array([x, y]));
    return [px, py];
  }
  let coordinates: PointPositions = new Map();
  $: if (slant) {
    const all = [...positions], told = engine!.ask_plane('numbers', Float64Array.from(all.flatMap(([, p]) => [p.x, p.y])));
    coordinates = new Map(all.map(([id], i) => [id, { x: told[2 * i], y: told[2 * i + 1] }]));
  } else coordinates = positions;
  function frameReach(): number {
    const { step } = gridStep(WORLD_SCALE * view.zoom), least = finger.matches ? 64 : 48;
    return step * WORLD_SCALE * view.zoom < least ? 2 * step : step;
  }
  /** The places along the sides of a plane that ends. */
  const ownSides = (): number[] => (family === 'padic' ? [-5, -5, 5, 5] : [...engine!.ask_plane('sides', new Float64Array())].filter(Number.isFinite));
  let sidesCache: { key: string; runs: Float64Array } | null = null;
  /** The sides of the two-holed torus: the same until its slider moves. */
  function sidesNow(): Float64Array {
    const key = JSON.stringify(snapshot.geometry?.plane);
    if (sidesCache?.key !== key) sidesCache = { key, runs: engine!.ask_plane('sides', new Float64Array()) };
    return sidesCache.runs;
  }
  let edgesCache: { key: string; runs: Float64Array } | null = null;
  /** The horizon of a black hole, its middle and the border of its diagram. */
  function edgesNow(): Float64Array {
    const key = JSON.stringify(snapshot.geometry?.plane);
    if (edgesCache?.key !== key) edgesCache = { key, runs: engine!.ask_plane('edges', new Float64Array()) };
    return edgesCache.runs;
  }
  let ownGridCache: { key: string; grid: Float64Array } | null = null;
  /** The grid that a geometry with a module of its own has. */
  function ownGridNow(): Float64Array {
    const shown = visibleWorld(), { step } = gridStep(WORLD_SCALE * view.zoom), key = JSON.stringify([shown, step, snapshot.geometry?.plane]);
    // The squares of the p-adic plane come in by their size on the screen, whatever the steps of a grid are.
    if (ownGridCache?.key !== key) ownGridCache = { key, grid: engine!.ask_plane('grid', new Float64Array([...shown, family === 'padic' ? WORLD_SCALE * view.zoom : step])) };
    return ownGridCache.grid;
  }
  /** Of the circles drawn at equal steps one that is easy to reach round, whatever the zoom: the marks are on it. */
  function shapeRadius(): number {
    const scale = WORLD_SCALE * view.zoom, step = gridStep(scale / engine!.metric_density(visibleWorld()), 1).step / 2;
    const places = engine!.shape_handles(0, 0, 1), reach = Math.max(.1, ...Array.from({ length: places.length / 3 }, (_, i) => Math.hypot(places[3 * i], places[3 * i + 1])));
    const wanted = Math.min(170, Math.max(90, .22 * Math.min(canvas.clientWidth, canvas.clientHeight))) / (scale * reach), { goal } = shapeRing;
    const round = Math.abs(goal / step - Math.round(goal / step)) < 1e-6;
    return goal && round && goal > .6 * wanted && goal < 1.7 * wanted ? goal : Math.max(1, Math.round(wanted / step)) * step;
  }
  /** Follows the marks for one frame; true while they move. */
  function followShape(dt: number): boolean {
    const there = !!engine && (normed || hilbert || !!slant) && mode === '2d' && (!embedded || (framed && (reaching || pointerAt !== null))), show = there && !landing && tool === 'select';
    if (!there || !engine) return shapes.step([], dt, false, null, 0, screenAt, () => false);
    let busy = false;
    if (hilbert) shapeRing = { about: 0, x: 0, y: 0, r: 1, goal: 1 };
    else if (slant) { if (!shapeGrab) { const r = frameReach(); shapeRing = { about: 0, x: 0, y: 0, r, goal: r }; } }
    else if (!shapeGrab) {
      const chosen = snapshot.objects.find((o) => o.id === selectedId), at = chosen && isPointObject(chosen) ? positions.get(chosen.id) : undefined, about = at ? chosen!.id : 0;
      // About another point it grows out of that one, as the circles do.
      if (about !== shapeRing.about || !shapeRing.goal) { shapes.leave(); shapeRing = { about, x: 0, y: 0, r: 0, goal: 0 }; }
      const goal = shapeRadius(), left = goal - shapeRing.r, there = Math.abs(left) * WORLD_SCALE * view.zoom < .2;
      shapeRing = { about, x: at?.x ?? 0, y: at?.y ?? 0, goal, r: there ? goal : shapeRing.r + left * (1 - Math.exp(-dt / 130)) };
      busy = !there;
    }
    const near = finger.matches ? 22 : 13;
    const covered = (place: Vec2) => [...positions.values()].some((p) => { const at = screenAt(p); return Math.hypot(at.x - place.x, at.y - place.y) < near + 4; });
    const places = slant ? [slant.u, slant.v].flatMap((way) => [way.x * shapeRing.r, way.y * shapeRing.r, 0]) : engine.shape_handles(shapeRing.x, shapeRing.y, shapeRing.r);
    return shapes.step(places, dt, show, pointerAt, near, screenAt, covered) || busy;
  }
  function drawShape(context: CanvasRenderingContext2D): void {
    if (!engine || !shapes.shown) return;
    if (slant) drawFrame(context, [slant.u, slant.v].map((way) => screenAt({ x: way.x * shapeRing.r, y: way.y * shapeRing.r })), screenAt({ x: 0, y: 0 }), accent(), .5 + .5 * shapes.strength);
    if (normed) {
      const run = engine.unit_circle(shapeRing.x, shapeRing.y, shapeRing.r, WORLD_SCALE * view.zoom);
      context.strokeStyle = `rgba(${accent()},${shapes.strength})`;
      context.lineWidth = 1.5;
      context.beginPath();
      const from = screenAt({ x: 0, y: 0 }), scale = WORLD_SCALE * view.zoom;
      for (let i = 0; i < run.length; i += 2) context.lineTo(from.x + run[i] * scale, from.y - run[i + 1] * scale);
      context.closePath();
      context.stroke();
    }
    shapes.draw(context, screenAt, accent(), finger.matches, shapeRing);
  }
  /** A tropical curve taken hold of by an edge or a vertex, or one of some signals, and where. */
  let curveGrab: { id: number; from: Vec2 } | null = null;
  /** What can be pulled, and what that does. */
  const PULLED: Partial<Record<BuiltKind, string>> = {
    tropical_curve: 'Pull an edge or a vertex: the terms that are equal there change together',
    signals: 'Pull a signal where it is sent: they all leave more often, or less',
    car: 'Turn it about its rear axle, or drag its point to move it',
    in_reach: 'Pull the border: the drive gets longer or shorter',
  };
  function pullCurve(at: Place): void {
    if (!engine || !curveGrab) return;
    const { id, from } = curveGrab;
    // Where the terms would no longer be numbers of a curve it stays as it was.
    try { engine.pull_built(id, new Float64Array([from.x, from.y, at.world.x, at.world.y]), 12 / (WORLD_SCALE * view.zoom)); } catch { return; }
    refresh(true);
  }
  function takeShape(handle: number, at: Place): void {
    const mark = shapes.place(handle);
    engine!.begin_action();
    shapeGrab = { handle, x: mark.x - at.world.x, y: mark.y - at.world.y, from: shapes.isWind(handle) ? { x: at.x, y: at.y } : null };
    shapes.held = mark;
    status = slant ? 'Drag it: the whole figure follows, as if it were seen at a slant' : shapes.isWind(handle) ? 'Drag it off: a wind blows that way, and with it one gets further in the same time' : snapshot.geometry?.gauge?.kind === 'lp' ? 'Drag it in or out: the unit circle goes from taxicab through Euclid to Chebyshev' : shapes.isSide(handle) ? 'Pull it out to make a corner' : 'Drag the corner; on the line between its neighbours it is gone';
    kick();
  }
  function dragShape(at: Place): void {
    if (!engine || !shapeGrab) return;
    if (slant) {
      const to = { x: (at.world.x + shapeGrab.x) / shapeRing.r, y: (at.world.y + shapeGrab.y) / shapeRing.r };
      // Nearly parallel arrows count nothing: there it stays where it was.
      try { engine.set_plane(JSON.stringify({ affine: shapeGrab.handle ? { ...slant, v: to } : { ...slant, u: to } })); } catch { return; }
      refresh(true);
      return;
    }
    // The middle comes under the pointer as it is dragged off, wherever it was taken.
    const { from } = shapeGrab, left = from ? Math.max(0, 1 - Math.hypot(at.x - from.x, at.y - from.y) / 60) : 1;
    if (from) shapes.settle(left);
    const { x, y, r } = shapeRing, held = engine.drag_shape(shapeGrab.handle, x, y, r, at.world.x + left * shapeGrab.x, at.world.y + left * shapeGrab.y);
    if (!held.length) return;
    shapes.held = { x: held[0], y: held[1] };
    refresh(true);
    const corners = (snapshot.geometry?.gauge ?? snapshot.geometry?.domain)?.corners?.length;
    status = normed ? `${gaugeName(snapshot.geometry?.gauge)}${corners ? ` · ${corners} corners` : ''}` : `The domain${corners ? ` has ${corners} corners` : ''} · its edge is infinitely far away`;
  }

  // --- The outline of the potter's wheel, on the rim of the body itself ---
  const rimMarks = new ShapeHandles();
  /** The place that is held, and from the pointer to it. */
  let rimGrab: { handle: number; dx: number; dy: number } | null = null;
  let rimPlaces: { of: Construction; places: Float64Array } | null = null;
  const onRim = (at: Vec2): Vec2 => space3d?.rimSpot(at) ?? { x: -1e4, y: 0 };
  const rimReach = () => (finger.matches ? 22 : 13);
  /** Draws them over the 3D view; true while they move. Rolled out, the body has no rim. */
  function drawRim(context: CanvasRenderingContext2D, dt: number, pointer: Vec2 | null): boolean {
    const there = !!engine && surfaceKind === 'wheel', show = there && (!embedded || framed) && !landing && tool === 'select' && snapshot.geometry?.surface?.size === 1;
    if (!show && !rimMarks.shown) return false;
    if (there && rimPlaces?.of !== snapshot) { const told = engine!.outline(); rimPlaces = { of: snapshot, places: told.slice(1 + 2 * told[0]) }; }
    const busy = rimMarks.step(there ? rimPlaces!.places : [], dt, show, pointer, rimReach(), onRim, () => false);
    rimMarks.draw(context, onRim, accent(), finger.matches, { x: 0, y: 0 });
    return busy;
  }
  function takeRim(hit: GlobeHit): boolean {
    const handle = rimMarks.shown && surfaceKind === 'wheel' && tool === 'select' ? rimMarks.at(hit, rimReach(), onRim) : null;
    const under = handle === null ? [] : engine!.outline_under(space3d!.rayAt(hit.x, hit.y));
    if (handle === null || !under.length) return false;
    const place = rimMarks.place(handle);
    engine!.begin_action();
    rimGrab = { handle, dx: place.x - under[0], dy: place.y - under[1] };
    rimMarks.held = place;
    status = rimMarks.isSide(handle) ? 'Pull it out: the outline gets another place to be shaped by' : 'Drag it: the surface follows · onto its neighbour it is gone';
    space3d!.redraw();
    return true;
  }
  function dragRim(hit: GlobeHit): void {
    const under = engine!.outline_under(space3d!.rayAt(hit.x, hit.y)), held = under.length ? engine!.drag_outline(rimGrab!.handle, under[0] + rimGrab!.dx, under[1] + rimGrab!.dy) : under;
    if (!held.length) return;
    rimMarks.held = { x: held[0], y: held[1] };
    refresh(true);
  }

  let lightCache: { key: string; grid: Float64Array } | null = null;
  /** The rays of light of the grid, made again when a hole changes or the view leaves the part they cover. */
  function lightGridNow(): Float64Array {
    const scale = WORLD_SCALE * view.zoom, { step } = gridStep(scale);
    // The rays run on past the view, so a little panning needs no new ones: the part covered goes by eighths of the screen.
    const wide = canvas.clientWidth / scale, high = canvas.clientHeight / scale;
    const cell = [wide / 8, high / 8];
    const left = Math.floor((-wide / 2 - view.x / scale) / cell[0]) * cell[0], low = Math.floor((-high / 2 + view.y / scale) / cell[1]) * cell[1];
    const key = `${place}|${surfaceKey()}|${holes.map((h) => `${h.x} ${h.y} ${h.mass}`)}|${left}|${low}|${view.zoom}|${wide}`;
    if (lightCache?.key !== key) lightCache = { key, grid: engine!.riemann_grid([left, low, left + wide + cell[0], low + high + cell[1]], step, scale) };
    return lightCache.grid;
  }

  /** How far each line went round each hole when it was last drawn. */
  let sides: Map<number, Float64Array> | null = null;
  /** When the quickest way goes over to the other side of a hole the line jumps: the old one fades out as the new one comes. */
  function followSides(): void {
    const now = readPacked(engine!.riemann_sides()), was = sides;
    sides = now;
    if (!was || !hcCache) return;
    const jumped = snapshot.objects.filter((o) => {
      const [a, b] = [was.get(o.id), now.get(o.id)];
      return a && b && a.length === b.length && a.some((turn, i) => Math.abs(turn - b[i]) > Math.PI);
    });
    if (jumped.length) fadeOver(jumped, hcCache.runs);
  }
  function fadeOver(jumped: GeometryObject[], curves: Map<number, Float64Array>): void {
    const at = performance.now();
    ghosts = [...ghosts, { t0: at, objects: jumped, positions, straights, circles, texts, shapes: { ...curveShapes(), curves } }];
    for (const object of jumped) if (!object.hidden) fades.set(object.id, { t0: at, show: true });
    kick();
  }

  /** The ways of the cars as they were last drawn: where each has its middle and of what stretches it is, and whether cars can reverse. */
  let ways: { now: Map<number, Float64Array>; reverse: boolean } | null = null;
  /** When a way of another kind has become the shortest, the old one fades out as the new one comes; so do all when the gears change. */
  function followWays(): void {
    const was = ways, now = readPacked(engine!.ask_plane('ways', new Float64Array())), { circle, reverse } = ownSettings(snapshot.geometry) as { circle: number; reverse: unknown };
    ways = { now, reverse: !!reverse };
    if (!was || !hcCache) return;
    const turned = was.reverse !== !!reverse;
    const jumped = snapshot.objects.filter((o) => {
      if (o.kind.type !== 'built') return false;
      if (o.kind.data.what === 'in_reach') return turned && circle > 0;
      const [a, b] = [was.now.get(o.id), now.get(o.id)];
      return !!a && !!b && a[2] !== b[2] && Math.hypot(a[0] - b[0], a[1] - b[1]) > .2 * circle;
    });
    if (jumped.length) fadeOver(jumped, hcCache.runs);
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
  /** Whether the dual of a projective figure is drawn, and how far it is drawn in. */
  let showDual = false;
  let dualP = 0;
  let dualCache: { positions: PointPositions; figure: DualFigure } | null = null;
  let ckGridCache: { key: string; grid: Float64Array } | null = null;
  let lightCone: LightCone | null = null;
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
    if (of === 'hilbert') return `${kept?.domain?.funk ? 'Funk' : 'Hilbert'} · ${(DOMAINS.find((d) => d.kind === (kept?.domain?.kind ?? 'triangle'))?.name ?? 'shaped').toLowerCase()}`;
    if (spaceOf(of)) return entryOf(kept)!.name;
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

  function toggleBend(): void {
    if (!bendHere) { planeOpen = planeOpen ? null : 'geometry'; return; }
    const wasOpen = bendShown;
    if (bendOpen && bendAside) {
      // Asked for, it comes back and what it made way for goes.
      showInspector = false;
      if (presenting) presentation.stopPresenting();
      if (tool === 'function') setTool('select');
    } else bendOpen = !bendOpen;
    bendAutoOpened = false;
    if (!bendOpen) planeOpen = null;
    try { window.localStorage.setItem('pnm-bend-open', String(bendOpen)); } catch { /* Storage may be unavailable. */ }
    // Focus stays with the control that stands where the other one was.
    void tick().then(() => document.querySelector<HTMLElement>(wasOpen ? '.curv-toggle' : '.bend-fold')?.focus());
  }

  /** The absolute of the plane as it is now: drawn thin, following both sliders. */
  function absoluteRun(): Float64Array | null {
    if (!engine || family !== 'cayley_klein' || absoluteP <= 0) return null;
    const key = `${engine.signature()} ${conformal ? `${view.zoom} ${turned}` : ''}`;
    if (absoluteCache?.key !== key) absoluteCache = { key, run: engine.ck_absolute(WORLD_SCALE * view.zoom) };
    return absoluteCache.run;
  }

  /** The square grid of a Cayley–Klein chart as the conformal model bends it, out to the farthest corner of the view. */
  function ckGridNow(): Float64Array {
    const scale = WORLD_SCALE * view.zoom, { step } = gridStep(scale);
    // The part covered grows by eighths of the screen, so that a little panning needs no new lines.
    const eighth = canvas.clientWidth / 8 / scale;
    const reach = Math.ceil(Math.hypot(canvas.clientWidth / 2 + Math.abs(view.x), canvas.clientHeight / 2 + Math.abs(view.y)) / scale / eighth) * eighth;
    const key = `${engine!.signature()} ${view.zoom} ${turned} ${reach}`;
    if (ckGridCache?.key !== key) ckGridCache = { key, grid: engine!.ck_grid(step, reach, scale) };
    return ckGridCache.grid;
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

  /**
   * At the ends of the Time slider: keeps a Cayley–Klein plane as the ordinary one it is there, or an ordinary one as a
   * Cayley–Klein plane on its way to the Time `goal`. The figure stays where it is on the screen, and only what is round
   * it (the grid, the edge) fades across. False when something has no meaning on the other side.
   */
  function crossTime(goal = 1, remove = false): boolean {
    if (!engine) return false;
    settleModel();
    settleGrowing();
    anchorId = null;
    resetPicks();
    const objects = snapshot.objects, shown = positions, chart = model === 'cayley_klein_chart' && documentK !== 0;
    // No picture of the other side is like the half plane.
    const framed = model === 'upper_half_plane' ? frameOf('poincare_disk') : null;
    bending = true;
    try {
      const { blockers } = engine.cross_time(elliptic, remove);
      clearBlocked();
      if (reportBlockers(blockers, { k: documentK, elliptic, plane: null, time: goal })) { redraw(); return false; }
      crossfade();
      keepGrid();
      refresh(true);
      if (framed) { view = framed; viewTarget = null; }
      // The models with straight lines are drawn twice as large as the chart.
      const larger = chart ? 2 : model === 'cayley_klein_chart' && documentK !== 0 ? .5 : 1;
      view = { ...view, zoom: view.zoom / larger };
      if (viewTarget) viewTarget = { ...viewTarget, zoom: viewTarget.zoom / larger };
      animatePresence(objects, shown);
      if (!toolAvailable(family, tool, place)) setTool('select');
      redraw();
      return true;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      return false;
    } finally {
      bending = false;
    }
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
      if (!toolAvailable(family, tool, place)) setTool('select');
      kick();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Plays the way from the curvature `from`, at which the plane was `drawn` in some model, to the one the document has just come back to. */
  function playBend(from: number, drawn: string): void {
    const to = documentK, asElliptic = elliptic, last = model, height = middleOf(), ms = 650;
    const started = performance.now();
    previewing = true;
    [bendGoal, bendNamed] = [to, true];
    let begun = false;
    const step = (now: number): void => {
      const t = Math.max(0, Math.min(1, (now - started) / ms));
      if (t >= 1) { endPreview(); return; }
      bending = true;
      try {
        const show = () => { engine!.bend_preview(from + (to - from) * eased(t), asElliptic); refresh(true); };
        if (begun) holdMiddle(show);
        else {
          begun = true;
          show();
          if (movesPoints(drawn) !== movesPoints(model)) leapFrom(drawn);
          // Where the camera is to be in the last model, as it is in this one.
          if (viewTarget) glideTo(movesPoints(last) === movesPoints(model) ? viewTarget : { x: viewTarget.x, y: viewTarget.y - height * WORLD_SCALE * viewTarget.zoom, zoom: 2 * viewTarget.zoom }, ms);
        }
        redraw();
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
      holdMiddle(() => { engine!.end_turn(); previewing = false; refresh(true); });
      redraw();
      animatePresence(objects, shown);
    } finally {
      bending = false;
    }
  }

  /** Shows how an undo or a redo changed the document. */
  function animateHistory(before: GeometryObject[], k: number, was: string, drawn: string): void {
    // A Cayley–Klein plane keeps its points where they are: what its signature changed fades across.
    if (isChart(family) || isChart(was) || family === 'riemannian') { crossfade(); animateDiff(before); return; }
    if (bendable && documentK !== k) { playBend(k, drawn); return; }
    if (family !== was) crossfade();
    animateDiff(before);
  }

  /** The view that shows the whole of a model, or the middle of one that has no end. */
  function frameOf(name: string): CanvasView {
    // Not where it is seen: on its way from space the canvas is a little smaller.
    const rect = { width: canvas.clientWidth, height: canvas.clientHeight };
    const frame = modelFrame(name);
    if (traits.glued || traits.net || traits.finite || traits.paper || traits.ends || family === 'hilbert') {
      // The domains to choose from lie in the unit circle; one shaped by hand may go beyond it.
      const edge = traits.glued ? [] : traits.ends ? ownSides() : traits.paper ? [...engine!.paper_outline()] : traits.finite ? [-prime / 2, -prime / 2, prime / 2, prime / 2] : traits.net ? engine!.polyhedron_net()!.faces.flat().flatMap((p) => [p.x, p.y]) : engine!.metric_boundary(), along = (k: number, end: (...of: number[]) => number) => end(end(-1, 1), ...edge.filter((_, i) => i % 2 === k));
      const [left, right, foot, head] = [along(0, Math.min), along(0, Math.max), along(1, Math.min), along(1, Math.max)];
      const [wide, high] = traits.glued ? engine!.glued_domain() : [right - left, head - foot];
      // It stands between the tools and the panel, with room for a line of words above and under it.
      // Embedded, paper keeps out of the strips along the borders in which things dissolve.
      const free = clearing(), ring = surfaceKind === 'ring', strip = traits.paper ? Math.min(EDGE, rect.height / 8) : 24, top = embedded ? strip : free.top + (traits.paper ? (low ? presenting ? 44 : 28 : 50) : 34), bottom = embedded ? rect.height - Math.max(takenBelow() + 24, strip) : free.bottom - (traits.paper && !low ? presenting && rect.width <= 760 ? 88 : 66 : low && barred ? scant ? 28 : 80 : 34);
      const scale = Math.min(ring ? .88 * free.right / wide : traits.glued ? frame.share * Math.min(free.right, rect.height) : 2 * frame.share * Math.min(free.right / wide, rect.height / high), Math.max(80, bottom - top) / high);
      const [x, y] = traits.glued ? [0, 0] : [(left + right) / 2 * scale, (foot + head) / 2 * scale];
      return { x: (free.right - rect.width) / 2 - x, y: y + (ring || low || traits.net || traits.finite || traits.paper ? (top + bottom - rect.height) / 2 : Math.min(0, bottom - (rect.height + high * scale) / 2)), zoom: scale / WORLD_SCALE };
    }
    // A bent plane is drawn as large as the unit and the curvature make it.
    const larger = engine?.curvature_rim() ?? 1;
    const zoom = (frame.share * Math.min(rect.width, rect.height)) / (WORLD_SCALE * larger);
    return { x: -frame.x * larger * zoom * WORLD_SCALE, y: frame.y * larger * zoom * WORLD_SCALE, zoom };
  }

  /** Brings the model into view whenever the document's geometry changes. */
  function followGeometry(): void {
    // The round torus is a rectangle, like the flat one, and not a plane.
    const now = surfaceKind === 'ring' ? 'ring' : family;
    if (now === lastFamily) return;
    const previous = lastFamily;
    lastFamily = now;
    // While the plane bends, the camera is moved by the bend or not at all.
    if (!canvas || bending) return;
    // Another metric is the same plane: the figure stays where it is.
    const open = (of: string) => of === 'euclidean' || of === 'minkowski' || of === 'cayley_klein' || of === 'normed' || of === 'riemannian' || of === 'inversive' || (isOwn(of as GeometryId) && !TRAITS[of as GeometryId].ends);
    if (snapshot.objects.length && open(previous) && open(now)) return;
    if ((curved || traits.paper) && !open(now)) glideToFrame(); else resetView();
  }

  /** The frame the camera was last sent to. */
  let frameShown: CanvasView | null = null;
  function glideToFrame(): void {
    glideTo(frameShown = frameOf(model));
    if (presenting) presentation.rebase(frameShown);
  }
  /** A glued surface, a net or a domain stands between the tools and the panel. Until the camera is moved, it goes along as they
   * take more room or less. */
  function followPanel(resized = false): void {
    const at = viewTarget ?? view, rest = frameShown ?? { x: 0, y: 0, zoom: 1 };
    if (!engine || !canvas || mode !== '2d') return;
    if (at.x !== rest.x || at.y !== rest.y || at.zoom !== rest.zoom) {
      // A sheet of paper that was moved is left where it is, unless its new size or the panel hides a part of it.
      if (traits.paper && frameShown && !low && ((resized && snapshot.geometry?.paper?.kind !== 'drawn') || at.zoom <= frameOf(model).zoom * 1.05) && sheetHidden(at)) glideToFrame();
      return;
    }
    if (traits.glued || traits.net || traits.finite || traits.paper || traits.ends || hilbert) { if (frameShown) glideToFrame(); return; }
    if (low || frameShown?.x) { resetView(); return; }
    // On a small screen the panel of the potter's wheel reaches over the origin, which then stands above it for as long.
    const high = canvas.clientHeight, { top, bottom } = clearing(), over = surfaceKind === 'wheel' && bottom < high / 2 + 60;
    if (over || (frameShown?.y && riemann)) glideTo(frameShown = { x: 0, y: over ? (top + bottom - high) / 2 : 0, zoom: 1 });
  }
  /** Whether the tools, or the panel with the bar of a fold over it, lie over the sheet as the camera shows it. */
  function sheetHidden(at: CanvasView): boolean {
    const heights = [...engine!.paper_outline()].filter((_, i) => i % 2).map((y) => canvas.clientHeight / 2 + at.y - y * WORLD_SCALE * at.zoom), free = clearing();
    return Math.max(...heights) > free.bottom - 60 || Math.min(...heights) < free.top;
  }
  /** Whether a tool of the paper has its bar over the bottom of a low window. */
  $: barred = !!traits.paper && (isFold(tool) || tool === 'mark');
  $: if (bendHeight || (low && !bendShown) || barred !== undefined || scant) followPanel();
  /** How much of the sheet's room the presentation takes in 3D, from the right or, where it is as wide as the window, from below. */
  let presentSide = 0, presentFoot = 0;
  /** Where a caption stands: under the middle of the sheet. */
  let sayAt = '';
  $: if (traits.paper || presentSide || presentFoot) besidePresentation(presenting, presentHeight);
  function besidePresentation(..._of: unknown[]): void {
    void tick().then(() => {
      const steps = traits.paper && presenting ? document.querySelector<HTMLElement>('.present') : null, room = clearing(), beside = room.right < canvas.clientWidth;
      if (steps) sayAt = `--say-x: ${room.right / 2}px; --say-y: ${canvas.clientHeight - room.bottom + 8}px`;
      presentSide = steps && beside ? canvas.clientWidth - steps.offsetLeft : 0;
      presentFoot = steps && !beside ? canvas.clientHeight - steps.offsetTop : 0;
      if (traits.paper) followPanel();
    });
  }
  $: extent = prime || JSON.stringify(snapshot.geometry?.polyhedron ?? { ...snapshot.geometry?.paper, colours: null });
  $: if (extent) followPanel(true);
  /** Which of the two pictures of a black hole there is, and whether there is a hole: each has a size of its own. */
  $: hole = snapshot.geometry?.plane?.horizon as { mass: number; penrose: number } | undefined;
  $: picture = hole && `${hole.penrose > .5} ${hole.penrose > .5 && hole.mass === 0}`;
  $: if (picture) followPanel();
  /** How far down the tools at the top reach. */
  const dockFoot = () => { const tools = document.querySelector<HTMLElement>('.dock'); return tools && tools.offsetTop < window.innerHeight / 2 ? tools.offsetTop + tools.offsetHeight : embedded ? 16 : 72; };
  /** The part of the canvas that the tools and the panel leave free, from the left edge to `right`. */
  function clearing(): { top: number; bottom: number; right: number } {
    const panel = bendShown ? document.getElementById('bend-panel') : null, { clientWidth: width, clientHeight: height } = canvas;
    const room = low ? { top: dockFoot() + 20, bottom: height - 36, right: panel?.offsetLeft ?? width } : { top: dockFoot(), bottom: panel?.offsetTop ?? height - 125, right: width };
    // The sheet stands beside the presentation or above it, where it can be larger.
    const steps = traits.paper && presenting ? document.querySelector<HTMLElement>('.present') : null;
    if (!steps) return room;
    const beside = { ...room, right: Math.min(room.right, steps.offsetLeft - 8) }, above = { ...room, bottom: Math.min(room.bottom, steps.offsetTop) };
    const size = ({ top, bottom, right }: typeof room) => Math.min(right, bottom - top);
    return size(beside) > size(above) ? beside : above;
  }
  /** How much of the 3D view the panel covers. */
  // In a frame the paper stands clear of its slider, once that is there.
  $: panelFoot = mode === '3d' ? (low ? barred ? scant ? 60 : 112 : 44 : embedded ? (bendShown ? takenBelow() : 0) : bendReach) : 0;
  /** How far up from the bottom the panel reaches, or in a low window how far in from the right. */
  $: bendReach = bendShown && bendHeight && !low ? window.innerHeight - (document.getElementById('bend-panel')?.offsetTop ?? window.innerHeight) : 0;
  $: bendSide = bendShown && bendHeight && low ? window.innerWidth - (document.getElementById('bend-panel')?.offsetLeft ?? window.innerWidth) : 0;

  // Changing model: the figure is seen to turn from one picture into the other, and any input finishes it at once.
  let turning: { frame: number; from: string } | null = null;
  /** The share of the new model in the picture: 1 when it has arrived. */
  let turned = 1;
  const TURN_MS = 700;

  function switchModel(next: string): void {
    settleModel();
    if (!engine || !MODELS[geometryOf(family).id] || next === model) return;
    const from = model;
    engine.set_model(next);
    anchorId = null;
    resetPicks();
    engine.model_frame(from, 0);
    turning = { frame: 0, from };
    turned = 0;
    refresh();
    const started = performance.now();
    const step = (now: number): void => {
      if (!turning || !engine) return;
      const t = Math.min(1, (now - started) / TURN_MS);
      if (t >= 1) { settleModel(); return; }
      turned = t * t * (3 - 2 * t);
      engine.model_frame(from, turned);
      // Drawn in the next frame, together with the camera that is on its way too.
      refreshGeometry();
      turning.frame = requestAnimationFrame(step);
    };
    turning = { frame: requestAnimationFrame(step), from };
    status = `${modelOf(next).name} model · ${modelOf(next).note}`;
    // Some models stand elsewhere or need more room than others, so the view travels with the figure.
    const [before, after] = [modelFrame(from), modelFrame(next)];
    if (before.share !== after.share || before.y !== after.y) glideTo(frameOf(next), TURN_MS);
  }

  function settleModel(): void {
    if (!turning || !engine) return;
    cancelAnimationFrame(turning.frame);
    turning = null;
    turned = 1;
    engine.end_model_frame();
    refresh();
  }

  /** The dual of the figure as it stands: `points, then id, x, y of each; lines, then each as the straights; curves as the conics`. */
  function dualNow(): DualFigure | null {
    if (!engine || !proj || dualP <= 0) return null;
    if (dualCache?.positions !== positions) {
      const flat = engine.projective_dual(), lines = 1 + 3 * flat[0], curves = lines + 1 + 7 * flat[lines];
      dualCache = { positions, figure: { points: readPositions(flat.subarray(1, lines)), straights: readStraights(flat.subarray(lines + 1, curves)), curves: readConics(flat.subarray(curves)) } };
    }
    return dualCache.figure;
  }

  /** Whether the curves behind a fold are shown. */
  let showWhy = false;
  function toggleWhy(): void {
    showWhy = !showWhy;
    if (!embedded) try { window.localStorage.setItem('pnm-show-why', String(showWhy)); } catch { /* Storage may be unavailable. */ }
    status = showWhy ? 'Show why · select a crease, or begin a fold: the curves are those that the crease has to touch' : 'The creases alone';
    kick();
  }

  function toggleDual(): void {
    showDual = !showDual;
    if (!embedded) try { window.localStorage.setItem('pnm-show-dual', String(showDual)); } catch { /* Storage may be unavailable. */ }
    engine?.set_dual(showDual);
    status = showDual ? 'Dual · a line for every point, a point for every line: points on one line give lines through one point' : 'The figure alone';
    if (mode === '3d') space3d?.sync();
    kick();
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
    round = (traits.globe && !(closed && stored)) || onSurface || (stored && !!traits.sheet);
    refreshGeometry();
  }

  /** What is said on arriving at a surface. */
  function surfaceStatus(): string {
    if (surface === 'ball') return 'Hyperbolic space in the Poincaré ball · straight lines and planes bow towards its centre · the flat disk is your 2D construction · drag to orbit';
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
    settlePassing();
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
    const next = wanted;
    wanted = null;
    // Unless the way there was cut short by leaving for another view.
    if (next) void tick().then(() => { if (mode === '3d' && !round) setTool(next); });
  }

  const CLOSED = 'Spherical space, the 3-sphere · straight lines close up, planes are spheres · Turn brings the far half near';

  /** Shows a spherical document in 3D as the globe, or as the space in which the figure lies on one plane of many. */
  function showSphere(next: SphereId, remove = false): void {
    surfaceOpen = false;
    if (!engine || mode !== '3d' || (next === 'space') === closed) return;
    try {
      const { blockers } = engine.set_sphere_space(next === 'space', remove);
      clearBlocked();
      if (reportBlockers(blockers, { k: documentK, elliptic, plane: null, globe: true })) return;
      space3d?.crossfade();
      setTool('select');
      selectedId = null;
      marqueeIds = [];
      turnSpace(0);
      refresh();
      refreshSpace(false);
      space3d?.fit();
      status = closed ? CLOSED : traits.inSpace;
      space3d?.announce(status);
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** How far that space is turned in the view, in radians: half a turn brings its far half to the middle. */
  let spaceTurn = 0;
  /** `moving` is for the slider: the figure is the same as before then. */
  function turnSpace(next: number, moving = false): void {
    spaceTurn = next;
    engine?.set_space_turn(next);
    if (mode === '3d' && closed) space3d?.sync(false, moving);
  }

  /** The change between the flat view and space while it is on its way: `up` into space. The flat picture lies in the
   *  scene all the while, seen as the camera sees the plane, and what is bent bends as it goes. */
  let passing: 'up' | 'down' | null = null;
  /** How much of the grid and the axes of the flat picture is already as in space: they change before the pictures are exchanged, and
   *  back after it. */
  let groundP = 0, groundTo: 0 | 1 | null = null, ground: Omit<SpaceGround, 'share'> | null = null;
  const GROUND_MS = 280;
  /** Only a plane that stays flat in space has its grid and axes there; elsewhere the axes go back into the origin first. */
  function readGround(): void {
    const has = traits.axes && !!space3d && (axesP > 0 || (gridP > 0 && isFlat()));
    ground = !has ? null : isFlat() ? space3d!.groundIn(tableView()) : { reach: 0, floor: null };
  }
  /** Ends the change of view at once: something else is going to be shown. */
  function settlePassing(): void {
    if (!passing) return;
    if (passing === 'up' && mode === '2d') passing = null; else space3d?.arrive();
    groundP = 0;
    passing = groundTo = null;
  }
  /** What is shown in space; it stays so while that is left. */
  let scene = { globe: false, ball: false, closed: false, surface: '' };
  $: if (passing !== 'down') scene = { globe: round, ball: hyper && !round, closed: closed && mode === '3d', surface: hyper && onSurface ? surface : traits.net ? 'net' : traits.sheet ? surfaceKind ?? 'sheet' : '' };
  /** Bodies rise straight out of the plane they stand on; the engine bends the rest. */
  const isFlat = () => !scene.globe && !scene.surface && !scene.closed || !!traits.paper;
  /** The flat picture as space has it. */
  function tableView(): TableView {
    const [unit = 1, upright = 0, x = 0, y = 0] = hyper ? [engine?.curvature_rim()] : isFlat() ? [] : engine?.flat_in_space() ?? [], scale = WORLD_SCALE * view.zoom;
    return { x: canvas.clientWidth / 2 + view.x + x * scale, y: canvas.clientHeight / 2 + view.y - y * scale, unit: unit * scale, upright, flat: isFlat(), round: traits.globe && !proj && !inversive };
  }
  function bendTo(rise: number): void {
    if (!engine || isFlat()) return;
    engine.show_stored(true);
    if (traits.net) engine.set_fold(fold * rise);
    else if (scene.surface && hyper) engine.set_surface('plane', scene.surface, rise);
    else if (scene.closed) engine.set_space_turn(spaceTurn * rise);
    else engine.set_rise(rise);
    space3d?.sync(false, false, true);
    engine.show_stored(mode === '3d');
  }
  /** One frame of that way: `time` goes from 1 in the flat view to 0 in space, and `share` with it, slower at both ends. */
  function passed(time: number, share: number): void {
    if (!passing || !space3d) return;
    const flat = figure.style, deep = space3d.layer().style;
    // The pictures are exchanged while the plane is seen from straight above. Under the sphere of an inversive plane the flat one
    // stays, and tilts with it.
    const seen = Math.max(0, Math.min(1, inversive ? (time - .4) / .4 : (time - EXCHANGE) / (1 - EXCHANGE)));
    bendTo(risen(time));
    if (time > 0 && time < 1) {
      flat.transition = deep.transition = 'none';
      flat.transformOrigin = '0 0';
      flat.transform = inversive ? space3d.planeTransform() : 'none';
      // What is in both is as strong as ever while the one fades into the other.
      flat.opacity = String(Math.sqrt(seen));
      deep.transform = 'none';
      deep.opacity = String(Math.sqrt(1 - seen));
      return;
    }
    if (time === 1) { fold = 1; if (hyper) engine?.set_surface('ball', 'ball', 1); else engine?.set_rise(1); engine?.set_space_turn(spaceTurn); }
    for (const style of [flat, deep]) for (const name of ['transition', 'transform', 'transform-origin', 'opacity']) style.removeProperty(name);
    if (time === 1 && groundP > 0) { groundTo = 0; kick(); } // its grid and axes are still those of space
    else { groundP = 0; passing = null; }
  }

  /** Changes the view as the hand asks for it: the grid and the axes of the plane first become those of space. */
  function turnView(): void {
    if (passing) return;
    if (mode === '3d') { setMode('2d'); return; }
    if (traitsOf(family, place).space !== false) {
      plane3d = planeItems();
      readGround();
      if (ground) { passing = 'up'; groundTo = 1; kick(); return; }
    }
    setMode('3d');
  }

  function setMode(next: '2d' | '3d'): void {
    if (next === mode) return;
    if (next === '3d' && traitsOf(family, place).space === false) { status = 'This plane has no 3D view'; return; }
    if (!passing) settleSurface();
    passing = next === '3d' ? 'up' : 'down';
    if (next === '2d') { readGround(); groundP = ground ? 1 : 0; }
    if (next === '3d') {
      mode = '3d';
      flatAsleep = true;
      useStored(true);
      // The sheet of paper is folded in space as on the table.
      if (!traits.paper) setTool('select');
      engine?.fit_surface();
      refreshSpace();
      status = hyper ? surfaceStatus() : closed ? CLOSED : traits.globe || traits.sheet ? traits.inSpace : spaceItems ? 'Drag to orbit · scroll to zoom · pick a tool on the left to build in 3D' : 'Empty 3D space — pick a tool on the left and click to place points';
      if (closed) space3d?.announce(status);
    } else {
      mode = '2d';
      space3d?.pass(1);
      useStored(false);
      readShadows();
      if (!traits.paper) setTool('select');
      status = 'Back to the 2D construction';
      kick();
    }
  }

  /** Goes down to the flat view, where the planes are bent and exchanged; false when it was called back on the way. */
  async function toFlat(): Promise<boolean> {
    if (mode === '3d') setMode('2d');
    while (passing) await new Promise(requestAnimationFrame);
    return mode === '2d';
  }

  // --- Parameters (sliders) ---
  let parameters: ParameterInfo[] = [];

  function readParameters(): void {
    if (!engine) return;
    try { parameters = JSON.parse(engine.parameters_json()); } catch { parameters = []; }
  }

  /** `k = 2` makes a slider, or sets one, `k = 2, 0..3` says where it ends, and `k = 2, 0..3, 1` which steps it takes. */
  function sliderIn(text: string): ParameterInfo | null {
    const number = String.raw`\s*([-+]?(?:\d+\.?\d*|\.\d+))\s*`;
    const found = new RegExp(String.raw`^\s*(\p{L}[\p{L}\d_]*)\s*=${number}(?:,${number}\.\.${number}(?:,${number})?)?$`, 'u').exec(text);
    if (!found || found[1] === 'x' || found[1] === 'y') return null;
    const [value, from, to, by] = found.slice(2).map(Number);
    const old = parameters.find((p) => p.name === found[1]), step = found[5] ? by : found[3] ? undefined : old?.step;
    // A slider with a step stays between its ends.
    if (step !== undefined) return { name: found[1], value, min: found[3] ? from : old!.min, max: found[3] ? to : old!.max, step };
    const reach = Math.max(5, 2 * Math.abs(value));
    return { name: found[1], value, min: Math.min(value, found[3] ? from : old?.min ?? -reach), max: Math.max(value, found[3] ? to : old?.max ?? reach) };
  }

  /** What hangs on the sliders is worked out again. */
  function slidersChanged(): void {
    readParameters();
    invalidateImplicit();
    readGeometry();
    scheduleSave();
    kick();
    if (mode === '3d') space3d?.slid();
  }

  function removeParameter(name: string): void {
    if (!engine) return;
    try {
      engine.remove_parameter(name);
      // A presentation being played does not bring it back.
      baseParameters = baseParameters.filter((p) => p.name !== name);
      slidersChanged();
      refresh();
      status = `Removed the slider ${name}`;
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  function changeParameter(parameter: ParameterInfo, value: number): void {
    if (!engine || !Number.isFinite(value)) return;
    try {
      engine.slide(parameter.name, value);
      slidersChanged();
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  // --- Points moved with the keys ---
  const ring = new KeyRing(), keys = new KeyMoves(takeByKeys, (error) => tell(error instanceof Error ? error.message : String(error)));
  /** What a screen reader is told in an embedded figure, which shows no line of hints. */
  let spoken = '';
  /** Whether the keyboard goes backwards, with Shift and Tab. */
  let backwards = false;
  const inSpace = () => mode === '3d' && !round;

  function tell(text: string): void {
    if (embedded) { spoken = text; return; }
    status = text;
    if (inSpace()) space3d?.announce(text);
  }

  /** A point's name and where it is. In space, the points of the figure on the floor have negative ids. */
  function pointSaid(id: number): string {
    if (inSpace() && id > 0) return space3d?.spotSaid(id) ?? '';
    const own = id < 0 ? -id - 1 : id, there = positions.get(own), at = there && counted(there), object = snapshot.objects.find((o) => o.id === own);
    return object && at ? `${objectTitle(object)} · (${at.x.toFixed(2)}, ${at.y.toFixed(2)})` : '';
  }

  /** The points that Tab goes through: those that can be dragged. */
  function keyStops(): number[] {
    const pinned = fixedPoints(snapshot.constraints);
    const figure = snapshot.objects.filter((o) => draggable(o) && !o.hidden && !layerBit(hiddenLayers | lockedLayers, o.layer) && !pinned.has(o.id) && positions.has(o.id)).map((o) => o.id);
    return inSpace() ? [...figure.map((id) => -id - 1), ...space3d?.movable() ?? []] : figure;
  }

  const keyAt = (): number | null => (inSpace() ? space3d?.selection() ?? null : selectedId);

  let ringAt: number | null = null;
  function setRing(id: number | null): void {
    ringAt = id;
    ring.set(mode === '3d' ? null : id);
    space3d?.setRing(mode === '3d' ? id : null);
    kick();
  }

  /** After undoing, the point the keyboard is at is still selected, if it is still there. */
  function keepRing(): void {
    if (ringAt === null || inSpace()) return;
    if (positions.has(ringAt)) selectedId = ringAt; else setRing(null);
  }

  /** The keyboard goes to a point, or lets go of the one it was at. */
  function goTo(id: number | null): void {
    marqueeIds = [];
    if (inSpace()) space3d?.hold(id);
    else { selectedId = id; space3d?.select(id); }
    setRing(id);
    if (id !== null) { keepInView(id); tell(pointSaid(id)); }
  }

  /** Moves the plane until a point is on the part of the canvas that is free. */
  function keepInView(id: number): void {
    const at = mode === '2d' ? positions.get(id) : undefined;
    if (!at) return;
    const { x, y } = screenAt(at), [left, right, top, bottom] = freeRoom();
    const dx = Math.max(left - x, Math.min(0, canvas.clientWidth - right - x)), dy = Math.max(top - y, Math.min(0, canvas.clientHeight - bottom - y));
    if (dx || dy) glideTo({ ...view, x: view.x + dx, y: view.y + dy });
  }

  function canvasFocus(event: FocusEvent): void {
    // By a press of the pointer it is the canvas that is taken, not a point; and coming back to the window changes nothing.
    if (ringAt !== null || !(event.currentTarget as HTMLElement).matches(':focus-visible')) return;
    const stops = keyStops();
    if (stops.length) goTo(stops[backwards ? stops.length - 1 : 0]);
  }

  function canvasBlur(event: FocusEvent): void {
    if (document.activeElement === event.currentTarget) return; // the window lost it, not the canvas
    keys.settle();
    if (ringAt !== null) { if (embedded) goTo(null); else setRing(null); }
  }

  function canvasKey(event: KeyboardEvent): void {
    const target = event.target as HTMLElement, onCanvas = target.classList?.contains('geometry-canvas') || target.classList?.contains('space3d');
    backwards = event.shiftKey;
    if (!ready || landing || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === 'Tab' && onCanvas) {
      const stops = keyStops(), k = stops.indexOf(keyAt() ?? NaN);
      const next = k < 0 ? undefined : stops[k + (event.shiftKey ? -1 : 1)];
      // After the last point the key goes on to what comes after the canvas.
      if (next !== undefined) { event.preventDefault(); goTo(next); }
    } else if (event.key === 'Escape' && onCanvas) {
      if (embedded) goTo(null); else setRing(null);
    } else if (ARROWS[event.key] && !(presenting && STEP_KEYS[event.key]) && (onCanvas || target === document.body) && keys.press(event.key, event.shiftKey)) event.preventDefault();
  }

  /** What the arrows move: the selection as one, or the selected point. */
  function takeByKeys(): Held | null {
    if (!engine) return null;
    const from = engine, id = keyAt(), solve = () => { if (snapshot.constraints?.length) from.live_solve(); refreshGeometry(); };
    const one = id !== null && keyStops().includes(id);
    if (one) setRing(id);
    if (inSpace()) return id === null || one ? space3d?.takeByKeys(tell) ?? null : null;
    /** `dx`, `dy` pixels on, or the next node of the grid where points keep to it. */
    const beside = (grid: boolean) => ([x, y]: number[], dx: number, dy: number): number[] => {
      const scale = WORLD_SCALE * view.zoom;
      return grid && gridSnap && canSnapGrid && !slant ? [...from.next_on_grid(x, y, dx / scale, -dy / scale, GRID_STEP)] : snapWorld(x + dx / scale, y - dy / scale, id, true);
    };
    if (marqueeIds.length && family === 'euclidean' && mode === '2d') {
      const ids = marqueeIds, [moving, held] = from.movable(ids);
      if (!moving) return null;
      from.begin_action();
      let by = [0, 0];
      return {
        at: () => by,
        beside: beside(true),
        put: (to) => { from.move_many(ids, to[0], to[1]); by = to; solve(); },
        done: () => { group = { ids, grip: { x: 0, y: 0 }, onPoint: false, by: { x: by[0], y: by[1] }, note: held ? ` · ${held} fixed or locked` : '' }; dropGroup(); tell(status); },
      };
    }
    if (!one) return null;
    from.begin_action();
    return {
      at: () => { const p = positions.get(id); return p ? [p.x, p.y] : [0, 0]; },
      // In a finite plane an arrow goes to the next place.
      beside: traits.finite ? ([x, y], dx, dy) => [...from.finite_nearest(x + Math.sign(dx), y - Math.sign(dy))] : mode === '3d' ? (at, dx, dy) => space3d?.besideOnGlobe(at, dx, dy) ?? at : beside(snapshot.objects.find((o) => o.id === id)?.kind.type === 'point'),
      put: ([x, y]) => { from.move_point(id, x, y); solve(); },
      done: ([x, y]) => { draggingId = id; lastDrag = { x, y }; finishPointer(); keepInView(id); tell(pointSaid(id)); },
      jumps: mode === '3d' || !!traits.finite,
    };
  }

  // --- Keyboard shortcuts ---
  let keysOpen = false;
  const KEYS: [string, string][] = [
    ['Space + drag', 'Pan (also middle or right drag)'], ['Scroll, + , −', 'Zoom'], ['0', 'Fit to the construction'],
    ['Ctrl K', 'Command palette'], ['Right click', 'Actions on an object'], ['Ctrl D', 'Duplicate the selection'],
    ['Ctrl Z', 'Undo'], ['Ctrl Y', 'Redo'], ['Ctrl S', 'Save'], ['Ctrl A', 'Select all'], ['Delete', 'Delete the selection'],
    ['Esc', 'Cancel'], ['Tab', 'Go from point to point on the canvas'], ['← ↑ ↓ →', 'Move the point or the selection by 10 pixels, with ⇧ by 1, or to the next node of the grid'], ['Enter', 'Finish a polygon'], ['→ ←', 'While presenting: play the next step, go back a step'], ['⇧ drag', 'Select an area'], ['G', 'Snap to grid'], ['O', 'Snap to objects'],
    ['⇧ G', 'Grid'], ['⇧ A', 'Axes'], ['⇧ K', 'Open or fold the curvature panel'], ['?', 'This list'],
  ];
  /** The tool of a key: two tools may share one where only one of them is to be had. */
  const keyed = (key: string) => TOOL_META.find((item) => item.shortcut.toLowerCase() === key && !SPACE_ONLY.includes(item.id) && toolAvailable(family, item.id, place));
  const TOOL_KEYS = TOOL_META.filter((item) => item.shortcut);

  // --- Reference of the formula language ---
  interface DocEntry { name: string; aliases: string[]; signature: string; doc: string; }
  let referenceOpen = false;
  $: if (traits.paper) referenceOpen = false; // functions are not drawn there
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
      formulaError = check.ok || !formula.trim() || sliderIn(formula) ? '' : `${check.message}${check.suggestion ? ` — did you mean ${check.suggestion}?` : ''}`;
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
      const slider = sliderIn(formula);
      if (slider) {
        engine.add_slider(slider.name, slider.value, slider.min, slider.max, slider.step);
        suggestions = [];
        slidersChanged();
        refresh();
        status = `Slider ${slider.name} from ${slider.min} to ${slider.max}${slider.step ? ` in steps of ${slider.step}` : ''}`;
        return;
      }
      selectedId = engine.add_formula(formula);
      suggestions = [];
      formulaError = '';
      refresh();
      const last = snapshot.objects.find((o) => o.id === selectedId);
      status = last?.kind.type === 'point_at' ? `Point ${objectTitle(last)} at (${last.kind.data.x}, ${last.kind.data.y})`
        : last && isInequality(last) ? `Region of ${formula}` : formula.includes('=') && !/^\s*(y|\w+\(x\))\s*=/.test(formula) ? `Curve ${formula}` : `Graph of ${formula}`;
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  // --- What the presentation timeline shows now ---
  let presentation: Presentation;
  let presenting = false;
  /** While presenting, these go from step to step, as do the two buttons of a clicker. */
  const STEP_KEYS: Record<string, 1 | -1> = { ArrowRight: 1, PageDown: 1, ArrowLeft: -1, PageUp: -1 };
  let presentHeight = 0;
  let presentTime = 0;
  let timelineAlpha: Map<number, number> | null = null;
  let timelineHighlight: number[] = [];
  let timelineDraw: Map<number, number> | null = null;
  let timelineIndicate: Map<number, number> | null = null;

  /** The sliders as they were before presenting, so leaving the presentation puts them back. */
  let baseParameters: ParameterInfo[] = [];

  let lastDrag: { x: number; y: number } | null = null;
  let picked: number[] = [];
  let createdByTool: number[] = [];
  /** How many of the picked are mirrors, once a figure for a limit set is picked after them; without one the mirrors themselves are repeated. */
  let mirrorCount: number | null = null;
  /** The Möbius maps beside the mirrors, each three points and their three images, and the points of the one that is being chosen. */
  let maps: number[][] = [], mapPoints: number[] | null = null;
  let angleDegrees = 90;
  let rapidityValue = 0.5;
  /** A number or a formula of sliders, such as 2k. */
  let dilationFactor = '2';
  let radiusValue = 2;
  let sidesValue = 5;
  let distanceValue = 3;
  let solveReport: SolveReport | null = null;
  // In 3D the three tools that need a number take it from the same boxes; those of a cone and of round solids have boxes of their own.
  const PARAM_3D: Partial<Record<Tool, 'angle' | 'factor' | 'radius' | 'half' | 'tilt' | 'base' | 'radii' | 'turning'>> = { rotate: 'angle', dilate: 'factor', circle_radius: 'radius', cone: 'half', tilted_plane: 'tilt', cylinder: 'base', solid_cone: 'base', frustum: 'radii', revolution: 'turning' };
  /** The angles of a cone and of a plane on it, in degrees: numbers or formulas of the sliders. */
  let halfAngle = '30', tiltAngle = '40';
  /** The radii of a cylinder, cone or frustum, and the graph a solid of revolution is made of. */
  let baseRadius = '2', topRadius = '1';
  let revolved = { expression: 'sqrt(x)', from: '0', to: '4', degrees: '360' };
  let spaceCone = false;
  $: multi = mode === '3d' && !round ? (PARAM_3D[tool] ? ({ param: PARAM_3D[tool] } as unknown as MultiTool) : null) : (MULTI_TOOLS[tool] ?? null);
  /** Whether a tool that takes any number of things has enough of them. */
  $: enough = (tool === 'polygon' && picked.length >= 3) || (tool === 'limit_set' ? !mapPoints && (maps.length > 0 || picked.length >= 2) : ofMany(tool) && picked.length >= 2);
  const pickCount = (spec: MultiTool) => (spec.picks.length ? spec.picks.length : Infinity);

  function resetPicks(): void { picked = []; createdByTool = []; anchorId = null; areaFrom = null; mirrorCount = null; maps = []; mapPoints = null; }
  /** The mirrors of a limit set are all there: what is picked from now on is repeated by them. */
  function pickFigure(): void {
    mirrorCount = picked.length;
    status = 'Choose what the mirrors repeat: points, circles, lines, segments or polygons';
  }
  /** One more Möbius map for a limit set: the next six points are for it. */
  function pickMap(): void {
    mapPoints = [];
    status = 'A Möbius map: choose the first of three points, and after them where each one goes';
  }

  function applyMulti(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    if (!engine) return;
    const spec = MULTI_TOOLS[tool];
    if (tool === 'tangent_at') { tangentAtClick(position, pointId); return; }
    const expected = mapPoints ? 'point' : spec.picks[picked.length] ?? (tool === 'limit_set' ? (mirrorCount === null ? 'curve' : 'any') : 'point');
    const hitCurve = () => curveAt(position);
    // A car is chosen anywhere on it.
    if (family === 'car' && expected === 'point' && pointId === null) {
      const car = curveAt(position, 9, isCar);
      if (car !== null) pointId = (snapshot.objects.find((o) => o.id === car) as BuiltObject).kind.data.of[0];
    }
    let target = expected === 'point' ? pointId : expected === 'any' ? (pointId ?? hitCurve()) : expected === 'vector' ? curveAt(position, 8, isVector) : expected === 'line' ? curveAt(position, 8, isStraight) : tool === 'turn_round' ? curveAt(position, 8, canTurn) ?? hitCurve() : hitCurve();
    try {
      // A polygon is closed by clicking its first vertex again.
      if (enough && tool !== 'limit_set' && target !== null && target === picked[0]) { finishMulti(); return; }
      if (target === null && expected !== 'curve' && expected !== 'line' && expected !== 'vector') {
        if (outsideDisk(position.world)) { status = DISK_HINT; return; }
        const [x, y] = snapWorld(position.world.x, position.world.y, null);
        target = engine.add_point(x, y);
        createdByTool.push(target);
        refresh();
        pulseAt({ x, y });
      }
      if (target === null && expected === 'vector') { status = 'Click a vector: draw one with the Vector tool'; return; }
      if (target === null) { status = spec.noun === 'measurement' || tool === 'turn_round' ? spec.prompts[Math.min(picked.length, spec.prompts.length - 1)] : 'Click a line, segment or ray'; return; }
      // The image of a point can be one of the points themselves.
      if (mapPoints ? mapPoints.includes(target, mapPoints.length < 3 ? 0 : 3) : picked.includes(target, mirrorCount ?? 0)) { status = 'Choose a different object'; return; }
      if (mapPoints?.length === 5) { maps = [...maps, [...mapPoints, target]]; mapPoints = null; }
      else if (mapPoints) mapPoints = [...mapPoints, target];
      else picked = [...picked, target];
      selectedId = target;
      anchorId = target;
      if (picked.length >= (tool === 'limit_set' ? 8 + (mirrorCount ?? -maps.length) : ofMany(tool) ? 64 : pickCount(spec))) { finishMulti(); return; }
      status = `#${target} chosen · ${mapPoints ? MULTI_TOOLS.mobius_map.prompts[1 + mapPoints.length] : mirrorCount === null && maps.length ? 'choose a mirror, add another map, or press Enter when they are all' : mirrorCount === null ? spec.prompts[Math.min(picked.length, spec.prompts.length - 1)] : 'choose more to repeat, or press Enter when that is all'}`;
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
  function carryOver(e: PnmEngine, id: number, move: (point: number) => number, scale?: string): number {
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
      case 'paper_edge': {
        const corners = snapshot.objects.flatMap((o) => (o.kind.type === 'paper_corner' ? [{ id: o.id, at: o.kind.data.index }] : [])).sort((a, b) => a.at - b.at);
        return e.add_segment(image(corners[k.data.index].id), image(corners[(k.data.index + 1) % corners.length].id));
      }
      case 'line': return e.add_line(image(k.data.start), image(k.data.end));
      case 'ray': return e.add_ray(image(k.data.start), image(k.data.through));
      case 'polygon': return e.add_polygon(k.data.vertices.map(image));
      case 'circle': return e.add_circle(image(k.data.center), image(k.data.through));
      case 'circle_radius': {
        const by = Number(scale ?? 1);
        if (!Number.isFinite(by)) throw new Error('A circle given by its radius is scaled by a plain number only');
        return e.add_circle_radius(image(k.data.center), k.data.radius * by);
      }
      default: throw new Error('Only points, segments, lines, rays, polygons and circles can be transformed as a whole');
    }
  }

  /** Adds what only inversive geometry has, in one undo step, and returns the last. */
  function addInversive(e: PnmEngine, ...kinds: InversiveObject['kind'][]): number {
    const made = e.add_inversive(JSON.stringify(kinds));
    createdByTool.push(...made);
    return made[made.length - 1];
  }

  /** Tangent at a point of a curve: click a point that is attached to a circle, conic or graph, or click the curve itself and a point is put there. */
  function tangentAtClick(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    if (!engine) return;
    const attached = pointId !== null && snapshot.objects.some((o) => o.id === pointId && o.kind.type === 'point_on');
    if (attached) { picked = [pointId!]; finishMulti(); return; }
    const host = curveAt(position);
    if (host === null) { status = 'Click a circle, conic or graph, or a point on one'; return; }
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
      const param = spec.param === 'angle' ? angleDegrees : spec.param === 'radius' ? radiusValue : spec.param === 'distance' ? distanceValue : spec.param === 'sides' ? sidesValue : spec.param === 'rapidity' ? rapidityValue : 0;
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
      status = `Created ${spec.noun} #${selectedId}`;
      resetPicks();
      cursorWorld = null;
      refresh();
      if (spec.done) status = spec.done(used);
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

  /** The angles of a plane whose lines are straight. */
  let angleCache: { snapshot: Construction; positions: PointPositions; angles: ReturnType<typeof readHyperbolicAngles> } | null = null;
  let gridCache: { key: string; grid: Float64Array; polar: Float64Array } | null = null;

  /** The grid of the curved plane out to the far corner of the screen, and its rim where the picture has one that is `round`. */
  function bentPlane(round: boolean): BentPlane {
    const rect = canvas.getBoundingClientRect();
    const scale = WORLD_SCALE * view.zoom;
    const extent = Math.ceil(Math.hypot(rect.width / 2 + Math.abs(view.x), rect.height / 2 + Math.abs(view.y)) / scale);
    // Both grids are kept while one gives way to the other; only the one in use is made otherwise.
    const key = `${documentK} ${engine!.curvature_rim()} ${extent} ${view.zoom} ${polarP > 0} ${polarP < 1} ${model} ${turned}`;
    if (gridCache?.key !== key) gridCache = { key, grid: polarP < 1 ? engine!.curvature_grid(extent, scale) : new Float64Array(0), polar: polarP > 0 ? engine!.curvature_polar_grid(extent, scale) : new Float64Array(0) };
    return { grid: gridCache.grid, polar: gridCache.polar, polarMix: polarP, rim: round ? (documentK < 0 ? -1 : 1) * (engine!.curvature_rim() ?? 0) : 0, k: documentK, closed: round && family === 'elliptic' };
  }

  /** The rectangle of a glued surface and the copies of it that reach the screen. */
  function gluedView(): GluedView {
    const [width, height, twisted, strip] = engine!.glued_domain();
    const middle = (a: { x: number; y: number }, b: { x: number; y: number }) => { const [x, y] = engine!.glued_middle(a.x, a.y, b.x, b.y); return { x, y }; };
    return { width, height, twisted: !!twisted, strip: !!strip, middle };
  }

  let mcCache: { snapshot: Construction; positions: PointPositions; zoom: number; measured: Map<number, MeasureValue> } | null = null;
  let hcCache: { snapshot: Construction; positions: PointPositions; zoom: number; runs: Map<number, Float64Array>; finite: LatticeFigure | null } | null = null;
  /** The curves of a Cayley–Klein chart cut to the view, cut again only when the view moves. */
  let clipCache: { runs: Map<number, Float64Array>; key: string; clipped: Map<number, Float64Array> } | null = null;
  /** What the copies of a kaleidoscope are drawn from: the figure, anew when it changes, and the copies, when the view does. */
  let figureCache: { snapshot: Construction; positions: PointPositions; fine: number; runs: Map<number, Float64Array>; fills: [Map<number, Float64Array>, Map<number, Float64Array>] } | null = null;
  let copyCache: { snapshot: Construction; key: string; copies: Float32Array } | null = null;
  /** The kaleidoscope that is seen: its copies spread out from the figure, and draw back to it before another takes its place. */
  let wheel: { of: string; spread: number; tiles: number; seen: Kaleidoscope | null; plane: string } = { of: '', spread: 0, tiles: 0, seen: null, plane: '' };
  const SPREAD_MS = 1500, GATHER_MS = 420;
  /** As far as copies are seen on a hyperbolic surface in 3D. */
  const SPACE_FAR = 5;
  const wheelOf = () => { const s = snapshot.geometry?.symmetry; return s ? `${s.p}|${s.q}|${!!s.turns}` : ''; };
  /** Moves the copies on their way; true while they are moving. */
  function turnWheel(dt: number): boolean {
    const goal = wheelOf(), plane = family;
    // Another plane has no room for them.
    if (wheel.of !== goal && (wheel.spread <= 0 || wheel.plane !== plane)) wheel = { ...wheel, of: goal, spread: 0, seen: null, plane };
    const to = goal && wheel.of === goal ? 1 : 0, tiles = goal ? (snapshot.geometry!.symmetry!.plain ? 0 : 1) : wheel.tiles;
    if (!goal && !wheel.of) { wheel.tiles = 0; return false; }
    if (wheel.spread === to && wheel.tiles === tiles) return wheel.of !== goal;
    if (wheel.spread === 0 && to) wheel.tiles = tiles;
    wheel.spread = to > wheel.spread ? Math.min(1, wheel.spread + dt / SPREAD_MS) : Math.max(to, wheel.spread - dt / GATHER_MS);
    wheel.tiles = tiles > wheel.tiles ? Math.min(1, wheel.tiles + dt / 420) : Math.max(tiles, wheel.tiles - dt / 260);
    if (to) {
      engine?.set_symmetry_front(frontOf(family === 'spherical' ? Math.PI : SPACE_FAR));
      if (onGlobe) space3d?.sync(false);
    }
    return true;
  }
  /** The part of the drawing on the screen: `[x0, y0, x1, y1]`. */
  const visibleWorld = (): number[] => {
    const scale = WORLD_SCALE * view.zoom, left = -(canvas.clientWidth / 2 + view.x) / scale, top = (canvas.clientHeight / 2 + view.y) / scale;
    return [left, top - canvas.clientHeight / scale, left + canvas.clientWidth / scale, top];
  };
  /** How far from the figure they have come, out of the distance `far` of the farthest that is seen. */
  const frontOf = (far: number) => (wheel.spread >= 1 ? 1e9 : (far + 2 * FRONT_BAND) * wheel.spread ** 2 * (3 - 2 * wheel.spread));
  /** The kaleidoscope as it is drawn now, or null when there is none to be seen. */
  function kaleidoscopeNow(): Kaleidoscope | null {
    const symmetry = snapshot.geometry?.symmetry;
    if (!engine || wheel.plane !== family) return null;
    if (!symmetry || wheel.of !== wheelOf()) return wheel.seen && wheel.spread > 0 ? { ...wheel.seen, front: frontOf(farthest(wheel.seen.copies)), tiles: wheel.tiles } : null;
    const width = canvas.clientWidth, height = canvas.clientHeight, scale = WORLD_SCALE * view.zoom, weights = engine.view_weights();
    const key = [view.x, view.y, view.zoom, width, height, ...weights].join();
    if (copyCache?.snapshot !== snapshot || copyCache.key !== key) {
      copyCache = { snapshot, key, copies: engine.symmetry_copies(visibleWorld(), scale, LEAST_COPY, MOST_COPIES) };
    }
    const front = frontOf(wheel.spread < 1 ? farthest(copyCache.copies) : 0);
    // The largest copy decides how finely the figure is cut.
    const fine = Math.min(3, Math.max(0, Math.ceil(Math.log((copyCache.copies[10] ?? 1) / FINEST) / Math.log(4)))), step = .15 / 2 ** fine;
    if (figureCache?.snapshot !== snapshot || figureCache.positions !== positions || figureCache.fine !== fine) {
      figureCache = { snapshot, positions, fine, runs: readPacked(engine.symmetry_runs(step)), fills: [readPacked(engine.symmetry_fills(step, 8)), readPacked(engine.symmetry_fills(.6, 3))] };
    }
    wheel.seen = { k: engine.symmetry_curvature(symmetry.p, symmetry.q), tile: engine.symmetry_tile(), copies: copyCache.copies, runs: figureCache.runs, fills: figureCache.fills, fine, weights, front, tiles: wheel.tiles,
      plainly: (most) => readPacked(engine!.symmetry_lines(visibleWorld(), scale, most, front)) };
    return wheel.seen;
  }
  function farthest(copies: Float32Array): number {
    let far = 0;
    for (let i = 11; i < copies.length; i += COPY_NUMBERS) far = Math.max(far, copies[i]);
    return far;
  }
  // What the model shown needs said about it: its boundary, which points are at infinity, what it leaves out.
  let modelBoundary: 'circle' | 'axis' | Float64Array = 'circle';
  let idealPoints = new Set<number>();
  let modelNote = '';

  /** Whether the flat canvas has gone out of sight behind the 3D view: from then on it is not drawn, until it comes back. */
  let flatAsleep = false;
  $: if (mode !== '3d' && flatAsleep) { flatAsleep = false; kick(); }

  /** The picture of a finite plane, on its way to what the engine says. */
  let lattice = new Lattice();
  let latticeAt = 0;
  /** A finite plane with the line or circle whose second point is still being chosen. */
  let choosing: { of: LatticeFigure; key: string; figure: LatticeFigure } | null = null;
  function latticeFigure(of: LatticeFigure): LatticeFigure {
    const from = anchorId === null ? undefined : positions.get(anchorId);
    if (!from || !cursorWorld || (tool !== 'line' && tool !== 'circle')) return of;
    const [x, y] = engine!.finite_nearest(cursorWorld.x, cursorWorld.y), key = [tool, from.x, from.y, x, y].join();
    if (choosing?.of !== of || choosing.key !== key) {
      const found = engine!.finite_preview(tool === 'circle', from.x, from.y, x, y), end = 1 + found[0];
      choosing = { of, key, figure: { p: of.p, strokes: new Map([...of.strokes, [CHOOSING, found.subarray(1, end)]]), dots: new Map([...of.dots, [CHOOSING, found.subarray(end)]]) } };
    }
    return choosing.figure;
  }
  /** Whether the tool takes a point next, and makes one where there is none. */
  const wantsPoint = () => tool === 'point' || !!mapPoints || (TWO_STEP_TOOLS[tool]?.picks[anchorId === null ? 0 : 1] ?? MULTI_TOOLS[tool]?.picks[picked.length]) === 'point';
  /** The place the pointer would put a point on. */
  function aimed(): Vec2 | null {
    if (!pointerAt || mode === '3d' || !wantsPoint()) return null;
    const scale = WORLD_SCALE * view.zoom, world = { x: (pointerAt.x - canvas.clientWidth / 2 - view.x) / scale, y: (canvas.clientHeight / 2 + view.y - pointerAt.y) / scale };
    if (outsideDisk(world)) return null;
    const [x, y] = engine!.finite_nearest(world.x, world.y);
    return { x, y };
  }
  function followLattice(): void {
    const figure = traits.finite && hcCache?.finite ? latticeFigure(hcCache.finite) : null;
    setLattice(figure, figure && lattice);
    if (!figure) { if (lattice.side) lattice = new Lattice(); return; }
    const now = performance.now(), ids = new Set(snapshot.objects.map((o) => o.id));
    const moving = lattice.follow(figure, (id) => ids.has(id), positions, mcCache!.measured, aimed(), Math.min(48, latticeAt ? now - latticeAt : 16));
    latticeAt = moving ? now : 0;
    setMeasurements(new Map([...mcCache!.measured].map(([id, value]) => [id, { ...value, ...lattice.anchors.get(id) }])));
    if (moving) kick();
  }

  function redraw(): void {
    // Behind the landing page the canvas is invisible: drawing a large draft there only kept the display busy
    // for seconds, and the click on the origin waited for it. Entering the canvas draws it.
    if (!canvas || !engine || landing || (flatAsleep && mode === '3d')) return;
    markInfinity();
    let preview: Preview | null = null;
    const anchor = anchorId === null ? null : positions.get(anchorId);
    if (anchor && cursorWorld && !traits.finite && (tool === 'line' || tool === 'segment' || tool === 'ray' || tool === 'circle')) {
      preview = { kind: tool, from: anchor, to: (hoverId !== null && positions.get(hoverId)) || cursorWorld };
      if (traits.glued) {
        // The engine takes the short way round and cuts the guide at the sides of the rectangle.
        const [wide, high] = engine.glued_domain();
        const within = (value: number, size: number) => Math.max(-size / 2, Math.min(size / 2, value));
        const [tx, ty] = snapWorld(within(preview.to.x, wide), within(preview.to.y, high), null);
        const run = riemann ? engine.riemann_preview(anchor.x, anchor.y, tx, ty, tool, WORLD_SCALE * view.zoom) : engine.glued_preview(tool, anchor.x, anchor.y, tx, ty);
        preview = run.length ? { ...preview, to: { x: tx, y: ty }, geodesic: run } : null;
      } else if (traits.net) {
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.glued_preview(tool, anchor.x, anchor.y, tx, ty);
        preview = run.length ? { ...preview, to: { x: tx, y: ty }, geodesic: run } : null;
      } else if (riemann) {
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.riemann_preview(anchor.x, anchor.y, tx, ty, tool, WORLD_SCALE * view.zoom);
        preview = run.length ? { ...preview, to: { x: tx, y: ty }, geodesic: run } : null;
      } else if (curved && isOwn(family)) {
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.ask_plane('preview', new Float64Array([OWN_TOOLS.indexOf(tool), anchor.x, anchor.y, tx, ty]));
        preview = run.length ? { ...preview, to: { x: tx, y: ty }, geodesic: run } : null;
      } else if (inversive) {
        const place = (id: number | null, at: Vec2) => (id !== null && rim.has(id) ? [NaN, NaN] : [at.x, at.y]);
        const run = engine.inversive_preview([...place(anchorId, anchor), ...place(hoverId, preview.to)], tool, WORLD_SCALE * view.zoom);
        preview = run.length ? { ...preview, geodesic: run } : null;
      } else if (curved && (!chart || conformal) && (tool === 'line' || tool === 'segment' || tool === 'ray')) {
        // The rubber band of a hyperbolic line is a geodesic, not a straight stroke; near the edge the cursor
        // lands on the boundary circle, where the line would end at infinity.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const to = { x: tx, y: ty };
        preview = { ...preview, to, geodesic: engine.hyperbolic_preview([anchor.x, anchor.y, to.x, to.y], tool, WORLD_SCALE * view.zoom, 0.25) };
      }
      if (preview && family === 'cayley_klein' && tool === 'circle') {
        // A circle of a Cayley–Klein plane is a conic of the chart, or two lines of simultaneous events.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.ck_circle_preview(anchor.x, anchor.y, tx, ty, WORLD_SCALE * view.zoom);
        preview = run.length ? { ...preview, geodesic: run } : null;
      } else if (preview && (normed || hilbert) && tool === 'circle') {
        // A circle of a normed plane is a copy of its unit circle; one of a Hilbert geometry stays inside the domain.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const run = engine.metric_circle_preview(anchor.x, anchor.y, tx, ty, WORLD_SCALE * view.zoom);
        preview = run.length ? { ...preview, geodesic: run } : null;
      } else if (preview && curved && !traits.glued && !traits.net && !riemann && !inversive && !isOwn(family) && tool === 'circle') {
        // The circle about the first point through the cursor is a smaller Euclidean circle in the disk; it exists only when it fits.
        const [tx, ty] = snapWorld(preview.to.x, preview.to.y, null);
        const ring = engine.hyperbolic_circle_preview([anchor.x, anchor.y, tx, ty], WORLD_SCALE * view.zoom);
        // Where the model draws a circle as something else, the outline comes as a polyline.
        preview = ring.length === 3 ? { ...preview, ring: { center: { x: ring[0], y: ring[1] }, radius: ring[2] } } : ring.length > 3 ? { ...preview, geodesic: ring } : null;
      }
    }
    const sheet = traits.paper ? paperNow() : null, folded = sheet?.folded ?? null;
    // A bent plane in its own disk or sphere draws its boundary from its curvature, and so does the Klein disk.
    const plain = mode === '2d' && (isDisk(model) ? !turning || isDisk(turning.from) : !turning && isPlain(family, model));
    setSphericalView(family === 'spherical' && !plain);
    setProjectiveDisk(projDisk);
    // The chart's line at infinity is a line like any other there, and opposite points of it are one too.
    setEllipticDisk(family === 'elliptic' || conformal);
    setAxisEnds(conformal ? engine.ck_axis_ends() : null);
    // Once flat, the plane still has the polar grid of the sphere for as long as the square one takes to come.
    setBentPlane(mode === '2d' && (traits.grid === 'bent' || (family === 'euclidean' && polarP > 0)) ? bentPlane(plain) : null);
    setGlued(traits.glued ? gluedView() : null);
    // A Cayley–Klein plane whose angles are boosts or shears is a spacetime too.
    const ckTime = family === 'cayley_klein' && documentT <= 0;
    if (curved && !ckTime) angleCache = null;
    else if (angleCache?.snapshot !== snapshot || angleCache.positions !== positions) angleCache = { snapshot, positions, angles: readHyperbolicAngles(snapshot.objects.some((o) => o.kind.type === 'angle' || o.kind.type === 'line_angle') ? engine.hyperbolic_angles() : []) };
    if (isSpacetime(family)) setSpacetime(new Map(), 0);
    else if (family !== 'minkowski' && !ckTime) setSpacetime(null);
    else {
      setSpacetime(angleCache!.angles, ckTime ? Math.sqrt(-documentT) : 1);
      // A circle of spacetime is a hyperbola: the rubber band comes from the engine.
      if (preview?.kind === 'circle' && family === 'minkowski') {
        const run = engine.minkowski_circle_preview(preview.from.x, preview.from.y, preview.to.x, preview.to.y);
        preview = run.length ? { ...preview, geodesic: run } : null;
      }
    }
    if (!curved) { setHyperbolicAngles(angleCache!.angles); setHyperbolicCurves(null); hcCache = null; clipCache = null; modelBoundary = 'circle'; idealPoints = new Set(); modelNote = ''; }
    else if (!hcCache || hcCache.snapshot !== snapshot || hcCache.positions !== positions || hcCache.zoom !== view.zoom) {
      // Tessellation depends only on the construction and the zoom, so panning and hovering reuse it.
      if (riemann) followSides(); else sides = null;
      if (family === 'car') followWays(); else ways = null;
      netCache = traits.net ? readNet() : null;
      const runs = readHyperbolicCurves(engine.hyperbolic_curves(WORLD_SCALE * view.zoom, 0.25));
      hcCache = { snapshot, positions, zoom: view.zoom, runs, finite: traits.finite ? { p: prime, strokes: runs, dots: readPacked(engine.finite_dots()) } : null };
      modelBoundary = hilbert ? engine.metric_boundary() : (isDisk(model) ? !turning || isDisk(turning.from) : !turning && isPlain(family, model)) || traits.glued || traits.net || traits.finite || isOwn(family) || (chart && !conformal) || riemann || inversive ? new Float64Array() : model === 'upper_half_plane' && !turning ? 'axis' : engine.model_boundary(WORLD_SCALE * view.zoom) ?? 'circle';
      // A point that was at infinity stays hollow while it fades away after being deleted.
      const present = new Set(snapshot.objects.map((o) => o.id));
      if (family === 'cayley_klein') {
        // Outside the absolute a point has no metric: drawn hollow, and said.
        const outside = engine.ck_outside();
        idealPoints = new Set(outside);
        modelNote = outside.length ? `${outside.length} ${outside.length === 1 ? 'point is' : 'points are'} outside the absolute: no distance or angle there` : '';
      } else if (riemann) {
        holes = [...readPacked(engine.riemann_holes())].map(([id, h]) => ({ id, x: h[0], y: h[1], mass: h[2], ring: h.subarray(3) }));
        idealPoints = new Set();
        modelNote = '';
      } else if (inversive) {
        idealPoints = new Set(rim.keys());
        modelNote = '';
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
    setPaper(sheet);
    // What is on folded paper is seen where the engine says it has come to.
    if (folded) { setHyperbolicCurves(new Map([...folded.strokes, ...[...folded.creases].map(([id, runs]) => [id, joined(runs.map(({ run }) => run))] as const)])); modelBoundary = NOWHERE; }
    if (hcCache) {
      // A Cayley–Klein chart sends its circles of simultaneous events as lines far longer than any screen: they
      // are cut to the view, again whenever the view moves. So are the rays of light among black holes, and the lines of
      // an inversive plane.
      if (inversive) idealPoints = new Set(rim.keys());
      const padic = family === 'padic';
      if (!chart && !riemann && !inversive && !padic && family !== 'laguerre') setHyperbolicCurves(hcCache.runs);
      else {
        const width = canvas.clientWidth, height = canvas.clientHeight, key = `${view.x}|${view.y}|${view.zoom}|${width}|${height}`;
        // Of a p-adic line there are deeper squares the closer one looks.
        const runs = () => (padic ? new Map([...hcCache!.runs, ...readHyperbolicCurves(engine!.ask_plane('squares', new Float64Array([WORLD_SCALE * view.zoom, ...visibleWorld()])))]) : hcCache!.runs);
        if (clipCache?.runs !== hcCache.runs || clipCache.key !== key) clipCache = { runs: hcCache.runs, key, clipped: clipRunsToView(runs(), view, width, height) };
        setHyperbolicCurves(clipCache.clipped);
      }
    }
    // Where time or space is open the rim runs out of any view, and a dashed stroke costs its whole length.
    setModelView(conformal && typeof modelBoundary !== 'string' ? clipToView(modelBoundary, view, canvas.clientWidth, canvas.clientHeight) : modelBoundary, idealPoints, modelNote);
    setHoles(riemann ? holes : [], place === 'strings');
    setKaleidoscope(kaleidoscopeNow());
    setNet(traits.net && netCache ? netCache.net : null, netCache?.twins, cutAt);
    setNeck(surfaceKind === 'wormhole' ? snapshot.geometry!.surface!.size : 0);
    setTint(riemann && tintP > 0 ? tintNow() : null);
    // On its first frame the picture with true angles is still the chart, whose grid is the square one.
    const angles = conformal ? (model === 'cayley_klein_conformal' ? turned : 1 - turned) : 0;
    setLightGrid(gridP > 0 ? (riemann ? lightGridNow() : inversive ? inversiveGridNow() : traits.grid === 'own' ? ownGridNow() : angles > 0 ? ckGridNow() : null) : null, conformal ? angles : 1);
    setDistanceShape(distanceNow(performance.now()));
    setAxisWays(slant && [slant.u, slant.v]);
    setAbsolute(absoluteRun(), absoluteP);
    setDual(dualNow(), dualP * dualP * (3 - 2 * dualP));
    followCone();
    if (!mcCache || mcCache.snapshot !== snapshot || mcCache.positions !== positions || mcCache.zoom !== view.zoom) {
      // Values change only with the construction; panning, zooming and hovering reuse them.
      const measured = snapshot.objects.some((o) => o.kind.type === 'measure' || o.kind.type === 'graph_area') ? readMeasurements(engine.measurements(WORLD_SCALE * view.zoom)) : new Map<number, MeasureValue>();
      for (const o of snapshot.objects) if ((o.kind.type === 'graph_area' || (o.kind.type === 'measure' && (o.kind.data.quantity === 'dot' || o.kind.data.quantity === 'ratio'))) && measured.has(o.id)) measured.get(o.id)!.name = engine.measure_name(o.id);
      if (inversive) for (const [id, [, imaginary]] of readRim(engine.cross_ratios())) { const value = measured.get(id); if (value) value.imaginary = imaginary; }
      const moved = mcCache?.snapshot !== snapshot || mcCache.positions !== positions;
      mcCache = { snapshot, positions, zoom: view.zoom, measured };
      setMeasurements(measured);
      if (moved) setNearest(snapshot.objects.some((o) => o.kind.type === 'nearest') ? readNearest(engine.nearest_regions()) : new Map());
      setCarried(snapshot.objects.some(isCarried) ? readCarried(engine.carried_arrows()) : NO_ARROWS);
    }
    followLattice();
    setCurveNames(besideCurves(namesToPlace(snapshot), 'curve_places'), WORLD_SCALE * view.zoom);
    setLineMarks(besideCurves(marksToPlace(snapshot), 'curve_marks'));
    setCircleGeometries(folded ? new Map() : circles);
    setArcGeometries(folded ? new Map() : arcs);
    setConicGeometries(folded ? new Map() : conics);
    setFunctionSampler((id, a, b, n) => { try { return engine?.function_samples(id, a, b, n) ?? null; } catch { return null; } });
    setImplicitSampler((id, x0, y0, x1, y1, cols, rows) => engine?.implicit_runs(id, x0, y0, x1, y1, cols, rows) ?? null);
    setAreaSampler((id, x0, y0, x1, y1, cols) => engine?.graph_area(id, x0, y0, x1, y1, cols) ?? null);
    setRegionSampler((ids, x0, y0, x1, y1, cols, rows) => engine?.region(new Uint32Array(ids), x0, y0, x1, y1, cols, rows) ?? null,
      (ids, x0, y0, x1, y1, cols, rows, gap) => engine?.region_texture(new Uint32Array(ids), x0, y0, x1, y1, cols, rows, gap) ?? null);
    const shown = folded ? folded.points : traits.finite ? lattice.places : morphedPositions(performance.now());
    drawConstruction(canvas, snapshot, shown, folded ? new Map() : straights, selectedId, { showGrid: gridP > 0 && !noGrid, showAxes: axesP > 0, bare: low, gridProgress: gridP, axesProgress: axesP, gridOf: `${family} ${place}`, ground: groundP > 0 && ground ? { share: eased(groundP), ...ground } : null }, view, new Set([...marqueeIds, ...timelineHighlight]), { hoverId, preview, pulses, reveals, sweeps, rounds, fades, ghosts: folded && paperShare ? [] : ghosts, pins: pins.draw(performance.now()), shadows: shadows3d, timeline: timelineAlpha ?? undefined, draw: timelineDraw ?? undefined, indicate: timelineIndicate ?? undefined, levels: litLevels(performance.now()), now: performance.now(), over: (context) => {
      const at = ring.id === null ? undefined : shown.get(ring.id);
      if (family === 'double_torus') drawSides(context, sidesNow(), screenAt);
      if (family === 'horizon') drawEdges(context, edgesNow(), screenAt, (run) => clipToView(run, view, canvas.clientWidth, canvas.clientHeight));
      drawShape(context);
      foldTool?.draw(context, screenAt, accent(), isManim());
      drawArrows(context);
      markTool?.draw(context, screenAt);
      cutTool?.draw(context, screenAt);
      drawCell(context);
      if (ring.draw(context, at ? screenAt(at) : null, accent())) kick();
    } });
    // What the drawing itself has set in motion, such as a name going to the other side of its curve.
    if (namesMoving(performance.now()) || gridTurning()) kick();
  }

  const NOWHERE = new Float64Array();
  /** The sheet of paper as it lies now, folded or opened out. */
  function paperNow(): PaperNow {
    const layers = foldTool?.layered() ?? null, one = layers === null && !!foldTool?.folding(), all = layers !== null || (!one && (paperShare > 0 || isCut)), folded = one || all ? readFolded(engine!.folded_view(unseen())) : null;
    placed = all ? folded!.points : null;
    return {
      faces: folded?.faces ?? [{ ring: engine!.paper_outline(), back: false, other: false, shade: 0 }], ink: paperInk(snapshot.geometry?.paper?.colours), folded, all, share: all ? layers ?? paperShare : foldTool?.share() ?? 0,
      creases: (all && !paperShare && layers === null ? null : folded?.creases) ?? marks.read(engine!, snapshot.objects, positions, performance.now()), shown: eased(creaseP), told: arrowOf && { id: arrowOf.id, share: eased(arrowP) }, two: twoP, tint: twoP > 0 && !all ? tintsNow() : [], checks: corners, stiff: all && pattern && !pattern.flat ? stiffNow() : [],
    };
  }

  /** Where the points are seen while everything is folded, for the pointer. */
  let placed: PointPositions | null = null;
  /** The corners round which the paper does not fold flat, where they have come to. */
  const stiffNow = (): Vec2[] => { const state = engine!.pattern_state(); return pairs(state, 2, state.length); };

  /** The part of the canvas that the panels leave free: how far it is from each edge, `[left, right, top, bottom]`. */
  function freeRoom(): number[] {
    const width = canvas.clientWidth, height = canvas.clientHeight, edge = (taken: number, size: number) => Math.min(taken, size / 5);
    const dock = embedded ? null : document.querySelector<HTMLElement>('.dock'), panel = embedded ? null : document.getElementById('bend-panel'), beside = low && panel;
    const above = !!dock && dock.offsetTop < height / 2, top = embedded ? 40 : above ? dock!.offsetTop + dock!.offsetHeight + 8 : 64;
    const bottom = Math.max(embedded && !parameters.length ? 40 : 84, dock && !above ? height - dock.offsetTop + 8 : 0, panel && !low ? height - panel.offsetTop + 8 : 0);
    return [edge(40, width), edge(beside ? width - beside.offsetLeft + 8 : showInspector && (width > 760 || low) ? 330 : 40, width), edge(top, height), edge(bottom, height)];
  }

  /** The places of the names of curves. */
  function besideCurves(wanted: number[], ask: 'curve_places' | 'curve_marks'): ArrayLike<number> {
    if (!wanted.length) return wanted;
    const width = canvas.clientWidth, height = canvas.clientHeight, scale = WORLD_SCALE * view.zoom, [left, right, top, bottom] = freeRoom();
    const x = (at: number) => (at - width / 2 - view.x) / scale, y = (at: number) => (height / 2 + view.y - at) / scale;
    return engine![ask](new Float64Array([x(left), y(height - bottom), x(width - right), y(top)]), scale, new Float64Array(wanted));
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
    if (viewTarget && journey?.to === viewTarget) {
      // Side by side with what else is on its way: at its pace, and growing by the same share from frame to frame.
      const { from, to, t0, ms } = journey, t = Math.min(1, (now - t0) / ms), s = eased(t);
      view = t < 1 ? { x: from.x + (to.x - from.x) * s, y: from.y + (to.y - from.y) * s, zoom: from.zoom * (to.zoom / from.zoom) ** s } : to;
      if (t < 1) busy = true; else viewTarget = journey = null;
    } else if (viewTarget) {
      const a = 1 - Math.exp(-dt / 90);
      const next = { x: view.x + (viewTarget.x - view.x) * a, y: view.y + (viewTarget.y - view.y) * a, zoom: view.zoom + (viewTarget.zoom - view.zoom) * a };
      const settled = Math.abs(viewTarget.x - next.x) < .25 && Math.abs(viewTarget.y - next.y) < .25 && Math.abs(viewTarget.zoom - next.zoom) < .0008;
      view = settled ? viewTarget : next;
      if (settled) viewTarget = null; else busy = true;
    }
    const tiled = snapshot.geometry?.symmetry && !snapshot.geometry.symmetry.plain;
    // The tiles of a kaleidoscope take the place of the grid.
    const gridTarget = (showGrid || family === 'padic') && !landing && !noGrid && !tiled ? 1 : 0, axesTarget = showAxes && !landing && !gridless ? 1 : 0, step = dt / 800;
    if (gridP !== gridTarget) { gridP = gridTarget > gridP ? Math.min(1, gridP + dt / GRID_MS) : Math.max(0, gridP - dt / GRID_MS); busy = true; }
    // The grid changes along with the curvature, not after it.
    const polarTarget = (bendGoal ?? documentK) > 0 ? 1 : 0;
    if (polarP !== polarTarget) { polarP = polarTarget > polarP ? Math.min(1, polarP + dt / 900) : Math.max(0, polarP - dt / 900); busy = true; }
    const absoluteTarget = showAbsolute && family === 'cayley_klein' && mode === '2d' ? 1 : 0;
    if (absoluteP !== absoluteTarget) { absoluteP = absoluteTarget > absoluteP ? Math.min(1, absoluteP + dt / 260) : Math.max(0, absoluteP - dt / 170); busy = true; }
    const dualTarget = showDual && proj && mode === '2d' ? 1 : 0;
    if (dualP !== dualTarget) { dualP = dualTarget > dualP ? Math.min(1, dualP + dt / 900) : Math.max(0, dualP - dt / 450); busy = true; }
    const tintTarget = tinted && riemann && place !== 'strings' ? 1 : 0;
    if (tintP !== tintTarget) { tintP = tintTarget > tintP ? Math.min(1, tintP + dt / 600) : Math.max(0, tintP - dt / 300); busy = true; }
    if (coneMoving(now)) busy = true;
    if (leaving || (spread && now - spread.t0 < RINGS_MS)) busy = true;
    if ((normed || hilbert || slant || shapes.shown) && followShape(dt)) busy = true;
    if (turnWheel(dt)) busy = true;
    if (groundTo !== null) { groundP = groundTo ? Math.min(1, groundP + dt / GROUND_MS) : Math.max(0, groundP - dt / GROUND_MS); busy = true; }
    if (axesP !== axesTarget) { axesP = axesTarget > axesP ? Math.min(1, axesP + step) : Math.max(0, axesP - step * .7); busy = true; }
    pulses = pulses.filter((pulse) => now - pulse.t0 < 1100);
    if (pulses.length) busy = true;
    for (const [id, start] of reveals) if (now - start > REVEAL_MS) reveals.delete(id);
    if (reveals.size) busy = true;
    for (const [id, start] of sweeps) if (now - start > SWEEP_MS) sweeps.delete(id);
    for (const [id, start] of rounds) if (now - start > ROUND_MS) rounds.delete(id);
    if (litFades.size) busy = true;
    if (sweeps.size || rounds.size) busy = true;
    for (const [id, start] of morphs) if (now - start > MORPH_MS) morphs.delete(id);
    if (morphs.size) busy = true;
    for (const [id, fade] of fades) if (now - fade.t0 > FADE_MS) fades.delete(id);
    if (fades.size || namesMoving(now)) busy = true;
    ghosts = ghosts.filter((ghost) => now - ghost.t0 < GHOST_MS);
    if (ghosts.length) busy = true;
    if (pins.step(now, dt, hoverId)) busy = true;
    if (glowMoving() || netMoving() || paperMoving()) busy = true;
    if (stepPaper(dt)) busy = true;
    if (foldTool) {
      const { paper, busy: turning } = foldTool.step(dt);
      if (paper && mode === '3d') space3d?.sync(false, true, true);
      if (turning) busy = true;
    }
    redraw();
    if (groundP === groundTo) { groundTo = null; if (groundP) setMode('3d'); else passing = null; }
    if (busy) kick(); else lastFrame = 0;
  }

  /** Remembers what is about to disappear so it can fade out instead of vanishing. */
  let texts = new Map<number, Vec2>();
  /** Why a text shows a `?`, or a formula as it was typed. */
  let textProblems = new Map<number, string>();
  /** Whether a text writes a value of something in space. */
  let spaceTexts = false;
  /** What the texts say, for the globe and for space, which have no place for them. */
  let textWords: { id: number; text: string; source?: string; color?: string }[] = [];
  function readTexts(): void {
    const flat = engine!.text_positions();
    texts = new Map();
    for (let i = 0; i + 2 < flat.length; i += 3) texts.set(flat[i], { x: flat[i + 1], y: flat[i + 2] });
    setTextPositions(texts);
    const live = liveTexts() ? JSON.parse(engine!.live_texts()) as [number, string, string | null, boolean][] : [];
    spaceTexts = live.some(([, , , space]) => space);
    const said = new Map(live.map(([id, shown]) => [id, shown]));
    for (const o of snapshot.objects) if (o.kind.type === 'text') setLiveText(o.id, said.get(o.id) ?? null);
    const formulas = new Map(snapshot.objects.flatMap((o) => (o.kind.type === 'text' && o.kind.data.math ? [[o.id, o.kind.data.content]] : [])));
    setFormulaTexts(formulas);
    textWords = snapshot.objects.flatMap((o) => (o.kind.type === 'text' && !o.hidden ? [{ id: o.id, text: said.get(o.id) ?? o.kind.data.content, source: formulas.get(o.id), color: o.style?.color }] : []));
    textProblems = new Map(live.flatMap(([id, , problem]) => (problem ? [[id, `? · ${problem}`]] : [])));
    for (const [id, source] of formulas) {
      const wrong = formulaProblem(id, source);
      if (wrong) textProblems.set(id, `A formula cannot be read: ${wrong}`);
    }
  }
  const liveTexts = () => snapshot.objects.some((o) => o.kind.type === 'text' && o.kind.data.live);
  /** What has been done in space may be a new value for a text, or a new name in it. */
  function spaceChanged(): void {
    scheduleSave();
    if (!engine) return;
    spaceItems = engine.space_item_count() + plane3d.length;
    if (!liveTexts()) return;
    snapshot = engine.snapshot();
    readTexts();
    kick();
  }
  /** Where the pointer took hold of the text being dragged, from its corner. */
  let textGrab: Vec2 | null = null;

  function captureGhost(ids: Iterable<number>): void {
    const wanted = new Set(ids);
    const objects = snapshot.objects.filter((object) => wanted.has(object.id));
    if (!objects.length) return;
    ghosts = [...ghosts, { t0: performance.now(), objects, positions, straights, circles, texts, shapes: curveShapes(), figure: wheel.seen ?? undefined }];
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
    const seen = seenPlaces();
    for (const object of snapshot.objects) {
      if (was.has(object.id)) continue;
      if (isPointObject(object)) pulseAt(seen.get(object.id)); else startReveal(object.id);
    }
  }

  function captureGhostFrom(objects: GeometryObject[]): void {
    if (!objects.length) return;
    ghosts = [...ghosts, { t0: performance.now(), objects, positions: oldMaps.positions, straights: oldMaps.straights, circles: oldMaps.circles, texts: oldMaps.texts, shapes: oldMaps.shapes, figure: wheel.seen ?? undefined }];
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

  /** Transformed points travel from their source to their image: a turn, a stretch, a flip or a slide. */
  const MORPH_MS = 1100;
  let morphs = new Map<number, number>();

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
      const to = positions.get(object.id);
      return to ? { x: src.x + (to.x - src.x) * e, y: src.y + (to.y - src.y) * e } : null;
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
  $: carryRound(selectedId);

  function startReveal(id: number | null): void {
    // The copies of a cell come in with the way they are folded.
    if (snapshot.objects.find((o) => o.id === id)?.kind.type === 'repeat') return;
    if (id === null) return;
    reveals.set(id, performance.now());
    carryRound(id);
    kick();
  }

  /** New objects: a line draws itself in, a point pulses. A whole file at once comes with the cross-fade instead. */
  const ARRIVALS_DRAWN = 64;
  function arrive(objects: GeometryObject[]): void {
    if (!objects.length || objects.length > ARRIVALS_DRAWN) return;
    const seen = seenPlaces();
    for (const object of objects) {
      // In the Manim theme a point grows in (its Create) instead of sending out rings.
      const pulses = isPointObject(object) && look === 'space';
      if (pulses) pulseAt(seen.get(object.id));
      // The circle that a point has grown to is drawn in like any other.
      if ((!pulses || family === 'laguerre') && !reveals.has(object.id)) startReveal(object.id);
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

  /** The tool stands on its family's button from now on. */
  function remember(id: DockItem): void {
    const group = groupOf(id);
    if (group) groupTool = { ...groupTool, [group.id]: id };
  }

  /** The tool of the space that was picked on a surface: it is taken up when the space is there. */
  let wanted: Tool | null = null;

  function setTool(next: Tool): void {
    if (next === 'infinity') { addInfinity(); return; }
    if (next === 'tropical_conic' || next === 'tropical_cubic') { addTropical(next === 'tropical_conic' ? [0, 0, 0, -2, 1, -2] : [0, 2, 2, 2, 3, 2, 0, 2, 2, 0]); return; }
    // Its key may be pressed where a sheet of paper has no such tool.
    if (traits.paper && !toolAvailable(family, next, place)) return;
    // These two go on from the paper as it lies.
    if (next !== 'select' && !(stack && (isFold(next) || next === 'cut'))) openSheet();
    if (mode === '3d' && round && hyper && SPACE_ONLY.includes(next)) { wanted = next; openGroup = null; switchSurface('ball'); return; }
    if (mode === '3d' && !round) {
      tool = next;
      remember(next);
      openGroup = null;
      status = (traits.paper ? next === 'mark' ? MARK_HINT : next === 'cut' ? CUT_HINT : isFold(next) ? foldTool?.hint(nthOf(next)) : null : null) ?? space3d?.useTool(next) ?? '';
      return;
    }
    tool = next;
    remember(next);
    openGroup = null;
    boxSelect = false;
    resetPicks();
    cursorWorld = null;
    status = next === 'select'
      ? 'Drag a point, or drag the canvas to move it'
      : next === 'point'
        ? 'Click the canvas to create a point'
        : next === 'function'
          ? 'Type a formula in x, an equation, inequalities, a point as (1, 2), or k = 2 for a slider, and press Enter'
          : next === 'graph_area' ? AREA_HINT
          : next === 'region_corners' ? 'Click the region that the inequalities have in common'
          : isFold(next) ? foldTool?.hint(nthOf(next)) ?? ''
          : next === 'mark' ? MARK_HINT
          : next === 'cut' ? CUT_HINT
          : next === 'text' ? 'Click to place a text' : MULTI_TOOLS[next]?.prompts[0] ?? TWO_STEP_TOOLS[next].first;
    // Points that are selected already are the ones meant.
    const meant = ofMany(next) ? marqueeIds.filter((id) => snapshot.objects.some((o) => o.id === id && isPointObject(o))).slice(0, 64) : [];
    if (meant.length >= 2) { picked = meant; marqueeIds = []; finishMulti(); }
  }

  const CUT_HINT = 'Draw a straight line across the paper: it is cut there through all its layers, and the smaller part falls off';
  const MARK_HINT = 'Tap a line, or the part of it between two others, to fold it for good as a mountain or a valley';
  const AREA_HINT = 'Click a graph where the region begins: a number, or a point on it';
  /** The graph a region is being made under, and where it begins. */
  let areaFrom: { graph: number; from: string } | null = null;
  /** An end of a region as a formula: a point it was given by, or the number near the click. */
  function areaEnd(position: { world: Vec2 }, pointId: number | null): string {
    const name = pointId === null ? undefined : snapshot.objects.find((o) => o.id === pointId)?.label;
    if (name && /^\p{L}[\p{L}\p{N}_]*$/u.test(name)) return `x(${name})`;
    const x = snapWorld(position.world.x, position.world.y, null)[0], scale = WORLD_SCALE * view.zoom;
    return Math.abs(x - Math.round(x)) * scale < 10 ? String(Math.round(x)) : String(Number(x.toFixed(Math.max(0, Math.ceil(Math.log10(scale))))));
  }
  /** Two clicks make a region: the first on a graph, where it begins, and the second where it ends. On another graph the second makes it the region between the two. */
  function pickArea(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    const graph = curveAt(position, 8, (o) => o.kind.type === 'function'), end = areaEnd(position, pointId);
    if (!areaFrom) {
      if (graph === null) { status = AREA_HINT; return; }
      areaFrom = { graph, from: end };
      anchorId = selectedId = graph;
      status = `From x = ${end} · click where it ends, on another graph for the region between the two`;
      redraw();
      return;
    }
    const data = { function: areaFrom.graph, ...(graph !== null && graph !== areaFrom.graph ? { other: graph } : {}), from: areaFrom.from, to: end };
    if (data.from === end) { status = 'The region ends where it begins: click another place'; return; }
    resetPicks();
    selectedId = engine!.add_graph_area(JSON.stringify({ type: 'graph_area', data }));
    refresh();
    startReveal(selectedId);
    if (!showInspector && canvas.clientWidth > 760) toggleInspector();
    status = `Region from ${data.from} to ${end} · its ends, its area and its sums are in Properties`;
  }

  interface Place { x: number; y: number; world: Vec2 }
  const screenAt = (world: Vec2): Place => ({ x: canvas.clientWidth / 2 + view.x + world.x * WORLD_SCALE * view.zoom, y: canvas.clientHeight / 2 + view.y - world.y * WORLD_SCALE * view.zoom, world });
  /** The copy of a kaleidoscope that is held: the matrix that leads from it to the figure, until the pointer lets go. */
  let heldCopy: Float64Array | null = null;
  /** How far, in pixels, a point held by its name is from the pointer (embedded, where names are not moved). */
  let nameGrip: Vec2 | null = null;
  /** Where the pointer is; on a copy that is held, the place of the figure it stands for. */
  function pointerPosition(event: PointerEvent): Place | null {
    const at = pointerPlace(event, nameGrip);
    if (!at || !heldCopy || !engine) return at;
    const [x, y] = engine.symmetry_moved(heldCopy, at.world.x, at.world.y);
    return screenAt({ x, y });
  }
  /** What of the figure a copy at this place shows, and the way from there to it; null where the figure itself is, or nothing. */
  function copyAt(at: Place, finger = false): { place: Place; deck: Float64Array } | null {
    if (!engine || !snapshot.geometry?.symmetry || !wheel.seen || wheel.spread < 1) return null;
    const w = canvas.clientWidth, h = canvas.clientHeight;
    const point = (p: Place, share: number) => hitTestPoint(snapshot, positions, p.x, p.y, w, h, (finger ? 22 : 12) * share, view);
    const curve = (p: Place, share: number) => hitTestCurve(snapshot, positions, straights, p.x, p.y, w, h, (finger ? 16 : 8) * share, view);
    if (point(at, 1) !== null || hitTestText(snapshot, at.x, at.y, w, h, view) !== null || hitTestMeasure(snapshot, at.x, at.y, w, h, view) !== null || curve(at, 1) !== null) return null;
    const found = engine.symmetry_sources(at.world.x, at.world.y);
    const places = Array.from({ length: found.length / 12 }, (_, i) => ({ place: screenAt({ x: found[12 * i], y: found[12 * i + 1] }), size: found[12 * i + 2], deck: found.subarray(12 * i + 3, 12 * i + 12) }));
    // The nearest first; a small copy is not caught from as far away as the figure is.
    for (const hits of [point, curve]) for (const share of [.35, .7, 1]) {
      const hit = places.find(({ place, size }) => hits(place, share * (size > 1 ? Math.sqrt(size) : size)) !== null);
      if (hit) return hit;
    }
    return null;
  }

  function pointerPlace(event: PointerEvent, shift: Vec2 | null = null): Place | null {
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    const x = event.clientX - rect.left + (shift?.x ?? 0);
    const y = event.clientY - rect.top + (shift?.y ?? 0);
    return {
      x,
      y,
      world: {
        x: (x - rect.width / 2 - view.x) / (WORLD_SCALE * view.zoom),
        y: (rect.height / 2 + view.y - y) / (WORLD_SCALE * view.zoom),
      },
    };
  }

  /** The object whose name is at a place of the screen. Embedded, a name stands for a point that can be dragged; other names are passed over. */
  function nameAt(at: Vec2): number | null {
    const among = embedded ? (object: GeometryObject) => draggable(object) && !layerBit(lockedLayers, object.layer) : undefined;
    return hitTestName(snapshot, positions, at.x, at.y, canvas.clientWidth, canvas.clientHeight, view, among);
  }

  /** Light follows the cursor; objects under it brighten; two-click tools show a rubber band. */
  function trackCursor(event: PointerEvent): void {
    let position = pointerPlace(event);
    if (!position) return;
    if (aura) aura.style.transform = `translate3d(${position.x}px, ${position.y}px, 0)`;
    if (panStart || marquee || draggingId !== null || pendingDrag || groupPress || group || nameGrab || shapeGrab || curveGrab || !engine) return;
    position = copyAt(position)?.place ?? position;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    pointerAt = event.pointerType === 'touch' ? null : { x: position.x, y: position.y };
    const first = hitTestPoint(snapshot, placed ?? positions, position.x, position.y, w, h, 12, view) ?? (tool === 'select' ? nameAt(position) : null);
    overShape = first === null && shapes.shown && tool === 'select' && shapes.at(position, 13, screenAt) !== null;
    if (shapes.shown) kick();
    const hit = overShape ? null : first ?? hitTestCurve(snapshot, positions, straights, position.x, position.y, w, h, 8, view) ?? (tool === 'select' ? hitTestArea(snapshot, position.x, position.y, w, h, view) : null);
    const cut = traits.net && hit === null ? hitTestCut(position.x, position.y, w, h, view) : null;
    const changed = hit !== hoverId || cut !== cutAt;
    hoverId = hit;
    cutAt = cut;
    if (changed) startSweep(hit);
    if (anchorId !== null) { cursorWorld = position.world; kick(); } else if (changed || (traits.finite && tool !== 'select')) kick();
  }

  function handlePointerDown(event: PointerEvent): void {
    settlePassing();
    settleTurn();
    settleModel();
    settleBend();
    if (!engine || !ready) return;
    if (event.button === 2) return; // the context menu's
    heldCopy = null;
    nameGrip = null;
    let position = pointerPosition(event);
    if (!position) return;
    if (event.pointerType === 'touch') {
      touches.set(event.pointerId, { x: event.clientX, y: event.clientY });
      if (touches.size >= 2) {
        // A second finger turns the press into a view gesture: drop whatever the first one began.
        pendingDrag = null;
        groupPress = curveGrab = null;
        marquee = null;
        panStart = null;
        foldTool?.release();
        markTool?.release();
        cutTool?.release();
        finishPointer();
        const [a, b] = [...touches.values()];
        gesture = { dist: Math.hypot(a.x - b.x, a.y - b.y) || 1, x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
        return;
      }
    }
    if (spacePressed || event.button === 1) {
      panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
      canvas.setPointerCapture(event.pointerId);
      canvas.classList.add('is-panning');
      event.preventDefault();
      return;
    }
    const finger = event.pointerType === 'touch';
    const copy = copyAt(position, finger);
    if (copy) { heldCopy = copy.deck; position = copy.place; }
    if (tool === 'cut') {
      if (stack || !openSheet()) cutTool!.down(position.world, finger);
      canvas.setPointerCapture(event.pointerId);
      return;
    }
    if (isFold(tool) || tool === 'mark') {
      if (!(!(isFold(tool) && asItLies()) && openSheet()) && !(isFold(tool) ? foldTool : markTool)!.down(position.world, finger)) {
        panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
        canvas.classList.add('is-panning');
      }
      canvas.setPointerCapture(event.pointerId);
      return;
    }
    if (tool !== 'select' && openSheet()) return;
    const pointId = hitTestPoint(snapshot, placed ?? positions, position.x, position.y, canvas.clientWidth, canvas.clientHeight, finger ? 22 : 12, view);

    if (tool === 'select') {
      textGrab = null;
      const named = pointId === null ? nameAt(position) : null;
      const first = pointId ?? hitTestText(snapshot, position.x, position.y, canvas.clientWidth, canvas.clientHeight, view) ?? hitTestMeasure(snapshot, position.x, position.y, canvas.clientWidth, canvas.clientHeight, view) ?? named;
      // The figure is taken first; then what shapes the plane it is in.
      const handle = first === null && shapes.shown ? shapes.at(position, finger ? 22 : 13, screenAt) : null;
      if (handle !== null) {
        takeShape(handle, position);
        canvas.setPointerCapture(event.pointerId);
        return;
      }
      const hit = first ?? hitTestCurve(snapshot, positions, straights, position.x, position.y, canvas.clientWidth, canvas.clientHeight, finger ? 16 : 8, view) ?? hitTestArea(snapshot, position.x, position.y, canvas.clientWidth, canvas.clientHeight, view);
      const hitObject = hit === null ? null : snapshot.objects.find((object) => object.id === hit) ?? null;
      if (hitObject?.kind.type === 'built' && PULLED[hitObject.kind.data.what] && !layerBit(lockedLayers, hitObject.layer)) {
        engine.begin_action();
        selectedId = hitObject.id;
        curveGrab = { id: hitObject.id, from: position.world };
        status = PULLED[hitObject.kind.data.what]!;
        canvas.setPointerCapture(event.pointerId);
        kick();
        return;
      }
      if (hitObject && family === 'euclidean' && marqueeIds.includes(hitObject.id)) {
        groupPress = { hit: hitObject.id, x: position.x, y: position.y, world: position.world };
        canvas.setPointerCapture(event.pointerId);
        return;
      }
      if (hitObject && hit === named && !embedded && !layerBit(lockedLayers, hitObject.layer)) {
        selectedId = hit;
        draggingId = null;
        nameGrab = { id: hitObject.id, x: position.x, y: position.y, from: hitObject.style?.name_offset ?? [0, 0], axes: nameAxes(hitObject), moved: false };
        canvas.setPointerCapture(event.pointerId);
        status = `Selected ${objectTitle(hitObject)} · drag its name to place it`;
      } else if (hitObject && draggable(hitObject) && layerBit(lockedLayers, hitObject.layer)) {
        selectedId = hit;
        draggingId = null;
        status = `Point #${hit} is on a locked layer`;
      } else if (hitObject && draggable(hitObject)) {
        selectedId = hit;
        engine.begin_action();
        draggingId = hit;
        const from = hit === named && !heldCopy ? positions.get(hit!) : undefined, scale = WORLD_SCALE * view.zoom;
        if (from) nameGrip = { x: (from.x - position.world.x) * scale, y: (position.world.y - from.y) * scale };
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
      } else if (hitObject && hitObject.kind.type !== 'graph_area') {
        selectedId = hit;
        draggingId = null;
        status = isPointObject(hitObject) ? `Point #${hit} is derived and moves with its parents` : `Selected ${objectTitle(hitObject)}`;
      } else {
        // The region under a graph is chosen where it is pressed, and lets the canvas be moved like an empty place.
        selectedId = hit;
        draggingId = null;
        marqueeIds = [];
        canvas.setPointerCapture(event.pointerId);
        if (boxSelect || event.shiftKey) {
          marquee = { x0: position.x, y0: position.y, x1: position.x, y1: position.y };
          status = 'Drag to select several objects';
        } else {
          panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
          canvas.classList.add('is-panning');
          status = hitObject ? `Selected ${objectTitle(hitObject)}` : 'Drag to move the canvas';
        }
      }
      if (hitObject) marqueeIds = [];
      redraw();
      return;
    }

    // Pressing a free point with a construction tool: wait to see whether it is a drag or a click.
    const pressed = pointId === null ? null : snapshot.objects.find((object) => object.id === pointId);
    if (pressed && draggable(pressed) && !layerBit(lockedLayers, pressed.layer)) {
      pendingDrag = { id: pressed.id, x: position.x, y: position.y, world: position.world, from: { x: event.clientX, y: event.clientY } };
      canvas.setPointerCapture(event.pointerId);
      return;
    }
    // The text tool moves focus to its words; the press must not take it away again.
    if (tool === 'text') event.preventDefault();
    applyTool(position, pointId);
  }

  /** On the globe the curve under the pointer comes from the 3D view; in the plane it is hit-tested on the canvas. */
  let globeHit: GlobeHit | null = null;
  function curveAt(position: { x: number; y: number }, tolerance = 8, among?: (object: GeometryObject) => boolean): number | null {
    // A flow is the ground the figure stands on, and no tool takes its ways for curves.
    const flow = snapshot.objects.find((o) => o.kind.type === 'flow')?.id;
    if (globeHit) return globeHit.curve === flow ? null : globeHit.curve;
    return hitTestCurve(flow === undefined && !among ? snapshot : { ...snapshot, objects: snapshot.objects.filter((o) => o.id !== flow && (!among || among(o))) }, positions, placed ? new Map() : straights, position.x, position.y, canvas.clientWidth, canvas.clientHeight, tolerance, view);
  }

  /**
   * The pointer on the globe drives the same tools as the plane: the spot under it is turned into a plane position
   * by the engine, and a point or curve under it is the one the 3D view found. Returns true when it took the press.
   */
  let globePress: { id: number; x: number; y: number; world: Vec2 | null } | null = null;
  /** The Riemann sphere while it is held: the direction that is under the pointer, and what the press was on. */
  let ballGrab: { at: number[]; press: GlobeHit; moved: boolean } | null = null;
  function globeEvent(phase: 'down' | 'move' | 'hover' | 'up' | 'click', hit: GlobeHit): boolean {
    if (!engine || !ready) return false;
    if (isFold(tool)) return foldInSpace(phase, hit);
    if (tool === 'mark') return markInSpace(phase, hit.world);
    if (tool === 'cut') return cutInSpace(phase, hit);
    if (paperShare > 0 && tool !== 'select' && (phase === 'down' || phase === 'click') && openSheet()) return true;
    if (phase === 'hover') return false;
    if (phase === 'down' || phase === 'click') settleSurface();
    if (phase !== 'move') heldCopy = null;
    // A dot of a line or circle of a finite plane belongs to it, and is no point of the figure.
    if (traits.finite && hit.point !== null && !snapshot.objects.some((o) => o.id === hit.point && isPointObject(o))) hit = { ...hit, point: null, curve: hit.point };
    if ((phase === 'down' || phase === 'click') && hit.world && hit.point === null && snapshot.geometry?.symmetry) {
      // A point of a copy stands for that of the figure.
      const found = engine.symmetry_point(hit.world.x, hit.world.y, .06);
      if (found.length) { heldCopy = found.subarray(1); hit = { ...hit, point: found[0], curve: null }; }
    }
    if (heldCopy && hit.world) {
      const [x, y] = engine.symmetry_moved(heldCopy, hit.world.x, hit.world.y);
      hit = { ...hit, world: { x, y } };
    }
    if (phase === 'down') {
      const object = hit.point === null ? null : snapshot.objects.find((o) => o.id === hit.point) ?? null;
      if (inversive && tool === 'select' && hit.at && object?.kind.type !== 'point') { settleGrowing(); ballGrab = { at: hit.at, press: hit, moved: false }; return true; }
      if (!object && takeRim(hit)) return true;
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
      if (rimGrab) { dragRim(hit); return true; }
      if (ballGrab) {
        ballGrab.moved ||= Math.hypot(hit.x - ballGrab.press.x, hit.y - ballGrab.press.y) >= 4;
        if (!ballGrab.moved || !hit.at) return true;
        engine.drag_ball(ballGrab.at, hit.at);
        ballGrab.at = hit.at;
        status = 'Turning the ball: the picture in the plane follows';
        refreshGeometry();
        return true;
      }
      if (globePress && Math.hypot(hit.x - globePress.x, hit.y - globePress.y) >= 5) {
        engine.begin_action();
        draggingId = selectedId = globePress.id;
        anchorId = null;
        globePress = null;
      }
      if (draggingId === null || !hit.world) return true;
      try {
        const [x, y] = traits.finite || traits.paper ? snapWorld(hit.world.x, hit.world.y, draggingId) : [hit.world.x, hit.world.y];
        engine.move_point(draggingId, x, y);
        lastDrag = { x, y };
        if (snapshot.constraints?.length) engine.live_solve();
        status = `Point #${draggingId}`;
        refreshGeometry();
      } catch (error) {
        status = error instanceof Error ? error.message : String(error);
      }
      return true;
    }
    if (phase === 'up') {
      if (rimGrab) { rimGrab = rimMarks.held = null; refresh(); return true; }
      const grab = ballGrab;
      ballGrab = null;
      if (grab) { if (grab.moved) refresh(); else globeEvent('click', grab.press); return true; }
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
      status = object ? (isPointObject(object) && object.kind.type !== 'point' ? `Point #${id} is derived and moves with its parents` : `Selected ${objectTitle(object)}`) : onSurface || traits.sheet ? 'Drag to turn the view' : 'Drag to turn the globe';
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

  /** The point that stands where one put at a place of a finite plane would. */
  function pointThere(world: Vec2): number | null {
    const [x, y] = engine!.finite_nearest(world.x, world.y);
    return snapshot.objects.find((o) => !o.hidden && isPointObject(o) && positions.get(o.id)?.x === x && positions.get(o.id)?.y === y)?.id ?? null;
  }

  function applyTool(position: { x: number; y: number; world: Vec2 }, pointId: number | null): void {
    if (!engine) return;
    if (traits.finite && !outsideDisk(position.world)) pointId ??= pointThere(position.world);
    try {
      if (tool === 'point') {
        if (traits.finite && pointId !== null) { selectedId = pointId; status = `Point #${pointId} is already there`; redraw(); return; }
        // Clicking a line, circle, arc... (not an existing point) puts a point on it that slides along it; in a finite plane it only goes where the dots are.
        const onCurve = pointId === null && !traits.finite ? curveAt(position) : null;
        const host = onCurve === null ? undefined : snapshot.objects.find((o) => o.id === onCurve);
        // The sphere, the elliptic and the Cayley–Klein planes also put points on arcs and the arcs of sectors.
        const unheld = ['polygon', 'parametric', 'text', 'beam', 'steiner_chain', 'gasket', 'limit_set', ...(['spherical', 'elliptic', 'cayley_klein'].includes(family) ? [] : ['sector', 'arc', 'semicircle'])];
        if (host && proj && !projDisk && conics.get(host.id)?.every(isAtInfinity)) { status = 'A point of the line at infinity is the direction of a line: use Point at infinity of a line'; return; }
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
      if (tool === 'graph_area') { pickArea(position, pointId); return; }
      if (tool === 'region_corners') {
        const made = engine.add_region_corners(position.world.x, position.world.y);
        refresh();
        status = `Put ${made.length} ${made.length === 1 ? 'point on the corner' : 'points on the corners'} of the region`;
        return;
      }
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
      if (proj && !projDisk && created?.kind.type === 'line' && !straights.has(created.id)) status = `Created line #${created.id}, the line at infinity, drawn round the edge of the view`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      anchorId = null;
    }
  }

  /** Creates every intersection point the two curves currently have (up to eight, for conics on the sphere). */
  function createIntersections(first: number, second: number, near: Vec2): number {
    if (!engine) throw new Error('The geometry engine is not ready');
    if (traits.glued || traits.net) {
      // Curves that wind round the surface meet many times: the one by the second click is made.
      const id = engine.add_intersection_near(first, second, near.x, near.y);
      status = `Created intersection #${id} · where they cross again, click near it to add it`;
      return id;
    }
    if (snapshot.objects.some((o) => (o.id === first || o.id === second) && o.kind.type === 'function')) {
      const made = [...engine.add_graph_intersections(first, second, near.x, near.y)], last = made[made.length - 1];
      const nearest = engine.snapshot().objects.find((o) => o.id === last);
      status = nearest?.kind.type === 'intersection' && nearest.kind.data.near !== undefined
        ? `Created intersection #${last} · where they meet again, click near it to add it`
        : `Created ${made.length === 1 ? 'intersection' : `${made.length} intersections:`} ${made.map((id) => `#${id}`).join(', ')}`;
      return last;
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
    const zoom = Math.min(mostZoom(), Math.max(0.25, view.zoom * (dist / gesture.dist)));
    const f = zoom / view.zoom;
    const px = mx - rect.left - rect.width / 2;
    const py = my - rect.top - rect.height / 2;
    viewTarget = null;
    view = { x: px - (px - view.x) * f + (mx - gesture.x), y: py - (py - view.y) * f + (my - gesture.y), zoom };
    gesture = { dist, x: mx, y: my };
    kick();
  }

  /** The name follows the pointer; the document learns its place when it is let go. */
  function dragName(position: { x: number; y: number }): void {
    if (!nameGrab) return;
    const grab = nameGrab, dx = position.x - grab.x, dy = position.y - grab.y;
    if (!grab.moved && Math.hypot(dx, dy) < 4) return;
    grab.moved = true;
    const object = snapshot.objects.find((o) => o.id === grab.id);
    if (!object) return;
    const within = (v: number) => Math.round(Math.max(-NAME_REACH, Math.min(NAME_REACH, v)));
    const [one, two] = grab.axes.map((way, i) => within(grab.from[i] + dx * way.x + dy * way.y));
    object.style = { ...object.style, name_offset: [one, two] };
    kick();
  }

  /** Takes hold of the selection, or says why it cannot be moved. */
  function startGroup(press: NonNullable<typeof groupPress>): void {
    if (!engine) return;
    const ids = marqueeIds;
    const [moving, held] = engine.movable(ids);
    if (!moving) { status = held ? 'The selection is fixed or on a locked layer' : 'Nothing in the selection can be moved'; return; }
    engine.begin_action();
    const pressed = snapshot.objects.find((o) => o.id === press.hit);
    const point = pressed && isPointObject(pressed) ? positions.get(press.hit) : undefined;
    group = { ids, grip: point ?? press.world, onPoint: !!point, by: { x: 0, y: 0 }, note: held ? ` · ${held} fixed or locked point${held === 1 ? ' stays' : 's stay'}` : '' };
  }

  function dragGroup(world: Vec2, press: Vec2): void {
    if (!engine || !group) return;
    const { ids, grip, onPoint, note } = group;
    let by = { x: world.x - press.x, y: world.y - press.y };
    // Held by a point, that point goes from node to node of the grid; held by a curve, the whole goes by whole steps.
    if (gridSnap && canSnapGrid) {
      const base = onPoint ? grip : { x: 0, y: 0 };
      const [x, y] = nodeNear(base.x + by.x, base.y + by.y);
      by = { x: x - base.x, y: y - base.y };
    }
    try {
      engine.move_many(ids, by.x, by.y);
      group.by = by;
      if (snapshot.constraints?.length) engine.live_solve();
      refreshGeometry();
      const step = counted(by);
      status = `Moving ${ids.length} object${ids.length === 1 ? '' : 's'} · (${step.x.toFixed(2)}, ${step.y.toFixed(2)})${note}`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function handlePointerMove(event: PointerEvent): void {
    if (touches.size >= 2) { moveGesture(event); return; }
    trackCursor(event);
    if (tool === 'cut' && !panStart) {
      const position = pointerPosition(event);
      if (position) cutTool!.move(position.world, event.pointerType === 'touch');
      return;
    }
    if ((isFold(tool) || tool === 'mark') && !panStart) {
      const position = pointerPosition(event);
      if (position && isFold(tool)) foldTool!.move(position.world, event.pointerType === 'touch');
      else if (position) markTool!.hover(position.world, event.pointerType === 'touch');
      return;
    }
    if (nameGrab || groupPress || shapeGrab || curveGrab) {
      const position = pointerPosition(event);
      if (!position) return;
      if (shapeGrab) { dragShape(position); return; }
      if (curveGrab) { pullCurve(position); return; }
      if (nameGrab) { dragName(position); return; }
      const press = groupPress!;
      if (!group) {
        if (Math.hypot(position.x - press.x, position.y - press.y) < 5) return;
        startGroup(press);
        if (!group) { groupPress = null; return; }
      }
      dragGroup(position.world, press.world);
      return;
    }
    if (pendingDrag && engine) {
      if (Math.hypot(event.clientX - pendingDrag.from.x, event.clientY - pendingDrag.from.y) < 5) return;
      engine.begin_action();
      draggingId = pendingDrag.id;
      selectedId = pendingDrag.id;
      anchorId = null;
      pendingDrag = null;
    }
    if (panStart) {
      if (viewTarget) {
        // A press alone leaves the canvas on its way; it is taken from where it is once the hand moves.
        if (Math.hypot(event.clientX - panStart.x, event.clientY - panStart.y) < 3) return;
        panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
        viewTarget = null;
      }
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
      // On folded paper it goes to the place of the sheet that is seen there.
      const under = placed && !textGrab ? engine.paper_beneath(position.world.x, position.world.y) : null;
      if (under && !under.length) return;
      const [x, y] = textGrab ? [position.world.x + textGrab.x, position.world.y + textGrab.y] : snapWorld(under ? under[0] : position.world.x, under ? under[1] : position.world.y, draggingId);
      engine.move_point(draggingId, x, y);
      lastDrag = { x, y };
      if (snapshot.constraints?.length) engine.live_solve();
      refreshGeometry();
      // A point dragged over the elliptic rim is not where the pointer is, nor is one on a curve.
      const slides = snapshot.objects.find((o) => o.id === draggingId)?.kind.type === 'point_on';
      const at = counted(((traits.edge(model) === 'rim' || traits.glued || traits.net || slides) && !textGrab && positions.get(draggingId)) || { x, y });
      status = `${textGrab ? 'Text' : `Point #${draggingId}`} · (${at.x.toFixed(prime ? 0 : 2)}, ${at.y.toFixed(prime ? 0 : 2)})`;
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
      if (isSheet(object)) continue;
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

  /** Records where a name was let go. */
  function dropName(): void {
    const grab = nameGrab;
    nameGrab = null;
    const object = grab?.moved ? snapshot.objects.find((o) => o.id === grab.id) : undefined;
    if (object) setNames([object.id], { name_offset: object.style?.name_offset });
  }

  /** Shows or hides the names of points and curves on the figure. */
  function showNames(objects: GeometryObject[], shown: boolean): void {
    const curves = objects.filter(isNamedCurve).map((o) => o.id);
    if (curves.length) engine?.show_names(new Uint32Array(curves), shown);
    setNames(objects.filter(isPointObject).map((o) => o.id), { name_hidden: !shown });
  }

  /** Changes the place or visibility of the names of points, keeping the rest of each point's style. */
  function setNames(ids: number[], patch: { name_hidden?: boolean; name_offset?: [number, number] }): void {
    if (!engine) return;
    try {
      for (const id of ids) engine.set_style([id], JSON.stringify({ ...snapshot.objects.find((o) => o.id === id)?.style, ...patch }));
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
    refresh();
  }

  /** Lets go of the selection where it is; it stays selected. A press that did not move it picks one object. */
  function dropGroup(): void {
    const press = groupPress, moved = group;
    groupPress = null;
    group = null;
    if (!moved) {
      if (!press) return;
      marqueeIds = [];
      selectedId = press.hit;
      const object = snapshot.objects.find((o) => o.id === press.hit);
      if (object) status = `Selected ${objectTitle(object)}`;
      redraw();
      return;
    }
    if (!engine) return;
    try {
      engine.end_live_move(moved.ids, moved.by.x, moved.by.y);
      if (snapshot.constraints?.length) { solveReport = JSON.parse(engine.solve_constraints()) as SolveReport; status = solveReport.message; }
      else status = `Moved ${moved.ids.length} object${moved.ids.length === 1 ? '' : 's'}${moved.note}`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
    refresh();
    marqueeIds = moved.ids;
    redraw();
  }

  /** A point whose coordinates are typed glides there, everything built on it following; one undo step. */
  const PLACE_MS = 320;
  function placePoint(id: number, x: number, y: number): void {
    const from = positions.get(id);
    if (!engine || !from) return;
    const move = (px: number, py: number) => {
      engine!.move_point(id, px, py);
      if (snapshot.constraints?.length) engine!.live_solve();
    };
    try {
      engine.begin_action();
      engine.move_point(id, x, y); // refused here when there is no such place
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      return;
    }
    const start = { ...from }, t0 = performance.now();
    let frame = 0;
    const end = () => {
      cancelAnimationFrame(frame);
      for (const kind of ['pointerdown', 'keydown'] as const) window.removeEventListener(kind, end, true);
      try {
        move(x, y);
        engine!.end_live_solve(id, x, y);
        const at = counted({ x, y });
        status = `Point #${id} · (${at.x.toFixed(2)}, ${at.y.toFixed(2)})`;
        if (snapshot.constraints?.length) { solveReport = JSON.parse(engine!.solve_constraints()) as SolveReport; status = solveReport.message; }
      } catch (error) { status = error instanceof Error ? error.message : String(error); }
      refresh();
    };
    const step = () => {
      const t = Math.min(1, (performance.now() - t0) / PLACE_MS), eased = t * t * (3 - 2 * t);
      if (t >= 1) { end(); return; }
      try { move(start.x + (x - start.x) * eased, start.y + (y - start.y) * eased); refreshGeometry(); } catch { end(); return; }
      frame = requestAnimationFrame(step);
    };
    // Whatever the person does next finds the point already there.
    for (const kind of ['pointerdown', 'keydown'] as const) window.addEventListener(kind, end, true);
    step();
  }

  function finishPointer(): void {
    foldTool?.up();
    markTool?.up();
    cutTool?.up();
    if (nameGrab) dropName();
    if (shapeGrab) { shapeGrab = shapes.held = null; refresh(); }
    if (curveGrab) { curveGrab = null; refresh(); }
    if (groupPress || group) dropGroup();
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
    heldCopy = null;
    nameGrip = null;
    panStart = null;
    canvas?.classList.remove('is-panning');
    if (wasDragging && engine && lastDrag && draggedBefore !== null) engine.end_live_solve(draggedBefore, lastDrag.x, lastDrag.y);
    if (wasDragging && engine && snapshot.constraints?.length) {
      try { solveReport = JSON.parse(engine.solve_constraints()) as SolveReport; status = solveReport.message; } catch { /* keep the dragged position */ }
    }
    if (wasDragging) refresh(); // full snapshot once, when the gesture ends
  }

  function handleWheel(event: WheelEvent): void {
    if (scrollsPage(event)) return;
    event.preventDefault();
    settlePassing();
    const rect = canvas.getBoundingClientRect();
    zoomAt(event.clientX - rect.left, event.clientY - rect.top, Math.exp(-event.deltaY * 0.0014));
  }

  /** The nearest the plane is looked at. A domain is small, and its edge is worth coming close to. */
  const mostZoom = (): number => (hilbert ? 16 * frameOf(model).zoom : family === 'padic' ? 64 : 4);

  /** Zooms about a screen point, gliding there; repeated wheel ticks accumulate on the pending target. */
  function zoomAt(px: number, py: number, factor: number): void {
    const rect = canvas.getBoundingClientRect();
    const base = viewTarget ?? view;
    const zoom = Math.min(mostZoom(), Math.max(0.25, base.zoom * factor));
    const f = zoom / base.zoom;
    viewTarget = { x: px - rect.width / 2 - (px - rect.width / 2 - base.x) * f, y: py - rect.height / 2 - (py - rect.height / 2 - base.y) * f, zoom };
    kick();
  }

  function zoomBy(factor: number): void {
    if (mode === '3d') { space3d?.zoomBy(factor); return; }
    const rect = canvas.getBoundingClientRect();
    zoomAt(rect.width / 2, rect.height / 2, factor);
  }

  /** The camera on a way that takes a set time. */
  let journey: { from: CanvasView; to: CanvasView; t0: number; ms: number } | null = null;
  /** Moves the camera, in `ms` or as soon as it can. */
  function glideTo(target: CanvasView, ms = 0): void {
    journey = ms > 0 ? { from: view, to: target, t0: performance.now(), ms } : null;
    viewTarget = target;
    kick();
  }

  function resetView(): void {
    const { top, bottom, right } = clearing();
    glideTo(low ? (frameShown = { x: (right - canvas.clientWidth) / 2, y: (top + bottom - canvas.clientHeight) / 2, zoom: 1 }) : { x: 0, y: 0, zoom: 1 });
  }

  /** Embedded, the sliders and the buttons are only there while the pointer is at the foot of the frame, or a finger has touched it. */
  let reaching = false;
  function reach(event: PointerEvent): void {
    const finger = event.pointerType === 'touch', up = window.innerHeight - event.clientY;
    // What is held stays; a finger only counts as it touches.
    if (finger ? event.type !== 'pointerdown' : event.type === 'pointermove' ? event.buttons : event.type === 'pointerleave' && event.target !== event.currentTarget) return;
    const within = event.type !== 'pointerleave' && up >= 0 && event.clientX >= 0 && event.clientX <= window.innerWidth;
    reaching = within && up < (reaching ? takenBelow(true) + 20 : finger ? 72 : 52);
  }

  /** Embedded, the height at the bottom that the sliders of the figure and the buttons take: no point of it is framed under them. The
   * panel of the geometry would take too much of a small frame, and lies over the figure while it is seen. */
  function takenBelow(panel = false): number {
    const tops = embedded ? [...document.querySelectorAll<HTMLElement>(`.params, .zoom-pill${panel ? ', .bend-panel' : ''}`)].map((e) => e.offsetTop) : [];
    return tops.length ? canvas.clientHeight - Math.min(...tops) : 0;
  }

  /** Frames every defined point, the regions under graphs and the texts; an empty construction returns to the origin. Embedded, the flat picture of the
   * sphere is framed by its equator too, as large as there is room, and never smaller than the app shows it. */
  function fitView(): void {
    if (mode === '3d') { space3d?.fit(); return; }
    const rect = { width: canvas.clientWidth, height: canvas.clientHeight };
    const equator = embedded && family === 'spherical' ? engine!.curvature_rim() : 0;
    if (traits.paper || (curved && !equator && family !== 'cayley_klein' && !normed && !inversive && (!isOwn(family) || traits.ends) && (!riemann || traits.glued))) { glideToFrame(); status = traits.framed(model); return; }
    const points = [...positions].filter(([id, p]) => !isAtInfinity(p) && !rim.has(id)).map(([, p]) => p);
    if (inversive || family === 'laguerre') {
      // The circles of a chain, a packing or a limit set go far beyond its points, and so do those with a direction. One that hardly bends any more is left out.
      const reach = rect.width / (WORLD_SCALE * .5);
      for (const { id, hidden, kind } of snapshot.objects) {
        const run = !hidden && (family === 'laguerre' || ['gasket', 'steiner_chain', 'limit_set'].includes(kind.type)) ? hcCache?.runs.get(id) : undefined;
        if (!run?.length || run.some((v) => Math.abs(v) > reach)) continue;
        const low = { x: Infinity, y: Infinity }, high = { x: -Infinity, y: -Infinity };
        for (let i = 0; i < run.length; i += 2) {
          if (Number.isNaN(run[i])) continue;
          low.x = Math.min(low.x, run[i]); high.x = Math.max(high.x, run[i]);
          low.y = Math.min(low.y, run[i + 1]); high.y = Math.max(high.y, run[i + 1]);
        }
        points.push(low, high);
      }
    }
    for (const { id, hidden, kind } of snapshot.objects) {
      const corners = !hidden && kind.type === 'graph_area' ? engine!.graph_area_frame(id) : undefined;
      if (corners) points.push({ x: corners[0], y: corners[1] }, { x: corners[2], y: corners[3] });
    }
    const written = textFrames(snapshot);
    points.push(...written.map((text) => text.at));
    if (equator) points.push({ x: 0, y: 0 });
    if (points.length === 0) { resetView(); status = 'View reset'; return; }
    const minX = Math.min(...points.map((p) => p.x)); const maxX = Math.max(...points.map((p) => p.x));
    const minY = Math.min(...points.map((p) => p.y)); const maxY = Math.max(...points.map((p) => p.y));
    const spanX = Math.max(maxX - minX, 2); const spanY = Math.max(maxY - minY, 2);
    const below = takenBelow(), free = clearing(), wide = low ? free.right : rect.width;
    const height = low ? free.bottom - free.top : rect.height - below;
    const least = equator ? frameOf(model).zoom : .25;
    let zoom = equator ? Math.max(least, (Math.min(rect.width, height) - 50) / (2 * equator * WORLD_SCALE))
      : Math.min(2.5, Math.max(least, Math.min(wide / (spanX * WORLD_SCALE * 1.5), height / (spanY * WORLD_SCALE * 1.5))));
    // The words are as large at any zoom, so they are measured on the screen. Those wider than most of it cannot be helped.
    const clear = 48;
    const reach = (scale: number) => {
      const xs = [minX * scale, maxX * scale], ys = [minY * scale, maxY * scale];
      // The equator is only a guide: it may come nearer to the border than what is drawn, where things dissolve.
      if (equator) { const near = equator * scale - 24; xs.push(-near, near); ys.push(-near, near); }
      for (const { at, w, h } of written) { xs.push(at.x * scale + Math.min(w, wide * .6)); ys.push(at.y * scale + Math.min(h, height * .6)); }
      return { left: Math.min(...xs), right: Math.max(...xs), low: Math.min(...ys), high: Math.max(...ys) };
    };
    let box = reach(WORLD_SCALE * zoom);
    const tooLarge = () => box.right - box.left > wide - 2 * clear || box.high - box.low > height - 2 * clear;
    while ((written.length || equator) && zoom > least && tooLarge()) {
      zoom = Math.max(least, zoom * .96);
      box = reach(WORLD_SCALE * zoom);
    }
    // Some of it is so near the south pole that it cannot all be seen: the equator stays in the middle.
    if (equator && tooLarge()) { glideToFrame(); status = traits.framed(model); return; }
    glideTo({ x: (wide - rect.width - box.left - box.right) / 2, y: (box.low + box.high) / 2 + (low ? free.top + free.bottom - rect.height : -below) / 2, zoom });
    status = 'Fitted to construction';
  }

  /** Everything on the canvas: what is shown and not on a locked layer. In flat space, the 3D objects. */
  function selectAll(): void {
    if (mode === '3d' && !round) { space3d?.selectAll(); return; }
    const ids = snapshot.objects
      .filter((object) => (traits.paper ? !isSheet(object) : !object.hidden) && !layerBit(hiddenLayers, object.layer) && !layerBit(lockedLayers, object.layer))
      .map((object) => object.id);
    if (!ids.length) return;
    selectedId = null;
    marqueeIds = ids;
    status = `Selected ${marqueeIds.length} object${marqueeIds.length === 1 ? '' : 's'}`;
    redraw();
  }

  /** Applies grid snapping (when enabled) to a world position. */
  function snapWorld(x: number, y: number, excludeId: number | null, loose = false): [number, number] {
    if (!engine) return [x, y];
    if (traits.finite) { const [near, up] = engine.finite_nearest(x, y); return [near, up]; }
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
    // Beside the net there is nothing: a point dragged out of it stays on its edge.
    if (traits.net) [x, y] = engine.polyhedron_place(x, y);
    // A corner of a sheet of one's own is pulled out of the paper, which follows it.
    const corner = traits.paper && excludeId !== null && snapshot.objects.some((o) => o.id === excludeId && o.kind.type === 'paper_corner');
    if (traits.paper && !corner) [x, y] = engine.paper_place(x, y);
    // On a sphere every position is one, and the engine brings what is past the elliptic rim in from the other side.
    if (traits.globe && (!inversive || snapshot.geometry?.motion?.flow || Math.abs(snapshot.geometry?.motion?.ball?.[0] ?? 1) < 1)) return [x, y];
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
    if (family === 'padic') {
      // To the digits that can be seen at this scale.
      const [px, py] = engine.ask_plane('place', new Float64Array([x, y, WORLD_SCALE * view.zoom]));
      return px === undefined ? [x, y] : [px, py];
    }
    if (loose) return [x, y];
    // Snapping to an object wins over the grid.
    if (objectSnap) {
      const hit = engine.snap_to_object(x, y, 8 / (WORLD_SCALE * view.zoom), excludeId ?? undefined);
      if (hit.length === 2) return [hit[0], hit[1]];
    }
    if (!gridSnap || !canSnapGrid) return [x, y];
    return nodeNear(x, y);
  }
  /** The corner of the squares of the grid, slanted or not, that is nearest to a place. */
  function nodeNear(x: number, y: number): [number, number] {
    if (slant) {
      const at = counted({ x, y });
      return placeAlong(Math.round(at.x / GRID_STEP) * GRID_STEP, Math.round(at.y / GRID_STEP) * GRID_STEP);
    }
    const [sx, sy] = engine!.snap_to_grid(x, y, GRID_STEP);
    return [sx, sy];
  }

  function toggleObjectSnap(): void {
    objectSnap = !objectSnap;
    status = objectSnap ? 'Object snap on' : 'Object snap off';
    try { window.localStorage.setItem('pnm-object-snap', String(objectSnap)); } catch {}
  }

  function toggleGridSnap(): void {
    if (!canSnapGrid) return;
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

  /** After the plane has changed in the 3D view: the Klein bottle it may be now has none. */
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
      const before = snapshot.objects, k = documentK, was = family, drawn = model, wasClosed = closed;
      if (!engine.undo()) { lastDepths[0] += 1; return; }
      foldTool?.reset();
      order.pop(); redoOrder.push('2d');
      selectedId = null;
      anchorId = null;
      status = 'Undo completed';
      // Drawn only once what was there has been kept to fade out.
      refresh(true);
      if (closed !== wasClosed && mode === '3d') { space3d?.crossfade(); setTool('select'); }
      keepRing();
      animateHistory(before, k, was, drawn);
      redraw();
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
      const before = snapshot.objects, k = documentK, was = family, drawn = model, wasClosed = closed;
      const again = kept?.folds.join() ?? '';
      if (!engine.redo()) { lastDepths[0] -= 1; return; }
      foldTool?.reset();
      redoOrder.pop(); order.push('2d');
      selectedId = null;
      anchorId = null;
      status = 'Redo completed';
      // Drawn only once what was there has been kept to fade out.
      refresh(true);
      if (kept && again === kept.folds.slice(0, -1).join() && (paperShare === 1 || !again)) foldTool?.carry(kept, true);
      if (closed !== wasClosed && mode === '3d') { space3d?.crossfade(); setTool('select'); }
      keepRing();
      animateHistory(before, k, was, drawn);
      redraw();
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
      const id = wholeCar(selectedId);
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
    if (presenting) presentation.stopPresenting();
    crossfade();
    foldTool?.reset();
    engine.reset();
    mode = '2d';
    useStored(false);
    surface = 'hemisphere';
    onSurface = false;
    space3d?.fit();
    turnSpace(0);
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
    groupPress = null;
    group = null;
    nameGrab = null;
    lastDrag = null;
    importReport = null;
    openError = '';
    solveReport = null;
    formula = 'sin(x)';
    formulaError = '';
    suggestions = [];
    presentation.forgetSlider();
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
    rounds = new Map();
    fades = new Map();
    morphs = new Map();
    // Written at once, so that closing the page right now does not bring the old drawing back.
    draft.save();
    space3d?.reloaded();
    status = 'New empty construction';
    kick();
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

  /** Copies what shows this figure on another page, as it is seen now: it holds the figure itself. */
  async function copyEmbed(): Promise<void> {
    if (!engine) return;
    const globe = modelGrid || (onGlobe && !hyper && !traits.sheet), fold = marked || lone ? paperGoal?.to ?? paperShare : 0, bit = (on: boolean) => (on ? '1' : '0');
    const code = embedCode(documentJson(), {
      ...(mode === '3d' ? { view: '3d' } : {}), ...(canGrid ? { grid: bit(globe ? globeGrid : showGrid) } : {}), ...(canAxes ? { axes: bit(globe ? globeAxes : showAxes) } : {}),
      ...(fold ? { fold: fold.toFixed(2), ...(lone ? { crease: String(lone.id) } : {}) } : {}), ...(showArrows && lone ? { arrows: '1' } : {}),
      // The panel of the geometry comes along while it is open; the plane of Euclid has nothing to say there.
      ...(family === 'euclidean' && !snapshot.geometry?.symmetry && !traits.paper ? {} : { controls: bit(bendOpen) }), ...(proj && showDual ? { dual: '1' } : {}), theme: look,
    });
    try {
      // Safari only lets a page copy at once: it is given what is still being packed.
      await navigator.clipboard.write([new ClipboardItem({ 'text/plain': code.then((text) => new Blob([text], { type: 'text/plain' })) })]);
      status = `Copied (${Math.ceil((await code).length / 1024)} kB) · paste it into a web page or a slide: the whole figure is in it`;
    } catch (error) {
      status = `Could not copy: ${error instanceof Error ? error.message : String(error)}`;
    }
  }

  let exportPreset: PresetId = 'paper';

  function cyclePreset(): void {
    const ids = Object.keys(PRESETS) as PresetId[];
    exportPreset = ids[(ids.indexOf(exportPreset) + 1) % ids.length];
  }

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
      if (format === 'svg') void space3d?.exportSvg();
      else if (format === 'png') void space3d?.exportPng();
      else void space3d?.exportFlat(format, pdfFace, customFont);
      return;
    }
    try {
      // While presenting, exports are still frames of the current timeline position.
      // Creases that are hidden on the paper are left out.
      engine.set_export_time(presenting ? presentTime : -1, traits.paper && creaseP <= 0 ? unseen() : undefined);
      await saveFigure(engine, format, filename, exportPreset, pdfFace, customFont, textWords.flatMap(({ id, text, source }) => (source === undefined ? [] : [{ id, shown: text, source }])));
      status = `${format.toUpperCase()} exported · ${PRESETS[exportPreset].label}${presenting ? ` · frame at ${(presentTime / 1000).toFixed(1)} s` : ''}${engine.export_leaves_copies_out() ? ' · without the smallest copies' : ''}`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Saves the construction as a GeoGebra `.ggb` file, or its creases as a `.fold` file, and says what could not be written. */
  function exportOther(kind: 'GeoGebra' | 'FOLD'): void {
    if (!engine) return;
    try {
      const skipped = (kind === 'FOLD' ? saveFold : saveGeogebra)(engine, filename);
      status = skipped.length ? `${kind} file saved · ${skipped.length} item${skipped.length === 1 ? '' : 's'} could not be written (${skipped[0]})` : `${kind} file saved`;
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
  /** What is built in hyperbolic space is shown there in 3D, a figure of the plane alone on the hemisphere. */
  function settleSpace(): void { surface = engine?.solids_json() === '[]' ? 'hemisphere' : 'ball'; }

  function finishOpen(): void {
    redoOrder = [];
    openError = '';
    selectedId = null;
    resetPicks();
    refresh();
    settleGrid();
    fitView();
    settleSpace();
    turnSpace(0);
    if (spaceItems > 0 && snapshot.objects.length === 0) setMode('3d');
    else if (mode === '3d') { if (spaceItems === 0 && snapshot.objects.length > 0) { mode = '2d'; useStored(false); kick(); } else { useStored(true); space3d?.reloaded(); } }
  }

  /** Opens the figure the address names. What goes wrong is told on the canvas: embedded, there is no other place. */
  async function openLinked(): Promise<void> {
    if (!engine) return;
    try {
      ({ report: importReport, filename, status } = await readFile(engine, await linkedFigure()));
      await showLinked();
    } catch (error) {
      status = openError = error instanceof Error ? error.message : String(error);
    }
    original = engine.to_json();
    openedIn = mode;
    if (embedded) {
      await tick(); // the sliders and the buttons are on the page now, and take their room
      await formulasReady(() => formulasDrawn(snapshot));
      fitView();
    }
  }

  async function showLinked(): Promise<void> {
    finishOpen();
    putShare(0);
    showArrows ||= asked.arrows;
    ready = true;
    await tick(); // the creases are known now, and the tool that knows which side of them goes over
    if (asked.fold) {
      lone = loners.find(({ id }) => id === asked.crease) ?? lone;
      putShare(asked.fold);
    }
    if (asked.dual) engine!.set_dual((showDual = true));
    if (asked.space) setMode('3d');
  }

  /** Embedded: the figure as it was opened. */
  function resetFigure(): void {
    if (!engine || original === null) return;
    if (mode === '3d') space3d?.crossfade(); else crossfade();
    engine.load_json(original);
    void showLinked().then(() => { setMode(openedIn); if (mode === '2d') fitView(); });
  }

  /** What the example that was opened last says: it is longer than other words, and stands on glass. */
  let told = '';
  /** The words on glass fade where they stand, while the next ones come. */
  function dissolves(node: HTMLElement) {
    if (!node.classList.contains('told')) return { duration: 0 };
    const { offsetLeft, offsetTop, offsetWidth } = node, apart = getComputedStyle(node).position === 'fixed';
    return { duration: 240, css: (t: number) => `opacity:${t};${apart ? '' : `position:absolute;left:${offsetLeft}px;top:${offsetTop}px;width:${offsetWidth}px;max-width:none;`}` };
  }
  function openExample(example: Example): void {
    if (!engine) return;
    try {
      engine.reset();
      example.build(engine);
      if (example.dual && !showDual) toggleDual();
      importReport = null;
      filename = `${example.id}.pnm.json`;
      finishOpen();
      status = told = example.blurb;
      if (example.kind === '3D' && mode !== '3d') setMode('3d');
      const { seen, kind } = example;
      void tick().then(() => {
        if (kind === '3D') { if (seen) space3d?.setOrbit(...seen); else space3d?.fit(); }
        space3d?.announce(example.blurb);
      });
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

  /** Opens a PnM project (.json), or imports a GeoGebra file (.ggb) or a crease pattern (.fold). */
  async function openFile(file: File): Promise<void> {
    if (!engine) return;
    if (file.size > MAX_IMPORT_BYTES) {
      status = `File is too large (maximum ${MAX_IMPORT_BYTES / (1024 * 1024)} MiB)`;
      return;
    }
    try {
      ({ report: importReport, filename, status } = await readFile(engine, file));
      finishOpen();
    } catch (error) {
      status = `Could not open ${file.name}: ${error instanceof Error ? error.message : String(error)}`;
    }
  }

  function handleDrop(event: DragEvent): void {
    event.preventDefault();
    dragOver = false;
    const file = event.dataTransfer?.files?.[0];
    if (file && !embedded) void openFile(file);
  }

  /** The look: Space (the sky, glass and light) or Manim (see lib/theme.ts). */
  let look: Theme = theme();
  const LOOKS: { id: Theme; label: string; short: string }[] = [{ id: 'space', label: 'Space theme', short: 'Space' }, { id: 'manim', label: 'Manim theme', short: 'Manim' }];

  /** Grid and axes are kept for each look: on in Space, off in Manim (a Manim video has neither) unless turned on there. */
  const guideKey = (what: 'grid' | 'axes') => `pnm-show-${what}${look === 'manim' ? '-manim' : ''}`;
  function readGuide(what: 'grid' | 'axes'): boolean {
    if (embedded) return look !== 'manim';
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
    if (!canGrid) return;
    if (modelGrid || (onGlobe && !traits.sheet)) { globeGrid = !globeGrid; kick(); return; }
    showGrid = !showGrid;
    try { window.localStorage.setItem(guideKey('grid'), String(showGrid)); } catch {}
    kick();
  }

  function toggleAxes(): void {
    if (!canAxes) return;
    if (onGlobe && !traits.sheet) { globeAxes = !globeAxes; kick(); return; }
    showAxes = !showAxes;
    try { window.localStorage.setItem(guideKey('axes'), String(showAxes)); } catch {}
    kick();
  }

  function toggleInspector(): void {
    showInspector = !showInspector;
  }

  // --- The function list ---
  let functionDockHeight = 0;
  let paramsHeight = 0;
  function formulaOf(object: GeometryObject): string {
    if (object.kind.type === 'function') return `y = ${graphFormula(object.kind.data.expression)}`;
    return object.kind.type === 'implicit' ? object.kind.data.expression : '';
  }
  $: pinnedPoints = fixedPoints(snapshot.constraints);
  /** The creases, which are dashed in space too. */
  $: folds = new Set(traits.paper ? snapshot.objects.filter(isCrease).map((o) => o.id) : []);
  $: creases = new Set(traits.paper ? snapshot.objects.filter((o) => o.style?.dash && o.style.dash !== 'solid').map((o) => o.id) : []);
  $: globeTones = new Map(snapshot.objects.flatMap((o) => { const color = toneOf(o, pinnedPoints, !!prime); return color ? [[o.id, color] as const] : []; }));
  $: functionObjects = snapshot.objects.filter(isFunctionObject);
  // --- Duplicate, the context menu, layers and the command palette ---
  let contextMenu: { x: number; y: number; title: string; items: MenuItem[] } | null = null;
  let paletteOpen = false;
  let geometryPanel: GeometryPanel | undefined;

  $: hiddenLayers = snapshot.hidden_layers ?? 0;
  $: lockedLayers = snapshot.locked_layers ?? 0;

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

  /** Whether paper can be folded along a line that is drawn on it. */
  const isFoldable = ({ id, kind }: GeometryObject): boolean => !!traits.paper && !kind.type.startsWith('paper_') && straights.has(id);
  /** What the menu of a crease begins with: the paper folded along it, and the way it is folded for good. */
  function foldItems(object: GeometryObject): MenuItem[] {
    const { id, folds: parts = [] } = object, all = parts.length === 1 && !parts[0].from && !parts[0].to ? parts[0].way : null, over = paperShare > 0 && lone?.id === id;
    const mark = (way: Way) => {
      const [ax, ay, bx, by] = lineEnds(id);
      try {
        engine!.fold_part(id, (ax + bx) / 2, (ay + by) / 2, way, true);
        status = way ? `The whole line is a ${WAY_NAMES[way].toLowerCase()}` : 'Not folded any more';
        markedNow();
      } catch (error) { status = error instanceof Error ? error.message : String(error); }
    };
    return [
      ...(loners.some((o) => o.id === id) ? [{ label: over ? 'Open the paper' : 'Fold along this', run: () => { selectedId = id; marqueeIds = []; void tick().then(() => foldPaper(over ? 0 : 1, 280)); } }] : []),
      ...(all === 'mountain' ? [] : [{ label: 'Mountain', run: () => mark(1) }]),
      ...(all === 'valley' ? [] : [{ label: 'Valley', run: () => mark(2) }]),
      ...(parts.length ? [{ label: 'Not folded', run: () => mark(0) }] : []),
    ];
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
    // A polygon lies over the segments that are its sides, and has none of the names itself.
    const corners = objects.length === 1 && first.kind.type === 'polygon' ? first.kind.data.vertices : [];
    const isSide = ({ kind }: GeometryObject) => kind.type === 'segment' && corners.some((id, i) => [id, corners[(i + 1) % corners.length]].sort().join() === [kind.data.start, kind.data.end].sort().join());
    const named = corners.length ? snapshot.objects.filter(isSide) : objects.filter((o) => isPointObject(o) || isNamedCurve(o));
    const nameless = named.every((o) => (isPointObject(o) ? o.style?.name_hidden : !o.style?.name_shown));
    const items: MenuItem[] = [
      ...(objects.length === 1 && isFoldable(first) ? foldItems(first) : []),
      { label: 'Duplicate', keys: 'Ctrl D', separated: objects.length === 1 && isFoldable(first), run: () => duplicate(ids) },
      { label: hidden ? 'Show' : 'Hide', run: () => setVisible(ids, hidden), disabled: layerHidden },
      ...(named.length ? [{ label: `${nameless ? 'Show' : 'Hide'} ${corners.length ? 'the names of its sides' : named.length === 1 ? 'the name' : 'the names'}`, run: () => showNames(named, nameless) }] : []),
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
    if (embedded) return;
    if (!ids.length) { openCanvasMenu(x, y); return; }
    if (figure) { selectedId = ids[0]; marqueeIds = []; redraw(); openObjectMenu(ids, x, y); return; }
    if (!space3d) return;
    const view = space3d;
    const hidden = ids.every((id) => view.isHidden(id)), { ids: lines, nameless, sides } = view.lines(ids);
    const items: MenuItem[] = [
      { label: 'Duplicate', keys: 'Ctrl D', run: () => view.duplicate(ids) },
      { label: hidden ? 'Show' : 'Hide', run: () => view.setHidden(ids, !hidden) },
      ...(lines.length ? [{ label: `${nameless ? 'Show' : 'Hide'} ${sides ? 'the names of its sides' : lines.length === 1 ? 'the name' : 'the names'}`, run: () => view.showNames(lines, nameless) }] : []),
      ...(ids.length === 1 && view.nameMoved(ids[0]) ? [{ label: 'Put the name back', run: () => view.placeNameBack(ids[0]) }] : []),
      ...(ids.length === 1 && view.opens(ids[0]) ? [{ label: view.opened(ids[0]) ? 'Fold up' : 'Unfold', run: () => view.unfold(ids[0]) }] : []),
      ...(ids.length === 1 ? [{ label: 'Rename…', run: () => view.rename(ids[0]) }] : []),
      { label: 'Delete', keys: 'Del', danger: true, separated: true, run: () => view.remove(ids) },
    ];
    contextMenu = { x, y, title: ids.length === 1 ? view.titleOf(ids[0]) : `${ids.length} objects`, items };
  }

  function openCanvasMenu(x: number, y: number): void {
    const concealed = hiddenLayers;
    const items: MenuItem[] = [
      { label: 'Select all', keys: 'Ctrl A', run: selectAll, disabled: !snapshot.objects.length },
      { label: 'Fit to view', keys: '0', run: fitView },
      ...(canGrid ? [{ label: 'Grid', keys: 'Shift G', separated: true, run: toggleGrid }] : []),
      ...(canAxes ? [{ label: 'Axes', keys: 'Shift A', separated: !canGrid, run: toggleAxes }] : []),
      ...(concealed ? [{ label: 'Show all layers', run: () => { for (let l = 0; l <= 9; l++) if (layerBit(concealed, l)) setLayerState(l, false, layerBit(lockedLayers, l)); } }] : []),
      { label: 'Command palette…', keys: 'Ctrl K', separated: true, run: () => (paletteOpen = true) },
    ];
    contextMenu = { x, y, title: '', items };
  }

  function handleContextMenu(event: MouseEvent): void {
    event.preventDefault();
    if (!engine || !ready || landing || embedded || mode === '3d') return;
    // A long press with a construction tool has already used the press.
    if ((event as PointerEvent).pointerType === 'touch' && tool !== 'select') return;
    const pointed = pointerPosition(event as PointerEvent);
    if (!pointed) return;
    const at = copyAt(pointed)?.place ?? pointed;
    const hit = hitTestPoint(snapshot, positions, at.x, at.y, canvas.clientWidth, canvas.clientHeight, 12, view)
      ?? hitTestText(snapshot, at.x, at.y, canvas.clientWidth, canvas.clientHeight, view)
      ?? hitTestMeasure(snapshot, at.x, at.y, canvas.clientWidth, canvas.clientHeight, view)
      ?? nameAt(at)
      ?? hitTestCurve(snapshot, positions, straights, at.x, at.y, canvas.clientWidth, canvas.clientHeight, 8, view)
      ?? hitTestArea(snapshot, at.x, at.y, canvas.clientWidth, canvas.clientHeight, view);
    finishPointer();
    if (hit === null) { openCanvasMenu(event.clientX, event.clientY); return; }
    if (!marqueeIds.includes(hit)) { marqueeIds = []; selectedId = hit; redraw(); }
    openObjectMenu(marqueeIds.length ? marqueeIds : [hit], event.clientX, event.clientY);
  }

  /** Every action and every tool available now, for the command palette. */
  function commandList(): Command[] {
    const action = (id: string, label: string, run: () => void, keys?: string, group = 'Action'): Command => ({ id, label, run, keys, group });
    const tools = groups.flatMap((group) => group.tools.map((id) => action(`tool-${id}`, labelOf(id, dockView), () => setTool(id as Tool), TOOL_META.find((t) => t.id === id)?.shortcut || undefined, group.label)));
    const flat = mode !== '3d';
    return [
      action('new', 'New construction', newProject),
      action('open', 'Open a file…', openProject),
      action('save', 'Save', saveProject, 'Ctrl S'),
      action('embed', 'Copy embed code', () => void copyEmbed()),
      action('undo', 'Undo', undo, 'Ctrl Z'),
      action('redo', 'Redo', redo, 'Ctrl Y'),
      ...(flat ? [
        action('duplicate', 'Duplicate the selection', () => duplicate(), 'Ctrl D'),
        action('delete', 'Delete the selection', deleteSelected, 'Del'),
        action('select-all', 'Select all', selectAll, 'Ctrl A'),
      ] : []),
      action('fit', 'Fit to view', fitView, '0', 'View'),
      ...(canGrid ? [action('grid', 'Toggle the grid', toggleGrid, 'Shift G', 'View')] : []),
      ...(canAxes ? [action('axes', 'Toggle the axes', toggleAxes, 'Shift A', 'View')] : []),
      ...(flat && bendable ? [action('curvature-panel', bendOpen && !bendAside ? 'Fold the curvature panel' : 'Open the curvature panel', toggleBend, 'Shift K', 'View')] : []),
      action('theme', look === 'space' ? 'Switch to the Manim theme' : 'Switch to the Space theme', () => setTheme(look === 'space' ? 'manim' : 'space'), undefined, 'View'),
      action('objects', 'Show or hide the Objects panel', toggleInspector, undefined, 'View'),
      action('dimension', flat ? 'Switch to 3D' : 'Switch to 2D', turnView, undefined, 'View'),
      action('keys', 'Keyboard shortcuts', () => (keysOpen = true), '?', 'Help'),
      action('toolbar', 'Customize the toolbar', () => (toolbarOpen = true), undefined, 'View'),
      ...(traits.paper ? [] : [action('formulas', 'Functions and equations', openReference, undefined, 'Help')]),
      ...(['svg', 'pdf', 'tikz', 'png'] as const).map((format) => action(`export-${format}`, `Export ${format === 'tikz' ? 'TikZ' : format.toUpperCase()}`, () => void exportAs(format), undefined, 'Export')),
      ...tools,
      ...PLACES.map(({ id, name }) => action(`geometry-${id}`, name, () => void geometryPanel?.pickOnMap(id), undefined, 'Geometry')),
      ...EXAMPLES.map((example) => action(`example-${example.id}`, example.title, () => openExample(example), undefined, 'Example')),
    ];
  }

  function deleteById(chosen: number): void {
    if (!engine) return;
    try {
      const id = wholeCar(chosen);
      captureGhost(withDescendants([id]));
      engine.delete_object(id);
      if (selectedId === id || selectedId === chosen) selectedId = null;
      status = `Deleted object #${id} and its dependants`;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }
</script>

<svelte:head>
  <title>PnM — Punctum et Motus</title>
  <meta name="description" content="A lightweight geometry workspace for points, lines and motion." />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <meta name="theme-color" content="#000000" />
</svelte:head>

<div class="app-shell" style={sayAt} class:passing={!!passing} class:landing class:mode-3d={mode === '3d'} class:on-paper={traits.paper} class:stack-dock={stackDock} class:low class:bending={bendShown} class:presenting class:inspecting={showInspector} class:reaching style:--bend-room={bendShown && !low ? `calc(var(--bend-bottom) + ${bendHeight + 12}px)` : null} style:--pm-h={parameters.length ? `${paramsHeight + 10}px` : '0px'} style:--present-h={presenting ? `${presentHeight + 10}px` : null}>
  <!-- The sky and the construction fill the whole window; everything else floats on top. -->
  <main class="stage" class:drag-over={dragOver} style:--above-bend={bendShown && !low ? `calc(var(--bend-bottom) + ${bendHeight + 12}px)` : null} ondragover={(event) => { event.preventDefault(); dragOver = !embedded; }} ondragleave={() => dragOver = false} ondrop={handleDrop}>
    <canvas bind:this={cosmosCanvas} class="cosmos" class:faded={lagging || look === 'manim'} data-paused={skyStopped} aria-hidden="true" ontransitionend={() => (skyStopped = lagging || look === 'manim')}></canvas>
    <canvas bind:this={afterimage} class="afterimage" aria-hidden="true"></canvas>
    <!-- As an application the canvas is given the arrow keys, which a screen reader otherwise keeps for itself. -->
    <!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
    <div bind:this={figure} class="figure">
      <canvas
        bind:this={canvas}
        class:hovering={(hoverId !== null || overShape) && tool === 'select'}
        class="geometry-canvas"
        aria-label="Geometry construction canvas"
        role="application"
        tabindex={landing || mode === '3d' ? -1 : 0}
        aria-describedby="canvas-keys"
        onfocus={canvasFocus}
        onblur={canvasBlur}
        onpointerdown={handlePointerDown}
        oncontextmenu={handleContextMenu}
        onpointermove={handlePointerMove}
        onpointerup={endPointer}
        onpointercancel={endPointer}
        onpointerleave={(event) => { pointerAt = null; if (event.pointerType !== 'touch') { foldTool?.hover(null); markTool?.hover(null); } overShape = false; if (hoverId !== null || cursorWorld || shapes.shown || cutAt !== null) { hoverId = cutAt = null; cursorWorld = null; redraw(); kick(); } }}
        onwheel={handleWheel}
        onlostpointercapture={(event) => { if (!touches.has(event.pointerId)) finishPointer(); }}
      ></canvas>
    </div>
    <p id="canvas-keys" class="visually-hidden">Tab goes from point to point, the arrow keys move the point, and Escape lets go of it.</p>
    {#if embedded}<p class="visually-hidden" role="status">{spoken}</p>{/if}
    <Space3D bind:this={space3d} {engine} foot={Math.max(panelFoot, presentFoot)} aside={Math.max(bendSide, presentSide)} head={dockFoot() + (low && traits.paper ? presenting ? 52 : 30 : 0)} onfocus={canvasFocus} onblur={canvasBlur} {...scene} finite={!!traits.finite} leaving={passing === 'down'} onpass={passed} tint={tinted} onspot={(id) => positions.get(id)} tones={globeTones} {creases} {shareOf} foldsShown={eased(creaseP)} edgesShown={(1 - eased(creaseP)) * Math.min(1, 4 * paperShare)} table={tableView} trail={tool === 'fold'} paper={traits.paper ? paperInk(snapshot.geometry?.paper?.colours) : null} pale={paperOnWhite(snapshot.geometry?.paper?.colours)} words={family === 'spherical' || (spaceCone && family === 'euclidean') || (spaceTexts && !onSurface) ? textWords : []} half={halfAngle} tilt={tiltAngle} base={baseRadius} top={topRadius} turning={revolved} bind:cone={spaceCone} onglobe={globeEvent} over={traits.paper ? overPaper : drawRim} angle={angleDegrees} factor={Number(dilationFactor)} radius={radiusValue} plane={traits.paper ? (cutLines.length ? cutLines : markLines.length ? markLines : cellLines.length ? cellLines : foldLines) : plane3d} two={twoP} room={freeRoom} onplanemove={movePlanePoint} onplanedone={planePointDone} visible={mode === '3d'} {filename} mesh={modelGrid && globeGrid} grid={(round ? globeGrid : showGrid) && !traits.paper && !landing && !hyper && !closed && !modelGrid} axes={(round ? globeAxes : showAxes) && !traits.paper && !landing && !hyper && !closed} bind:perspective={perspective3d} bind:showHidden={showHidden3d} bind:technical={technical3d} bind:workZ={workZ3d} bind:count={spaceItems} onmenu={openSpaceMenu} onzoom={(z) => (zoom3d = z)} onstatus={(text) => (status = text)} onchange={spaceChanged} onmoving={() => { if (liveTexts()) readTexts(); }} />
    <div bind:this={aura} class="aura" aria-hidden="true"></div>
    {#if marquee}
      <div class="marquee-box" style="left:{Math.min(marquee.x0, marquee.x1)}px;top:{Math.min(marquee.y0, marquee.y1)}px;width:{Math.abs(marquee.x1 - marquee.x0)}px;height:{Math.abs(marquee.y1 - marquee.y0)}px"></div>
    {/if}
    {#if (!ready || openError) && !landing}
      <div class="canvas-overlay" out:glide={{ y: 0, duration: 300 }}>
        {#if engineError}
          <strong>Geometry engine unavailable</strong>
          <span>{engineError}</span>
          <small>Run the WebAssembly build command, then restart the development server.</small>
        {:else if openError}
          <strong>This figure could not be opened</strong>
          <span role="alert">{openError}</span>
          {#if !embedded}<a href={window.location.pathname}>Open PnM without it</a>{/if}
        {:else}
          <span class="loading-orb"></span>
        {/if}
      </div>
    {/if}
  </main>

  <GeometryPanel bind:this={geometryPanel} bind:blocked bind:elliptic bind:flatView bind:planeOpen bind:bendFrame bind:bendGoal bind:bendNamed bind:bendHeight bind:geometryButton bind:showAbsolute {showDual} {toggleDual} {showWhy} {toggleWhy} {twoColours} {toggleTwo} {showArrows} {toggleArrows} creased={folds.size > 0} creasesOn={creasesShown[folded ? 'folded' : 'flat']} {toggleCreases} {marked} lone={lone && (marked || presenting || lone.id !== loners[loners.length - 1]?.id || lone.id === selectedId ? 'chosen' : 'last')} short={lone ? turnOf(lone) < 1 : !!pattern?.short} {explains} pattern={lone ? null : pattern} kept={kept?.folds.length ?? 0} share={paperGoal?.to ?? paperShare} moving={paperShare} {foldPaper} bind:tinted bind:status
    {engine} {canvas} {snapshot} {selectedId} {family} {model} {closeHalfPlane} {proj} {normed} {hilbert} {riemann} {inversive} {surfaceKind} {mode} {twist} {fold} {setFold} {setBox} {enterSolid} {enterPaper} setPaper={setPaperTo} {closed} {spaceTurn} {turnSpace} {showSphere} {settleMotion} {toFlat} away={!bendHere} {enterInversive} {enterRiemann} {firstHole} {enterSurface} {growMasses} {growSurface} {settleGrowing} {turnOutline} {sizeSurface} {setTwist} {documentK} {documentT} {bendShown} {bendable} {view} {viewTarget} {nowCell} {nowName}
    {refresh} {redraw} {kick} {glideTo} {crossfade} {bend} {steer} {crossTime} {switchPlane} {chooseGeometry} {planeName} {stopBend} {settleBend} {clearBlocked} {toggleBend} {clearing} />

  {#if !embedded}

    <div class="hud hud-left">
      <div class="menu-wrap">
        <button class:active={menuOpen} class="glass-button" aria-label="Menu" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => { menuOpen = !menuOpen; examplesOpen = false; }}>
          <svg viewBox="0 0 24 24">{@html ICONS.menu}</svg>
        </button>
        {#if menuOpen}
          <div class="menu" role="menu" use:dragScroll use:scrolls out:glide={{ y: -6, duration: 170 }}>
            <button role="menuitem" onclick={() => { menuOpen = false; newProject(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.file}</svg>New</button>
            <button role="menuitem" onclick={() => { menuOpen = false; openProject(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.open}</svg>Open… <small>.json · .ggb · .fold</small></button>
            <button role="menuitem" onclick={() => { menuOpen = false; saveProject(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.save}</svg>Save<kbd>Ctrl S</kbd></button>
            <button role="menuitem" onclick={() => { menuOpen = false; void copyEmbed(); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.embed}</svg>Copy embed code <small>web · slides</small></button>
            <button role="menuitem" onclick={() => { menuOpen = false; exportAs('svg'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export SVG</button>
            <button role="menuitem" onclick={() => { menuOpen = false; exportAs('pdf'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export PDF</button>
            <button role="menuitem" onclick={() => { menuOpen = false; exportAs('tikz'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export TikZ</button>
            <button role="menuitem" onclick={() => { menuOpen = false; exportAs('png'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export PNG</button>
            {#if mode === '2d' && family === 'euclidean'}<button role="menuitem" transition:slide={{ duration: 240 }} onclick={() => { menuOpen = false; exportOther('GeoGebra'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export GeoGebra (.ggb)</button>{/if}
            {#if traits.paper}<button role="menuitem" transition:slide={{ duration: 240 }} onclick={() => { menuOpen = false; exportOther('FOLD'); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Export crease pattern (.fold)</button>{/if}
            <button role="menuitem" onclick={cycleFace}><svg viewBox="0 0 24 24">{@html ICONS.check}</svg>PDF font: {pdfFace === 'custom' ? customFontName : pdfFace[0].toUpperCase() + pdfFace.slice(1)}</button>
            <button role="menuitem" onclick={() => fontInput?.click()}><svg viewBox="0 0 24 24">{@html ICONS.export}</svg>Choose PDF font file (.ttf)…</button>
            {#if !traits.paper}<button role="menuitem" transition:slide={{ duration: 240 }} onclick={() => { menuOpen = false; openReference(); }}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Functions &amp; equations…</button>{/if}
            <button role="menuitem" onclick={() => { menuOpen = false; paletteOpen = true; }} disabled={!ready}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Command palette<kbd>Ctrl K</kbd></button>
            <button role="menuitem" onclick={() => { menuOpen = false; keysOpen = true; }}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Keyboard shortcuts<kbd>?</kbd></button>
            <button role="menuitem" onclick={() => { menuOpen = false; toolbarOpen = true; }}><svg viewBox="0 0 24 24">{@html ICONS.panel}</svg>Customize toolbar…</button>
            <button role="menuitem" onclick={cyclePreset}><svg viewBox="0 0 24 24">{@html ICONS.check}</svg>Preset: {PRESETS[exportPreset].label}</button>
            <hr />
            <button role="menuitem" aria-expanded={examplesOpen} aria-controls="menu-examples" onclick={() => { examplesOpen = !examplesOpen; exampleShelf = exampleFolder(entry?.id); }}><svg viewBox="0 0 24 24">{@html ICONS.docs}</svg>Examples<small>{EXAMPLES.length}</small></button>
            {#if examplesOpen}
              <!-- The menu may be as tall as the screen already: what unfolds is brought into view. -->
              <div id="menu-examples" role="group" aria-label="Examples" transition:slide={{ duration: 260 }} onintroend={(event) => event.currentTarget.scrollIntoView({ block: 'nearest', behavior: 'smooth' })}>
                {#each EXAMPLE_FOLDERS as folder (folder.id)}
                  <button role="menuitem" class="geo-head" aria-expanded={exampleShelf === folder.id} onclick={() => (exampleShelf = exampleShelf === folder.id ? null : folder.id)}><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.500 7.500 6 4 9.500" /></svg><b>{folder.name}</b><small>{folder.rows.length}</small></button>
                  {#if exampleShelf === folder.id}
                    <div class="geo-rows" transition:slide={{ duration: 260 }} onintroend={(event) => event.currentTarget.scrollIntoView({ block: 'nearest', behavior: 'smooth' })}>
                      {#each folder.rows as { example, geometry } (example.id)}
                        <button role="menuitem" onclick={() => { menuOpen = false; openExample(example); }} disabled={!ready}><svg viewBox="0 0 24 24">{@html geometry.icon}</svg>{example.title}<small><MathText text={geometry.name} /></small></button>
                      {/each}
                    </div>
                  {/if}
                {/each}
              </div>
            {/if}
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
            {#if canSnapGrid}<button role="menuitemcheckbox" transition:slide={{ duration: 240 }} aria-checked={gridSnap} onclick={toggleGridSnap}><svg viewBox="0 0 24 24">{@html ICONS.magnet}</svg>Snap to grid<kbd>G</kbd><i class:on={gridSnap}></i></button>{/if}
            <button role="menuitemcheckbox" aria-checked={objectSnap} onclick={toggleObjectSnap}><svg viewBox="0 0 24 24">{@html ICONS.magnet}</svg>Snap to objects<kbd>O</kbd><i class:on={objectSnap}></i></button>
            <hr />
            <p class="menu-keys"><kbd>Space</kbd> drag to pan · <kbd>Scroll</kbd> zoom · <kbd>0</kbd> fit · <kbd>Ctrl A</kbd> select all · <kbd>Esc</kbd> cancel</p>
          </div>
        {/if}
      </div>
      <span class="file-name">{filename.replace(/\.pnm\.json$/i, '')}</span>
      {#if mode === '3d'}
        <span class="file-name tag3d" transition:unfold={{ gap: 8 }}>{round ? snapshot.objects.length : spaceItems} {(round ? snapshot.objects.length : spaceItems) === 1 ? 'object' : 'objects'}</span>
        {#if !round}<label class="zchip" transition:unfold={{ gap: 8 }} data-tip="Height of the plane new points are placed on">z <input type="number" step={hyper || closed ? 0.1 : 0.5} bind:value={workZ3d} aria-label="Work plane height" /></label>{/if}
      {/if}
      <input bind:this={fontInput} class="visually-hidden" type="file" accept=".ttf,font/ttf" onchange={handleFontFile} />
      <input bind:this={fileInput} class="visually-hidden" type="file" accept=".json,.pnm.json,.ggb,.fold,application/json" onchange={handleFileOpen} />
    </div>

    <div class="hud hud-right">
      <button class="glass-button" aria-label="Undo" data-tip="Undo · Ctrl Z" onclick={undo} disabled={!canUndo}><svg viewBox="0 0 24 24">{@html ICONS.undo}</svg></button>
      <button class="glass-button" aria-label="Redo" data-tip="Redo · Ctrl Y" onclick={redo} disabled={!canRedo}><svg viewBox="0 0 24 24">{@html ICONS.redo}</svg></button>
      <button class:active={bendShown} class="glass-button curv-toggle" aria-label={`Geometry: ${plainText(geometryName)}`} aria-expanded={bendShown} aria-controls="bend-panel" data-tip={`${geometryName}${curvatureText ? ' · ' + curvatureText : ''} · ⇧ K`} onclick={toggleBend}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">{@html (entry ?? geometry).icon}</svg>
        {#key geometryName}<span in:glide={{ y: 4, duration: 220 }}><MathText text={geometryName} /></span>{/key}
      </button>
      {#if models3d && mode === '3d'}
        {@const shown = models3d.find((info) => info.id === (hyper ? surface : closed ? 'space' : 'globe')) ?? models3d[0]}
        <div class="curv-wrap surface-wrap" class:open={surfaceOpen} transition:unfold={{ gap: 8 }}>
          <button class:active={surfaceOpen} class="glass-button mode-toggle view-toggle" aria-label={`Model: ${shown.name}`} aria-haspopup="menu" aria-expanded={surfaceOpen} data-tip={surfaceOpen ? undefined : `${shown.name} · ${shown.note}`} onclick={() => (surfaceOpen = !surfaceOpen)}>{shown.name}</button>
          {#if surfaceOpen}
            <div use:scrolls class="menu curv-menu" role="menu" aria-label="Model" transition:glide>
              <p class="menu-keys curv-title">Model</p>
              {#each models3d as info (info.id)}
                {#if info.id === 'ball' || info.id === 'space'}<p class="menu-keys curv-title">Space</p>{/if}
                <button role="menuitemradio" aria-checked={info === shown} class:current={info === shown} onclick={() => (info.id === 'globe' || info.id === 'space' ? showSphere(info.id) : switchSurface(info.id))}>
                  <span>{info.name}<small>{info.note}</small></span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
      <!-- At K = 0 one picture has straight lines and true angles: there is nothing to change to. -->
      {#if MODELS[geometry.id] && mode === '2d' && !(family === 'cayley_klein' && documentK === 0)}<button transition:unfold={{ gap: 8 }} class="glass-button mode-toggle view-toggle" aria-label={`${modelOf(model).name} model · switch to the ${nextModel(family, model).name} model`} data-tip={`${modelOf(model).note} · click for ${nextModel(family, model).name}`} onclick={() => switchModel(nextModel(family, model).id)}>{modelOf(model).name}</button>{/if}
      {#if proj && mode === '2d'}<button transition:unfold={{ gap: 8 }} class="glass-button mode-toggle view-toggle" aria-label={projDisk ? 'Disk view · switch to the affine chart' : 'Chart view · switch to the disk'} data-tip={projDisk ? 'The whole plane · click for the affine chart' : 'The plane z = 1 · click for the disk'} onclick={toggleProjectiveView}>{projDisk ? 'Disk' : 'Chart'}</button>{/if}
      {#if traits.space !== false}<button transition:unfold={{ gap: 8 }} class:active={mode === '3d'} class="glass-button mode-toggle" aria-label={mode === '3d' ? 'Switch to 2D' : 'Switch to 3D'} data-tip={mode === '3d' ? 'Click for 2D' : proj ? 'Click for the sphere model' : traits.globe ? 'Click for the sphere' : 'Click for the 3D view'} onclick={turnView}>{mode === '3d' ? '3D' : '2D'}</button>{/if}
      <button class:active={showInspector} class="glass-button" aria-label="Objects and properties" aria-expanded={showInspector} data-tip="Objects" onclick={toggleInspector}><svg viewBox="0 0 24 24">{@html ICONS.panel}</svg></button>
    </div>

    <div class="zoom-pill glass" aria-label="View controls" style:bottom={tool === 'function' && !low ? `calc(var(--fd-bottom) + ${functionDockHeight + 14}px + var(--pm-mobile))` : null}>
      <button aria-label="Zoom out" onclick={() => zoomBy(1 / 1.25)}><svg viewBox="0 0 24 24"><path d="M6 12h12"/></svg></button>
      <span>{Math.round((mode === '3d' ? zoom3d : view.zoom) * 100)}%</span>
      <button aria-label="Zoom in" onclick={() => zoomBy(1.25)}><svg viewBox="0 0 24 24"><path d="M6 12h12M12 6v12"/></svg></button>
      <i></i>
      {#if mode === '2d'}<button transition:unfold={{ gap: 2 }} class:on={boxSelect} class="icon" aria-label="Select area" aria-pressed={boxSelect} data-tip="Select area · ⇧drag" onclick={toggleBoxSelect}><svg viewBox="0 0 24 24">{@html ICONS.boxselect}</svg></button>{/if}
      <button class="icon" aria-label="Fit to construction" data-tip="Fit · 0" onclick={fitView}><svg viewBox="0 0 24 24">{@html ICONS.fit}</svg></button>
      {#if canGrid}<button transition:unfold={{ gap: 2 }} class:on={modelGrid ? globeGrid : onGlobe && !hyper && !traits.sheet ? globeGrid : showGrid && !noGrid} class="icon" aria-label="Toggle grid" aria-pressed={modelGrid || onGlobe ? globeGrid : showGrid} data-tip="Grid · ⇧G" onclick={toggleGrid}><svg viewBox="0 0 24 24">{@html ICONS.grid}</svg></button>{/if}
      {#if canAxes}<button transition:unfold={{ gap: 2 }} class:on={onGlobe && !hyper && !traits.sheet ? globeAxes : showAxes && !gridless} class="icon" aria-label="Toggle axes" aria-pressed={onGlobe ? globeAxes : showAxes} data-tip="Axes · ⇧A" onclick={toggleAxes}><svg viewBox="0 0 24 24">{@html ICONS.axes}</svg></button>{/if}
      <button class:on={presenting} class="icon" aria-label="Presentation mode" aria-pressed={presenting} data-tip="Present" onclick={() => (presenting ? presentation.stopPresenting() : presentation.startPresenting())}><svg viewBox="0 0 24 24">{@html ICONS.present}</svg></button>
    </div>
  {:else if original !== null && !openError}
    <div class="zoom-pill glass" aria-label="View controls">
      <button aria-label="Zoom out" onclick={() => zoomBy(1 / 1.25)}><svg viewBox="0 0 24 24"><path d="M6 12h12"/></svg></button>
      <button aria-label="Zoom in" onclick={() => zoomBy(1.25)}><svg viewBox="0 0 24 24"><path d="M6 12h12M12 6v12"/></svg></button>
      <i></i>
      <button aria-label="Reset" data-tip="Back to the start" onclick={resetFigure}><svg viewBox="0 0 24 24">{@html ICONS.undo}</svg></button>
      {#if framed && traits.space !== false}<button transition:unfold={{ gap: 2 }} class="turn-view" aria-label={mode === '3d' ? 'Switch to 2D' : 'Switch to 3D'} onclick={turnView}>{mode === '3d' ? '3D' : '2D'}</button>{/if}
    </div>
  {/if}

  {#if parameters.length}
    <aside use:scrolls class="params glass" aria-label="Parameters" bind:offsetHeight={paramsHeight} style:--fd-up={tool === 'function' ? `${functionDockHeight + 14}px` : null} transition:glide>
      {#each parameters as parameter (parameter.name)}
        <div class="slider" class:removable={!embedded} transition:glide={{ y: 0, duration: 180 }}>
          <b>{parameter.name}</b>
          <Slider min={parameter.min} max={parameter.max} step={parameter.step ?? ((parameter.max - parameter.min) / 200 || 0.01)} value={parameter.value} label={`Parameter ${parameter.name}`} put={(to) => changeParameter(parameter, to)} />
          <input class="num" type="number" min={parameter.step && parameter.min} step={parameter.step ?? 'any'} value={parameter.value} onchange={(e) => { changeParameter(parameter, Number(e.currentTarget.value)); if (parameter.step) e.currentTarget.value = String(parameters.find((p) => p.name === parameter.name)?.value); }} aria-label={`Value of ${parameter.name}`} />
          {#if !embedded}<button aria-label={`Remove the slider ${parameter.name}`} onclick={() => removeParameter(parameter.name)}>×</button>{/if}
        </div>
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
    <aside use:scrolls class="reference glass" aria-label="Keyboard shortcuts" out:glide={{ y: -8, duration: 200 }}>
      <header>
        <strong class="ref-title">Keyboard shortcuts</strong>
        <button class="report-close" aria-label="Close" onclick={() => (keysOpen = false)}>×</button>
      </header>
      <dl class="key-list">
        {#each KEYS as [keys, what] (keys)}<dt><kbd>{keys}</kbd></dt><dd>{what}</dd>{/each}
      </dl>
      <p class="menu-label">Tools</p>
      <dl class="key-list">
        {#each TOOL_KEYS as item (item.id)}<dt><kbd>{item.shortcut}</kbd></dt><dd>{item.label}{SPACE_ONLY.includes(item.id) ? ' (3D)' : ['pattern', 'fold'].includes(groupOf(item.id, TOOL_GROUPS)?.id ?? '') || item.id === 'lands' ? ' (origami)' : ''}</dd>{/each}
      </dl>
    </aside>
  {/if}

  {#if toolbarOpen}
    <aside use:scrolls class="reference glass toolbar-editor" aria-label="Customize toolbar" out:glide={{ y: -8, duration: 200 }}>
      <header>
        <strong class="ref-title"><svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS.panel}</svg>Customize toolbar</strong>
        <span class="toolbar-editor-actions">
          <button class="dash-chip" disabled={toolbarPrefs === DEFAULT_TOOLBAR || (!toolbarPrefs.hidden.length && !Object.keys(toolbarPrefs.order).length)} onclick={() => arrangeToolbar(DEFAULT_TOOLBAR)}>Reset</button>
          <button class="report-close" aria-label="Close" onclick={() => (toolbarOpen = false)}>×</button>
        </span>
      </header>
      <p class="toolbar-editor-note">Untick a tool to take it off the toolbar; its shortcut and the command palette still reach it. The arrows move it within its family. The tools of the 3D space are here while it is open. Saved on this device.</p>
      {#each families as group (group.id)}
        {@const list = ordered(group.id, group.tools, toolbarPrefs)}
        <p class="menu-label">{group.label}</p>
        <ul class="toolbar-editor-list">
          {#each list as id, at (id)}
            <li class:off={toolbarPrefs.hidden.includes(id)} class:elsewhere={!offeredHere.has(id)} animate:flip={{ duration: 220 }}>
              <label>
                <input type="checkbox" checked={id === ALWAYS_SHOWN || !toolbarPrefs.hidden.includes(id)} disabled={id === ALWAYS_SHOWN} onchange={() => arrangeToolbar(toggled(toolbarPrefs, id))} />
                <svg viewBox="0 0 24 24" aria-hidden="true">{@html iconOf(id, dockView) ?? ''}</svg>
                <span>{labelOf(id, dockView)}</span>
              </label>
              <button aria-label="Move {labelOf(id, dockView)} up" disabled={at === 0} onclick={() => arrangeToolbar(moved(toolbarPrefs, group.id, group.tools, id, -1))}>↑</button>
              <button aria-label="Move {labelOf(id, dockView)} down" disabled={at === list.length - 1} onclick={() => arrangeToolbar(moved(toolbarPrefs, group.id, group.tools, id, 1))}>↓</button>
            </li>
          {/each}
        </ul>
      {/each}
    </aside>
  {/if}

  {#if referenceOpen}
    <aside use:scrolls class="reference glass" aria-label="Functions and equations" out:glide={{ y: -8, duration: 200 }}>
      <header>
        <strong class="ref-title"><svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS.docs}</svg>Functions &amp; equations</strong>
        <button class="report-close" aria-label="Close" onclick={() => (referenceOpen = false)}>×</button>
      </header>
      <section class="ref-intro">
        <p>Pick <b>Function graph</b> and type a formula. Write <code>sin(x)</code> or <code>y = x^2</code> for a graph, or an equation in <code>x</code> and <code>y</code> for any curve:</p>
        <ul>
          <li><code>x^2 + y^2 = 1</code> circle · <code>x^2/4 + y^2 = 1</code> ellipse · <code>x*y = 1</code> hyperbola</li>
          <li><code>y^2 = x^3</code>, <code>sin(x) = y^2</code>, <code>x = 2</code> (vertical line)</li>
          <li>Inequalities shade a region: <code>y &gt; x^2</code>, or several at once, <code>x &gt;= 0, y &gt;= 0, x + 2y &lt; 4</code>.</li>
          <li><code>f(x) = x^2</code> is called f from then on: <code>f'(x)</code> and <code>f''(x)</code> are its derivatives, and <code>integral(f, 0, x)</code> its integral from 0. The tool <b>Region under a graph</b> shows one, with its sums.</li>
          <li><code>k = 2</code> makes a slider, and <code>k = 2, 0..3</code> one that runs from 0 to 3; <code>n = 3, 1..10, 1</code> takes only whole numbers. Any formula can use it: <code>(x - k)^2 + y^2 = 4</code>.</li>
        </ul>
        <p>Operators: <code>+ − * / ^</code>, <code>x²</code>, <code>2x</code>, <code>|x|</code>, <code>x!</code>, <code>30°</code>, comparisons <code>&lt; ≤ == ≠ &amp;&amp; ||</code>, <code>if(cond, a, b)</code>.</p>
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

  <Presentation bind:this={presentation} bind:presenting bind:presentHeight bind:presentTime bind:timelineAlpha bind:timelineHighlight bind:timelineDraw bind:timelineIndicate bind:baseParameters {marked} creases={loners} {presentFold} openPaper={() => foldPaper(0, 150)} onmoved={() => besidePresentation()} bind:view bind:viewTarget bind:status
    {engine} {canvas} {cosmosCanvas} {snapshot} {positions} {selectedId} {mode} {space3d} {parameters} {filename}
    {kick} {scheduleSave} {readParameters} {readGeometry} {downloadFile} />

  {#if landing && !loading}
    <section class="landing" class:entering aria-label="Welcome" out:glide={{ y: 0, duration: 700 }}>
      <h1 class="visually-hidden">Punctum et Motus</h1>
      <div class="axis axis-x" aria-hidden="true"></div>
      <div class="axis axis-y" aria-hidden="true"></div>
      <div class="landing-copy landing-top"><span>A geometry workspace</span></div>
      <canvas class="landing-title" aria-hidden="true" use:title></canvas>
      <button class="origin" onclick={() => enterCanvas()} disabled={!ready} aria-label={draftObjects > 0 ? 'Continue your canvas' : 'Begin a new canvas'}>
        <span class="origin-dot"></span>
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

  {#if traits.paper && ready}
    <FoldTool bind:this={foldTool} bind:status bind:waiting={foldLines} {engine} {snapshot} positions={stackPlaces ?? positions} kept={stack} flat={paperShare === 0} carried={putShare} {kick} {selectedId} why={showWhy} bind:explains active={isFold(tool)} nth={nthOf(tool)} probe={probePaper} place={putPoint} made={foldsMade}
      reach={(px) => px / (mode === '3d' ? WORLD_SCALE : placingScale())} beside={(at) => stack ? !sheetAt(at, OUTSIDE_DISK_PX / 2) : offPaper(at) > OUTSIDE_DISK_PX / 2 / placingScale()}
      foot={bendShown && !low ? `calc(var(--bend-bottom) + ${bendHeight + 12}px)` : null} />
    <MarkTool bind:this={markTool} bind:status bind:lit={markLines} {engine} {kick} active={tool === 'mark'} probe={probePaper} ends={lineEnds} marked={markedNow}
      foot={bendShown && !low ? `calc(var(--bend-bottom) + ${bendHeight + 12}px)` : null} />
    <CutTool bind:this={cutTool} bind:status bind:lit={cutLines} {engine} {kick} positions={stackPlaces ?? positions} kept={stack} colours={snapshot.geometry?.paper?.colours} active={tool === 'cut'} probe={probePaper} made={cutMade}
      reach={(px) => px / (mode === '3d' ? WORLD_SCALE : placingScale())} />
  {/if}

  {#if mode === '2d' && tool !== 'select' && (anchorId !== null || picked.length > 0 || tool === 'limit_set')}
    <div class="finish-chip glass" class:many={tool === 'limit_set'} style:bottom={bendShown && !low ? `calc(var(--bend-bottom) + ${bendHeight + 12}px)` : null} transition:glide={{ y: 0, duration: 200 }}>
      {#if enough}<button class="ready" onclick={finishMulti} transition:unfold={{ gap: 6, duration: 240 }}>Done</button>{/if}
      {#if enough && tool === 'limit_set' && mirrorCount === null}<button onclick={pickFigure} transition:unfold={{ gap: 6, duration: 240 }}>Repeat a figure</button>{/if}
      {#if tool === 'limit_set' && mirrorCount === null && !mapPoints}<button onclick={pickMap} transition:unfold={{ gap: 6, duration: 240 }}>Add a map</button>{/if}
      {#if anchorId !== null || picked.length > 0 || mapPoints}<button onclick={cancelPicks} transition:unfold={{ gap: 6, duration: 240 }}>Cancel</button>{/if}
    </div>
  {/if}

  {#if !embedded}
    <KnowledgeGuide family={snapshot.geometry?.symmetry ? 'symmetry' : family} hidden={landing || (family === 'euclidean' && !snapshot.geometry?.symmetry)} />

    <div class="hint" aria-live="polite">
      {#key statusKey}<span class:told={!!told && status === told} in:glide={{ y: 5, duration: 220 }} out:dissolves><MathText text={status} /></span>{/key}
      {#if tool === 'function'}
        <span class="formula" transition:glide={{ y: 0, duration: 200 }}>
          <label class="param">y = / equation <input bind:this={formulaInput} placeholder="sin(x)   or   x^2 + y^2 = 1   or   x >= 0, x + 2y < 4   or   (1, 2)" type="text" maxlength="512" autocomplete="off" spellcheck="false" bind:value={formula} oninput={updateSuggestions} onkeydown={formulaKey} onfocus={updateSuggestions} aria-label="Function formula" /></label>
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
        <label class="param" transition:glide={{ y: 0, duration: 180 }}>factor <input type="text" class="formula" bind:value={dilationFactor} aria-label="Factor: a number or a formula of sliders" spellcheck="false" autocapitalize="off" /></label>
      {:else if multi?.param === 'half'}
        <label class="param" transition:glide={{ y: 0, duration: 180 }}>half-angle <input type="text" class="formula" bind:value={halfAngle} aria-label="Half-angle of the cone in degrees: a number or a formula of sliders" spellcheck="false" autocapitalize="off" />°</label>
      {:else if multi?.param === 'tilt'}
        <label class="param" transition:glide={{ y: 0, duration: 180 }}>tilt <input type="text" class="formula" bind:value={tiltAngle} aria-label="Tilt of the plane in degrees: a number or a formula of sliders" spellcheck="false" autocapitalize="off" />°</label>
      {:else if multi?.param === 'base' || multi?.param === 'radii'}
        <label class="param" transition:glide={{ y: 0, duration: 180 }}>radius <input type="text" class="formula" bind:value={baseRadius} aria-label="Radius of the base: a number or a formula of sliders" spellcheck="false" autocapitalize="off" /></label>
        {#if multi.param === 'radii'}<label class="param" transition:glide={{ y: 0, duration: 180 }}>other radius <input type="text" class="formula" bind:value={topRadius} aria-label="Radius of the other base: a number or a formula of sliders" spellcheck="false" autocapitalize="off" /></label>{/if}
      {:else if multi?.param === 'turning'}
        <span class="formula turning" transition:glide={{ y: 0, duration: 180 }}>
          {#each [['y =', 'expression', 'Function whose graph is turned'], ['from x =', 'from', 'Where it begins: a number or a formula of sliders'], ['to', 'to', 'Where it ends: a number or a formula of sliders'], ['by', 'degrees', 'By how many degrees it is turned: a number or a formula of sliders']] as [name, key, title] (key)}
            <label class="param">{name} <input type="text" class:short={key !== 'expression'} bind:value={revolved[key as keyof typeof revolved]} aria-label={title} maxlength="512" autocomplete="off" spellcheck="false" autocapitalize="off" onkeydown={(event) => { if (event.key === 'Enter') space3d?.revolve(); }} />{key === 'degrees' ? '°' : ''}</label>
          {/each}
          <button class="param-go" onclick={() => space3d?.revolve()}>Turn</button>
        </span>
      {/if}
    </div>

    {#if importReport}
      <aside use:scrolls class="report glass" aria-label="Import report" out:glide={{ y: 10, duration: 200 }}>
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
        {#if importReport.format !== 'FOLD'}<p class="report-note">Skipped content is kept in the saved file under metadata, not discarded.</p>{/if}
      </aside>
    {/if}

    <nav class="dock glass" aria-label="Construction tools" ontransitionend={(event) => { if (event.target === event.currentTarget && event.propertyName === 'top') followPanel(); }}>
      {#each groups as group (group.id)}
        {@const current = toolMeta(shownTool(group, groupTool))}
        <div class="tool-group" class:own={group.id === 'light'} class:open={openGroup === group.id} class:multi={group.tools.length > 1} transition:unfold={{ gap: 4 }}>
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
            <div class="flyout glass" role="menu" aria-label={group.label} use:dragScroll use:scrolls out:glide={{ y: 8, duration: 150 }}>
              {#each group.tools as id, at (id)}
                {@const item = toolMeta(id)}
                {#if at > 0 && isExtra(id) && !isExtra(group.tools[at - 1]) && !toolbarPrefs.order[group.id]}<i class="flyout-line" aria-hidden="true"></i>{/if}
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
      <aside use:scrolls class="function-dock glass" aria-label="Functions" bind:offsetHeight={functionDockHeight} transition:glide={{ y: 14, duration: 240 }}>
        <header><strong class="ref-title"><svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS.docs}</svg>Functions</strong><span class="count-pill">{functionObjects.length}</span></header>
        {#if functionObjects.length === 0}
          <p class="function-empty">Type a formula in the bar and press Enter.</p>
        {:else}
          <ul>
            {#each functionObjects as object (object.id)}
              <li class:selected={selectedId === object.id} class:dim={object.hidden} animate:flip={{ duration: 220 }} in:glide={{ y: 6, duration: 200 }} out:glide={{ y: 0, duration: 150 }}>
                <button class="function-pick" onclick={() => { selectedId = object.id; redraw(); }}>
                  <i style:background={object.style?.color ?? toneOf(object, pinnedPoints, !!prime) ?? '#fff'}></i>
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

    <Inspector corner={corners.find((c) => c.id === selectedId)} {flattenCorner} {repeatCell} {turnCut} textProblem={selectedId === null ? undefined : textProblems.get(selectedId)} bind:selectedId bind:marqueeIds bind:status bind:solveReport open={showInspector} {engine} {snapshot} positions={coordinates} restated={movesPoints(model) || bendable || !!slant} turnsRound={family !== 'minkowski' && family !== 'cayley_klein'} {tool} {pinnedPoints} placePoint={(id, x, y) => placePoint(id, ...placeAlong(x, y))}
      {refresh} {redraw} {setVisible} {deleteById} {deleteSelected} {setLayerState} {openObjectMenu} {startMorph} />
  {/if}
</div>
