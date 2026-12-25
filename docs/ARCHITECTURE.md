# Architecture

## Overview

PnM uses a Rust-first hybrid architecture. Rust owns mathematical truth; Svelte/TypeScript owns the UI and browser presentation; Canvas 2D draws the current scene; Tauri 2 hosts the same web application in a desktop WebView.

```text
Svelte + TypeScript UI
        |
        | commands / snapshots
        v
pnm-wasm (wasm-bindgen)
        |
        v
pnm-core (Rust)
        |
        +-- geometry primitives
        +-- construction objects and references
        +-- project validation / serialization
        +-- basic SVG export

Canvas 2D + WebGL 2 layer <--- construction snapshot

Tauri 2 ---> desktop WebView hosting this same frontend/WASM package
```

## Responsibility boundaries

### `pnm-core`

- UI-independent data types and construction operations.
- Stable numeric object IDs.
- Point, line, and circle definitions.
- Reference validation and dependency-aware deletion.
- Project JSON validation and serialization.
- Basic deterministic SVG export.
- Geometry kernels beyond Euclid, as stateless functions that do not touch the Euclidean engine: `hyperbolic` (Poincaré disk), `spherical` (unit sphere) and `projective` (P²(ℝ)); elliptic geometry (`elliptic`) works with the unit vectors and curve types of `sconstruct`, counting `p` and `−p` as one. `geometry` holds the family and model of a document (default Euclidean). A model other than the one a family keeps its coordinates in is only a way of drawing: `view` maps what is shown (positions, curves, angles, dimension lines, exports) and maps back what is pointed at, and can stand part of the way between two models so one is seen to turn into the other (on the sphere by moving the point it is seen from, in the hyperbolic plane by a Möbius map, so that every frame is a picture of the plane). What a model does not show (the far hemisphere of the gnomonic view) is a NaN gap in a polyline and is left out of positions; the boundary of a model that is not the unit circle comes from `model_boundary`, and while a 3D view is up the engine speaks the kept coordinates (`show_stored`). Hyperbolic conics are sampled in `hconic` and hyperbolic 3D (the Poincaré ball, sampled through the Klein model) in `hsolid`; the constraint solver switches to hyperbolic residuals in such a document. `hyperbolic` and `spherical` are wired into constructions (`hconstruct` and `sconstruct`, reusing the Euclidean object kinds with their own meaning), WASM and the UI; `projective` is wired in as well (`pconstruct`: every point and line is a homogeneous triple and incidence is all there is; lines reach the canvas as ordinary straight geometries, and a point at infinity is reported at `INFINITE_REACH` along its direction, a display convention that the renderer draws on the rim of the view while dependent objects keep using the exact triple; in the `projective_disk` view every position is instead read and reported as the orthographic top view of the closed upper hemisphere, the rim being the line at infinity, and lines and conics reach the canvas as the polylines of that picture) A spherical document stores each point as its stereographic image (`sconstruct::from_plane` / `to_plane`), computes with unit vectors, and hands the canvas polylines, circle images and angle shapes through the same channels as the disk; its 3D view is the globe produced by `spherical_items` (the graticule, the figure, filled polygons, measurement numbers and dimension lines). The globe is built on with the plane's tools: `Space3D` turns the pointer into what is under it (`Viewer3D.globeAt`, `pickGlobe`) and the engine turns the spot into a plane position (`globe_to_plane`), so `App.svelte` runs the same `applyTool` as for a plane click.
- An elliptic document stores each point as its stereographic image in the closed unit disk and takes a position asked for outside it to its antipode. Its outlines are polylines of the disk with three marks, NaN points whose `y` is `PEN_UP`, `PEN_DOWN` (between them the outline runs along the rim: a filled region is closed there, no side is stroked) or `RING` (two parts of one region); `ViewMap::marked_outline` carries them into the gnomonic view, and the canvas and the exports read them. A dimension line that goes over the rim has a plain NaN point there.
- `bend` makes the Euclidean, hyperbolic, spherical and elliptic planes one plane of curvature K in [−1, 1]. The family follows the sign of K, so the kernels above do the work at K = ∓1, and `geometry.curvature` and `geometry.unit` give the length scale L = unit / √|K|: coordinates are p = z / 2L, lengths shown are L times those of the kernel, and the views magnify by 2L. Changing K keeps each point's direction and measured distance from the origin, solves the constraints again and keeps points on curves and chosen intersections where they were. `bend_blockers` and `switch_blockers` name what has no meaning on the other side, read from the same tables that check a loaded file. `switched` takes the flat plane to another metric or other sides with every coordinate kept. A change of curvature or plane is one undo step, computed from where a drag of the slider began. `minkowski` is the 1+1 spacetime, which keeps the Euclidean affine code and replaces what needs a metric.
- `constraints` solves the constraints of a document, and the lengths a slider keeps, piece by piece: constraints that share free points make one piece. Each step is Levenberg–Marquardt on normal equations that `sparse` stores without their zeros and eliminates in an order that adds few. The same elimination tells which equations follow from others, up to the share `REST` of a row, and so counts the degrees of freedom. A length asked for beside others must be new by the share `GOOD_PART`, or the solver would crawl.
- `kappa` is the kernel of the curved plane that came before (metric `|dz| / (1 + K|z|²/4)`); it is kept to read such files, which `opened` turns into the plane of their curvature, and to draw the grid of a bent plane.
- `quotient` is the torus, the Möbius strip and the Klein bottle: a rectangle and the maps that take the plane back into it. A construction is made in the plane on the nearest copies and read in the rectangle; an intersection's index counts the meetings outwards along the first curve, so it does not change when a point crosses a side. Curves reach the canvas cut at the sides, with the same NaN marks as the elliptic outlines, and so do dimension lines; a line or a ray runs on to a side of the rectangle, and one that closes is drawn once round. The canvas draws the rectangle only. All three share the rectangle, so going from one to another changes the family and nothing else; the round torus of `surfaces` has a rectangle of another height, and points keep their share of it (`carried_to`). The 3D pictures of the torus and the strip (`Glue::embed`) do not keep lengths; a ray is turned back into a place on a mesh of the embedding.
- `conformal` is a plane whose metric is a factor λ(x) times the flat one, that of light among black holes or of a curved surface (see `docs/RIEMANNIAN.md`), `gconstruct` the constructions in it, and `surfaces` those surfaces in space. A document's solution is made once and kept with its objects, and the line between two points once for each pair and set of holes, so a drag solves only what it changes. When a point moves, the way round a hole is the shortest there is at each moment, not the one it was on.
- `inversive` is the plane with one point at infinity (see `docs/INVERSIVE.md`). Points are pairs of complex numbers, circles and lines one quadratic form of four numbers, and Möbius maps 2 × 2 matrices, so infinity needs no case of its own. The document keeps the figure as it is built; how the picture is moved, by the flow and by a turn of the Riemann sphere, is the field `motion` of the geometry. It is applied where the figure is drawn and undone where the pointer is read, like the other `ViewMap`s, and it is not an undo step.
- `symmetry` repeats the figure of a Euclidean, hyperbolic or spherical document under the triangle group (2, p, q), a field `symmetry` of the geometry that no construction knows of. A point p is lifted to X = (2p, 1 − K|p|²), on which every element is one 3×3 matrix. The engine gives the page the figure as short pieces and the visible elements as matrices, and the graphics card multiplies them (`lib/copies.ts` in 2D, `lib/spaceCopies.ts` in 3D), so a drag sends the figure once and not once for each copy. A press on a copy is folded back through the mirrors to the figure.
- `hsurface` puts the hyperbolic plane on a surface in space: the disk point p goes to (s p, s − 1) with s = 2 / (1 ± |p|²) for the hemisphere and the hyperboloid. The pseudosphere is the upper half plane above a horocycle, rolled up; one spot on it stands for many places of the plane, so a press is read as the place nearest a given one. A change of surface follows one of four continuous ways (disk and hemisphere, hemisphere and hyperboloid, hyperboloid and disk through the quadrics ρ² = 2h − K h², hemisphere and pseudosphere), and any other pair goes by way of the hemisphere. While the ball is coming or going its sphere and solids are sent along, fading. It returns 3D items for the viewer, and turns a ray under the pointer back into a disk point, so building on a surface runs the same commands as on the disk. The surface shown is view state of `pnm-wasm`, not part of the document. The app offers the three surfaces and the ball itself; the ball (`set_surface("ball", …)`) is also what the flat view outside 3D has.
- `hsolid` is hyperbolic space in the Poincaré ball. Points are kept in the ball; lines, planes and faces are worked out in the Klein ball, where they are flat, and carried back in small pieces, with more of them towards the corners. Bisectors and reflections are linear on the hyperboloid (`lift`), and circles are Euclidean circles of the ball. A volume is the signed sum over the faces of the solids between each and one place inside (`wedge`): a closed form along the ray and an adaptive integral along the sides, which holds up to corners next to infinity.
- `derivative` finds the derivatives of a formula, of any order, from the left and from the right by the rules: it carries a short Taylor series of each side through the compiled program of `expr`. A function without a rule (`gamma`) is measured from both sides instead, and only for its first derivative. A graph has a tangent at a point where it is continuous and both are finite and equal. A point on a graph keeps its x, and a drag puts it where the graph is nearest to the pointer.
- `integral` integrates by the rule of Gauss and Kronrod, cutting where it is least sure, to about ten digits; what cutting does not settle has no integral. A program keeps the sums it has made (`Sums`), so a graph of `integral(f, 0, x)` reaches each place from the one before it.
- `calls` knows which formulas call which functions, by their names: for what goes when a function is deleted, and for writing a new name into the formulas.
- `graph_area` holds the regions under graphs and between them. Everything is a matter of the height `f - g`: its integral, its size, and the strips of a sum. Lower and upper sums look at each strip in at least 8 places, narrow the best ones by the golden section, and look beside them for a pole. The places of a `point` sum are a formula worked out for every strip, so that a file always gives the same ones, also those chosen at random. The page asks for the outlines in the part of the plane it shows, and the number is of the whole region.
- `region` holds the curves of equations and the regions of inequalities. An inequality is an `Implicit` object whose formula has a comparison, and all that are shown make one system. A linear one cuts the frame exactly; any other is followed on a grid whose crossings are found by halving (`HALVINGS`), and a crossing over which the values do not come together (`JUMP`) is a jump or a pole, not a border. The result is closed outlines, filled by the even-odd rule. The hatching of the common region and the crosses on the rest are worked out here too, as strokes that hang on the origin, so the canvas and every export draw the same ones. The grid is worked out a row at a time (`Program::eval_row`), and the canvas asks for cells twice as wide while the machine lags.
- `named` lets an equation use what a text can, such as `MF/MH`. The names it uses are kept with the numbers of their objects in the field `refs` of the `Implicit`, all of them made before it, so nothing can go round in a circle; a name follows its object when that is renamed. For each figure the formula is written out once with the present values and everything downstream works with that. A value that is not defined makes the whole equation undefined. A point on such a curve keeps the place it was dropped (`near`) and is the point of the curve closest to that. A place of the curve already found bounds the search: every round looks at a grid that far to all sides, finest around `near`, and shrinks it to the best place there is.
- `meet` finds where the graph of a function meets another graph or something straight. The difference of two polynomials is a polynomial, whose roots are parted by those of its derivative, so an intersection is a number from the left, or along a line from its first point to its second. Any other is the root closest to `near` that is crossed in the same direction, found in windows that grow; a pole or a jump is not taken for one.
- `vectors` makes sums, multiples and projections of vectors out of objects there already were (translations, dilations, feet of perpendiculars), as one undo step each. A dilation may take its factor from a formula of sliders, in its field `by`.
- `places` finds where the name of a curve stands, from the curve as it is drawn: the polylines of the curved geometries, or the lines, arcs and samples of the flat one. The canvas (`curve_places`), the exports and the 3D view (`names_beside`, with its lines as they are seen on the screen) ask the same code, so a name is on the same side everywhere. The page only measures the letters and moves a name gently when its side changes.
- `marks` draws what says that things are equal, parallel or at right angles: strokes at the middle of a line in pixels (`curve_marks`, on the same curves as `places`), and the mark of an angle as distances about its vertex, which the exports and the surfaces in 3D share. The canvas draws the arcs of an angle itself and asks the engine only whether it is a right one.
- `live` reads the values in a text (see `docs/LIVE_TEXT.md`). It finds the names in `{…}`, adds what they ask for to a copy of the document, measures that with the code the measurements use, and leaves the arithmetic to `expr`. The field `live` of a text is set when its words are written, so a text of an older project keeps its braces. The canvas, picking and every export take the finished words from here. Objects of space are read by `live/space.rs`, which asks `solid::Solved`: everything in space worked out once, measured by the function the tools of space use.
- Input limit: 16 MiB of JSON text; maximum 100,000 objects and a maximum absolute coordinate of 1,000,000,000 units.

### `pnm-wasm`

- Exposes a small WebAssembly API around the Rust core.
- Owns undo/redo snapshots for the first application version; each history stack is limited to 100 entries and a 500,000 retained-object budget.
- Converts Rust errors into JavaScript exceptions at the FFI boundary.
- Does not contain geometric algorithms of its own.

### `apps/web`

- Svelte components and UI state.
- TypeScript pointer and keyboard event handling.
- Converts canvas coordinates into mathematical world coordinates.
- Calls the WASM engine for all construction operations.
- Draws the returned model on Canvas 2D (`lib/renderer.ts`), with lines, curves, points and their glows from a hidden WebGL 2 canvas (`lib/glLayer.ts`) copied onto it.
- Typesets mathematical notation in interface text with KaTeX (`lib/math.ts`, `lib/MathText.svelte`): text marks formulas with `$…$`, KaTeX is a lazily loaded chunk prefetched when the browser is idle, only woff2 fonts are shipped, and each formula is rendered once and cached. Canvas labels, tooltips and accessible names stay plain Unicode text.
- Formulas in the texts of a figure (`lib/formula.ts`) are set by KaTeX once, out of sight; the places of their letters, lines and roots are read from the page there, and the canvas draws them itself. Two other ways were tried on `\frac{BC}{\sin A}` with a number that changes in every frame. A layer of HTML over the canvas took about 2.3 ms a formula and frame, and would have to be kept in step with the drawing order, Manim's Write, the video and picking. A picture made from an SVG took 10 ms, came at least a frame late, and has no fonts of its own. Drawn on the canvas, only the digits of a value change while a point is dragged: all digits are equally wide, so a formula is set with zeros and set again only when a number gets longer or shorter. 300 set formulas are kept, apart from those of the interface. For SVG, PDF and PNG `lib/outlines.ts` turns the same places into outlines, with the letters read from KaTeX's TrueType files by `pdf_font`; those files are only fetched then. The words between the formulas stay text. The engine cuts a text into words and formulas in `tex`, which also reads a formula as plain words (`a² = 25`) for exports without a page.
- Two themes (`lib/theme.ts`): Space, the default, and Manim. The theme sits on `<html data-theme>` and in localStorage; CSS gives the Manim stage its charcoal background (the panels stay as in Space), grid and axes are kept per theme (off in Manim), and the renderers ask `isManim()` for colours (`lib/palette.ts`), stroke widths, fonts (KaTeX's Computer Modern, loaded with the theme) and the kind of motion (Manim's `smooth` rate, Create, Write, FadeOut). Glows report zero in the Manim theme (`lib/quality.ts`), which removes every halo at once. For the Manim stage the engine also gives the skin of a hyperbolic surface (`set_skin`, `Lift::skin` and `ball_skin` in `hsurface.rs`: small faces labelled `skin`); the 3D viewer shades it smoothly from corner normals and fills it with WebGL on a canvas of its own laid under the figure, the one place WebGL is used, while Canvas 2D draws everything else. A solid skin hides and dashes what is behind it; a see-through one (opacity under 0.7) is lit like glass, brightest toward its outline, and hides only its own grid.
- Handles browser file picker and Blob-based downloads.

### `src-tauri`

- Tauri 2 application shell.
- Uses the same frontend and WASM engine as the browser build.
- Starts with a restrictive capability configuration and no native plugin permissions.
- Future native commands should call the same `pnm-core`, never a second geometry implementation.

## WASM boundary rules

- Keep the API small and typed.
- Pass whole commands, not many tiny geometric operations.
- Return a compact snapshot after a completed edit or a batch of pointer events.
- Keep all object references and derived geometry in Rust.
- Add explicit error conversion and reject invalid values at the core boundary.
- If performance measurements show snapshot serialization is expensive, introduce incremental scene updates or shared linear buffers.

## Numeric policy

- All geometry is `f64`; coordinates are limited to `MAX_ABS_COORDINATE`. A result outside that range is reported as undefined, never clamped.
- `RELATIVE_TOLERANCE` (1e-12, scaled by operand size) decides "parallel", "tangent", "concentric" and "touching". Nearly tangent or nearly parallel input is treated as exactly so; anything visibly different is not.
- `PARAMETER_TOLERANCE` (1e-9) is absolute slack on a segment/ray parameter so an intersection at an end point is still found.
- `SOLVE_TOLERANCE` (1e-7) is how closely the live solver keeps a constraint. An angle within it of 90° is a right angle, so one that a constraint keeps perpendicular is marked by a square.
- Do not add other ad-hoc epsilons; add or reuse a named constant and a test.
- Non-Euclidean kernels add named constants, each with its own meaning: `DISK_BOUNDARY_MARGIN` (1e-9, keeps `1 - |p|²` away from zero in the Poincaré disk; points closer to the boundary are rejected, not clamped), `MATRIX_DETERMINANT_LIMIT` (1e-9, smallest `|det M| / ‖M‖_F³` of a projective transformation), `MAX_TESSELLATION_SEGMENTS` (4096, render budget per arc). Unit-vector and homogeneous-triple degeneracy (coincident, antipodal, equal up to scale) uses `RELATIVE_TOLERANCE`. Clamping is used only where a value is mathematically bounded.
- Projective triples are stored scaled to unit norm with a fixed sign and compared up to scale with a tolerance, never with `==`; a point at infinity (`z ≈ 0`) is valid, never replaced by a huge coordinate in the document (only the position handed to the canvas, which has no other way to place it, is its direction at `INFINITE_REACH`).
- Grid snapping (`Vec2::snapped`) rounds to a step and normalizes negative zero.

## Renderer strategy

The live renderer is Canvas 2D, because it is simple, broadly available, and avoids one DOM element per geometry object. Rust remains responsible for construction semantics. TypeScript only maps scene coordinates to pixels and issues draw calls.

Rasterising many large glowing strokes was its measured bottleneck, so those, and the points, are drawn with WebGL 2 on a hidden canvas and copied over (`docs/PERFORMANCE.md`). Both ways go through the same `Pen` in `renderer.ts`; Canvas 2D takes over where WebGL 2 is missing or would run on the processor, and a layer whose context is lost is made again. Anything new that is stroked should use the pen, so that both draw it. The 3D viewer strokes the lines and the grid of a Cayley–Klein quadric on a layer of the same kind; the points of all lines and faces of the 3D view cross from the engine as numbers (`space_lines`), not in the JSON of `space_json`. Consider WebGPU later if GPU compute or advanced 3D needs justify its platform and fallback complexity. SVG remains the first vector export target.

## Desktop strategy

Tauri hosts the same Svelte build and WebAssembly package. The app does not enable shell, filesystem, dialog, or updater plugins. New native capabilities must be justified by a user feature, granted with least privilege, and validated on each supported OS.
