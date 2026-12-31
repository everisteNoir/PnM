# Format Compatibility Matrix

This matrix is a roadmap and audit record. An empty status does not mean a format is unsupported forever; it means implementation or verification has not been completed. Do not claim an import feature until there are representative fixtures and tests.

## Compatibility levels

1. **Recognition/validation** — identify the file type and safely validate its basic structure.
2. **Visual import** — reproduce appearance; objects may not remain editable.
3. **Semantic import** — import object types, dependencies, and constraints into the internal model.
4. **Internal save** — save the imported construction as `.pnm.json`.
5. **Round-trip export** — write supported changes back to the source format while preserving unknown data where feasible.

## Initial catalog

| Software family | Candidate format(s) | Recognition | Visual import | Semantic import | Internal save | Round-trip | Notes |
|---|---|---:|---:|---:|---:|---:|---|
| GeoGebra | `.ggb` (ZIP + `geogebra.xml`) | Done (ZIP + XML root check) | Not separate | **Partial** (see below) | Done | Not started | Only the documented public XML structure is read; no GeoGebra code is used. `.ggt` and the other variants are not handled. Fixtures are hand-written. |
| Origami programs (Origami Simulator, ORIPA, Rabbit Ear) | `.fold` (FOLD 1.2, JSON) | By its extension | Not separate | **Crease patterns** (see below) | Done | Done for creases | Folded forms are refused. |
| Angulus | To be identified | Not started | Not started | Not started | Not started | Not started | Inspect authorized sample projects and documentation first. |
| Geometer's Sketchpad | `.gsp` | Not started | Not started | Not started | Not started | Not started | Determine versions and available specifications. |
| Cabri | Product/version-specific | Not started | Not started | Not started | Not started | Not started | Distinguish Cabri products and generation differences. |
| Cinderella | Native formats to audit | Not started | Not started | Not started | Not started | Not started | Determine semantic and constraint representation. |
| Dr. Geo | Native formats to audit | Not started | Not started | Not started | Not started | Not started | Review open-source parser possibilities and version variants. |
| GCLC | Source/project formats | Not started | Not started | Not started | Not started | Not started | Distinguish source semantics from rendered output. |
| Compass and Ruler / CaR | Native formats to audit | Not started | Not started | Not started | Not started | Not started | Verify file versions and object model. |
| Calques 3D | Native formats to audit | Not started | Not started | Not started | Not started | Not started | Selected 3D compatibility; later phase. |
| Other 3D tools | To be selected | Not started | Not started | Not started | Not started | Not started | Add based on usage and technical feasibility. |

## Rules

- Never infer a file format from its extension alone.
- Track exact application and file versions.
- Record whether a format is documented, open, proprietary, archive-based, or externally dependent.
- Preserve original source files; do not rewrite them in place.
- Never silently discard unknown source fields.
- A visual import must not be described as semantically editable.
- Round-trip export is a separate milestone and must be tested independently.
- Sample files must be legally shareable before being committed to this repository.

## Native `.pnm.json`: geometry field

`geometry` (`{"family": ..., "model": ...}`) is optional. When it is absent the document is Euclidean, and a Euclidean document is written without it, so existing projects open and save unchanged and the schema version stays 2. Older PnM builds reject a document that carries `geometry` (unknown field). This build also rejects a family and model that do not belong together. A hyperbolic document shown in the Klein model or the upper half-plane carries the model `klein_disk` or `upper_half_plane`, and a spherical one shown in the gnomonic view carries `gnomonic`; the coordinates are still those of the Poincaré disk or of the stereographic projection, and builds without the model reject the file. `family: "hyperbolic"` (Poincaré disk) is supported: a hyperbolic document may contain only points in the closed unit disk (a point on the boundary circle is an *ideal point*, at infinity: it is stored exactly on the unit circle, and points between the disk and its boundary are rejected), lines, segments (a segment with an ideal end is a ray, with two a whole line), rays, perpendicular and angle bisectors, midpoints, centres of circles (`center`), intersections (of lines, segments and circles), perpendiculars, limiting parallels (`limiting_parallel`: the two lines through a point that approach the ends of a line), common perpendiculars (`common_perpendicular`), horocycles (`horocycle`: about an ideal point), hypercycles (`hypercycle`), loci (`locus`), reflections, rotations and translations of points, points on objects, tangents (`tangent`, `tangent_at`), arcs, sectors and semicircles, circles (`circle_compass`, `circle`, `circle_radius`, `circle_three`: hyperbolic circles, which must fit inside the disk), polygons (geodesic sides, simple outlines), `angle` and `line_angle` (their vertex inside the disk) and `measure` objects (every quantity except `slope`, with `parallel_angle` existing only here), and no constraints or 3D objects; anything else is rejected on load. `family: "spherical"` (the unit sphere, shown by stereographic projection) is supported: its points are plane images of sphere points (origin = north pole, unit circle = equator), and it may contain points, lines, segments, rays, perpendiculars, perpendicular and angle bisectors, midpoints, centres, intersections, circles (`circle`, `circle_radius`, `circle_compass`, `circle_three`), arcs, sectors, semicircles, tangents (`tangent`, `tangent_at`), polygons, `angle` and `line_angle`, reflections, rotations, translations, points on objects, `locus`, `measure` objects (every quantity except `slope`) and the spherical-only kinds `antipode`, `pole` and `polar`; parallels, dilations, offsets, limiting parallels and constraints are rejected on load, and `antipode` is rejected in any other geometry, `pole` and `polar` in any but the spherical and elliptic ones, and `common_perpendicular` in any but the hyperbolic one. Export to `.ggb` is refused for hyperbolic, spherical and elliptic documents. `family: "elliptic"` (the sphere with opposite points counted as one, model `elliptic_disk` or `gnomonic`) is supported: its points are stereographic images in the closed unit disk (one outside it is read as its antipode), and it may contain points, lines, segments, midpoints, centres, intersections (index 0 for two lines, 0 to 1 for a line and a circle, 0 to 3 for two circles), perpendiculars, perpendicular and angle bisectors, circles (`circle`, `circle_radius`, `circle_compass`, `circle_three`), polygons, `angle` and `line_angle`, reflections, rotations, points on objects, `pole`, `polar` and `measure` objects (every quantity except `slope`); everything else is rejected on load. Older builds reject the file. `family: "projective"` (the real projective plane, shown in an affine chart, or as the unit disk when `model` is `projective_disk`, which changes only how positions are read and drawn) is supported: its free points are finite points of the chart, and it may contain points, lines (the join of two points; a line through two points at infinity is the line at infinity, drawn round the edge of the view), intersections (the meet of two lines, which may be a point at infinity), points on lines (`point_on`), `conic_five` (a conic through five points, no three collinear), `conic_tangents` (the conic that touches five lines, no three through one point; only here), and the projective-only kinds `point_at_infinity`, `harmonic_conjugate`, `projective_image` (four points and their four images), `perspectivity` (of a point from a centre onto a line), `involution` (of a point, with a centre and an axis), `conic_polar` (the polar of a point for a conic) and `conic_pole` (the pole of a line for a conic; both also exist in Euclidean documents, where the conic may be a circle) and `measure` objects of the quantity `cross_ratio`, which is available only there; segments, rays, midpoints, circles, perpendiculars, angles, other measures, transformations, constraints and 3D objects are rejected on load, the intersection of a line with a conic may be asked for index 0 or 1 and that of two conics for 0 to 3, and the other projective-only kinds are rejected in any other geometry. `inversion` (of a point in a circle) and `triangle_centre` (`centroid`, `circumcentre`, `incentre` or `orthocentre`) are Euclidean only. Export to `.ggb` is refused for projective documents too.

A spherical document whose `geometry` has `"space": true` shows the 3-sphere in 3D instead of the globe, and only such a one may contain 3D objects. Their positions are stereographic images, with the plane of the 2D figure at z = 0, and the kinds are those of hyperbolic space without `parallel_line` and `limiting_line`: points (`point`, `point_on`, `midpoint`), `line`, `segment`, `plane`, perpendicular lines and planes, bisectors, tangents, circles and their parts, spheres, polygons, pyramids, cubes, intersections, reflections, rotations and translations of points, and measures. Older builds reject `space`.

`geometry` may also carry `curvature` (−1 to 1) and `unit`, on a hyperbolic, spherical or elliptic document bent to another curvature or length scale; one with K = −1 or +1 and unit 1 is written without them, as before, and older builds reject the others. Coordinates are then those of the model at K = ∓1 and the length scale is unit / √|K|. `family: "curvature"` (model `curvature_plane`) is read and opened as the Euclidean, hyperbolic or spherical plane of its curvature. `family: "minkowski"` (model `minkowski_plane`) and `family: "torus"`, `"mobius"` and `"klein_bottle"` (models `flat_torus`, `mobius_strip`, `flat_klein_bottle`) are also supported; each accepts only the kinds its dock offers, and everything else is rejected on load. A Euclidean, hyperbolic or spherical document may carry `symmetry` (`p` and `q` from 3 to 12, and `turns` and `plain`), when its curvature is the one those numbers need. On the glued surfaces coordinates are those of a rectangle 12 wide and 8 tall about the origin, a position outside it is read as the place it is glued to, and an intersection may have an index up to 63. `null_line` and `boost` exist only in Minkowski documents. The kinds and limits of `family: "riemannian"` (model `conformal_plane`) and `family: "inversive"` (model `inversive_plane`) are listed in `docs/RIEMANNIAN.md` and `docs/INVERSIVE.md`. `family: "polyhedral"` (model `polyhedron_net`) is the surface of the solid in `polyhedron`: `{"kind": "box", "size": [4, 3, 2]}` with three edges from 0.5 to 6, `{"kind": "tetrahedron"}`, or likewise `prism`, `pyramid`, `octahedron`, `dodecahedron`, `icosahedron`, `cuboctahedron` or `truncated_octahedron`. Its free points are places of the net, and one outside it is rejected; it may contain points, lines, segments, rays, perpendiculars, midpoints, centres, intersections (index up to 63), circles (`circle`, `circle_radius`, `circle_compass`), points on objects, `angle`, `text` and `measure` objects (`distance`, `length`, `radius`, `area`), and everything else is rejected on load. `family: "finite"` (model `finite_grid`) has its prime in `finite`, `{"p": 7}`; its kinds and limits are in `docs/FINITE.md`. `family: "origami"` (model `paper_sheet`) has its sheet in `paper`; its corners and sides are objects, and `fold` is a crease; see `docs/ORIGAMI.md`. Older builds reject all these files, and `.ggb` export refuses them.

## Native `.pnm.json`: texts with values, inequalities, factors from sliders

These are new kinds of content in fields and objects there already were, so the schema version stays 2. A project without them is written as before; an older build refuses one that has them, or cannot read its formula.

- A `text` with `"live": true` writes the values between its braces. Without the field it says its `content` as it is, braces included.
- A `text` with `"math": true` has formulas in LaTeX between dollar signs, and values in them as `\val{…}`. Without the field a dollar sign is a dollar sign.
- An `implicit` object whose `expression` has one of `<`, `<=`, `>`, `>=` is an inequality. A `function` such as `x >= 0` from an older project is still the graph of 0 and 1 it was.
- A formula may call `f'(…)`, `f''(…)` and `integral(…, a, b)`. In a file where a slider or a function is called `integral`, the word means that. A `function` keeps its name in `label`, as before: one written as `f(x) = …` in an older file without a `label` still has none.
- A `graph_area` object, also only in a Euclidean document, is the region between the graph of `function` and Ox, or that of `other`, `from` one `x` `to` another. Both ends are formulas, and `refs` lists the names of objects in them, as in an equation. Optional: `area: true`, its number is the area and not the integral, and `sum` (`rule`: `left`, `right`, `middle`, `lower`, `upper`, `trapezoid` or `point`; `parts`: how many strips, a formula; and, only with `point`, `at`: where on its strip the height is taken, from 0 to 1, a formula of sliders and of `i`, the number of the strip). `size_hidden` in its style hides the number.
- A step of `timeline` with `"action": "fold"` may name one crease in `targets`: it folds the paper along that one, and not along all that are marked. With `"back": true` the paper opens again before the step is over.
- A slider of `parameters` may have a `step`: its value is then `min` and a whole number of steps, never beyond `max`. A value in a file that stands between two steps goes to the nearest. Without `step` a slider takes any value, as before.
- A `dilate` with `"by": "2k"` takes its factor from that formula of sliders; `factor` is what it was when it was made.
- `point_on` and `tangent_at` may name a `function`; the `parameter` of the point is its x.
- Two points of a line, a segment or a vector may stand on one spot.
- An `implicit` object with `refs` (`[["F", 1], ["M", 5]]`) uses the objects with these numbers under these names in its `expression`. They have to come before it in the file.
- A `point_at` object (`x`, `y`), only in a Euclidean document or on a sheet of paper, is the point with these coordinates, which are formulas; `refs` lists the names of objects in them, as in an equation.
- A `point_on` with `near` is the place of the curve of an equation nearest to that point; its `parameter` is not used.
- An `intersection` may name a `function`, and then a second one or a line, a ray or a segment. Without `near` its `index` counts the meetings of two polynomials, 0 to 31; with it the meeting is the one nearest to that x, coming from below (`index` 0) or from above (1).
- An `angle` with `"inner": true` is the smaller angle between its rays, at most 180°. Without the field it opens anticlockwise from the first ray to the second, up to 360°.
- In the `style` of a curve, `"name_shown": true` writes its `label` beside it. `name_offset` moves that name along the curve and away from it, in pixels; for a point it is right and down, as before. A straight object of `solids` has the same two fields of its own.
- Marks are in the `style` too: `ticks` (0 to 3) across the middle of a segment, `parallel` (0 to 2) arrows on a line, `arcs` (1 to 3) of an angle, `"square": true` for a square where the angle is 90°, and `"size_hidden": true` for an angle without its number. Without them an angle is one arc with its number, as before.
- In `solids`: `cone`, `tilted_plane`, `plane_cone`, `dandelin`, `cone_touch`, `plane_touch` and `line_circle`, only in a Euclidean document. `by` on a `cone` or a `tilted_plane` takes its angle from a formula of sliders.
- `"space": true` on a `text` with `live` says that it was written when there was something in space, so a name that means something on the plane and in space is refused in it instead of being read on the plane.
- In `solids`, also only in a Euclidean document: `frustum` (`base` and `top`, the points at the centres of its bases, with `radius` and `top_radius`; equal it is a cylinder, one of them 0 a cone) and `revolution` (the graph of `expression` turned about Ox, `from` one x `to` another, by `degrees`). Next to each number an optional formula of sliders: `by` and `top_by`, or `from_by`, `to_by` and `by`.

## FOLD `.fold` — what is supported

FOLD is a JSON format for origami, by Erik Demaine, Jason Ku and Robert Lang. `crates/pnm-import/src/fold.rs` reads and writes the crease pattern in it; a file is at most 16 MiB.

| In the file | In PnM |
|---|---|
| Border edges (`B`) | The sheet: centred, 8 along its longer side, and a square one becomes the square sheet. Without them the sheet is the smallest one that holds every edge, and that is said |
| `M` and `V` | A segment folded as a mountain or a valley; edges that go straight on in the same way become one |
| `F`, `U` | A segment that is not folded |
| No assignment | The sign of the fold angle |
| Fold angles between 0° and ±180° | The angle the crease stops at |
| Fold angles beyond ±180° | Folded by 180°, and reported |
| `C`, `J`, other frames, `faceOrders` and other fields | Left out, and reported |
| A folded form, vertices at different heights, an outline that goes in or has holes, more than 8 corners, more than 4,000 folded creases | Refused, with the reason |

Written are the sheet, every line on it with the way it is folded and how far, the copies of a repeated cell, cut edges as border, and the faces. Left out, and listed when the file is saved, are points on no crease, circles, texts, measurements, sliders, constraints, hidden objects and the steps of a presentation. A round sheet is written as a polygon, and that one, like a sheet with a hole, cannot be read back.

## GeoGebra `.ggb` — what is supported (Phase 3)

`.ggb` is a ZIP archive; the browser unpacks `geogebra.xml` (bounded to 16 MiB, zip-bomb safe) and `pnm-import` converts it. DTDs are refused.

| GeoGebra | Imported as | Notes |
|---|---|---|
| free Point | Point | Points at infinity are reported and skipped. One whose coordinates are formulas of sliders, `(c - a, b)`, stays one, both ways; written back, one that names objects keeps only its present place, and that is reported |
| Segment, Ray, Line(A,B) | Segment, Ray, Line | |
| Line(P, line) | Parallel | |
| PerpendicularLine, PerpendicularBisector, AngularBisector | Perpendicular, perpendicular bisector, angle bisector | |
| Circle(centre, point), Circle(A,B,C), Circle(centre, number) | Circle, circle through three, fixed-radius circle | |
| Midpoint, Intersect | Midpoint, Intersection | Solution index is chosen to match the stored coordinates; also where a graph meets a graph, a line, a ray or a segment, and written back |
| Polygon | Polygon plus its side segments | |
| Reflect, Rotate, Dilate | Reflection, rotation, dilation | Rotation angle and factor must be plain numbers |
| Reflect(point, circle) | Inversion | |
| Translate(point, Vector(A, B)) | Translation | A free vector is reported |
| TriangleCenter(A, B, C, n) | Centroid, circumcentre, incentre, orthocentre | n = 1 to 4; others are reported |
| Polar(point, conic) | Polar line | |
| Distance, Length, Perimeter, Area, Radius, Slope | Measurement | |
| point written as `A + (dx, dy)` | Fixed offset from `A` | |
| Tangent(point, circle) | Both tangents | |
| Point(path) | Point on object | Slides along a line, segment, ray, circle or the graph of a function; start position from the stored coordinates |
| Semicircle, CircleSector, CircleArc | Semicircle, sector, arc | |
| Circle(centre, segment) | Compass circle | Radius stays equal to the segment length |
| text with fixed words | Text | At a place or on a point; a text built from values, or pinned to the screen, is reported |
| CurveCartesian(x, y, t, from, to) | Parametric curve | Plane curves only; written back the same way |
| list | — | Reported as Info: the members are imported, the grouping is not |
| function with a formula | Function graph | Numbers, `x`, `π`, `ℯ`, `+ - * / ^`, sin cos tan asin acos atan sinh cosh tanh sqrt abs ln log exp floor ceil. Formulas using other names, `if`, or other functions are reported |
| OrthogonalLine, IntersectPath | Perpendicular, intersection | Aliases |
| xAxis / yAxis, free lines | Hidden helper lines / helper points | Reported as Info |
| Cylinder and Cone of two 3D points and a radius | Solid (`frustum`) | One object with its circles and its side; the radius may be a slider or a formula. On a circle with a height, they are reported. 3D objects are not written to `.ggb` |
| everything else | **Skipped, listed in the report** | Source XML is kept (bounded) in the document `metadata.source.skipped`; dependants are skipped too |

Line type, thickness, point size and light colours are imported as styles, whether the name of an object is shown, and where that of a point is; both are written back too. So are decorations: ticks and arrows on a segment, the arcs of an angle, its square at 90° and whether its size is written. Of three arrows two are kept, and ticks or arrows on an arc are left out, which the report says; a segment with both ticks and arrows is written with its ticks. Sliders are read and written with their ends and their step; one that does not stand on one of its steps keeps its value and loses the step, which the report says. Not imported (always listed in the report): 3D surfaces and other 3D objects beyond those described below, Sequence, Histogram and other statistics, spring, dark colours, opacity, free lines/conics, translation by a free vector (by a vector between two points it is imported), angles other than `Angle[A, B, C]` and `Angle[line, line]`, conics beyond `Ellipse[F1,F2,P]`, `Hyperbola[F1,F2,P]`, `Parabola[F,line]`, `Conic[A,B,C,D,E]` and free conics given by their matrix (degenerate ones are reported), 3D, spreadsheet, CAS, scripts. free vectors, `Angle[line, line]`, `Vector[A, B]` (a segment drawn with an arrowhead) and `Angle[A, B, C]` (the angle at B, anticlockwise from BA to BC) are imported; an inner angle is written with its sides in the order that gives its size now, and with `allowReflexAngle` off. `Locus[Q, P]` and `Envelope[line or circle, P]` (with `P` a point on a path) are imported as live objects, drawn by replaying the construction with `P` at 240 places along its path. Hidden objects are imported hidden. Free equations of curves (`x^2 + y^2 = 1`) are imported as live curves; inequalities are not drawn. Sliders (numbers with a `<slider>`) are imported as parameters. In a 3D file, points given by a formula or by `Rotate` (for example `(t * B) + ((1 - t) * A)`) are imported as live 3D points that follow their points and sliders; a point with `trace` on draws its path as the slider that drives it sweeps its range. The formulas understood are `+ - * / ^`, `x() y() z()`, `sin cos tan sqrt abs exp ln`, `Distance`, `Midpoint`, `Angle[A, B, C]` and `Rotate(point, angle, centre)` (about the vertical axis). Layers are imported as drawing order. Export back to `.ggb` is available from the menu. An equation that uses points is written with the numbers they give it at that moment, and a meeting of a graph that is no polynomial by the place where it is; the report names what does not follow the points any more, and what GeoGebra cannot find.
