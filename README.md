# PnM — Punctum et Motus

**Point and Motion.** An open-source geometry workspace built around a reusable Rust geometry engine.

> A point is where motion begins.

![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Version](https://img.shields.io/badge/version-0.4.0-informational.svg)
![Core](https://img.shields.io/badge/core-Rust-orange.svg)
![Web](https://img.shields.io/badge/app-web--first-4c8.svg)

## Open and use

PnM is a **web-first, local-first geometry workspace**. Open the website and start constructing immediately:

- No account, login, registration, or user profile.
- No required backend, database, or cloud service.
- Geometry calculations run locally in the browser through the Rust/WebAssembly engine.
- Drafts autosave in the current browser profile using local storage.
- Users explicitly download `.pnm.json` projects and SVG exports.
- Opening a project by file picker or drag-and-drop is supported.

Local autosave is convenience storage, not a backup service. It belongs to the browser profile and origin, may be cleared by browser settings, is not encrypted by PnM, and is not automatically synchronized to another device. Do not store secrets in projects. Use **Save** to download a portable project file.

## What is in it today

- Independent Rust `pnm-core` geometry engine, `pnm-import` file adapters and `pnm-wasm` browser bridge.
- Svelte 5 + TypeScript + Vite web application drawn on Canvas 2D and WebGL 2, over a calm starry background.
- **2D constructions:** points, lines, segments, rays, vectors, circles (centre and point, three points, compass, radius), arcs, sectors, semicircles, polygons, midpoints, intersections, perpendicular and parallel lines, bisectors, tangents, angles, reflections, rotations, translations, dilations and inversion in a circle, triangle centres, pole and polar, plus measurements (distance, length, perimeter, area, radius, slope, dot product).
- **Regions and arrows:** the region nearest to each of some points (Voronoi) and the triangles between neighbours (Delaunay) by the distance of the geometry in use, and an arrow carried round a polygon that comes back turned by the curvature inside.
- **Always true:** tries the figure in many positions and lists what held in all of them: points on one line or one circle, lines through one point.
- **One plane of any curvature, and more**: the geometry button opens the panel at the bottom, which chooses the plane (or a **Riemannian** plane, curved differently in every place: the space round **black holes**, where lines are rays of light, a **wormhole**, a surface turned on a **potter's wheel** whose outline is shaped by hand, the flat plane with **cosmic strings** in it, the surface of a **box or one of eight other solids** laid flat as its net, or a rectangle whose sides are glued into a **torus** (flat, or round as in space), a **Möbius strip** or a **Klein bottle**; the wormhole, the pottery, the solids, the torus and the strip also in 3D; see `docs/RIEMANNIAN.md`; the **Inversive** plane of circles, lines and Möbius maps, with a flow between two poles and the Riemann sphere in 3D; see `docs/INVERSIVE.md`; **Projective** geometry, with the dual of the figure beside it if you like; the **finite** plane, whose coordinates are whole numbers mod a prime, on a square and on a torus in 3D; see `docs/FINITE.md`; **Origami**, where every line is a fold of a sheet of paper, with a tool for each of the seven axioms, in 2D and in 3D, and where whole patterns of mountains and valleys are checked, repeated from one cell, folded and cut; see `docs/ORIGAMI.md`; and the **normed planes** ℓp and hexagonal and **Hilbert / Funk** geometry, with circles at equal steps that show the shape of their distance, and with a unit circle or domain that is shaped by hand on the canvas; see `docs/NORMED.md`). In the plane a slider sets K from −1 to +1 and the figure follows: **hyperbolic** below zero (Poincaré disk, Klein disk or upper half-plane, with limiting parallels, horocycles, hypercycles, the angle of parallelism, conics, constraints, triangle centres, segments of given length, text, and in 3D on the hemisphere, the hyperboloid or the pseudosphere, or hyperbolic space itself in the Poincaré ball, with solids, volumes and limiting parallels), Euclidean at zero, **spherical** above it (drawn on the plane stereographically or gnomonically, and in 3D on a globe or in spherical space itself, the **3-sphere**, where lines close up, planes are spheres and a slider turns the far half near) or, by a switch, **elliptic** (the sphere with opposite points counted as one: a disk with its rim glued to itself or the gnomonic view, and a hemisphere in 3D). A table chooses one of the nine **Cayley–Klein** planes, a list beside it, in the folders **Riemann**, **Finsler**, **Incidence** and **Constructions**, any other geometry, and a **Time** slider moves between them: angles that are turns, Galilean shears or Lorentz boosts, so the plane can also be **Galilean**, **Minkowski** spacetime (with intervals, rapidities, boosts and light lines), **de Sitter**, **anti-de Sitter** or one of the two Newton–Hooke spacetimes, in a chart whose lines are straight or a conformal picture whose angles are true. **Projective** geometry (the real projective plane as an affine chart, a disk, or a half sphere in 3D, with harmonic conjugates, projectivities, perspectivities and involutions) stands apart, having no metric. They share the same tools, animations and effects wherever a tool has a meaning there; the dock only offers what the geometry supports. A book button at the bottom right opens a *Geometry guide* on what each model is built from.
- **A map of the geometries**, beside the list: what belongs to what, with the same triangle in its circle drawn in each of them.
- **Planes with other rules** (`docs/planes/`): **Affine**, without lengths and angles; **Moulton**, where lines break and Desargues' theorem fails; the **two-holed torus**, an octagon with its sides glued; **Tropical**, where a sum is a maximum; **p-adic**, where close means the same last digits; **Laguerre**, where circles and lines go in a direction and all radii can grow together; an **expanding universe**, with its light, its redshift and its horizons; a black hole with its **event horizon**, falling bodies and the diagram of Penrose; and the plane of a **car**, which never goes sideways, with its shortest ways and what is in its reach.
- **Symmetry:** a switch that repeats the figure in a kaleidoscope on the sphere, the Euclidean or the hyperbolic plane, by the pattern {p, q} of your choice, in 2D, 3D and exports; any copy can be dragged. See `docs/SYMMETRY.md`.
- **Conics:** ellipse, hyperbola (both branches), parabola, conic through five points or from its equation, tangent at a point, conic–conic and conic–circle intersections.
- **Loci and envelopes** that follow the construction live as you drag.
- **Function graphs** `y = f(x)` with a formula language, autocompletion and sliders (type `k = 2`, or `n = 3, 1..10, 1` for whole numbers only), and points, tangents and secants on them, and the points where they meet lines and each other.
- **Calculus**: `f'(x)`, `f''(x)` and `integral(f, a, b)` in every formula, and the region under a graph or between two as an integral, an area or a sum of up to 1000 strips (left, right, middle, lower, upper, trapezoid, or at any points).
- **Inequalities** in x and y and systems of them, with the common region hatched, the rest crossed out, and points on its corners.
- **Vectors:** sums (parallelogram and tip to tail), multiples, projections and dot products that follow the vectors they were made from.
- **Values in a text:** `a² = {BC^2}` always says what the figure measures, also in space, and formulas in LaTeX stand between dollar signs, as in `$a^2 = \val{BC^2}$`. See [docs/LIVE_TEXT.md](docs/LIVE_TEXT.md).
- **Objects tab** grouped by type, creation order, dependency tree, layer or visibility; with the Function tool the plotted functions are listed under the formula bar.
- **Points by their coordinates**, `(1, 2)` or `P = (c - a, b)`, which follow the sliders and the points they name.
- **Equations of curves** such as `x^2 + y^2 = 1` or `x*y = 1`, drawn live, with points that run on them; an equation can use the points of the figure, as in `x^2 + y^2 = (MF/MH)^2*(x + 2)^2`; *Functions & equations* in the menu lists every function the formula language understands.
- **Constraints** solved live while dragging, with explanations for under- and over-constrained constructions; smart snapping to objects and the grid.
- **Marks** for equal segments and angles, parallel lines and right angles, in one size at every zoom.
- **Editing:** a selection that moves as one, duplicate (`Ctrl D`), coordinates typed in Properties, names of points, lines and curves that can be shown, hidden or dragged to another place, a right-click menu, a command palette (`Ctrl K`), a toolbar that can be customized, drawing layers that can be hidden or locked, and two themes: Space (the default) and one that looks and moves like Manim.
- **3D view** (GeoGebra-style): points (free or held on an object), lines, planes, spheres, circles, arcs, sectors, tangents to spheres, polygons, cubes, pyramids, prisms, regular polyhedra, polyhedra on points of your own, cylinders, cones and frustums, solids of revolution, two-napped cones with their plane sections and Dandelin spheres, and intersections, with lengths, areas and volumes; a solid with flat faces opens to its net; drag a point across the Oxy plane, click it again to move it along Oz, and it snaps onto nearby planes. The 2D construction appears on the Oxy plane and can be dragged from there. The flat view tilts into space and curved planes rise out of it. 2D and 3D share one bottom-left view pill, one undo timeline and one toolbar, whose tools are grouped in 3D by what they make: lines, planes, circles, solids, the cone and its sections.
- **Move tool and touch:** one Move tool drags points and pans the canvas; *Select area* (or Shift-drag) draws a selection box. Pinch and two-finger gestures work in 2D and 3D, the dock wraps on phones, and a long press opens a tool group.
- **Keyboard:** Tab goes through the points on the canvas, in 2D and 3D, and the arrow keys move them; `?` lists all shortcuts.
- **Infinite feel:** lines, grids and curves dissolve towards the edges of the view instead of stopping; 3D lines are cut to the screen so they never end short.
- **Animation:** objects draw themselves in and fade out when deleted or hidden, grid and axes toggles animate, and 2D/3D switch with a cross-fade.
- **Landing page and examples:** the origin of the coordinate plane opens your latest local draft (or a blank canvas); the menu's *Examples* row unfolds into more than forty ready-made constructions (2D and 3D), in folders by geometry; each says what to try when it opens, and `Ctrl K` finds them by name.
- **Presentation mode:** a document-level timeline with steps (show, draw-in, hide, highlight, indicate, camera, pause, captions, sliders animated from one value to another with an easing, and in 3D an orbit or full spin of the view) and deterministic playback, which can be recorded as a video (WebM, or MP4 where the browser offers only that).
- **Import:** GeoGebra `.ggb` files (points, lines, circles, conics, loci, envelopes, vectors, angles, polygons, transformations, styles) and crease patterns of origami in `.fold` files, with an honest report of what could not be imported. See [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md).
- **Export:** `.ggb` (GeoGebra), `.fold` (the creases of a sheet of paper), SVG, PDF (built-in or embedded TrueType font), TikZ and PNG for 2D in every geometry (publication presets, light and dark; `.ggb` is Euclidean only), and the same pictures of the 3D view, its hidden lines dashed.
- Per-object styles (colour, width, dash, opacity, point size), visibility, labels and an inspector.
- A keyboard-shortcut list (`?`) and a search box in the Objects tab.
- Colours by kind of object, after celestial bodies (a pinned point is a red giant, a circle Saturn, a conic a violet nebula); your own colour always wins.
- Local autosave and restoration without accounts or a server; open `.pnm.json`, `.ggb` and `.fold` by file picker or drag-and-drop.
- **Links and embedding:** **Copy embed code** in the menu gives one line of HTML that shows the figure, in any geometry, on a web page or a slide; or open a figure from its web address (`?src=`).
- Initial Tauri 2 desktop shell using the same web/WASM frontend.
- GitHub Actions workflows for checks and GitHub Pages deployment.

## Figures on your own web page and slides

Draw a figure in any geometry, choose **Copy embed code** in the menu, and paste the line into the page or the slide (Slidev, reveal.js and
whatever else takes HTML):

```html
<iframe src="https://everistenoir.github.io/PnM/?embed=1&amp;theme=space#figure=…"
        title="A figure made with PnM" width="100%" height="420" style="border: 0"></iframe>
```

The line holds the whole figure, so there is no file to put anywhere. The reader drags the points and the sliders; nothing is installed and
nothing is kept on the device. Slides, figures kept as files on a server, the parameters and a script for many figures are in
[docs/EMBEDDING.md](docs/EMBEDDING.md).

## Deliberately not included yet

- Outside the Euclidean plane: `.ggb` export, function graphs and the regions under them, inequalities and vector operations. Spacetime documents have no constraints, loci, arcs or 3D objects; glued surfaces have no conics, slope or 3D objects.
- Elliptic documents have no rays, semicircles, translations or 3D objects beyond the half sphere. Spherical space has no parallels, rays, prisms, vectors, dilations or cones. Projective documents have no constraints and no conic sections other than those through five points or touching five lines. Hyperbolic space has no prisms, vectors, dilations or cones. Tools that have no meaning in a geometry are not offered in its dock.
- Cloud accounts, synchronization, collaboration, uploading a drawing to get a link to it, or server-side storage.
- Angulus and other external formats (no authorised samples or specifications yet). The `.ggb` writer leaves out conics given by an equation, inequalities, regions under graphs, constraints, the copies of a kaleidoscope and what GeoGebra has no command for, and lists them.
- Lists, statistics, spreadsheet, CAS and scripting from GeoGebra files.
- Moving a selection as one outside the Euclidean plane.
- WebGPU rendering.
- A universal 60 FPS guarantee (measured results are in `docs/PERFORMANCE.md`).

See [PLAN.md](PLAN.md), [docs/ROADMAP.md](docs/ROADMAP.md), [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md), and [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

## Technology

| Layer | Technology |
|---|---|
| Geometry and document truth | Rust (`pnm-core`) |
| Browser bridge | Rust + `wasm-bindgen` (`pnm-wasm`) |
| Web UI | Svelte 5 |
| UI language | TypeScript |
| Build tool | Vite |
| 2D renderer | Canvas 2D, with a WebGL 2 layer for lines, curves and points |
| Desktop shell | Tauri 2 (optional target) |
| Native project | Versioned JSON (`.pnm.json`) |
| Vector export | SVG, generated in Rust |
| Draft persistence | Browser local storage; no cloud sync |
| License | MIT |

## Requirements

- Rust stable toolchain (the workspace MSRV is recorded in `Cargo.toml`).
- `wasm32-unknown-unknown` target.
- `wasm-pack`.
- Node.js 22 or newer and npm.
- For desktop builds: the platform prerequisites documented by [Tauri 2](https://v2.tauri.app/start/prerequisites/).

### One-time setup (Windows PowerShell)

From the repository root:

```powershell
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
Set-Location .\apps\web
npm install
Set-Location ..\..
```

### Run the web app locally

```powershell
.\scripts\dev-web.ps1
```

The app starts at `http://127.0.0.1:1420`. No login or backend setup is involved.

### Build the web app

```powershell
.\scripts\build-web.ps1
```

The static production bundle is written to `apps/web/dist`.

### Deploy automatically

Enable **Settings → Pages → Build and deployment → Source → GitHub Actions** once. After that, every push to `main` that passes CI builds the Rust/WebAssembly engine and Svelte frontend, then publishes the web app. See [DEPLOYMENT.md](docs/DEPLOYMENT.md).

### Optional desktop app

The desktop build is a secondary distribution target. Use the `scripts/dev-desktop.*` and `scripts/build-desktop.*` helpers after installing the operating system prerequisites for Tauri 2.

## Checks

From the repository root:

```powershell
cargo fmt --all -- --check
cargo test -p pnm-core
cargo clippy -p pnm-core --all-targets -- -D warnings
cargo check -p pnm-wasm --target wasm32-unknown-unknown
```

Frontend checks:

```powershell
Set-Location .\apps\web
npm run check
npm run build
npm run test:ui
Set-Location ..\..
```

`test:ui` drives the built app in a headless Chrome or Edge (`BROWSER_PATH` overrides which) and needs no extra packages. `node scripts/ui-test.mjs --bench 1000` prints the built-in benchmark's timings.

## Native project format

PnM uses a JSON-based project with the `.pnm.json` suffix. Schema version 1 stores typed objects and stable numeric IDs. A line references two distinct point IDs; a circle references a centre and a point on its circumference. The format is experimental and may evolve before a 1.0 release. Future versions must provide explicit migrations.

## Project structure

```text
PnM/
├── apps/web/               # Svelte + TypeScript + Vite frontend
├── crates/pnm-core/        # UI-independent Rust geometry engine
├── crates/pnm-wasm/        # WebAssembly bridge for pnm-core
├── src-tauri/              # Optional Tauri 2 desktop shell
├── docs/                   # architecture, compatibility, roadmap
├── examples/               # sample native projects
├── benchmarks/             # benchmark scenarios and templates
├── .github/workflows/      # CI, Pages deployment, license audit
├── scripts/                # build, dev, and license-report helpers
├── .gitattributes          # line endings, binary assets, generated files
├── .editorconfig           # consistent editor defaults
├── PLAN.md
├── Cargo.toml
├── LICENSE                 # MIT for PnM-authored code
├── THIRD_PARTY_NOTICES.md  # direct dependency attribution inventory
└── THIRD_PARTY_LICENSES.html # generated-report index
```

Generated files under `apps/web/public/wasm` and `apps/web/dist` are build artifacts and are intentionally not committed.

## Design principles

- Open and use: no login, account, or required backend.
- Local-first by default; the user controls project files.
- Rust owns mathematical truth; the frontend owns presentation.
- Use the right language for each layer; do not enforce purity for its own sake.
- Keep the core independent from UI, renderer, and platform APIs.
- Treat imported files as untrusted input.
- Measure performance before adopting a more complex renderer.
- Preserve interoperability and user ownership.
- State compatibility limitations clearly.

## Contributing

Bug reports, focused pull requests, mathematical test cases, and legally shareable sample geometry files are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before substantial changes.

## License and third-party components

PnM-authored source code is distributed under the MIT License. See [LICENSE](LICENSE).
Third-party dependencies retain their own licenses; the MIT license does not relicense them.

- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists direct dependencies, report tooling, and upstream sources.
- [THIRD_PARTY_LICENSES.html](THIRD_PARTY_LICENSES.html) is the index for generated Rust and npm dependency reports.
- [docs/LICENSING.md](docs/LICENSING.md) explains the dependency policy and report workflow.
- [docs/COPYRIGHT_AUDIT.md](docs/COPYRIGHT_AUDIT.md) records the latest dependency inventory, open decisions, and release-readiness status.

Generate the full, version-specific reports after installing dependencies and creating lockfiles:

```powershell
.\scripts\generate-third-party-licenses.ps1
```

```bash
./scripts/generate-third-party-licenses.sh
```

Review unknown or unusual license entries manually. Commit the generated lockfiles and reviewed reports before publishing a release. The web build copies the attribution documents into `apps/web/public/third-party/`, so they are included in the deployed site at `/third-party/THIRD_PARTY_LICENSES.html`.

---

*Punctum et Motus — from points to motion.*
