# PnM — Punctum et Motus

## Product Plan, Architecture and Technical Roadmap

| Field | Value |
|---|---|
| Project | **Punctum et Motus** |
| Short name | **PnM** |
| Meaning | *Point and Motion* |
| Tagline | *A point is where motion begins.* |
| Repository | <https://github.com/everisteNoir/PnM> |
| License | MIT |
| Current version | **0.4.0 — Web-first, local-first workspace, with a plane of any curvature, the Cayley–Klein, normed and projective planes, spacetime and glued surfaces** |
| Document status | Living product and engineering plan |
| Last updated | 2026-12-27 |

---

## 1. Vision

PnM is an open-source, lightweight, high-performance geometry workspace for creating, editing, understanding, and presenting mathematical constructions.

Its long-term purpose is to **extend and interoperate with established geometry tools such as GeoGebra and Angulus rather than replace them**. PnM should let users create constructions from scratch, inspect and open supported files from other tools, continue editing mathematical objects and their relationships where source formats permit it, and prepare clear visuals for teaching, research, and mathematical writing.

PnM combines six priorities:

1. **A dependable geometry and construction engine written in Rust.**
2. **An immediate, no-account experience:** users open the website and begin constructing without registration, sign-in, mandatory cloud setup, or an account wall.
3. **A performance-conscious, secure application architecture**, selecting the right technology for each layer instead of enforcing one language everywhere.
4. **A calm, minimalist workspace** in which the construction canvas remains central.
5. **Interoperability and user ownership**, with explicit import/export fidelity and no unnecessary lock-in.
6. **A precise mathematical presentation experience**, inspired by the visual craft of Manim but not limited to animation.

PnM should be useful as a geometry editor first. Broad file compatibility, publication exports, presentation features, and eventual 3D capabilities must build on a correct and maintainable 2D foundation.

## 2. Identity and Product Positioning

### 2.1 Name and identity

- Full name: **Punctum et Motus**.
- Short name: **PnM**.
- Repository: `everisteNoir/PnM`.
- Rust packages: `pnm-core`, `pnm-wasm`, and future `pnm-*` crates.
- Product phrase: **Point and Motion**.

The name connects two ideas: the geometric point as a fundamental object and motion as the interaction that reveals geometric relationships. The identity is independent and does not imply official affiliation with GeoGebra, Angulus, or another product.

### 2.2 Positioning

PnM is an open-source geometry workspace and interoperability layer. It is not intended to become a closed ecosystem or require users to abandon their existing construction tools.

PnM should:

- help users create, inspect, and manipulate constructions;
- preserve semantic objects and dependencies when importing supported formats;
- retain access to original source files;
- provide dependable vector and mathematical exports;
- remain lightweight and understandable before expanding into advanced workflows.

## 3. Product Principles

1. **Extension, not replacement.** Preserve the role and workflows of existing geometry applications. Never claim official integration or endorsement without authorization.
2. **Rust owns mathematical truth.** Geometry, construction relationships, constraints, document validation, import interpretation, and export semantics belong in Rust.
3. **Use the right language for each layer.** Rust is mandatory for core computation and correctness-critical logic. Svelte and TypeScript are acceptable for presentation, UI state, event orchestration, and browser-specific rendering when they improve maintainability and delivery speed.
4. **No language purity for its own sake.** Do not rewrite a useful component in Rust merely to make the repository appear single-language. Prefer the simplest secure implementation that meets measured performance requirements.
5. **Semantic editing over picture conversion.** Preserve object identity, dependencies, and constraints whenever a source format exposes enough information.
6. **Measured performance.** Rust does not automatically make an entire application fast. Profile the geometry engine, WASM boundary, renderer, UI updates, memory use, and file pipeline.
7. **Minimal UI, powerful tools.** Keep the construction canvas central and expose advanced controls contextually.
8. **Static editing first.** Presentation and animation remain optional additions, not prerequisites for normal geometry work.
9. **Interoperability and user ownership.** Make import/export fidelity explicit, preserve originals, and avoid unnecessary proprietary project formats.
10. **Honest compatibility.** Distinguish file recognition, visual import, semantic import, internal save, and round-trip export.
11. **Security at boundaries.** Treat imported documents and all browser/native inputs as untrusted.
12. **Modular engineering.** Keep the Rust geometry core independent from Svelte, TypeScript, Canvas, WebAssembly, Tauri, and platform APIs.
13. **Local-first by default.** A construction remains in the current browser unless the user explicitly downloads or shares it. No telemetry, analytics, login, or remote service is required for core editing.
14. **Transparent persistence.** Autosave is a convenience draft in browser storage, not a cross-device backup. Always provide a portable project download and explain the limits of browser storage.

## 4. Target Users and Core Workflows

### 4.1 Open and continue a construction

1. Open a supported GeoGebra, Angulus, or other construction file.
2. Inspect a compatibility report describing supported, read-only, approximated, and unsupported content.
3. Select and drag free points; supported dependent objects update.
4. Add points, lines, circles, intersections, transformations, and other supported objects.
5. Add or modify geometric constraints when a supported solver is available.
6. Save an editable PnM project and/or export the result.

### 4.2 Build a construction from scratch

Use direct manipulation and concise construction tools. Users should not need to navigate a dense toolbar or learn a programming language to make a basic construction.

### 4.3 Inspect mathematical relationships

Users should be able to select an object, inspect its properties, understand which objects it depends on, and eventually trace why it moved or changed.

### 4.4 Prepare a mathematical visual

Arrange a construction, adjust labels and visual hierarchy, then optionally create a sequence of reveal, highlight, transform, or camera-focus steps. Preview and scrub the sequence before exporting.

### 4.5 Export for mathematical writing

Export to SVG, PDF, TikZ, and raster images such as PNG. Clearly communicate whether an export is faithful vector output, a simplified representation, or a lossy conversion.

## 5. Technology Direction: Rust-first Hybrid Architecture

### 5.1 Decision

Starting with version 0.2.0, PnM adopts a **Rust-first hybrid architecture** rather than requiring a Rust-only application source.

The architecture is:

- **Rust:** mathematical model, geometry algorithms, dependency evaluation, constraints, document validation, import/export, and performance-critical computation.
- **WebAssembly:** makes the same Rust core available to the browser without maintaining a separate geometry implementation in TypeScript.
- **Svelte:** component-based web UI and presentation layer.
- **TypeScript:** typed UI state, browser event handling, renderer orchestration, and calls into the Rust/WASM API.
- **Canvas 2D:** initial high-throughput 2D scene renderer, avoiding a DOM/SVG element per mathematical object.
- **Tauri 2:** desktop application shell using the operating system's WebView.
- **CSS:** visual styling and responsive layout.

This is not an abandonment of Rust. Rust remains the source of truth for the geometry engine and document semantics. The hybrid decision exists to optimize the total application, not to maximize the percentage of Rust files.

### 5.2 Technology baseline for 0.2.0

The frontend toolchain uses exact versions in `package.json`. Rust dependencies use reviewed compatible version requirements; a generated `Cargo.lock` should be committed after dependency resolution in a network-enabled environment:

| Layer | Technology | 0.2.0 baseline |
|---|---|---|
| Core language | Rust | Stable toolchain; MSRV 1.90 |
| Geometry library | `pnm-core` | 0.2.0 |
| Browser bridge | `wasm-bindgen` + `serde-wasm-bindgen` | Stable 0.2 / 0.6 lines |
| UI framework | Svelte | 5.60.2 |
| UI language | TypeScript | 5.9.3 |
| Build tool | Vite | 8.4.1 |
| Svelte compiler integration | `@sveltejs/vite-plugin-svelte` | 7.3.3 |
| Desktop shell | Tauri | 2.13.0 |
| 2D rendering | Canvas 2D | First implementation |
| Project serialization | JSON | PnM schema version 1 (experimental) |
| Styling | CSS | System fonts; no required remote asset host |

These are a version baseline, not a claim that each package will remain the newest release. Update dependencies through reviewed changes, verify compatibility, and commit lockfiles when dependency installation is performed in a network-enabled development environment.

### 5.3 Architecture diagram

```text
                    PnM Application
                           |
             +-------------+-------------+
             |                           |
       Svelte + TypeScript           Tauri 2 shell
        Web / UI layer              Desktop WebView
             |                           |
             +-------------+-------------+
                           |
                PnM platform adapter
                           |
                 pnm-wasm / WASM API
                           |
                    pnm-core (Rust)
                           |
       +-------------------+-------------------+
       |                   |                   |
  Geometry model     Construction graph   Document validation
       |                   |                   |
       +-------------------+-------------------+
                           |
                Scene data / SVG export
                           |
                    Canvas 2D renderer
```

In 0.2.0, the desktop WebView and regular browser use the same WebAssembly geometry adapter. A later native Tauri command adapter may call `pnm-core` directly if profiling shows that it provides a meaningful benefit for file handling, long-running computation, or platform integration. Do not maintain two divergent geometry engines.

### 5.4 Boundary contracts

- Svelte/TypeScript sends commands such as `add_point`, `move_point`, `add_line`, `add_circle`, `delete_object`, `undo`, and `redo`.
- Rust validates command arguments and owns object IDs and document truth.
- Rust returns structured snapshots or compact scene data at explicit boundaries.
- UI code may transform pointer coordinates into world coordinates, but may not reimplement geometric construction rules.
- Canvas code draws supplied scene data; it must not become a second geometry engine.
- Avoid excessive per-object calls across the WASM boundary. Prefer batches or compact snapshots for larger scenes.
- Keep the WASM API small and versioned as it becomes a public internal interface.

## 6. Repository and Module Architecture

### 6.1 Current 0.2.0 layout

```text
PnM/
├── apps/
│   └── web/                  # Svelte + TypeScript + Vite
│       ├── src/
│       │   ├── App.svelte
│       │   ├── main.ts
│       │   └── lib/
│       │       ├── renderer.ts
│       │       └── types.ts
│       ├── public/wasm/      # generated WebAssembly package (not committed)
│       ├── package.json
│       └── vite.config.ts
│
├── crates/
│   ├── pnm-core/             # UI-independent Rust geometry/document core
│   └── pnm-wasm/             # wasm-bindgen API for browser use
│
├── src-tauri/                # Tauri 2 desktop shell and capabilities
├── docs/                     # architecture, compatibility, roadmap
├── examples/                 # sample .pnm.json files
├── benchmarks/               # benchmark scenarios and result templates
├── scripts/                  # PowerShell and shell developer scripts
├── .github/workflows/        # CI
├── Cargo.toml                # Rust workspace
├── PLAN.md
├── CHANGELOG.md
├── README.md
└── LICENSE
```

Generated WASM JavaScript glue and `.wasm` output are build artifacts. They are not hand-maintained frontend source and are ignored by Git.

### 6.2 Planned Rust crates

Begin with a small number of packages and split only when a stable responsibility or dependency boundary exists.

| Crate | Responsibility | Status |
|---|---|---|
| `pnm-core` | Shared geometry model, construction operations, project validation, basic SVG export | Implemented baseline |
| `pnm-wasm` | Browser-facing bindings for the Rust core | Implemented baseline |
| `pnm-geometry` | Robust primitives, intersections, transforms, predicates, numeric tolerances | Future extraction from core |
| `pnm-construction` | Typed objects, stable IDs, dependency DAG, operations | Future extraction from core |
| `pnm-constraints` | Constraint representation and solver interface | Planned |
| `pnm-document` | Versioned project, metadata, styles, layers, migrations | Planned extraction |
| `pnm-import` | Format adapters and compatibility diagnostics | Planned |
| `pnm-export` | TikZ, SVG, PDF, raster export pipeline | Basic SVG exists; future extraction |
| `pnm-render` | Platform-independent render scene and buffers | Planned |
| `pnm-cli` | Batch conversion, validation, and export commands | Planned |

The 0.2.0 source should not create empty crates just to imitate the eventual architecture. The table is a roadmap of logical boundaries.

### 6.3 Planned frontend modules

- `workspace`: document tabs, dirty state, navigation, application-level state.
- `tool-state`: selected tool, tool anchors, drag sessions, snapping mode.
- `canvas`: viewport transform, input mapping, renderer selection, selection overlay.
- `inspector`: contextual object properties and constraint display.
- `object-list`: searchable and collapsible construction tree.
- `file-commands`: browser open/save/download and future Tauri file adapters.
- `wasm-adapter`: initialization, typed bridge, error normalization, batch calls.

The frontend should remain presentation-oriented. Do not introduce math rules into view components.

## 7. Geometry and Construction Engine

### 7.1 Geometry model

The initial model uses stable numeric object IDs and typed object variants. The first supported objects are:

- point: a finite 2D position;
- line: references two distinct existing points and represents the infinite line through them;
- circle: references a centre point and a distinct point on its circumference.

Derived geometry should be calculated from referenced objects rather than duplicated coordinates. This allows dependent geometry to update when a source point moves.

### 7.2 Construction graph

The long-term construction model must support:

- stable IDs independent of display order;
- typed object definitions;
- dependency edges;
- deterministic evaluation order;
- dependency invalidation after a source change;
- cycle detection for future constraint-driven relationships;
- clear deletion semantics for dependants;
- metadata and styles separate from mathematical definitions.

The 0.2.0 baseline uses explicit point references and dependency-aware deletion. A general DAG and incremental evaluator remain future work.

### 7.3 Future geometry coverage

Prioritize in this order, subject to test coverage:

1. Points, segments, rays, infinite lines, circles.
2. Midpoints, perpendicular/parallel constructions, intersections.
3. Angles, arcs, polygons, loci, and conic sections.
4. Translations, rotations, reflections, dilations, and compositions.
5. Numeric and symbolic measurements where feasible.
6. Constraint-driven constructions and solver-backed objects.
7. Advanced curves and selected 3D primitives.

Do not imply that a tool is supported until its construction semantics, degeneracy behavior, and tests exist.

#### 7.3.1 Non-Euclidean and projective geometry

Geometry **family**, **curvature** and **representation model** are separate concepts (`pnm-core::geometry`). Projective geometry is an incidence geometry with its own kernel; it is not a curvature value.

**Current implementation**

- Euclidean 2D geometry (everything above) and the 3D view. A document with no `geometry` field is Euclidean and is read and written unchanged.

**Also implemented (0.3.1)** — one geometry per document, chosen in the geometry menu; the tools, animations and effects are the same in each, so an object is drawn, hidden and deleted the same way everywhere.

- Geometry-family and model separation, stored as an optional `geometry` field (schema version unchanged). The projective disk view is stored as model `projective_disk`.
- Hyperbolic, `K = -1`, in the Poincaré disk (`hyperbolic.rs` kernel, `hconstruct.rs` constructions). Point, Line, Segment, Midpoint, Intersection (lines, segments and circles), Perpendicular, Circle (three kinds), Polygon, Angle, Line angle and Measure reuse the existing object kinds with hyperbolic meaning; points may also be ideal (on the boundary circle, at infinity: infinite distance, no midpoint, they end geodesics). Further tools: limiting parallels, common perpendicular, locus. Every other kind is refused when created and when a file is loaded. Exports (SVG, PDF, TikZ, PNG, `.ggb`) and constraints are not available.
- Spherical, `K = +1` (`spherical.rs`, `sconstruct.rs`): great circles, segments, rays, bisectors, small circles, arcs and sectors, polygons, isometries, measurements (area is the angle sum minus (n − 2)π), antipode, pole and polar, turning the sphere to put a point at the centre. Drawn on Canvas 2D through the stereographic projection and, in the 3D view, on a globe where figures can be built and moved with the plane's tools. SVG, PDF, TikZ and PNG export draw what the canvas draws; `.ggb` export is refused.
- Elliptic, `K = +1` (`elliptic.rs`): the sphere with antipodes identified, as a disk glued to itself or gnomonically, and as a hemisphere in 3D.
- A plane of chosen curvature `K ∈ [−1, 1]` (`kappa.rs`), with a slider. Euclidean, hyperbolic, spherical and elliptic geometry are one entry of the menu: the family follows the sign of K, a switch at K = +1 chooses sphere or elliptic, and the figure bends with the slider (`bend.rs`).
- Bending keeps the **measure** of lengths (segments, polygon sides, circle radii, measured distances, and the distance of each piece of the figure from the origin) with the ruler of the new plane, so positions change and numbers do not (`bend.rs`, using the constraint solver). A figure with more lengths than the plane has room for loosens some and the status line says how many; above 16 free points only the distance from the origin is kept so that the animation stays smooth.
- The tools are the same where they have a meaning: constraints (fix, distance, perpendicular, equal length, on an ellipse, hyperbola or parabola), a segment of given length (`Offset`), the four triangle centres, text notes, and ellipse, hyperbola and parabola by foci and directrix (`hconic.rs`, `sconic.rs`) in the hyperbolic, spherical and elliptic planes. Above K = 0 the plane is drawn with a polar grid that cross-fades with the square one.
- Minkowski spacetime (`minkowski.rs`).
- The nine **Cayley–Klein** planes (`ck.rs` kernel, `ckconstruct.rs` constructions; see `docs/CAYLEY_KLEIN.md`). Two numbers choose a plane: κ₁ = K sets the measure of distance and κ₂ = Time the measure of angle. The point form is `1 + κ₁κ₂x² + κ₁y²` in the chart, with time up the screen (y) and space across (x); the line form is `diag(κ₁κ₂, 1, κ₂)`. The names follow Herranz–Ortega–Santander (arXiv math-ph/9910041):

  | Angle \ distance | K < 0 | K = 0 | K > 0 |
  |---|---|---|---|
  | Rotation (κ₂ = +1) | hyperbolic | Euclidean | sphere · elliptic |
  | Galilean (κ₂ = 0) | co-Minkowski (expanding Newton–Hooke) | Galilean | co-Euclidean (oscillating Newton–Hooke) |
  | Boost (κ₂ = −1) | de Sitter | Minkowski | anti-de Sitter |

  The first row and the Minkowski cell are the existing geometries. The other five are one family, `cayley_klein`, stored with a `signature {k1, k2}` in `[−1, 1]²`. Both numbers have sliders; a change of signature keeps the lengths drawn as they measured (a Cayley–Klein residual in `constraints`, reusing the curvature slider's `LengthPlan`) and is one undo step. The UI picks a cell from a 3×3 table in the curvature panel, which folds into a pill.
- The flat torus, Möbius strip and Klein bottle (`quotient.rs`), in the Riemann entry, drawn as their rectangle; the torus and the strip also in 3D.
- Projective, with no curvature (`projective.rs`, `pconstruct.rs`): every point and line is a homogeneous triple and incidence is what counts. Points (also at infinity), join, meet, point at infinity of a line, harmonic conjugate, cross-ratio, projective map from four pairs of points, conic through five points, pole and polar, line–conic intersection, complete quadrangle. The plane is shown as the affine chart (points at infinity on the rim of the view) or as the disk, which is the closed upper half sphere seen from above with opposite rim points identified; the 3D view shows that half sphere. SVG, PDF, TikZ and PNG export draw the chart or the disk; `.ggb` export is refused.
- A **Geometry guide** panel (book button, non-Euclidean documents only) explains what each model is built from.
- Open work for each geometry is listed in the backlog of `docs/ROADMAP.md`.

**Future wishes**

- Constant curvature outside [−1, 1], and variable curvature `K(x, y)` (a separate Riemannian-geometry phase).
- The further hyperbolic models (Klein disk, upper half-plane, hyperboloid, hemisphere, pseudosphere) are done.
- Advanced projective geometry: duality (conics given by tangents). Perspectivities, involutions and the intersection of two conics are done.
- Conics by five points, intersections, tangents and held points on the spherical and elliptic conics; constraints, loci, arcs and tangents on the glued surfaces; the normed planes (Taxicab and Chebyshev metrics).
- Cayley–Klein, further: the closed time-like lines of de Sitter and anti-de Sitter (quotients by ±), their 3D hyperboloid, conics by five points, a conformal disk model for κ₁ ≠ 0.
- Evaluating Shewchuk-style robust predicates (the `robust` crate) if a predicate shows a measured need; none is a dependency today.

### 7.4 Numeric correctness

- Use `f64` as the default coordinate representation in the core.
- Reject NaN, infinite, and out-of-range coordinates at input boundaries. The current core limits absolute x/y values to 1,000,000,000 units.
- Define scale-aware geometric tolerances; do not scatter arbitrary epsilon constants through the code.
- Distinguish exact predicates from approximate constructions where the implementation allows it.
- Test near-degenerate, coincident, parallel, collinear, and very large/small coordinate cases.
- Keep rendering precision separate from geometric precision.
- Consider robust predicates and filtered exact arithmetic when the geometry feature set demands it.

## 8. Document Model and Native Project Format

### 8.1 Current format

The native project is JSON-based and uses the `.pnm.json` suffix. Schema version 1 currently contains:

- `schema_version`;
- `next_id`;
- a list of typed objects with stable IDs and references.

The current format is experimental and may evolve before 1.0. Do not silently reinterpret older documents. Add explicit migrations when the schema changes.

### 8.2 Versioning and validation requirements

- Validate the schema version before using a project.
- Ensure object IDs are unique and non-zero.
- Ensure `next_id` is greater than every existing ID.
- Verify every dependency reference and expected object type.
- Reject non-finite coordinates.
- Bound input size and object count.
- Preserve unknown fields or source data where feasible for future round-trip support.
- Keep original imported source files unchanged.

### 8.3 0.2.0 input safeguards

The current Rust core applies these baseline limits:

- maximum JSON input size: **16 MiB**;
- maximum object count: **100,000**;
- finite-coordinate validation and a coordinate magnitude bound of 1,000,000,000 units;
- stable unique IDs and valid point references;
- explicit rejection of unsupported schema versions.

These are defensive starting limits, not a promise that 100,000 objects will render smoothly. The actual comfortable scene size must be established by benchmarks. Limits may be configured in a later version if real workloads justify it.

### 8.4 Future metadata

Plan for document metadata, application version, units, coordinate-system settings, viewport, labels, styles, layers, construction history, source attribution, and optional presentation data. Keep transient UI state out of the mathematical object definitions unless saving it is explicitly useful.

## 9. Rendering and Performance Strategy

### 9.1 Rendering path

The 0.2.0 frontend uses Canvas 2D. It redraws a retained construction snapshot and does not create one DOM node per geometric object.

Potential future renderers:

- **Canvas 2D:** preferred initial baseline due to simplicity, portability, and ease of profiling.
- **WebGL 2:** evaluate for high-volume 2D scenes or advanced batched rendering if it materially outperforms Canvas on representative hardware.
- **WebGPU:** evaluate later for large scenes, GPU culling, compute-assisted rendering, and future 3D needs. Do not make it a mandatory dependency before browser support and fallbacks are understood.
- **SVG:** retain as a vector export format and potentially as a specialized overlay, not necessarily the primary live renderer for very large scenes.

### 9.2 Performance requirements

Aim for 60 FPS during ordinary pan, zoom, selection, and point dragging on supported devices. This is a target, not a current performance claim or universal guarantee.

Keep pointer-to-feedback latency low. Avoid blocking the UI thread with full-document recomputation. Keep expensive imports, solving, and exports cancellable and off the UI thread where practical.

### 9.3 Engineering techniques to evaluate

- incremental dependency recomputation;
- a dependency DAG with stable object IDs and efficient invalidation;
- spatial indexing for hit-testing, snapping, viewport queries, and selection;
- viewport culling and batched draw commands;
- coalescing pointer input and limiting redraw frequency;
- compact WASM boundary payloads and batch operations;
- cached derived geometry and text layouts with explicit invalidation;
- allocation reuse in measured hot paths;
- worker/WASM off-main-thread computation for expensive operations;
- careful separation between model updates and rendering.

Do not implement a complex GPU architecture before profiling demonstrates that a simpler renderer is insufficient.

### 9.4 Benchmark scenes and targets

Maintain repeatable scenes with approximately 100, 1,000, and 10,000 objects. A larger 100,000-object stress scene may be used for memory and scalability investigation, not as an assumed interactive target.

Measure:

- initial load and WASM initialization time;
- pan/zoom frame time;
- point drag feedback latency;
- dependent-object recomputation cost;
- hit-testing and snapping latency;
- import, save, and export time;
- CPU and memory during sustained editing;
- memory behavior during undo/redo and repeated open/close cycles.

Publish measured hardware, browser/WebView, build mode, scene size, and results. Never turn an unmeasured target into a marketing claim.

## 10. Interaction and User Interface

### 10.1 Visual language

- Quiet neutral surfaces and restrained accent colors.
- Clear typography, subtle borders, and compact controls.
- Generous canvas space and minimal ornament.
- Avoid dashboard clutter and persistent panels full of rarely used actions.
- Support tuned light and dark themes.
- Use motion sparingly and purposefully.
- Ensure construction colors remain distinguishable in both themes and exported output.

### 10.2 Workspace layout

- **Canvas:** primary, spacious, distraction-free area.
- **Tool rail:** selection, point, line, circle, construction, and constraint tools.
- **Inspector:** contextual properties for the selected object.
- **Object list:** searchable, collapsible construction objects and dependency information.
- **Command palette:** future quick access to commands.
- **Presentation timeline:** hidden by default and available only when requested.

### 10.3 Interaction quality

- Predictable selection and drag behavior.
- Visible handles and clear snapping feedback.
- One coherent undoable action per user gesture.
- Reliable undo/redo across construction edits.
- Keyboard shortcuts and accessible focus states.
- Contextual menus and inspector editing instead of unnecessary modal dialogs.
- Informative empty, loading, error, and unsupported-import states.
- A way to inspect why an object moved or failed to solve, without exposing solver internals to every user.

### 10.4 0.2.0 interaction scope

The current UI includes select/drag, point, line, and circle tools; an object list; a basic inspector; light/dark appearance; new/open/save project actions; SVG export; undo/redo; and keyboard shortcuts for common tools and history operations. The current history implementation stores snapshots and limits each stack by entry count and retained-object budget; a future milestone should replace snapshots with operation-based history.

The object inspector is intentionally basic. Rich style editing, labels, snapping, accessibility audit, mobile-specific tool design, and a full command palette remain future work.

## 11. Import and Interoperability Strategy

### 11.1 Broad compatibility requirement

Broad format coverage remains a long-term product requirement. The compatibility roadmap must not quietly shrink to only one or two formats. The goal is to support the agreed catalog of commonly used 2D and selected 3D geometry construction formats, with each version and feature level tracked independently.

“All formats” means all identified, commonly used formats within the public compatibility catalog. It does not mean an unconditional promise to parse every undocumented, historical, proprietary, or corrupted file.

### 11.2 Initial compatibility catalog

Audit the following software families. Confirm exact extensions, versions, licensing, sample availability, and format specifications before implementation:

- GeoGebra, including `.ggb`, `.ggt`, and other documented variants assessed separately.
- Angulus, after identifying its actual project format and version variants from sample files and documentation.
- Geometer’s Sketchpad (`.gsp`).
- Cabri, with product and version differences recorded explicitly.
- Cinderella and its native project formats.
- Dr. Geo and its native project formats.
- GCLC and Compass and Ruler / CaR source and project formats.
- Selected 3D geometry tools, including Calques 3D and other widely used applications chosen during the audit.
- Additional tools based on demonstrated usage and community demand.

Keep graphing/plotting tools distinct from dynamic geometry systems where their file semantics differ.

### 11.3 Format adapter architecture

- Define a format-adapter interface around a shared internal construction model.
- Isolate parser dependencies from the geometry core.
- Record whether a format is documented, open, proprietary, versioned, archive-based, or dependent on an external application/library.
- Prioritize implementation based on prevalence, technical accessibility, semantic richness, and legal feasibility.
- Evaluate documented interchange formats or optional user-assisted conversion paths where direct parsing is not suitable.
- Keep adapters modular so community contributions do not compromise the Rust core.

### 11.4 Compatibility levels

Track each format and version independently at these levels:

1. **Recognition and validation:** identify the file and validate basic structure.
2. **Visual import:** reproduce appearance; objects may not remain semantically editable.
3. **Semantic import:** map supported objects, dependencies, and constraints into the internal model.
4. **Internal save:** preserve the imported construction in `.pnm.json`.
5. **Round-trip export:** write changes back to the source format while preserving supported and unknown data where feasible.

Never claim full editability or round-trip support merely because a file can be opened. Each import should display a concise compatibility report and never silently discard unsupported source data.

### 11.5 First adapters

GeoGebra `.ggb` is a candidate for the first adapter, subject to format and licensing review. Investigate Angulus using authorized sample files before committing to full import/edit support. The order may change based on the audit, but the wider compatibility catalog remains visible in the roadmap.

## 12. Export Pipeline

Planned export formats:

- **SVG:** vector output for diagrams and web documents.
- **PDF:** vector-first output suitable for papers and lecture notes.
- **TikZ:** readable, editable TeX output where feasible.
- **PNG/raster:** selectable resolution and transparent background where supported.
- **Presentation/video:** deterministic frame rendering and optional video/animated formats in a later phase.

Use one shared render/export scene representation where practical to reduce discrepancies between preview and exported output. Test fonts, labels, clipping, line widths, coordinate scaling, theme-independent output, and large-coordinate behavior.

The 0.2.0 baseline includes a basic SVG export from the Rust core. PDF, TikZ, PNG, and video export are roadmap items.

## 13. Security, Privacy and Reliability

### 13.1 General security model

Security should come from small trust boundaries, validation, limited permissions, and dependency hygiene—not from language choice alone.

- Treat every external project file as untrusted input.
- Bound input sizes, decompression ratios, object counts, nesting, and parser work.
- Validate IDs, references, numeric values, enum variants, and schema versions.
- Avoid unsafe Rust in the core unless a measured need exists and the unsafe contract is documented and tested.
- Keep parsers isolated from the application and geometry core.
- Keep browser code from owning mathematical state.
- Do not execute code embedded in imported files.
- Do not fetch remote scripts, fonts, or runtime code for basic application operation.
- Keep a dependency inventory and review licenses and security advisories before upgrades.

### 13.2 Browser security

- Use a restrictive Content Security Policy appropriate to WASM and the app's asset loading.
- Avoid unnecessary CDN dependencies and remote font requests.
- Validate file size before reading and validate full document contents in Rust after reading.
- Avoid unsafe HTML insertion for imported text or labels.
- Do not persist sensitive document data to remote services by default.
- Keep errors useful without exposing internal paths or secrets.

### 13.3 Desktop security

- Use Tauri 2 capabilities with least privilege.
- Add native plugin permissions only when a feature requires them.
- Expose a narrow command API rather than arbitrary filesystem or shell access.
- Keep CSP enabled and restrict navigation to trusted application surfaces.
- Validate all data crossing IPC boundaries.
- Review update and installer channels before enabling automatic updates.

In 0.2.0, the Tauri capability file grants no native plugin permissions. The desktop shell hosts the same web/WASM frontend; native file-dialog, filesystem, shell, and updater plugins are not enabled.

### 13.4 Reliability

- Maintain deterministic geometry tests and regression fixtures.
- Version the internal document format and add migration tests.
- Handle malformed files gracefully without panics or silent truncation.
- Keep format adapters isolated so one parser cannot corrupt the core model.
- Make expensive operations cancellable where practical.
- Test repeated open/edit/save/export cycles and undo/redo stability.

## 14. Testing and Quality Gates

### 14.1 Core tests

- primitive and vector arithmetic;
- point/line/circle validation;
- stable ID allocation;
- dependent-object update behavior;
- dependency-aware deletion;
- serialization round trips;
- malformed and unsupported project versions;
- non-finite coordinate rejection;
- input size and object count limits;
- deterministic SVG export.

### 14.2 WASM and frontend tests

- WebAssembly build for `wasm32-unknown-unknown`;
- correct module initialization in a real browser;
- typed bridge contract and error propagation;
- coordinate mapping under CSS scaling and high-DPI display;
- pointer capture and drag release behavior;
- Canvas rendering at different viewport sizes;
- file open size checks and invalid-project handling;
- theme and responsive layout checks;
- keyboard shortcuts and focus behavior.

### 14.3 Desktop tests

- compile the Tauri shell on supported CI platforms;
- verify WebView loads the production frontend and local WASM assets;
- verify capability restrictions and CSP;
- test window resize, file input, and download behavior on Windows, Linux, and macOS;
- test platform-specific WebView versions where possible.

### 14.4 Performance gates

Before adopting a new renderer or adding expensive features, retain benchmarks for dependency updates, hit-testing, pan/zoom, import/export, and memory growth during editing and undo/redo.

## 15. Desktop and Web Distribution

### 15.1 Web

The web application should be deployable as a static Vite build with its generated WASM package. Core geometry operations should work offline after the application assets are loaded; no geometry request should require a remote server.

### 15.2 Desktop

Tauri 2 provides the desktop shell. Its use of a system WebView avoids bundling a separate full browser runtime, but actual memory usage and package size must be measured on each target OS.

### 15.3 Platforms

Initial priority:

1. Windows desktop and modern Chromium-based browsers.
2. Linux desktop and Firefox/Chromium browsers.
3. macOS desktop and Safari/WebKit browsers.
4. Mobile/tablet web layouts as the 2D interaction model matures.

Avoid promising platform parity before testing the platform-specific WebView, graphics, file handling, and input paths.

## 16. Development and Dependency Policy

- Keep Rust dependency features minimal and review transitive dependency growth.
- Pin the frontend baseline and review security patches promptly.
- Commit `Cargo.lock` for the application/workspace and `apps/web/package-lock.json` once generated by a clean install in a network-enabled environment.
- Do not hand-author lockfiles.
- Review licenses and maintenance status before adding format parsers, renderers, solver libraries, or native plugins.
- Avoid dependencies that duplicate a responsibility already handled by the core without a clear benefit.
- Prefer small, focused modules over prematurely splitting every feature into a crate.
- Run formatter, tests, Clippy, Svelte checks, WASM build, and desktop compile checks before tagging releases.

## 17. Web-first, Local-first Workspace (since 0.3.0)

The product contract below still holds in 0.4.0; `CHANGELOG.md` lists what each release added.

### 17.1 Product contract

PnM is designed around the simplest possible first-use experience:

- Open the public web app and start immediately.
- No account, sign-in, registration, profile, or onboarding gate.
- No required backend, database, API, telemetry, analytics, or cloud storage.
- Geometry computation runs in the browser using the Rust/WebAssembly core.
- The browser stores a recoverable local draft after edits.
- Users can open `.pnm.json` projects with a file picker or drag-and-drop, download a project copy, and export SVG.

### 17.2 Local persistence behavior

- The current implementation stores the active draft, filename, theme, and viewport in browser `localStorage`.
- Draft writes are debounced after edits and view changes, and flushed on the page-hide event.
- The local draft is scoped to the same browser profile and website origin. It is not synchronized across devices or browsers.
- Browser storage may be cleared, unavailable in restricted/private contexts, or exceed its quota. It is not encrypted by PnM and should not be treated as a place for secrets. The UI must show storage failures and retain the explicit project download path.
- Imported user files are read locally in the browser. The application does not upload their contents to a PnM server.
- A future IndexedDB implementation may replace localStorage for larger files, but must preserve the same no-account/local-first product contract.

### 17.3 Interaction delivered in 0.3.0

- First-run welcome state with one-click first-point creation, sample triangle, and Open action.
- Pointer-centered wheel zoom and visible zoom controls.
- Pan with Space + drag, middle-button drag, or right-button drag.
- Fit-to-construction and reset-view commands.
- Drag-and-drop `.pnm.json` opening.
- Theme preference stored locally.
- Keyboard shortcuts for file actions, tools, undo/redo, zoom, fit, and reset.
- Autosave status shown in the workspace.

### 17.4 Verification status

**Update 2026-12-06:** the Phase 1 work on branch `claude/phase1-constructions` (segment, ray, midpoint, intersection, perpendicular, parallel, dependency graph) was checked on a Windows machine with `cargo fmt`, `cargo clippy -D warnings`, `cargo test -p pnm-core` (31 tests), `svelte-check`, `wasm-pack`, `npm run build`, and manual use in a local browser. GitHub Actions results for that branch and the Tauri desktop build are still unconfirmed. The paragraph below describes the earlier 0.3.0 preparation environment and is kept for history.

Static repository checks, strict TypeScript checks for the renderer and extracted Svelte script logic, and a viewport-coordinate round-trip test were completed. Package installation timed out and Cargo/Rust are unavailable in the preparation environment, so Svelte compilation, npm production build, Rust tests, WebAssembly build, Tauri build, and browser interaction tests remain unverified. See [docs/VERIFICATION.md](docs/VERIFICATION.md). Do not claim that deployment succeeded until GitHub Actions reports a successful workflow run.

## 18. Historical Release: 0.2.0 — Hybrid Architecture Foundation

### 18.1 Delivered in source

- Migration from the Rust-only Dioxus UI prototype to the Rust-first hybrid architecture.
- Independent `pnm-core` crate retained as the source of geometric truth.
- `pnm-wasm` bridge exposing the core to the browser.
- Svelte 5 + TypeScript web application scaffold.
- Canvas 2D scene rendering for the supported object set.
- Select/drag, point, line, and circle tools.
- Object list and basic object inspector.
- Undo/redo snapshot history for supported actions, bounded to 100 entries and a 500,000 retained-object budget per stack.
- New/open/save `.pnm.json` project flow.
- 16 MiB input size guard, 100,000-object validation limit, and bounded coordinate range in Rust.
- Basic SVG export generated from the Rust core.
- Light/dark appearance and responsive layout baseline.
- Tauri 2 desktop shell with a restrictive initial capability set and CSP.
- CI definitions for Rust core, WebAssembly/Svelte, and desktop compilation.
- Updated documentation, compatibility matrix, and roadmap.

### 18.2 Explicitly not delivered in 0.2.0

- A general dependency DAG or incremental recomputation engine.
- Intersections, conics, transforms, snapping, or constraint solver.
- GeoGebra/Angulus/other external format import.
- Round-trip format export.
- TikZ, PDF, PNG, or video export.
- GPU renderer, WebGL 2, WebGPU, or a 3D engine.
- Native Tauri filesystem/dialog plugins or OS-native commands.
- Published performance results or a 60 FPS guarantee.

### 18.3 Verification status

The source package includes native Rust tests, a WASM build path, frontend checks, and Tauri CI configuration. A build/test pass must be established in a machine with Rust, wasm-pack, Node.js, npm dependencies, and platform Tauri prerequisites installed. Do not treat the existence of CI configuration as proof that all jobs have passed.

## 19. Development Roadmap

### Phase 0 — Architecture and format feasibility

- Stabilize the hybrid boundary and versioned core API.
- Audit representative project files from GeoGebra, Angulus, Geometer's Sketchpad, Cabri, Cinderella, Dr. Geo, GCLC, CaR, and selected 3D tools.
- Record format versions, semantics, licensing, test fixtures, and unknown-data behavior.
- Publish and maintain the compatibility matrix.
- Establish baseline benchmark scenes and a repeatable measurement environment.

**Exit criteria:** reviewed architecture, first format audit, sample fixtures, and benchmark protocol.

### Phase 1 — Core 2D editor foundation

- Strengthen geometry primitives and numeric tolerance policy.
- Introduce a construction graph with stable IDs and deterministic evaluation.
- Add segment, ray, midpoint, and intersection constructions.
- Extend current pan/zoom with snapping foundations, object hit-testing, and viewport-aware selection.
- Refine undo/redo into explicit operation history rather than relying indefinitely on full-document snapshots.
- Add property-based and regression tests.

**Exit criteria:** responsive native constructions with predictable dependency updates and reliable interaction.

### Phase 2 — Rendering and performance

- Benchmark Canvas 2D on representative scenes.
- Add redraw scheduling, scene batching, viewport culling, and hit-test indexing as justified by measurements.
- Compare Canvas 2D against WebGL 2 on the same workloads.
- Introduce a renderer abstraction only when a second renderer is justified.
- Measure browser and Tauri WebView memory, startup time, and frame latency.

**Exit criteria:** published performance measurements and a tested renderer strategy.

### Phase 3 — Document model and first import adapter

> Status: mostly done. Schema v2 + migration, metadata, labels, visibility and the GeoGebra adapter with reports and fixtures are implemented. Styles and real-world sample testing are done. Layers (0–9, with hide and lock) and the round-trip export to `.ggb` (Euclidean documents only) are done too. **Open:** nothing from this list; what the `.ggb` writer still skips is under Phase 4.

- Expand the native schema with migrations, metadata, styles, and layers.
- Audit GeoGebra `.ggb` and choose a legal, maintainable import approach.
- Add the first adapter with recognition, visual import, semantic import, and explicit compatibility diagnostics.
- Preserve unknown source data when feasible.
- Add regression fixtures from permitted sample files.

**Exit criteria:** representative external files open with honest and testable import reports; supported objects remain editable.

### Phase 4 — Geometry tools and constraints

> Status: mostly done. All listed constructions plus a seven-constraint solver with rank-based explanations exist. Constraints are solved live while dragging (display only; one undo step is recorded on release) and shown as badges on the canvas. Ellipse, hyperbola and parabola exist (point on curve, tangent at a point, line intersections) with constraints that keep a free point on a conic. 3D now has live constructions (points, planes, spheres, solids, intersections). Loci, envelopes, vectors (a segment with an arrowhead) and three-point angles are done too. Constraints now reach derived points (a midpoint, an intersection...) and can keep a point on a five-point conic; free vectors and angles between two lines import and draw; objects have drawing layers (0–9); the construction exports back to a `.ggb`; PDF labels can use a built-in face or an embedded TrueType font; and transformed points animate from source to image. **Open:** GeoGebra tools outside the supported list (lists, statistics, CAS, scripting), and the objects the `.ggb` writer still skips (conic equations among them; tangent at a point, compass circles, translations and measurements are written since 2026-12-16).

- Add intersections, perpendicular/parallel lines, midpoints, polygons, and transformations.
- Define a constraint representation and a small supported solver subset.
- Explain under-constrained, over-constrained, and inconsistent constructions in the UI.
- Keep numerical solver behavior deterministic and testable.

**Exit criteria:** core construction workflows are mathematically dependable and explain solver outcomes.

### Phase 5 — Publication exports and visual refinement

> Status: partly done. TikZ, PDF, PNG, SVG, presets and a dark theme exist. Per-object styles are done. PDF labels use Helvetica, Times or Courier (Latin-1) or an embedded TrueType font. **Open:** verifying desktop-build parity on real machines (CI only compiles the Tauri shell).

- Implement TikZ, PDF, and PNG export.
- Improve SVG fidelity, labels, fonts, clipping, and styles.
- Add reusable visual themes and publication presets.
- Verify export consistency across browser and desktop builds.

**Exit criteria:** reliable workflow from import/create through edit to publication output.

### Phase 6 — Angulus and compatibility expansion

- Determine Angulus file semantics from authorized samples and documentation.
- Add the Angulus adapter if technically and legally viable.
- Implement prioritized adapters for the remaining catalog.
- Track recognition and semantic support independently for each format/version.
- Consider round-trip export only after semantic import is stable.

**Status:** only GeoGebra is implemented. `pnm_import::detect` recognises files by content. Angulus and the other catalogue formats are **blocked**: no authorised samples or specifications exist, and inventing a reader from a file extension would be guesswork. They report as unknown. Round-trip export is not started.

**Exit criteria:** every format in the agreed catalog has a documented status and tested recognition/import path; supported subsets and limitations are visible.

### Phase 7 — Manim-inspired presentation mode

- Add an optional deterministic timeline of scene steps.
- Implement reveal, hide, highlight, fade, transform, move-camera, and focus actions for supported objects.
- Provide deterministic playback and scrubbing.
- Preview at reduced quality if needed and export high-quality still frames.
- Evaluate animated/video export separately.

**Status:** implemented as a document-level timeline (show, hide, highlight, camera, pause, captions) with deterministic playback and scrubbing in the app. Also done: a Focus step (centres the selected object) and still-frame export at the current timeline position. The presentation can be recorded as a video (WebM or MP4), played in real time by the browser. Not done: transform steps in the timeline (a slider step moves what depends on it, but there is no step that transforms an object), and an encoder that renders every frame offline.

**Exit criteria:** users can build a polished mathematical explanation without leaving the geometry workspace.

### Phase 8 — 3D exploration

- Audit 3D use cases, file formats, numerical needs, and renderer options.
- Extend the internal scene model behind renderer abstractions.
- Add a limited 3D model only after the 2D editing, import, and export foundations are robust.

**Status:** a live 3D view exists (points, lines, planes, spheres, solids, intersections, dragging in the Oxy plane and along Oz, snapping onto planes, one undo timeline with 2D, the 2D construction shown and draggable on the Oxy plane, SVG/PNG export). Imports of 3D objects from other formats are still reported as unsupported.

**Exit criteria:** a deliberately scoped 3D prototype with measured performance and clear interoperability limitations.

## 20. Success Criteria

PnM is successful when users can:

- create and edit mathematical constructions directly;
- drag free points while preserving supported relationships;
- inspect object properties and understand dependencies;
- open files from the agreed compatibility catalog with explicit reports about what is editable or unsupported;
- export reliable SVG, PDF, TikZ, and raster outputs;
- work in a calm interface without sacrificing discoverability;
- optionally turn constructions into precise visual explanations;
- use the same mathematical core in web and desktop applications.

Engineering success is measured by correctness, repeatable performance, memory stability, security, maintainability, interoperability, and user experience—not by language count or framework novelty.

## 21. Explicit Non-Goals

- Replacing GeoGebra or Angulus.
- Claiming official integration or endorsement without authorization.
- Supporting every feature of every source format in the first release.
- Claiming universal speed or object limits based only on the use of Rust.
- Requiring animation for normal geometry editing.
- Building a general-purpose video editor.
- Prioritizing complex 3D before reliable 2D editing and import/export.
- Rewriting all UI or platform code in Rust solely to enforce a single-language rule.
- Enabling broad native filesystem, shell, or network permissions without a feature-specific need.

## 22. Technical References to Evaluate

These are research leads, not automatically selected dependencies or endorsements. Review license, API stability, maintenance, size, performance, and platform behavior before reuse.

- [Svelte](https://svelte.dev/) — UI component framework.
- [Vite](https://vite.dev/) — web development server and production build.
- [Tauri 2](https://v2.tauri.app/) — desktop shell and capability-based permissions.
- [wasm-bindgen](https://rustwasm.github.io/wasm-bindgen/) — Rust/WASM interoperability.
- [WebAssembly](https://webassembly.org/) — browser execution target for the shared Rust core.
- [Manim Community](https://www.manim.community/) — mathematical animation and presentation workflow reference.
- [Murali](https://muraliengine.com/) — Rust-native deterministic mathematical animation concepts.
- [JSXGraph](https://jsxgraph.org/) — interactive geometry behavior and browser integration reference.
- [mocanvas](https://github.com/SYMBIO/mocanvas) — Rust/WASM canvas architecture and performance research lead.

Any reuse must undergo license, compatibility, and maintenance review before implementation or distribution.

---

*Punctum et Motus — from points to motion.*

## 23. Web Deployment and Release Automation

- Publish the static web application independently from desktop releases.
- Use GitHub Actions to compile the Rust geometry engine to WebAssembly, run Svelte/TypeScript checks, build the Vite site, and deploy `apps/web/dist` to GitHub Pages.
- Deploy production only from `main`; pull requests run validation but do not replace the live site.
- Keep desktop packaging and signing in separate workflows so web deployment does not require native desktop toolchains.
- Keep secrets and private user documents out of the public web artifact.
- Maintain a documented path for custom domains and alternative static hosts.

## 24. No-login Web Product Contract

The public web application is the primary PnM product. It must remain usable without creating an account. Do not add a mandatory login, cloud profile, remote API, analytics, or telemetry to basic geometry workflows. Optional future cloud capabilities, if ever justified, must be opt-in and must not prevent offline/local editing.

### Current persistence promise

- Autosave: same browser profile and same site origin only.
- Portable ownership: users can download `.pnm.json` at any time.
- Import: file picker and drag-and-drop, processed in the browser.
- Export: SVG generated from the Rust core and downloaded by the browser.
- No server-side document processing is required for the current feature set.

The current implementation keeps the draft in localStorage and says so when the browser refuses to store it (for example, when its quota is full). Browser localStorage is not encrypted by PnM and should not contain secrets. Larger projects remain editable but must be downloaded manually; an IndexedDB-backed draft store is a planned improvement for larger documents.


## 25. Third-Party Licensing, Attribution, and Repository Hygiene

PnM is an MIT-licensed open-source project, but the repository license applies only to code and assets authored by PnM contributors. Dependencies, fonts, icons, datasets, format specifications, and bundled tools retain their respective terms. Every distributed build must provide clear third-party attribution appropriate to the components it actually ships.

### Dependency inventory

- Maintain a direct dependency inventory with package name, selected version, SPDX license expression, upstream repository, and whether it is a runtime, build, or development dependency.
- Generate complete transitive reports from the committed lockfiles for the Rust core/WASM workspace, the separate Tauri desktop crate, and the npm frontend graph.
- Include full license texts and copyright notices where available and required.
- Treat automatically detected, guessed, missing, or compound license information as requiring manual review.
- Do not treat an allow-list as blanket approval: review the exact package version and license expression before accepting a new dependency.

### Tooling and report outputs

- `cargo-about` with `about.toml` and `about.hbs` generates Rust dependency reports. The core/WASM workspace and Tauri desktop package are scanned separately because they have separate Cargo dependency graphs.
- `license-checker-rseidelsohn` is used as an external npm audit utility, not as a runtime dependency. The generated JSON inventory is rendered as an HTML report by a small Node script.
- `THIRD_PARTY_NOTICES.md` records direct dependencies and upstream sources.
- `THIRD_PARTY_LICENSES.html` is the index for the generated reports; the full Rust/npm reports and detected npm license files are generated by the repository scripts.
- Run `scripts/generate-third-party-licenses.ps1` on Windows or `scripts/generate-third-party-licenses.sh` on Linux/macOS after dependency changes and before releases.

### Lockfiles and reproducibility

- Commit `Cargo.lock` for the root Rust workspace, `src-tauri/Cargo.lock` for the desktop crate, and `apps/web/package-lock.json` for the frontend.
- Use `npm ci` and `--locked` in CI and release workflows. The license-audit workflow fails if a lockfile is missing; it never generates one.
- Regenerate and review third-party reports whenever manifests or lockfiles change.
- Do not fabricate lockfiles or dependency versions; reports must reflect the exact resolved graph.

### Repository metadata

- `.gitattributes` normalizes text files to LF, keeps binary formats out of text conversion, and marks generated web/WASM/target output for GitHub language statistics.
- `.editorconfig` provides consistent encoding, line endings, and indentation.
- Keep generated reports and license texts under version control when they are required for source or binary redistribution; do not ignore them as build artifacts.
- Copy the project license and third-party notices into the static web build, and include the corresponding license/notices resources in desktop bundles.

### Verification and open decisions

- `scripts/check-license-reports.mjs` verifies reports against lockfiles, `cargo tree` for every distributed target, and `scripts/license-policy.json`.
- The dated inventory, open owner decisions (copyright holder, MPL-2.0 acceptance, icon provenance) and the readiness verdict are in `docs/COPYRIGHT_AUDIT.md`.

### Release requirements

Before tagging a release, verify that the direct dependency inventory matches the manifests, all lockfiles are committed, Rust and npm reports are generated, unknown entries are resolved, and the distribution includes the relevant notices/license texts. Keep the MIT license for PnM-authored code separate from third-party licenses.


## 20. Black Universe Design System and Streamlined Workspace

**Status:** Proposed product direction and implementation roadmap. The requirements in this section are goals; they must not be described as delivered until implemented and verified.

### 20.1 Design intent

PnM should have a distinctive, premium black interface inspired by the depth and restraint of a night sky and the material quality of macOS dark interfaces. The experience should feel like working in a quiet, expansive universe: almost entirely black, carefully layered, precise, and focused on the construction canvas.

This is not a colorful space-game interface and must not imitate another product's complete interface. Avoid prominent nebula illustrations, decorative stars behind controls, loud gradients, and constant glowing effects. The universe concept should be expressed primarily through depth, subtle lighting, restrained motion, and the spacious canvas.

### 20.2 Default Black Universe theme

The default appearance is a dark theme with a nearly black visual foundation. Use a small, semantic palette and preserve strong readability.

| Token / surface | Direction | Initial token |
|---|---|---|
| Application background | True black | `#000000` |
| Main canvas | Near-black, visually distinct from chrome | `#050505` |
| Sidebar / inspector | Deep charcoal | `#0B0B0B` |
| Raised surfaces / menus | Layered charcoal | `#121212` |
| Hover surface | Slightly lifted neutral black | `#191919` |
| Default border | Restrained dark gray | `#242424` |
| Strong border / divider | Visible neutral gray | `#343434` |
| Primary text | Soft white for comfortable reading | `#F5F5F5` |
| Secondary text | Neutral gray | `#A3A3A3` |
| Disabled text | Muted gray with accessible contrast where applicable | `#686868` |
| Selection | Neutral high-contrast outline and fill | Theme token, not hard-coded per component |
| Focus | Clearly visible accessible focus ring | Theme token |

These values are starting points, not a substitute for contrast testing. Keep the application predominantly black and grayscale. Object colors in the mathematical construction remain user-controlled and must not be recolored merely to match the application chrome.

Requirements:

- Black is the default theme on first launch.
- Persist the user's theme preference locally and restore it on later visits.
- Use semantic CSS variables/tokens rather than scattered literal colors.
- Keep canvas, toolbar, panels, menus, dialogs, status bar, and mobile controls visually consistent.
- Support a subtle optional ambient depth treatment, but keep it static or extremely restrained by default.
- Do not place decorative star particles or moving backgrounds beneath geometry; mathematical content must remain easy to inspect.
- Provide a light theme as an explicit alternative and ensure both themes preserve construction colors and export fidelity.
- Provide accessible focus/selection states. PnM deliberately does not follow the operating system's reduced-motion setting: motion is part of the app.

### 20.3 Streamlined toolbar and command organization

The canvas is the primary workspace. The default toolbar must be concise and should expose only frequent actions.

**Primary tool rail (proposed):**

1. Select / move.
2. Point.
3. Line tools (with segment, ray, and infinite line in a compact tool group).
4. Circle.
5. Construction tools (midpoint, intersection, perpendicular, parallel, and future tools).
6. Text / label, when supported.
7. More tools.

**Workspace actions (proposed):**

- Undo and redo.
- Zoom out, zoom percentage, zoom in, and fit to content.
- Grid and snap controls.
- Object/layer panel visibility.
- Properties/inspector visibility.
- Open, save/download, and export grouped under a concise file menu.

Organization rules:

- Use recognizable icons with tooltips and accessible labels.
- Group related tools in flyout menus or press-and-hold menus; do not permanently display every variant.
- Show the active tool clearly without oversized or colorful decoration.
- Keep frequently used actions one interaction away.
- Place advanced and infrequent commands in a command palette or contextual menu when implemented.
- Allow users to customize/reorder or pin frequently used tools only after a reliable toolbar customization model exists.
- On narrow screens, replace the fixed desktop rail with a compact, touch-friendly tool tray or bottom toolbar.
- Avoid duplicate controls across the toolbar, inspector, and menus unless duplication improves accessibility or workflow.

### 20.4 Drag-and-drop and direct manipulation

Drag-and-drop should be treated as a first-class interaction model for both mathematical objects and supported UI customization.

**Canvas object interactions:**

- Drag free points and supported movable objects with pointer capture so the interaction remains stable if the pointer leaves the object.
- Show a subtle hover state before selection and a clear selected state during manipulation.
- Display a lightweight drag preview or placement indicator where useful.
- Provide snapping guides and target feedback when snapping is enabled.
- Use a short, smooth transition for visual feedback; do not animate the mathematical object's actual position behind the pointer in a way that causes lag or loss of precision.
- Coalesce high-frequency pointer events and redraw at the display refresh rate where practical.
- Commit one coherent undoable operation when the gesture completes; cancellation must restore the previous valid state.
- Support mouse, pen/stylus, and touch using Pointer Events.
- Prevent accidental page scrolling while a canvas gesture is active, without disabling normal page scrolling elsewhere.

**Toolbar and panel interactions:**

- Support drag-to-reorder or drag-to-pin tools only when toolbar customization is enabled.
- Show a clear insertion marker and animated placeholder while dragging a toolbar item.
- Animate the surrounding items into their new positions with restrained easing.
- Support keyboard alternatives (move earlier/later, pin/unpin) so reordering is not drag-only.
- On touch devices, use long-press to initiate reorder and provide a visible drag handle; do not require hover.
- Support drag-and-drop project files onto the workspace with an explicit valid/invalid drop state and clear import feedback.
- Preserve existing project-file validation and size limits when handling dropped files.

**Motion quality:**

- Prefer transform/opacity animations over layout-heavy animation.
- Use short, consistent durations for interface feedback; tune through usability testing rather than applying one duration to every interaction.
- Avoid spring/bounce effects that make a precision geometry editor feel playful or imprecise.
- Do not add a reduced-motion mode (decided 2026-12-12): motion is part of the app.
- Never delay pointer feedback or geometry updates to wait for an animation.

### 20.5 Responsive and adaptive workspace

PnM must adapt its layout and interaction model to phones, tablets, iPads, laptops, and desktop PCs. Responsive behavior is based on available viewport space and input capability, not device brand detection.

**Desktop and laptop:**

- Keep the canvas central and maximize usable drawing area.
- Use a compact vertical tool rail and optional inspector/object-list panels.
- Allow panels to collapse and restore without losing workspace state.
- Support mouse, keyboard shortcuts, trackpad gestures, and high-DPI displays.

**Tablet and iPad:**

- Support portrait and landscape orientations.
- Use touch targets sized for reliable finger input.
- Allow inspector and object list to open as drawers or floating panels when permanent sidebars would constrain the canvas.
- Support Apple Pencil/stylus and touch without confusing drawing input with page gestures.
- Provide accessible alternatives to hover-only tooltips and context menus.
- Reflow tool groups when the viewport becomes narrow.

**Mobile phones:**

- Prioritize the canvas and essential tools.
- Use a compact bottom tool tray or similarly reachable control layout.
- Put secondary controls in contextual sheets or menus.
- Use touch-friendly selection handles and clear gesture affordances.
- Avoid forcing desktop three-column layouts onto a narrow screen.
- Keep file open/save/export reachable and provide clear feedback when a feature is unavailable on a particular platform.
- Ensure dialogs, property editors, and menus fit the viewport and remain usable with the on-screen keyboard.

**Responsive engineering requirements:**

- Use CSS Grid/Flexbox and content-driven breakpoints rather than fixed device assumptions.
- Account for safe areas, orientation changes, browser chrome, and virtual keyboard resizing.
- Test keyboard navigation, touch, pointer, stylus, and trackpad input.
- Keep a usable fallback when hover, right-click, or a particular gesture is unavailable.
- Test both browser and Tauri WebView behavior on supported platforms.

### 20.6 Functional improvements

Prioritize improvements that make the existing geometry workflow more dependable before adding broad new feature areas.

**Interaction and editing:**

- Reliable pointer capture and cancellation for drag operations.
- Multi-selection and box/lasso selection when supported by the object model.
- Duplicate, delete, and contextual object actions.
- Clear selection, hover, snapping, and construction-preview feedback.
- Operation-based undo/redo as the long-term replacement for full-document snapshots.
- Keyboard shortcuts with discoverable help and no conflict with browser/system shortcuts.

**Workspace and organization:**

- Collapsible object list and inspector with remembered visibility.
- Search/filter objects when scene size makes it useful.
- Layer visibility and locking after layer semantics are implemented in the document model.
- Tool grouping and optional toolbar customization.
- Command palette as a later enhancement, not a prerequisite for a concise toolbar.

**Canvas and precision:**

- Zoom to cursor, fit to content, and reset view.
- Optional grid, axes, snapping, and snap indicators.
- Selection and hit-testing tuned for touch as well as mouse.
- High-DPI rendering and viewport resize handling.
- Smooth pan and zoom without sacrificing coordinate precision.

**Files and reliability:**

- Clear open/import validation and error reporting.
- Drag-and-drop project opening with the same validation path as file-picker opening.
- Save/download status and visible local-storage failure handling.
- Preserve the local-first contract: no mandatory account, upload, analytics, or remote storage.
- Improve export choices only when each format has a tested and accurately described implementation.

Do not mark a feature as complete solely because a UI button or menu item exists. Each function requires a working command path, model validation, undo/redo behavior where applicable, responsive interaction, and tests.

### 20.7 Accessibility and usability

- Maintain readable text and control contrast against black surfaces.
- Provide visible keyboard focus and meaningful accessible names for icon-only controls.
- Ensure every drag action has a keyboard or alternative interaction where practical.
- Do not communicate selection, errors, or snapping only through color.
- Keep touch targets comfortable and avoid controls that depend on hover.
- Test with keyboard-only navigation and screen-reader semantics for toolbars, dialogs, and panels.

### 20.8 Implementation roadmap and acceptance criteria

**Design foundation**

- Define semantic black-theme tokens and component states.
- Implement black as the first-run default and persist theme preference.
- Audit contrast, selection visibility, focus, and light-theme parity.
- Remove decorative effects that reduce canvas clarity.

**Toolbar and workspace**

- Consolidate tools into concise groups.
- Add responsive panel behavior and compact mobile tool navigation.
- Add accessible tooltips, labels, and keyboard alternatives.
- Keep advanced actions contextual.

**Interaction and motion**

- Stabilize pointer capture, drag cancellation, and gesture lifecycle.
- Add smooth insertion/reorder feedback for customizable toolbar items.
- Add consistent hover, active, selected, drop-target, and invalid-drop states.
- Preserve direct manipulation latency.

**Cross-device verification**

- Verify phone portrait and landscape layouts.
- Verify iPad/tablet portrait and landscape layouts, including stylus/touch behavior.
- Verify laptop and desktop layouts at common and high-DPI viewport sizes.
- Verify keyboard, mouse, touch, pen, and trackpad paths where available.
- Test browser and Tauri WebView separately.

**Functional quality gates**

- Add automated tests for drag state lifecycle, cancellation, undo/redo, and toolbar ordering.
- Add responsive layout and pointer/touch regression tests.
- Verify dropped files use the same validation and size limits as file-picker imports.
- Profile pan, zoom, selection, and dragging on representative lower-powered mobile and desktop devices.
- Confirm no interaction blocks the main thread unnecessarily.
- Update documentation and screenshots only after the implementation has been tested.

**Exit criteria:** a coherent, predominantly black PnM interface; a concise and responsive tool system; reliable mouse/touch/stylus/keyboard interactions; smooth but non-distracting motion; and passing automated plus manual checks on the supported device classes. These criteria do not imply that every item is already implemented.


## Implemented UI update — Midnight Universe toolbar

The web application has an all-black dark palette and a compact horizontal toolbar with one button per family of tools; the other tools of a family are in its flyout. A light theme, toolbar customisation (add, remove, reorder) and a command palette are not implemented.

---

## Future Directions

What PnM could take on next, to choose from one at a time; nothing here is promised or begun. A new geometry has to earn its place: it shows
something no other one does, it can be dragged, its formulas are exact, and it does not repeat what PnM has. Size is how much work it is.

### New geometries

They go into the folders of the Geometry list, by the larger kind they belong to.

| Folder | Geometry | What there is to see | Builds on | Size |
|---|---|---|---|---|
| Riemann | **Two-holed torus** | A hyperbolic octagon with its sides glued; lines that wind round both holes | the hyperbolic plane, the glued surfaces | Medium |
| Riemann | **Refraction** | Light that breaks at water, bends in a lens and makes a mirage | the black holes | Medium |
| Finsler | **Car** | A car cannot turn sharply, so the way from A to B is not the way from B to A | the wind of the normed planes | Medium |
| Finsler | **Rotating black hole** | Light goes round faster with the spin than against it | the black holes, the wind | Large |
| Incidence | **Tropical** | Lines have the shape of a Y, and two of them still meet in one point | the projective plane | Medium |
| Incidence | **Affine** | Euclid without lengths and angles: circles and ellipses are one | the Euclidean and the projective plane | Small |
| Incidence | **Moulton** | Lines break where they cross an axis, and Desargues' theorem fails | the projective plane | Small |
| Incidence | **Laguerre** | Circles and lines with a direction, and points that are circles of radius 0 | the inversive plane | Medium |
| Incidence | **p-adic** | Every triangle is isosceles, and every point of a disk is its centre | the finite plane | Medium |
| Thurston (new, 3D) | **Closed spaces** | The 3-torus and the dodecahedral space, where one sees oneself from many sides | flat, spherical and hyperbolic space | Large |
| Thurston (new, 3D) | **The five other spaces** | In Nil, for one, a closed walk ends higher up by the area it goes round | spherical and hyperbolic space | Very large |

### New features

| Feature | What it is for | Size |
|---|---|---|
| **Recognition of properties** | Tries many positions of a figure and says what always holds: "these three points are always on one line" | Medium |
| **Vectors carried round a loop** | A vector carried parallel to itself comes back turned by the curvature inside | Small |
| **Tools of one's own** | Makes a new tool of a construction | Medium |
| **Voronoi cells and Delaunay triangles** | The region nearest to each point, by the distance of the geometry it is in | Medium |
| **Cubic curves and the sum of points** | Over the real numbers and on the finite plane | Medium |
| **The 17 wallpaper groups, the 7 friezes, Penrose tilings** | More patterns for the Symmetry tool | Medium |
| **Parametric and polar curves, surfaces z = f(x, y), vector fields** | More functions in 2D and 3D | Large |
| **A picture behind the figure** | Constructing over a photograph | Small |
| **A link that holds the figure** | Sends a figure as an address, without a server | Small |
| **Installed as an app, and used offline** | Opens at once and is loaded only one time | Small |
| **STL files** | Pottery, polyhedra and solids of revolution for a 3D printer | Small |

### Origami, further on

What the folding of paper leaves out for now (`docs/ORIGAMI.md` has what there is).

- Folds made by hand that are more than one crease: the inside reverse fold, the squash and the petal fold; so a crane is folded from its pattern and not step by step.
- Curved creases.
- Finding by itself how to cut any polygon out with one straight cut.
- Several creases at once, which would construct the eleven-sided polygon.

### Still open in what there is

- Envelopes and graphs of functions in the hyperbolic plane; cones, and what planes cut from them, in hyperbolic space.
- Tangents and loci of points on the curve of an equation, and where a graph meets a circle or a conic.
- Moving a group of objects outside the Euclidean plane.
- Videos made frame by frame.

### Suggested first

Of the geometries the two-holed torus and the tropical plane; of the features the recognition of properties and the link that holds the figure.
