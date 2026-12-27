# Roadmap

This roadmap complements `PLAN.md`. The current release is 0.4.0: a web-first, local-first geometry workspace whose plane has an adjustable curvature (hyperbolic, Euclidean, spherical, elliptic), with the other Cayley–Klein planes, Minkowski spacetime, normed planes, Hilbert and Funk geometry, the projective plane and the torus, Möbius strip and Klein bottle beside it. The 0.2.0 section below records the hybrid-architecture foundation it grew from. PnM is still not a complete geometry editor. Geometries and features that could come later are in `PLAN.md`, under *Future Directions*.

## Current progress (2026-12-23)

The curvature work (one plane of any K, the new models, measured lengths kept when bending) was merged into `main` in pull requests 23 and 24.

| Area | State |
|---|---|
| Rust core: 2D constructions, conics, constraints, measurements, 3D, presentation timeline, and the hyperbolic, spherical, elliptic, projective and Cayley–Klein geometries | Done; 512 unit tests in `pnm-core` and 22 in `pnm-import` passing |
| Explicit dependency graph (parents, children, ancestors, descendants) | Done; used for deletion and the properties panel |
| WASM bridge and web UI for all of the above | Done; main interactions covered by automated UI tests, the rest exercised by hand |
| Tool rail: mouse-drag scrolling, hidden scrollbar | Done |
| `npm run check`, `npm run build`, `wasm-pack` build, `cargo fmt`/`clippy -D warnings` | Passing on the author's Windows machine |
| CI on GitHub | Runs on every pull request. The interaction-test job can fail when the runner's browser takes more than 15 s to start; re-running it clears that |
| Operation-based undo/redo, labels and styles | Done (undo/redo in `pnm-core`/`pnm-wasm`; styles and an inspector in the UI) |
| Automated UI tests | Main interactions covered by `scripts/ui-test.mjs` (headless Chrome or Edge), run in CI |
| Desktop (Tauri) build and smoke test | Not part of 0.4.0, which is released for the web only |
| Third-party license compliance | Audit in `docs/COPYRIGHT_AUDIT.md`; MPL-2.0 acceptance and the provenance of the desktop icon still open; both concern only the desktop shell |

## 0.2.0 — Hybrid Architecture Foundation

- [x] Separate Rust geometry core.
- [x] WebAssembly bridge.
- [x] Svelte + TypeScript UI.
- [x] Canvas 2D for points, lines, and circles.
- [x] Basic open/save project and SVG export paths.
- [x] Initial Tauri 2 desktop shell and capability policy.
- [x] Versioned project validation with input limits.
- [ ] Confirm all CI jobs pass on supported runners.
- [ ] Run browser and desktop smoke tests on real machines.

## 0.3.x — Core interaction and geometry quality

- [x] Pan and zoom with pointer-centered zoom (delivered in 0.3.0).
- [x] More accurate object hit-testing and selection: curve hit-testing, handles on a selected object's defining points, and marquee multi-select (drag on empty canvas; Delete removes the selection as one undo step). Dragging a selection moves all of it in the Euclidean plane, as one undo step (2026-12-23); the other geometries have no such move yet.
- [x] Segment, ray, midpoint, and intersection tools (line/segment/ray/circle pairs).
- [x] Perpendicular and parallel tools.
- [x] Explicit construction dependency graph.
- [x] Operation-based undo/redo (`pnm_core::History`; one drag is one step, memory grows with the size of the edit, not the document).
- [x] Numeric tolerance policy (`RELATIVE_TOLERANCE`, `PARAMETER_TOLERANCE`, coordinate range) with near-tangent/near-parallel/end-point tests.
- [x] Grid snapping for point creation and drag (key G, 0.5 step, persisted); object snap (key O) projects new and dragged points onto lines, segments, rays and circles; they stay free points, not constrained to the object.
- [ ] Better labels, styles, and inspector editing.
- [x] Automated UI interaction tests (2026-12-16): placing, dragging, undo/redo, context menu, palette, texts, drafts, video, 3D, the other geometries.

## 0.4.x — Performance and renderer foundation

- [x] Benchmark scenes at 100, 1,000, and 10,000 objects: `--bench` times the renderer and engine alone, `--bench-interact` the frames of real interactions in the flat plane and three Cayley–Klein planes (2026-12-19).
- [x] Coalesce pointer input and redraws.
- [x] Add viewport culling and spatial indexing when justified: measured, not justified (2026-12-19, see `docs/PERFORMANCE.md`). Off-screen parts cost little and cutting circles to the screen did not help; hit-testing stays well under a millisecond.
- [x] Profile WebAssembly boundary serialization (2026-12-19): about 12 ms per edit and 11 ms per drag event at 10,000 objects; no change needed.
- [x] Compare Canvas 2D with WebGL 2 on identical workloads (2026-12-19): a WebGL 2 prototype of the line and point layer is at least eight times faster on an integrated GPU.
- [x] Draw lines, curves, points and their glows with WebGL 2, falling back to Canvas 2D (2026-12-23): 1,000 objects keep to one frame of the display while hovering, panning and drawing, and nearly always while sliding K or Time (see `docs/PERFORMANCE.md`).
- [x] Publish measured CPU, frame-time, memory, and startup results (`docs/PERFORMANCE.md`, 2026-12-19).
- [x] Find why opening a 10,000-object draft takes about 11 s (2026-12-19): the Objects list put all 10,000 rows on the page, each gliding in, and the hidden canvas behind the landing page was drawn; both fixed, it now opens in about 6–7 s, the rest being three frames of Canvas 2D raster (see `docs/PERFORMANCE.md`).

## 0.5.x — Native document model and first importer

- [x] Add schema migrations and project metadata.
- [x] Audit GeoGebra `.ggb` format and licensing.
- [x] Implement recognition and validation for the selected first format.
- [x] Add visual import and compatibility diagnostics.
- [x] Implement semantic import for a documented supported subset.

## 0.6.x — Constraints and more geometry

- [x] Add transformations and additional construction primitives.
- [x] Define the constraint model and solver interface.
- [x] Add a small tested subset of geometric constraints.
- [x] Explain inconsistent, under-constrained, and over-constrained states.

## 0.7.x — Publishing and format expansion

- [x] Improve SVG export and implement PDF, PNG, and TikZ.
- [ ] Add Angulus format investigation and adapter if feasible.
- [x] Expand the public compatibility matrix and adapter catalog.
- [x] Add round-trip export only for formats with proven semantic fidelity.

## Later — Presentation and 3D

- [x] Deterministic presentation timeline and mathematical reveal/highlight actions.
- [x] Still-frame export and video of the presentation (2026-12-16). Recorded in real time by the browser; an encoder that renders every frame offline is not done.
- [x] 3D feasibility audit and renderer abstraction extension.
- [x] Limited 3D prototype after stable 2D foundations.

## Backlog: tools and geometries still missing (2026-12-11)

Not scheduled; each item needs its own construction, tests and UI. A tool is only listed in a geometry's dock once the engine has it and tests for it (see `lib/geometries.ts`).

**Spherical and projective geometry** (planned phases G3 and G4 in the curvature guide)
- [x] Spherical (done, 2026-12-12): great circles, segments, rays, bisectors, small circles, arcs and sectors, polygons, isometries, measurements (area = angle sum − (n − 2)π), antipode, pole and polar, on the 2D canvas (stereographic) and in a view-only 3D globe.
- [x] Globe (2026-12-12): place, drag and measure on it with the plane's tools, filled polygons, dimension lines.
- [x] Spherical leftovers (2026-12-12): turn the sphere to put a point at the centre, circles through the south pole drawn as lines, filled sectors on the globe, `.ggb` export refused (GeoGebra has no spherical plane).
- [x] Elliptic geometry, the sphere with antipodes identified: disk, gnomonic view and hemisphere (2026-12-17).
- [x] Constraints on the sphere and in the elliptic plane (fix, distance, perpendicular, equal length, on an ellipse, hyperbola or parabola) (2026-12-18).
- [x] Elliptic arcs and sectors, tangents (from a point and at a point) and loci (2026-12-19).
- [x] Elliptic: points on arcs and sectors, and intersections with them, kept to the part of the circle the arc runs over (2026-12-20).
- [x] Spherical: points on arcs, sectors and semicircles, and intersections with them (2026-12-23).
- [x] Euclidean, hyperbolic, spherical and elliptic geometry as one plane, with a curvature slider from −1 to +1 and, at 0, the choice of another metric (2026-12-17).
- [x] The nine Cayley–Klein planes, with a 3×3 Geometry table, a Time slider and the absolute: Galilean, co-Euclidean, co-Minkowski, de Sitter and anti-de Sitter join the planes already there (2026-12-18).
- [x] Normed planes (ℓp from taxicab to Chebyshev with a p slider, hexagonal, drawn unit circle) and Hilbert / Funk geometry in a triangle, square, hexagon or polygon (2026-12-19).
- [x] Riemann: a plane whose curvature changes from place to place, that of light among black holes, with rays, circles, areas and photon rings (2026-12-23).
- [x] Riemann: cosmic strings, a flat plane with the tips of cones in it (2026-12-26).
- [x] Riemann: the surface of a box, a tetrahedron or an octahedron, laid flat as its net and folded up in 3D, with the shortest ways over its faces (2026-12-26).
- [x] Riemann: a potter's wheel, a surface turned about an axis whose outline is shaped by hand, in the plane and in 3D (2026-12-26).
- [x] Riemann: a wormhole and a round torus, in the plane and in 3D, coloured by curvature, the wormhole twisted into a helicoid; the flat torus, the Möbius strip and the Klein bottle are chosen in the same row (2026-12-24).
- [x] Symmetry: a kaleidoscope {p, q} on the sphere, the Euclidean and the hyperbolic plane, in 2D and 3D, whose copies can all be dragged (2026-12-24).
- [x] Inversive geometry: circles and lines as one kind, Möbius maps, touching circles, chains and packings, a flow between two poles, and the Riemann sphere (2026-12-24).
- [x] Normed planes and Hilbert geometry: circles at equal steps about the chosen point, a grid of the domain that crowds towards its edge, and smooth changes of unit circle and domain (2026-12-24).
- [x] Cayley–Klein: arcs and sectors, where a turn of the plane reaches from one end to the other (2026-12-23).
- [x] Cayley–Klein: a picture with true angles for K ≠ 0, points at infinity, points on arcs, sectors and Galilean circles (2026-12-25).
- [x] Minkowski spacetime: intervals, rapidities, boosts and light lines (2026-12-17), and a 3D view on its two flat sheets (2026-12-23).
- [x] Torus, Möbius strip and Klein bottle: their rectangle on the canvas, 3D for the first two, and switching between them and the plane with the construction kept (2026-12-17).
- [x] Arcs, sectors, half circles, tangent lines, loci and constraints on those three, over their sides (2026-12-24).
- [x] Spherical: the turn of the sphere is animated, points sliding on a circle given by its radius are carried through it, and the plane view has a grid of latitude and longitude (2026-12-16).
- [x] Projective (done, 2026-12-12): homogeneous points (including points at infinity, drawn on the rim of the view), join and meet, point at infinity of a line, harmonic conjugate, cross-ratio, projective map from four point pairs, point on a line. Drawn in an affine chart; labelled as "not a curvature".
- [x] Projective, second part (2026-12-12): the sphere model in the 3D view (points as opposite pairs, lines as great circles, the equator as the line at infinity, building and dragging on it), conics through five points, pole and polar, line and conic meet.
- [x] Projective half-sphere model and disk view (2026-12-12): the closed upper hemisphere in 3D and its orthographic top view as a disk, opposite rim points identified, switchable with the affine chart.
- [x] Projective complete quadrangle tool (2026-12-12): six sides and three diagonal points from four points; the harmonic property is tested.
- [x] Projective: perspectivity and involution tools, two conics meeting in up to four points (2026-12-16).
- [x] Projective: conics given by five tangents (duality), and the line at infinity drawn round the edge of the chart (2026-12-23).
- [x] Projective: the dual of the figure beside it, in the chart, the disk and on the half sphere (2026-12-26).
- [x] Spherical space, the 3-sphere, in 3D beside the globe: lines, planes, spheres, circles, polygons, pyramids, cubes, motions and measurements, with a slider that turns the far half near (2026-12-27).
- [x] The finite plane: points, lines, circles and conics mod a prime from 3 to 23, on a square and on a torus in 3D (2026-12-27).

**Constant-curvature plane, bending and the curved tools (2026-12-18)**
- [x] Bending keeps the measure of lengths (segments, polygon sides, radii, measured distances, distance from the origin) with the new plane's ruler; lengths that do not fit are loosened and counted in the status line.
- [x] Triangle centres (centroid, circumcentre, incentre, orthocentre) and text notes in the hyperbolic, spherical and elliptic planes.
- [x] Ellipse, hyperbola and parabola by foci and directrix on the sphere and in the elliptic plane, drawn in 2D and on the globe or hemisphere.
- [x] A polar grid above K = 0 that cross-fades with the square grid; the curvature slider travels with a bend chosen by name.
- [x] Spherical and elliptic conics: by five points, intersections with lines, circles and other conics, tangents at a point and points held on them (2026-12-19).
- [x] Keeping every length in figures of up to 250 free points and 400 lengths, with a sparse solver (2026-12-25). In larger ones each point keeps its distance from the origin exactly and the panel counts the lengths that change.
- [x] Interaction tests (`scripts/ui-test.mjs`) for the new tools in the curved planes: centres, a measured distance, a fixed point and text on the sphere kept through a bend, and conics on the sphere, in the elliptic and in the hyperbolic plane (2026-12-19).
- [x] One grid from one model to the next, and no jump of the figure when a plane is bent flat from the Klein disk, the half-plane or the gnomonic view (2026-12-28).
- [x] A document opened at K > 0 shows the polar grid at once instead of cross-fading from the square one (2026-12-19).

**Hyperbolic**
- [x] Klein model beside the Poincaré disk, with the change between them animated (2026-12-17).
- [x] Upper half-plane, and the gnomonic view of the sphere (2026-12-17).
- [x] Hyperboloid and hemisphere of the hyperbolic plane in 3D, built and dragged on directly (2026-12-17).
- [x] Pseudosphere, a list to choose the 3D model, and continuous changes between all four (2026-12-17).
- [x] Common perpendicular of two ultra-parallel lines, locus (2026-12-12).
- [x] Angle of parallelism, horocycles and hypercycles (2026-12-16).
- [x] Ellipse, hyperbola and parabola as hyperbolic loci; constraints (fix, distance, perpendicular, equal length, on a locus); first 3D objects in the Poincaré ball (point, midpoint, segment, line, ray, plane, polygon, sphere) (2026-12-16).
- [x] Hyperbolic conics meet lines, circles, cycles and each other, carry points and have a tangent at a point (2026-12-19).
- [x] Hyperbolic space (3D): lines meet planes and spheres, planes meet in lines, points are held on lines, planes and spheres, reflections, rotations and translations, and measurements (2026-12-19).
- [x] Hyperbolic space is offered again, as **3D space** in the list of 3D models, and has pyramids, cubes, circles, arcs, sectors, perpendiculars, bisectors, tangents, limiting parallels and volumes (2026-12-25).
- [x] Conic through five points, that of the Klein model (2026-12-23).
- [ ] Still open: envelope, function graphs; in 3D: cones and what planes cut from them. Prisms, vectors and dilations have no single meaning in hyperbolic space, so they are not offered there.
- [x] Segment of given length in the hyperbolic, spherical and elliptic planes (2026-12-18). Dilation has no meaning there.
- [x] SVG, PDF, TikZ and PNG export of hyperbolic, spherical and projective documents (2026-12-16).
- [ ] Export to `.ggb` (GeoGebra has no hyperbolic plane, so this stays refused unless a way to express it is found).
- [x] Limiting-parallel order (index 0/1) no longer swaps when the reference line is moved across a diameter (2026-12-16); the two tangents were checked and do not swap.

**Euclidean 2D**
- [x] Inversion in a circle, triangle centres (centroid, circumcentre, incentre, orthocentre) as tools (2026-12-16).
- [x] Pole and polar of a circle or conic in the Euclidean plane (2026-12-16).
- [x] `.ggb` export of `Offset`, `Translate`, `TangentAt`, `CircleCompass` and measurements (2026-12-16).
- [x] Equations and inequalities that use the points of the figure, and points on the curve of any equation (2026-12-24).
- [x] The points where a graph meets another graph, a line, a ray or a segment (2026-12-24).
- [ ] Still open: tangents and loci of points on the curve of an equation, and where a graph meets a circle or a conic.

**3D**
- [x] Tangent lines from a point to a sphere; a point on the sphere (for the tangent plane) is made with the Point tool (2026-12-16).
- [x] Point on a line, plane, sphere or circle, picked by the viewing ray (2026-12-16).
- [x] Arc, sector and semicircle in space (2026-12-16).
- [x] A cone of two nappes, tilted planes, the section of a plane and a cone, and the Dandelin spheres, in Euclidean space (2026-12-24).
- [x] Measurements as selectable objects in the Objects tab with their own style: picked by their number on the canvas, with a colour and a text size that are saved and exported (2026-12-19).

**Workspace items from `PLAN.md` (§10, §20)**
- [x] Search in the Objects tab, a keyboard-shortcut list, saving the draft when the page is hidden (2026-12-12).
- [x] Duplicate a selection; a context menu on objects (2026-12-16), and both in the 3D view (2026-12-19).
- [x] Coordinates of a free point typed in Properties; names of points hidden and placed on the canvas (2026-12-23).
- [x] Layer visibility and locking (2026-12-16).
- [x] A light theme (2026-12-16); replaced by the Space and Manim themes (2026-12-19).
- [x] Manim theme follow-ups (2026-12-20): picked, let go and hovered objects turn yellow and thicken and turn back on Manim's
  `smooth` rate; a floor grid and Create/FadeOut timing in 3D; a "Manim scene" export preset (white paper, objects in darker Manim shades).
- [x] A command palette (2026-12-16).
- [x] Toolbar customisation: hide and reorder tools, kept on the device, with Reset (2026-12-19).
- [x] A draft store (IndexedDB) for documents too large for localStorage (2026-12-16).
- [x] Automated UI interaction tests (2026-12-16): placing, dragging, undo/redo, context menu, palette, texts, drafts, video, 3D, the other geometries.

## Nine additions for lessons (started 2026-12-25)

In this order, on the branch `claude/hyperbolic-space`, at least one commit each; nothing is pushed before the owner agrees. For all of them: older
`.pnm.json` files open and save unchanged (new fields are optional, `schema_version` stays 2, noted in `docs/COMPATIBILITY.md`), geometry stays in `pnm-core`,
and what is new is in SVG, PDF, TikZ, PNG and embedded figures, in both themes.

- [x] 1. The inner angle: an `Angle` that never passes 180°, the default of the tool; the arc, its number and `{α}` agree in every geometry.
- [x] 2. Names of segments, lines, rays, vectors, circles and graphs on the figure, off by default, outside the polygon a side belongs to.
- [x] 3. Marks: one to three arcs or a square on angles, one to three ticks on segments, one or two arrows for parallels. Only to look at.
- [x] 4. A step for sliders: `n = 3, 1..10, 1`.
- [x] 5. Points moved by the keyboard, in the app and in embedded figures.
- [x] 6. Formulas between `$…$` in texts on the figure, with live values as `\val{…}`.
- [x] 7. Cylinder, circular cone, frustum and solids of revolution, with volume and total area (Euclidean space only).
- [x] 8. Measures of space in texts: lengths, distances, angles, areas and volumes.
- [x] 9. Calculus: `f'(x)`, `integral(f, a, b)`, and the region under a graph or between two, with Riemann sums (Euclidean plane only).
