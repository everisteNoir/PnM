# Cayley–Klein planes

PnM has one plane geometry for every pair of a **measure of distance** and a **measure of angle**, each of them elliptic, parabolic or hyperbolic. That makes nine planes. Two numbers choose one:

- **K = κ₁**, the curvature, which decides how distances behave;
- **Time = κ₂**, which decides what an angle is: a turn (+1), a Galilean shear (0) or a Lorentz boost (−1).

The geometry is chosen from the **Geometry** table on the curvature panel at the foot of the screen. Both numbers also have a slider, so the plane can be moved from one cell to the next and everything in between is drawn too.

## The table

| Angle \ distance | K < 0 | K = 0 | K > 0 |
|---|---|---|---|
| **Rotation** (Time = +1) | Hyperbolic | Euclidean | Sphere · elliptic |
| **Galilean** (Time = 0) | Co-Minkowski (expanding Newton–Hooke) | Galilean | Co-Euclidean (oscillating Newton–Hooke) |
| **Boost** (Time = −1) | de Sitter | Minkowski | Anti-de Sitter |

The names follow F. J. Herranz, R. Ortega and M. Santander, *Trigonometry of spacetimes: a new self-dual approach to a curvature/signature (in)dependent trigonometry*, [arXiv:math-ph/9910041](https://arxiv.org/abs/math-ph/9910041). On screen time runs **upwards** (y) and space **across** (x).

The three cells of the first row and the Minkowski cell are the planes PnM already had: choosing them gives the same documents as before, with all their tools and models. The other five cells are new and are drawn in one chart.

## The chart

A point is drawn at its place `(x, y)` in a projective chart, as in the Klein disk. Its weight is

```
Q(x, y) = 1 + κ₁κ₂ x² + κ₁ y²
```

and the points with `Q = 0` form the **absolute**, a conic that may be empty, a pair of lines or a hyperbola. Distances and angles are measured against it, as in the Klein disk, whose rim is the absolute of the hyperbolic cell. The **Absolute** switch in the table draws it as a thin dashed line. A point beyond the absolute has no distance and is drawn hollow, and the status line says so.

Lines of the chart are straight lines of the plane. That is why the two sliders can move the figure without moving any point: what changes is what the points measure.

## What each number does

- **Time = 0 (Galilean row).** Time is absolute. Two events at the same height are simultaneous and are measured by their distance in space; any other two are measured by the time between them. A perpendicular is vertical, and a circle is two lines of simultaneous events.
- **Time < 0 (boost row).** The plane is a spacetime with light lines of slope √−Time, drawn dashed through the origin. Choose a point to see its light cone. Intervals are proper distances σ (space-like) or proper times τ (time-like), as in Minkowski spacetime, and the angle between two directions is a rapidity φ.
- **K.** In the boost row K < 0 gives de Sitter (a time-like line is endless, a space-like one closes up) and K > 0 anti-de Sitter (a time-like line closes up).

## Duality

Swapping the two numbers swaps points and lines. Euclidean and co-Euclidean, Minkowski and co-Minkowski, and hyperbolic and anti-de Sitter are dual pairs. The elliptic, Galilean and de Sitter planes are their own duals.

## Moving K and Time

Both sliders keep the lengths drawn (segments, the sides of polygons, the radii of circles and measured distances) as they measured when the drag began. The points move as little as they must, and a point that nothing joins to another keeps its place. Where the new plane has no room for all of them, the status line says how many could not be kept. In the Galilean plane time is absolute, so the times along the sides of a triangle must add up. A space-like interval has no counterpart in a plane whose angles turn. A drag of a slider is one undo step.

## Tools

Point, line, segment, ray, midpoint, intersection, perpendicular, centre, circle, ellipse and hyperbola from two foci, conic through five points, polygon, the two angle tools, reflection in a line, rotation, translation, the parallel and the limiting parallels, the distance, length, area and radius measures, and text.

A **rotation** turns by an angle of the plane: degrees when angles turn, a rapidity (in the same units) for a boost, a difference of speeds for a Galilean shear. A **translation** moves along the line from its first point to its second by the interval between them; it is two half turns, so it exists in all nine planes. Where K = 0 a line has one **parallel** through a point. Where the absolute is real, the two **limiting parallels** run from the point to where the line meets the absolute, as in the Klein disk.

**Ellipse and hyperbola** are measured from their foci, so like a circle they look different in every cell: the points whose two distances to the foci have the same sum, or the same difference, as at the point given. Each is one conic of the chart. In the boost row that conic can touch a light line through a focus, and there the sum turns into the difference: both arcs are drawn. The point must be time-like from both foci or space-like from both; otherwise there is no sum to keep, and the status line says so. In the Galilean row only times count, so an ellipse is two lines of simultaneous events outside its foci, and a hyperbola two between them.

A **conic through five points** is not measured at all. Five points have only one conic through them, and the chart is a projective plane, so the same five points give the same curve in every cell. When the five lie on a circle of the plane, it is that circle.

**In 3D** the plane is shown on its quadric `W² + k1 (k2 X² + Y²) = 1`. A chart point `(x, y)` goes to `±(x, y, 1)/√Q`. The quadric is the sphere, the bowl of the hyperbolic plane, the one-sheeted hyperboloids of de Sitter and anti-de Sitter, a cylinder at Time = 0, or two flat sheets at K = 0. Its axis stands upright. The chart is projective, so it is already the quotient by ±: every point is shown as its two opposite points, and every line as a whole closed curve through the chart's line at infinity. That is how the time-like lines of anti-de Sitter close up round the waist of their hyperboloid, while those of de Sitter run off as hyperbolas. The surface has no edge: it is all there up to radius 3 and then dissolves until radius 8, with its grid and the figure on it. You build on the quadric with the plane's own tools; a click is the chart point under it. At K = 0, which includes Minkowski spacetime, the quadric is the two flat sheets W = ±1. A flat plane has no length of its own to go by, so when the view opens the sheets are shown in a unit that brings the free points of the figure into the part that is all there; the unit then stays while points are dragged. Measurements, angles and texts are written there as in the chart. The arc of an angle and the distance of a dimension line are measured on the surface, not in the chart, so they keep their size next to the absolute. The words stand at the one of the two opposite points that is nearer the eye.

The area of a polygon is the integral of `dx dy / Q^(3/2)` over it. At K = 0 that is its area in the chart. In the hyperbolic cell it is the area of the Klein disk, and in the elliptic cell that of the sphere seen from its centre; the engine's tests check both. A polygon that reaches the absolute has no area.

## Limits of this first version

- A point at infinity is undefined.
- A point cannot be placed on a Galilean circle (a pair of lines).
- All lengths are kept only in a document of at most 16 points. In a larger one each point keeps its distance from the origin, moving along its ray from there, and the panel says how many of the lengths drawn change.
- Arcs, sectors, parabolas, loci, constraints and GeoGebra export are not available.
- In 3D the plane is shown on its quadric, but solids cannot be built there.

The work still open is listed in [the roadmap](ROADMAP.md).

## Code

- `crates/pnm-core/src/ck.rs`: the kernel. Distances, angles, poles, perpendiculars, reflections, midpoints, circles, the absolute and light directions, cross-checked against the hyperbolic, spherical and Minkowski kernels.
- `crates/pnm-core/src/ckconstruct.rs`: the constructions, measures and drawing.
- `apps/web/src/lib/geometries.ts`: `CK_CELLS`, the table.
