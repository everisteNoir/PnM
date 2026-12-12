# Changelog

All notable changes to PnM are documented here.

## [Unreleased]

### Added

- Tools for every geometry: **Reflect about a point** (half-turn), **Regular polygon from its centre** (centre, one corner, number of sides: works in the plane, the disk and on the sphere, where the polygon is built from rotations of the corner), **Median** (a vertex to the midpoint of the opposite side), and **Reflect / Rotate / Translate / Dilate now carry a whole figure** (segment, line, ray, polygon or circle) as well as a single point: click the figure's edge instead of a vertex, and the image is rebuilt on transformed points, so it follows the original when that is dragged.
- Hyperbolic: **common perpendicular** of two lines that never meet (the line orthogonal to both; refused for lines that meet or end together at infinity) and **foot of the perpendicular** from a point to a line (also in the plane). **Locus** now works in the disk and on the sphere (the path of a point as another goes round a circle, line, arc or geodesic).
- Fixed: **Tangent at a point on a curve** only worked after attaching a point to the curve with the Point tool and then clicking that point. Click the circle or conic itself (or a point that sits on it) and the tangent is made there.
- The globe (3D view of a spherical document) now starts without the Oxyz grid and axes; the grid and axes buttons turn them on, and its work-plane height box is gone.
- The globe is no longer view-only: **build and move the figure on it** with the same dock as the plane. A click on the globe is turned into a plane position by the engine (`globe_to_plane`), a point or curve under the pointer is the one the 3D view finds on the near side, and the same tools run (every spherical tool, including tangent at a curve, point on a curve, polygons and measurements); drag a free point over the sphere and its great circles follow; drag empty space to turn the globe. Polygons are filled on the globe, and each measurement shows its number and dimension line on the sphere.
- Spherical, finishing touches: **Turn the sphere** (Transform group): choose a point and the whole figure is rotated so that it sits at the centre of the plane view, which brings the far side within reach (the south pole used to be out of reach). It is an isometry, so every distance, angle and area is unchanged, and it is one undo step. It is refused when a point would land on the south pole, and when a point slides on a circle given by its radius. **Sectors are filled on the globe**, and a **circle through (or very near) the south pole** is drawn as the line it is in the plane instead of an enormous circle.
- **Export GeoGebra** is refused for hyperbolic and spherical documents (GeoGebra has no such plane, so the file would have meant something else); the menu item is disabled there. Save as `.pnm.json` or export an image.
- Spherical **dimension line**: the distance between two points and the length of a segment are drawn as in the plane and the disk, a small circle standing the same angle off the great arc with a gauge line at each end (an antipodal pair has no single arc, so only the number is shown).
- Fixed: a hyperbolic dimension line **broke into a polygon when its points were dragged near the boundary circle**. It is now sampled again where it bends, so it stays round, and its number sits on a point of its own instead of the middle vertex.
- Fixed: going to the globe and back left dashed "shadow" rings with heights (`P3 z=0.28`) over the 2D sphere; the globe's points are the document's own and have none.
- One set of effects in every geometry: the white sweep that runs along a picked object and the glow riding the tip of a growing curve now play in the disk and on the sphere as in the plane, and a closed curved polygon draws its outline in the same first 55% of the draw-in before the fill blooms.
- **Spherical geometry** (K = +1), unlocked in the geometry menu. A point is stored as its stereographic image on the plane (the origin is the north pole, the unit circle is the equator, the south pole is the one point at infinity and cannot be placed), so the canvas keeps its panning, zooming and dragging and angles are drawn true. Lines are great circles (every pair meets in two opposite points, so there is no Parallel), segments are the shorter arc, rays run half way round, perpendiculars, perpendicular and angle bisectors, circles (centre and point, centre and radius, three points, compass), arcs, sectors, semicircles, tangents, polygons, angles, midpoints, centres, points on objects, reflections, rotations and translations are all spherical. Measurements are in radians and steradians: distance and length are angles, a polygon's area is its angle sum minus (n − 2)π, a circle of radius r has circumference `2π sin r` and area `2π(1 − cos r)`. New tools exist only here: **Antipode**, **Pole** of a line and **Polar** of a point. The **3D** button shows the document as a globe (graticule plus the figure drawn on the unit sphere); it is view-only, so points are moved and constructions built in the 2D view. No dilation, constraints or 3D objects in a spherical document; older builds cannot open its files.
- Hyperbolic: **limiting parallels** (the two lines through a point that approach the ends of a given line without meeting it; the tool sits in the Relations group, and the Euclidean-only Parallel stays hidden). Older builds cannot open files that use it.
- **Centre** of a circle, ellipse or hyperbola (Euclidean and hyperbolic circles; it reads and writes GeoGebra's `Center`), **segment with given length** and **angle with given size** (an angle is made from a rotated point, so it works in hyperbolic geometry too). The segment's end is a new kind of point, offset from the start by a length and a direction; it is not exported to `.ggb` and is listed as skipped.
- Fixed: a 2D vector's arrowhead vanished unless the vector was hovered or selected. Points (2D and 3D) are drawn a little smaller.
- A 2D vector's head now rides the growing tip and swells in as the vector is drawn, instead of appearing at the end.
- 3D: **vector** (a segment ending in a small white cone, slender (about 2.4 times as long as wide) and the same size on screen whatever the vector's length or the zoom, usable wherever a line is) and **tangent plane** to a sphere at a point on it.
- 3D: more of the 2D toolset now works in space. **Bisector plane** (the perpendicular bisector of a segment is a plane in 3D), **angle bisector** (a line; undefined for opposite arms), **reflect** a point in a plane, **rotate** a point about a line (the axis direction sets the sense), **translate** by a vector, **dilate** about a point, and **sphere with radius**. The Measure group works on 3D objects: distance, angle (at the middle of three points), length of a segment or circle, perimeter and area of a polygon, area of a sphere, cube, pyramid or prism, **volume** (new, 3D only) of a sphere or solid, and radius. A measurement is a live 3D object shown as a number standing in space; it follows the figure while you drag, is deleted with what it measures, and is saved with the document. Rotation angle, scale factor and radius are typed in the same boxes as in 2D. Vectors are not drawn in 3D yet.
- Hyperbolic geometry: **arcs, sectors, semicircles, tangents, points on objects, vectors and the compass**. An arc is part of a hyperbolic circle, from its start point round the centre to the direction of the end point (a semicircle runs from its second point half way round the midpoint); a sector adds the two geodesic radii. Lengths and areas are hyperbolic: an arc of angle θ on a circle of radius r has length `θ sinh r` and its sector has area `θ (cosh r − 1)`. Tangents from a point to a hyperbolic circle (two from outside, one from a point on it, none from inside) and the tangent at a point on a circle are geodesics that touch it and are perpendicular to the radius there. A point placed on a line, segment, ray, circle or tangent slides along it by hyperbolic projection (it stops at the ends of a segment). The vector tool works in the disk (the head follows the curve) and the compass makes a circle of the distance between two points.
- **Regular polygon** tool (Euclidean): choose the two ends of the first side and the number of sides (3–64); the polygon turns anticlockwise. Its other corners are rotations, so the whole figure follows the two points when they are dragged. **Compass** tool: a circle whose radius is the distance between two points (the construction already existed and could be imported; it now has a button).
- Hyperbolic geometry: **ray, perpendicular bisector, angle bisector, reflection, rotation and translation**. A ray runs from its start through a second point to the boundary circle (its rubber band is drawn as the true geodesic ray). The perpendicular bisector is the geodesic perpendicular to a segment at its hyperbolic midpoint, so every point of it is equally far from both ends; the angle bisector splits the angle at its vertex (a straight angle by the perpendicular). Reflection in a line, rotation about a point and translation along the geodesic from one point to another are isometries of the disk, so distances, angles and areas are preserved; points at infinity stay on the boundary circle. They follow the figure when points are dragged. There is no dilation (the hyperbolic plane has no similarities) and no single parallel through a point: it has two limiting parallels and many ultraparallels, so *Parallel* is still not offered.
- Hyperbolic geometry: **circles, angles and polygons**. A circle is the set of points at one hyperbolic distance from its centre (centre and point, centre and radius, three points); it is drawn as the smaller Euclidean circle it is in the disk (its centre is *not* the hyperbolic centre) and the engine refuses a circle that would not fit in the disk, a centre or radius point at infinity, and three points that lie on a line, horocycle or hypercycle instead. Circles can be intersected with lines, segments and each other (two points each; the classic two-circle construction works). Polygons are bounded by geodesic segments, may have vertices at infinity and are refused when they cross themselves; Angle and Angle between two lines are read at the vertex from the conformal disk, and a vertex at infinity is refused. The Measure group now also measures perimeter (infinite with a vertex at infinity), area (Gauss–Bonnet, π for an ideal triangle) and radius, and the length and area of a circle (`2π sinh r`, `2π(cosh r − 1)`); slopes still do not exist in the disk. The circle tool shows its rubber band as the true hyperbolic circle.
- Distances to infinity are drawn as an open dimension: the line standing off a segment runs on to the boundary circle and dissolves there instead of stopping, there is no gauge line at an end at infinity, and the length is written as an upright **∞** a little larger than ordinary numbers (a whole line is open at both ends).
- Hyperbolic geometry: points at infinity. A point placed or dragged within a few pixels of the boundary circle snaps onto it and becomes an ideal point (drawn hollow). Lines and segments may end at one, so a segment can be a ray or a whole line running between two points of the boundary; the distance to an ideal point is infinite (shown as ∞), its midpoint does not exist, two lines sharing an ideal end never meet, and the perpendicular from an ideal point to a line is built by reflecting the point. Points still cannot lie between the disk and its boundary. The old rule that kept a dragged point just inside the circle (which made lengths near the rim look finite) is gone.
- Measure tools (new **Measure** group in the dock): distance between two points, length of a segment, arc or circle, perimeter of a polygon, area of a polygon, circle or sector, radius of a circle and slope of a line. A measurement is a real object (it can be hidden, styled, undone, saved, and is deleted with what it measures), shown as a small label that follows the figure while you drag. Distance and segment length are drawn like a technical dimension: a faint line standing off the segment with a gauge line at each end and the number written under it, turned along the line (kept a fixed distance away on screen, whatever the zoom); the other quantities are a small label. Values are computed in the engine (`pnm-core::measure`), per geometry; in a hyperbolic document the quantities are hyperbolic lengths and areas, and the dimension line of a distance or segment length is curved (it stays the same hyperbolic distance from the segment). Measurements are not written to `.ggb` yet (they are listed as skipped in the export report), and a `.pnm.json` containing them cannot be opened by older builds.
- The tools each geometry offers now come from one table (`TOOLS_BY_GEOMETRY` in `lib/geometries.ts`), so the dock of a geometry grows as the engine learns its constructions.
- Geometry button next to the 3D button, named after the current geometry (**Euclidean**, **Hyperbolic**): its menu lists each geometry with its curvature (K = 0, K = −1, K = +1, none for projective) and picks the geometry of the document. The picker reads from one table (`lib/geometries.ts`) and takes K from the document when it has one, so real-valued curvature can reuse it later. *Hyperbolic* (K = −1) works in the Poincaré disk: the boundary circle is drawn, lines and segments are geodesics (diameters or arcs orthogonal to the boundary), and the Point, Line, Segment, Midpoint, Intersection, Perpendicular, Circle, Polygon and Angle tools use hyperbolic meaning (the perpendicular is orthogonal in the disk, a midpoint is the hyperbolic midpoint). Other tools, the grid, axes and 3D are unavailable in a hyperbolic document, and exports are refused rather than drawn as Euclidean. Switching geometry starts a new empty construction after a confirmation. Spherical and projective are listed but disabled until their constructions exist; projective geometry is shown as "not a curvature".
- Engine: hyperbolic, spherical and projective geometry kernels in `pnm-core` (`hyperbolic`, `spherical`, `projective`), with the document's family and model stored in an optional `geometry` field (absent means Euclidean; existing files are unchanged). Only the hyperbolic one is reachable from the app so far.

- 3D: hidden edges are dashed by default (switch "Hidden edges dashed" in the menu off to get the plain view). It draws a technical-drawing view: edges that show are solid, edges hidden behind a face are dashed (found along each line, so a line that passes behind a face changes style exactly where it crosses its outline), and faces lose their own outline in favour of their edges.

### Changed

- 3D: a sphere is drawn with fewer and thinner lines: five parallels and five meridian circles as hairlines (a faint grid, not dashed when behind the surface) and no outline on its facets, so it reads as a ball without a dense wire mesh. Zooming in adds finer grid layers (the spacing halves at about 110 px and again at about 240 px of on-screen radius, fading in), so a large sphere does not look sparse; the engine offers them as extra layers (`Item.detail`) and the view decides which to draw.
- 3D: the dissolve at the borders of the view is now a CSS gradient mask on the canvas instead of four gradient strips painted every frame; an empty frame went from about 10 ms to 3-4 ms in the benchmark, and the dissolve no longer drops out while the machine is struggling. Hidden-edge lookups always go through the screen grid (30% less occlusion time on sparse scenes), and colour parsing is cached.
- 3D: where a face covers an edge is now solved exactly along the edge (`lib/hiddenLines.ts`) instead of sampled at 13 or 49 points, so the dashed/solid change falls exactly where the edge crosses the face's outline. In the benchmark, 30 cubes drawn with hidden edges dashed went from 24 to about 10 ms of drawing work per frame (spread out) and from 50 to about 10 ms (overlapping). Dashes keep their rhythm across a hidden stretch, a face's own edges no longer count it as covering them, and hidden edges stay dashed while the machine is too slow for the other effects. The 3D benchmark gained cube scenes (`/?bench=100`).
- 3D: a sphere now swells out of its centre when it is made and shrinks back as it fades when deleted. A deleted solid made of several pieces (a sphere's faces and rings) used to leave only its first piece fading while the rest vanished at once.
- Look: a very faint cold-blue nebula drifts behind the stars (painted once into a cached canvas and slid with `drawImage`), and the stage has a soft lighter centre fading to black at the edges.
- Look: one accent colour (a cold light blue, `--accent` in `app.css` and `ACCENT` in `renderer.ts`) now marks what you are touching: the selected or hovered object (unless you gave it a colour), its handles, the pulse when a point is placed, focus rings, active tools and sliders. A picked curve also gets a spark of white-hot light that runs once along it (about 0.9 s, skipped on a slow machine). Everything else stays black and white.
- View bar: the presentation button is now the last one, and grid and axes sit next to each other.
- 3D: the ground grid keeps its dissolve towards the distance at all times (it was dropped while a slow machine was moving). Its lines are cut into five pieces drawn in eight opacity levels instead of one gradient per line, which is also cheaper (the grid-and-axes-only frame went from 18-29 ms to about 11 ms in the benchmark). Points keep their glow unless the scene has over 200 items and the machine is slow.
- Narrow screens, 3D: the slider panel sits above the hint line instead of touching it.
- 3D: a sphere is now a polyhedron of translucent faces (24 x 12, 15 degrees each) like the faces of any other solid, with its meridians and parallels drawn faint like the ground grid instead of bright wire. Lines with a low opacity are now drawn that faint (the floor was 35%).
- 3D: points and lines that lie behind a translucent face are dimmed by it, and a line that passes through a face is dimmed only where it is behind (faces were always drawn under every line and point, so depth was hard to read). It is skipped while a slow machine is moving.
- Mobile: double-tapping no longer zooms the page (`touch-action: manipulation`, `maximum-scale=1`, and iOS gesture events blocked), so there is nothing to reload to undo.
- 3D: the viewer uses the same adaptive quality as 2D (no point glows, line halos or edge fade, and a flat ground grid, while a slow machine is moving; an orbit frame in the benchmark takes about a third as long), and dragging a 3D point no longer re-reads the object definitions on every move.
- Adaptive drawing quality: on a machine that cannot keep about 28 fps, the curve halo and the edge fade are skipped while panning, zooming or dragging and drawn again when you stop (a pan frame in the curve benchmark takes about half as long). Fast machines are unaffected.
- Panning and hovering over function graphs and equation curves no longer resample them: samples are cached over a box slightly larger than the screen (pan about 15x faster in the curve benchmark). Curve halos use one wide stroke instead of two.
- Function graphs and equation curves are evaluated through a compiled stack program (`Expr::compile`) instead of walking the expression tree for every sample; values are identical, and zooming a curve-heavy scene is about 25% faster.
- 3D: dragging a point and refreshing the object count no longer serialise the whole scene to JSON (`space_item_count`, `space_point`).
- The geometry engine's WebAssembly file is preloaded so it downloads while the page scripts load.
- `?bench=N` also measures startup, point drag, curve pan/zoom and hover hit-testing; results in `benchmarks/README.md`.

### Fixed

- Toolbar layout: on windows too narrow to hold the toolbar between the buttons on either side of it (roughly 760–1250 px wide, depending on the tools), it covered the undo, redo, geometry and 3D buttons. It now drops to a row of its own below them whenever it would overlap, and the hints and panels that hang under it move down with it. The file menu and the geometry menu are drawn above the toolbar instead of under it.
- Long menus scroll: a tool family's menu (for example Constraints) that is taller than the window now scrolls with the mouse wheel, its scrollbar, a mouse drag or a swipe, instead of running off the screen; the file menu can also be dragged. Entries no longer squash into each other, and the menu is a little wider so long names wrap less.
- Lag while working in 2D: the 3D view kept redrawing itself behind the 2D canvas on every frame (its idle orbit never stopped), about 1,500 canvas strokes a second doing nothing. A hidden 3D view now draws nothing, and the background sky drops to 10 frames a second once it has settled. Measurement dimension lines also no longer recompute every point's position once per measurement.
- Narrow screens: with the function tool open, the slider panel no longer covers the function list, and the zoom bar now sits above both instead of behind them.

### Added

- Presentation: two new steps. *Draw* grows the selected objects stroke by stroke (hidden until its step) instead of fading them in, and *Indicate* swells a soft accent glow around them once, like a "look here". Captions now write themselves in word by word.
- Landing page: the title assembles itself from points of light over the starry sky and then settles into smooth Garamond-style lettering with *et* in italic accent colour (the first of EB Garamond, Garamond, Iowan Old Style, Palatino Linotype, Georgia that the system has; no font is bundled), and the origin of a coordinate plane is the way in. Clicking it opens your latest local draft (or a blank canvas); "New canvas" starts empty. A ring spreads from the origin and the grid and axes grow out of it. The animation runs for about two seconds and then stops drawing. The four examples (a slider-driven wave, a triangle and its circumcircle, a stretching ellipse, a 3D point circling a sphere) stay in the menu under *Examples*, which now scrolls on a short window.
- Presentation: an "Animate slider" step runs a slider from one value to another over time (smooth, linear, ease-in or ease-out), so graphs, equation curves and 3D points that depend on it move during playback. Leaving the presentation puts the sliders back, and the saved file keeps the value they had before. Still-frame exports show the slider at that moment. The presentation panel also opens in 3D (slider, pause and camera steps), so 3D points and objects driven by a slider can be animated. In 3D, "Camera here" turns the view to where it is now and "Spin 360°" turns once around the scene (yaw is interpolated without taking the short way round); leaving the presentation restores the view. Every step's duration, and a slider step's start and end values, can be edited in the panel.
- Objects tab: grouped by kind by default (Points, Constructed points, Lines, Circles & arcs, Conics, Polygons, Functions & curves, Angles, Loci), with other views — creation order, a built-from tree, drawing layers, and shown/hidden. Groups collapse; each row shows its definition and has eye and delete buttons.
- With the Function tool, the functions and equations you have plotted are listed at the bottom, attached to the formula bar (show/hide, delete, select); the zoom bar moves up above them and the side tab shows only properties.
- About 40 more functions for formulas: `sinc`, `sind/cosd/tand`, `haversin`, `exp2`, `expm1`, `ln1p`, `pow`, `quotient`, `clamp`, `lerp`, `smoothstep`, `heaviside`, `sawtooth`, `triangle`, `logistic`, `relu`, `lgamma`, `erfc`, `lambertW`, `nPr`, `fib`, `isPrime`, `totient`, `sumDigits`, `mean`, `median`, `stdev`, `normalPDF`, `normalCDF`, `binomialPMF`, `poissonPMF`, `exponentialPDF`, `distance`, and `round(x, digits)`. The reference in the menu shows them all, with a page icon.
- Curves given by an equation in `x` and `y`, such as `x^2 + y^2 = 1`, `x*y = 1` or `(x - a)^2 + y^2 = r^2` (sliders allowed): type them in the Function tool. They are drawn live at the screen's resolution, can be selected, exported (SVG, PDF, TikZ, PNG, `.ggb`) and are imported from GeoGebra files.
- *Functions & equations* in the menu: a searchable reference of every built-in function, constant and notation.
- 3D points given by a formula or by `Rotate` in a `.ggb` import as live points driven by sliders, with the path of a traced point drawn; the parameter sliders now also show in the 3D view. Opens `Magnus.ggb`-style files that were empty before.
- Constraints can name derived points as well as free ones (the free points they depend on move), and a new constraint keeps a point on the conic through five points.
- Angle between two lines (tool, and import of `Angle[line, line]`), and free vectors from GeoGebra files (drawn from their start to a movable end point).
- Drawing layers 0–9 per object (Layer in the inspector; imported from GeoGebra), drawn back to front.
- *Export GeoGebra (.ggb)* in the menu. Objects with no GeoGebra command, and constraints, are listed rather than dropped silently.
- PDF export: choose Helvetica, Times or Courier (Latin-1 accents now work), or embed your own TrueType font so labels can use any glyph it has.
- Transformed points (reflection, rotation, dilation, translation) travel from source to image when created, and can be replayed from the inspector.
- 3D: a Done/Cancel chip while a shape is half-built; hold a finger on a control to see its tooltip. The dock icon of a tool group now follows the tool you picked.
- 3D lines no longer stop short when seen along their length: the camera's near cut is much closer, and an end that is cut by the camera or runs to infinity fades out instead of ending.
- Select and Pan are one **Move** tool: drag a point to move it, drag the empty canvas to pan, and a new *Select area* button in the bottom-left pill (or Shift-drag) draws a selection box. Touch: pinch to zoom and two fingers to pan in 2D, pinch and two-finger orbit in 3D, larger touch targets, a dock that wraps instead of overflowing, long-press to open a tool group, Done/Cancel chip for multi-point tools, and the object list as a bottom sheet on phones. 2D lines and rays are clipped to the canvas rather than at a fixed distance from their origin, so they never visibly end.
- 3D lines, rays and planes are now cut against the camera and the screen instead of at a fixed distance: they run on indefinitely, no longer vanish when the camera looks along them, and dissolve at the screen border. README rewritten to match what the app does today.
- Everything that runs off the edge of the view dissolves instead of stopping: a soft fade along the borders of the 2D and 3D canvases, lines and rays that fade out at their far ends in 3D, a 3D ground grid whose lines fade towards the edges, and a 2D grid that appears with a soft band instead of a hard ring. New tools: Vector (a segment with an arrowhead, also exported to SVG) and Angle (an arc at the vertex with its size in degrees); both import from GeoGebra's `Vector` and `Angle` commands.
- Locus and Envelope: the Locus tool traces a point while another point runs along a curve, the Envelope tool draws the curve a family of lines or circles wraps around (the perpendicular bisectors of a point and a point on a circle give an ellipse). Both follow the construction live, export to SVG, and import from GeoGebra's `Locus` and `Envelope` commands, so the sample `envelope.ggb` now imports completely.
- Smart snapping: in 3D a dragged point is pulled onto a nearby plane (or, going up and down, onto the Oxy plane, a horizontal plane or another point's height) and says so; in 2D snapping to objects is now on by default (toggle in the menu). The plane drag guide is a dashed grid that fades out with distance, so it reads as an infinite plane. All nine sample `.ggb` files open; non-geometric objects (lists, statistics, Envelope, complex expressions) are listed in the import report.
- One undo/redo timeline for 2D and 3D: Undo steps back through edits in the order they were made, whichever view they were made in (3D point, then 2D point, and so on).
- 3D polish and 2D↔3D link: deleted 3D objects fade out, the 3D grid and axes fade and grow when toggled like in 2D, switching 2D/3D cross-fades with the camera swinging in, and the 2D construction (points, lines, circles, conics, polygons) now appears flat on the Oxy plane in the 3D view. Every 2D object can be selected and dragged across the Oxy plane from 3D (a line, circle or polygon moves its free points together) (one undo step, constraints re-solve), and 3D points show in 2D as faint dashed rings with their height. Points deleted in 2D now really fade out (the glow was resetting the fade).
- The bottom-left pill is the same in 2D and 3D (zoom, fit, grid, axes; presentation stays 2D-only). In 3D the perspective switch and show-hidden live in the menu, the object count and work-plane height next to the file name, and exports use the menu. The starry sky has fewer, steady stars with an occasional single pulse.
- 3D performance: the ground grid is capped at about thirty lines however large the scene, projection constants are computed once per frame, point glows use one cached sprite per colour, hover picking runs once per frame, and the view no longer spins by itself while objects exist. The 3D controls moved into the bottom-left pill shared with 2D. The starry sky is drawn at a quarter of the resolution at 24 fps.
- The 3D view shares the 2D toolbar (same groups, icons and shortcuts; tools without a 3D behaviour are hidden and a Space group adds planes and solids). Points move in the Oxy-parallel plane on a drag; clicking a selected point again switches to dragging along Oz, with an on-screen plane or axis guide.
- Conics, continued: hyperbolas draw and accept points on both branches, touching curves are found as intersections, conics through five points and conics given by an equation (also imported from `.ggb` `Conic[...]` commands and conic matrices), more formula functions (asec, acsc, acot, sech, csch, coth, fact). The toolbar groups are reordered with the function graph last.
- 3D construction like the 2D tools: live 3D points, lines, planes, spheres, circles, polygons, pyramids, prisms, cubes and their intersections, dragging, undo/redo, hiding, deleting, draw-in animation, SVG and PNG export of the 3D view (see `docs/3D_PROTOTYPE.md`).
- Conics: ellipse and hyperbola (two foci and a point), parabola (focus and directrix) with draw-in animation, points that slide on them, tangent at a point, line, conic and circle intersections (up to four points), export to every format, and three constraints that keep a free point on a conic.
- Formula language rewrite: GeoGebra function names and aliases, `if` chains, comparison chains, named parameters (sliders) and references to earlier functions; formula bar with autocomplete (signatures, docs, Tab/Enter), live errors with position and "did you mean".
- Parameter panel with sliders; GeoGebra numeric elements import as parameters.
- 3D view with a 2D/3D toggle: orbit/zoom, perspective or orthographic, hidden items, SVG export. 3D .ggb content (points, lines, planes, polygons, quadrics, circles) imports as static geometry.
- Grid and axes now animate when toggled; new graphs grow outward from the origin; slower draw-in; smoother point fade-out.
- Constraints are solved live while dragging (display only, one undo step on release) and drawn as badges on the canvas.
- Presentation: Focus step and still-frame export at the current timeline position.
- `pnm_core::space`: a scoped 3D prototype (points, segments, orbit camera, projection, SVG) with measurements in `docs/3D_PROTOTYPE.md`.

- **Phase 3:** native schema v2 with an explicit migration from v1, document metadata, optional object labels and an undoable hidden flag (colour styles and layers are still open). New `pnm-import` crate with a GeoGebra `.ggb` importer (`docs/COMPATIBILITY.md` lists exactly what maps) that returns a per-object compatibility report, shown in the app; skipped source XML is preserved in the document. Open `.ggb` from the menu or drop it on the canvas. New dependency: `roxmltree` (MIT OR Apache-2.0).
- **Phase 4:** more constructions (circle through three points, fixed-radius circle, tangents, perpendicular and angle bisectors, polygon, reflection, rotation, translation, dilation) and a deterministic constraint solver (fixed, horizontal, vertical, distance, parallel, perpendicular, equal length on free points) that reports fully / under / over-constrained or inconsistent systems in plain language. Constraint edits and solves are undoable.
- **Phase 5:** TikZ, PDF and PNG export next to SVG, sharing one scene so all formats agree, with publication presets (paper, worksheet, slide, as on screen).
- **Phase 7 (presentation mode):** an optional timeline stored in the document (`timeline` in the project JSON): show, hide, highlight, camera move and pause steps with captions. `timeline::evaluate` is a pure function of the time, so playback, scrubbing and still frames agree. Edit it from the Present button.
- **Phase 3/4 follow-ups:** point on object (click a line, segment, ray or circle with the Point tool; it slides along it), arc, sector, semicircle, compass circle (radius = a distance), function graphs `y = f(x)` (safe built-in expression parser, no `eval`), all in SVG/TikZ/PDF/PNG export. The GeoGebra importer now reads Point(path), OrthogonalLine, IntersectPath, Semicircle, CircleSector, functions, built-in axes, inline commands such as `Segment[A, B]`, numeric inputs, free lines and two-output intersections; 3D objects, lists, loci, envelopes and curves are reported as unsupported. Tested against real sample files kept locally and not committed.
- **Phase 6:** `pnm_import::detect` recognises PnM, GeoGebra archives and GeoGebra XML by content; everything else is reported as unknown (see `docs/COMPATIBILITY.md`).
- The tool bar now sits at the top of the window.
- Per-object styles (line style solid / dashed / dotted / dash-dot, thickness, opacity, colour, point size), edited in the Properties panel, saved in the document, imported from GeoGebra (dark colours are skipped because they would be invisible on the black canvas) and honoured by SVG, PDF, PNG and TikZ export.
- New animations: polygons draw their outline edge by edge and then bloom their fill; deleted objects (and undone creations) fade out with a ring; hiding and showing cross-fade; undo/redo of a deletion redraws the objects in.
- Exports are clean figures: no glow, stars or screen effects, only the chosen preset (paper, worksheet, flat dark slide).

- Added marquee selection: dragging on empty canvas in the Select tool selects every point inside the rectangle and every object whose defining points are all inside. Delete removes the selection as a single undo step (`History::record_remove_many`, `delete_objects`).
- Added object snap (`Construction::snap_to_object`, key O / Settings toggle): new and dragged points are projected onto the nearest line, segment, ray or circle within 8 px. The dragged point's own constructions are ignored. The result is still a free point.
- Selecting a line, segment, ray, circle or derived line now rings its defining points with dashed handles.
- Added a documented numeric tolerance policy (`RELATIVE_TOLERANCE`, `PARAMETER_TOLERANCE`) with near-tangent, near-parallel, segment end-point and out-of-range tests.
- Added grid snapping (`Vec2::snapped`, `snap_to_grid`, key G / Settings toggle) for point creation and dragging.
- Added a direct third-party dependency notice inventory and a documented dependency-license review policy.
- Added `cargo-about` configuration/template for Rust core/WASM and Tauri dependency reports.
- Added npm dependency license scanning, HTML rendering, and a generated report index.
- Added `.gitattributes` for consistent LF normalization, binary asset handling, and generated-file classification, plus `.editorconfig` defaults.
- Added third-party notice copying to web builds and Tauri bundle metadata for the project license and dependency notices.
- Added a manual/PR-triggered license-audit workflow and documented lockfile/release requirements.

### Changed

- Enabled `serde_json`'s `float_roundtrip` feature so saving and reloading a project is bit-exact (it previously shifted some coordinates by one ulp, e.g. 1.16 → 1.1600000000000001). Found by a new randomized round-trip test; no new dependencies.
- Restored `LICENSE` to the exact text of the repository's initial commit: the later edit had cut the MIT liability disclaimer and altered the holder line. The copyright holder line is `PnM contributors`, confirmed by the owner.
- The Tauri bundle now installs the full license set (`LICENSE`, notices, all generated reports, npm license texts, licensing guide) under `licenses/`, not only the notices and the index.
- CI and Pages deployment use `npm ci`; the license-audit workflow runs on every pull request, on `v*` tags and on relevant pushes, requires committed lockfiles, uses `--locked`, and fails when reports are stale.
- `THIRD_PARTY_NOTICES.md` now lists the MPL-2.0 components with source locations and no longer describes the reports as unverified.

### Changed

- Undo/redo is now operation-based (`pnm_core::History`) instead of storing a full copy of the document per step. A drag is one step, merely pressing on a point no longer creates an empty undo step, and history keeps up to 500 steps. Randomized tests check that undoing and redoing arbitrary edit sequences restores the exact construction.
- The tool rail can be scrolled by dragging with the mouse (a drag never triggers a tool click), and by the mouse wheel when it overflows horizontally. Its scrollbar is hidden.

### Added

- Explicit `DependencyGraph` in `pnm-core` (`parents`, `children`, `ancestors`, `descendants`), exposed to the web app. Deleting an object now uses it (linear time instead of repeated full scans), and the properties panel shows what an object is built from, what uses it, and how many objects a delete would remove.
- Perpendicular and parallel lines through a point (tools N, A). They follow their reference line, segment, ray or another derived line, and can be intersected like any line. `pnm-wasm` exposes `straight_geometries()` so the renderer no longer recomputes line geometry.
- Segment, ray, midpoint and intersection constructions in `pnm-core`, exposed through `pnm-wasm` and the web UI (tools S, R, M, X). Midpoints and intersections are derived points that follow their parents; an intersection that no longer exists is hidden, not an error.
- Project files may now contain `segment`, `ray`, `midpoint` and `intersection` objects (schema version stays 1; older PnM versions cannot open files that use them). Objects may only reference objects with smaller IDs, which rules out dependency cycles.
- `scripts/check-license-reports.mjs` and `scripts/license-policy.json`: verify reports against lockfiles, `cargo tree` and an npm license policy.
- A "Licenses" link in the web app status bar pointing to the deployed third-party license index.
- `docs/COPYRIGHT_AUDIT.md`: dependency inventory, open owner decisions and distribution-readiness verdict.

## [0.3.0] — 2026-12-05

### Product direction

- Made PnM a web-first, local-first application: open the site and start using it without an account, login, registration, backend, or cloud service.
- Clarified that local autosave is browser-profile storage, not cloud synchronization or a substitute for downloading project files.

### Added

- Automatic local draft save and restoration using browser local storage.
- First-run welcome workspace with a one-click sample triangle and immediate access to the point tool.
- Pointer-centered wheel zoom, Space/middle/right-drag pan, zoom controls, reset view, and fit construction.
- Drag-and-drop `.pnm.json` project opening.
- Local theme persistence, file/tool keyboard shortcuts, and a visible autosave state.
- Explicit privacy and data ownership notes in the app and documentation.

### Notes

- The web app still runs entirely in the user's browser; local autosave is not synchronized between browsers or devices.
- No authentication, analytics, telemetry, API calls, or cloud storage are included in this release.
- Static JSON/TOML/YAML and targeted TypeScript/viewport checks passed; full Rust/WASM/Svelte builds remain unverified in this environment (see `docs/VERIFICATION.md`).
- Rust/WASM and frontend production builds have not been executed in this environment; see the handoff notes for the verification status.

## [0.2.0] — 2026-12-05

### Changed

- Replaced the experimental Dioxus-only application UI direction with a Rust-first hybrid architecture.
- Adopted Svelte + TypeScript for the UI and Canvas 2D for the initial live renderer.
- Kept mathematical and document logic in a standalone Rust core.
- Added a WebAssembly boundary so the same Rust geometry engine runs in the browser and Tauri WebView.
- Added an initial Tauri 2 desktop shell.
- Updated the project plan, architecture documentation, compatibility matrix, and roadmap.

### Added

- `pnm-wasm` WebAssembly bridge with a small typed engine API.
- Browser UI for selection, point, line, and circle construction.
- Canvas 2D renderer for supported objects.
- Project new/open/save flow for `.pnm.json` files.
- Rust-generated SVG export.
- Rust-side project input-size and object-count limits.
- Tauri capability configuration with no native plugin permissions enabled by default.
- Web, WASM, and desktop CI jobs.

### Notes

- 0.2.0 is an experimental foundation, not a feature-complete geometry editor.
- External format import, constraints, advanced geometry, GPU renderers, and publication exports beyond SVG remain future work.
- CI configuration is included, but this source handoff has not been verified by running Rust, WASM, npm, or Tauri builds in the current environment.

## [0.1.0] — 2026-12-05

### Added

- First experimental Rust geometry core.
- Initial Dioxus/WebAssembly UI prototype.
- Point, line, and circle construction.
- Basic project JSON support, undo/redo, and SVG export.

### Superseded

- The Rust-only Dioxus UI prototype has been superseded by the 0.2.0 hybrid architecture. The independent Rust geometry model remains the foundation.
