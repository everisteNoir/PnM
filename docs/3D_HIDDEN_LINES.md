# 3D hidden edges

How the 3D view decides which edges are drawn solid and which dashed, why it is built this way, and what was measured.
Code: `apps/web/src/lib/viewer3d.ts` (`withFaceEdges`, `dimBehindFaces`, the draw loop) and `apps/web/src/lib/hiddenLines.ts`.

## Rule

A technical-drawing view, on by default (menu: "Hidden edges dashed"): an edge is **solid where it shows, dashed where a
face covers it**; something lying on a face is visible. Faces never outline themselves in this view: their edges are lines,
drawn once each, so they can be dashed like any other.

## Method: exact intervals, no depth buffer

The view is Canvas 2D, so there is no depth buffer to test against. Instead, per frame:

1. Faces (convex, at most 8 vertices) are projected and fanned into triangles. Each triangle stores the **nearness**
   `1 / (distance + depth)` of its corners. On screen this quantity is affine across a planar face and along a straight
   edge (depth is not, in a perspective view), so both are linear functions.
2. Triangles are bucketed on a 48 px screen grid. A straight edge walks the cells it crosses and tests only those faces
   (a face that is entirely behind the edge's nearest end is skipped).
3. For one edge and one triangle (`hiddenInTriangle`): the stretch of the edge inside the triangle is three linear
   inequalities; where the face is nearer than the edge is one more. The covered stretch is therefore one interval, solved in
   closed form. There is no sampling, so no crossing is missed and the split points are exact.
4. `pieces` sweeps the covered stretches of an edge (O(k log k)) into consecutive pieces. In the technical view any cover
   means hidden; otherwise covers dim the edge (their factors multiply).
5. Hidden pieces are dashed. Each carries its offset along the original edge (`dashPhase`), so the dash rhythm continues
   across a hidden stretch instead of restarting.

Points and curves (polylines with more than two points) are tested at their vertices, not solved.

### Tolerance and a face's own edges

A small, scale-aware tolerance (`eps` in `dimBehindFaces`) keeps edges that lie in a face visible. Edges generated from a
face skip that face as an occluder. Edges that come from the engine (a cube's twelve edges) are *not* exempt from their own
solid's faces: the back edge of a cube must stay hidden behind its front face.

Lessons that cost time: a sample or a cut point must get its nearness by interpolating nearness, never by interpolating
depth along the screen segment (that is wrong in perspective and marks coplanar edges as hidden). `visibleSegment` has the
same rule.

### Grid on a surface

Items with opacity under 0.3 (a sphere's meridians and parallels) are "thin": hairlines, never dashed, and dimmed to one
fixed level behind a surface (otherwise they pulse from facet to facet). A sphere also offers finer grid layers
(`Item.detail` 1 and 2, produced by `solid.rs`); the view fades them in from about 110 and 240 px of on-screen radius.

## What was measured, and what was decided

Numbers are from the built-in benchmark (`/?bench=100`, cube scenes in `lib/bench.ts`), on one machine with a software canvas
and noisy timings; compare ratios, not absolutes.

- With many overlapping solids the occlusion pass dominated the JavaScript side (30 overlapping cubes: about 22 ms of a frame
  with occlusion, 1.6 ms without). Solving intervals exactly brought the dashed view from about 50 to about 10 ms there. The
  plain dimming view did not get faster.
- A frame's rasterisation, not the visibility code, dominates larger scenes.
- **Not done on purpose**: a software depth buffer (480k pixels per frame in JavaScript would cost more than the exact
  solve), BSP trees, ray casting, a GPU depth pass, workers. Revisit a low-resolution tiled depth buffer only if the
  occlusion pass goes over about 4 ms on the 1000-item benchmark or the `faces * items` guard (1.5M) trips on common scenes.
- Tried and slower, so removed: batching many lines into one path (a large union of strokes rasterises slower than separate
  strokes), pre-rendered label sprites for points.
- The view-border dissolve is a CSS gradient mask on the canvas (`fadeEdgesWithMask`) rather than four gradient strips
  painted each frame; an empty frame went from about 10 to 3-4 ms.

## Limits

- Faces with more than 8 vertices or a concave outline are ignored as occluders.
- SVG/PNG export of the 3D view draws no hidden-edge dashes yet; the interval solver is the part to reuse for that (a port
  to `pnm-core` would be needed for the PDF and TikZ exporters).
- Above the `faces * items` guard the pass is skipped and edges are drawn undimmed.
