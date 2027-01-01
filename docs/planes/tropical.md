# The tropical plane: a sum is a maximum

In the **tropical plane** the larger of two numbers takes the place of their sum, and their sum the place of their product. An equation such as `ax + by + c = 0` becomes `max(x + a, y + b, c)`, and its line is where the largest of the three is there twice: three rays from one vertex, to the left, down and up to the right.

Much of plane geometry stays, and some of it gets better. Two points have one line and two lines meet in one point, whatever their position: there are no parallels. Any five points have one conic through them. A curve of degree `d` and one of degree `e` meet `d · e` times.

Where more than one line goes through two points, because they are beside, above or diagonal to one another, the one is taken that the lines through points nearby come to. So nothing ever jumps or goes missing while a point is dragged.

## Tools

| Tool | What it makes |
|---|---|
| Point | Anywhere |
| Line | The three rays through two points. Its vertex is at one of them when they are beside, above or diagonal to one another |
| Segment | The part of that line between the points: along it to the vertex and on from there |
| Polygon | Closed by such segments |
| Conic through 5 points | Always one, by Cramer's rule with maxima for sums |
| Conic, Cubic | A curve by the numbers of its terms, 6 or 10 of them. Pull it by an edge or a vertex |
| Intersection | Two lines once, a line and a conic twice, two conics 4 times, two cubics 9 times. A place where they meet twice counts as two intersections |
| Point on | On a line, a segment or a curve. It stays on its edge, and when that closes it goes on along the one that opens there |

In the order of picking, as objects of the engine:

| Object | Kind | Picked |
|---|---|---|
| Line, Segment | `line`, `segment` | two points |
| Conic through 5 points | `conic_five` | five points |
| Polygon | `polygon` | its corners in order |
| Conic, Cubic | `built`, `{"what": "tropical_curve", "of": [], "numbers": […]}` | nothing. The numbers of 1, x, y, x², xy, y², and for a cubic also x³, x²y, xy², y³ |

`set_numbers(id, numbers)` gives such a curve other numbers. `pull_built(id, [fromX, fromY, toX, toY], reach)` pulls it by the place `from`, where it was taken hold of when the drag began: the terms that are equal within `reach` of it, in units of the plane, are changed so that the edge or vertex goes along. Inside a region, where one term is the largest by more than that, nothing moves. Both are one undo step for one drag.

Good numbers to begin with: a conic `[0, 0, 0, -2, 1, -2]`, a cubic `[0, 2, 2, 2, 3, 2, 0, 2, 2, 0]`, whose middle region is closed: a tropical elliptic curve.

## Slider: Thin

`thin` from 0 to 1, 1 to begin with, no steps; marks at 0 "Base e" and 1 "Tropical".

Drawn on paper with logarithmic axes an ordinary line is a soft Y, and the larger the base of the logarithms, the closer it comes to the tropical one. At 1 the picture is the tropical one. Below that, lines and curves are drawn as the two sides of the band in which the ordinary ones with the same numbers lie, for the base `e^(1/(1 − thin))`; for a line the sides are the images of the lines `±x ± y = 1` themselves. Points, segments and polygons are as they are at every setting, and so is what is built from them.

`{"tropical": {"thin": 1}}`

## In 3D

Over every place stands the largest of the terms of one curve there. That is a convex roof of flat faces, one for each term, and its edges stand over the curve. The whole flat picture lies on it. The curve is the last one that is shown, or the one that the settings name: `{"tropical": {"thin": 1, "roof": 7}}`.

## What is not there

- No lengths, angles or areas, and no circles. Along an edge there is the lattice length, which counts steps from one place with whole numbers to the next; `edges` below says it.
- No parallels, perpendiculars or midpoints.
- GeoGebra export is not offered.

## What the app can ask

`ask_plane(what, with)`; NaN, NaN stands between two runs.

| What | With | Answer |
|---|---|---|
| `preview` | `kind, x0, y0, x1, y1` | The segment (`kind` 0) or line (1) through two places that are not in the figure yet, as runs |
| `edges` | `id` of a line, segment or curve | For each edge `i0, j0, i1, j1, weight, length, x0, y0, x1, y1`: the exponents of its two terms, how many steps there are between them, its lattice length (infinite for a ray) and its ends as drawn |
| `vertices` | `id` | `x, y, multiplicity` of each vertex |
| `terms` | `id, x0, y0, x1, y1` | For each term `i, j, number, x, y`: its exponents, its number, and the middle of its region in that window, where it can be written; NaN when the region is not there |
| `meetings` | `id, id` | `x, y, multiplicity` of each place where the two meet |

The **dual subdivision** is drawn from `edges`: each row is the piece from `(i0, j0)` to `(i1, j1)` in the triangle of the exponents, at a right angle to its edge. Together they cut the triangle into one cell for each vertex, whose area is half the multiplicity, and two dots on the sides of the triangle are joined for each ray.

## Examples

- **Two lines that are nearly parallel.** Points (−3, −1), (1, 1), (−3, 1.5), (3, 2); a line through the first two, one through the others, and their intersection.
- **A conic through five points.** Points (−3, 1), (2, 2.5), (0, −2), (3, −1), (−1, 3), the conic through them, a line through the first two, and both intersections.
- **A tropical elliptic curve.** The cubic above, seen in 3D.

## In the engine

`crates/pnm-core/src/planes/tropical`. `poly.rs` has the polynomials: an edge is read off from each pair of terms, a vertex is where edges end, and the multiplicity of a meeting is the mixed area of the two cells there. `amoeba.rs` draws the band: from the places of the tropical curve towards the middle of a region, Newton's method finds where one term is as large as all others together.

The tests go through random curves, half of them with numbers on a grid, where most places are special: Bézout's number, the balance of the edges at every vertex, and the cells, which fill the triangle.
