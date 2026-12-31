# The finite plane: points mod p

The **finite plane** has whole numbers mod a prime `p` for its coordinates, and nothing between them. It has `p²` points, every line has `p` of them, and there are `p² + p` lines. Two points still have one line through them, and beside a line there is still one parallel through each point.

A residue is written centred, from `−(p − 1)/2` to `(p − 1)/2`, so for `p = 7` the points are at −3 to 3 each way. `p` is a prime from 3 to 23, and 7 to begin with. All of it is worked out in whole numbers, so nothing here is nearly on a line.

## Tools

| Tool | What it makes |
|---|---|
| Point | On the nearest point of the plane. Dragged out of the square it stays on its side |
| Line | The `p` points on it. Two lines meet once, or are parallel |
| Parallel, Perpendicular | Through a point. Directions `u` and `v` are perpendicular when `u · v = 0` mod p |
| Midpoint | Half of the sum, for 2 has an inverse. It need not be drawn between the two points |
| Circle | All points as far from the centre as one of them, by quadrance |
| Conic through 5 points | The one conic through them. When four are on a line there is none, or more than one |
| Intersection | A line and a circle or conic meet in up to 2 points, two circles in 2, two conics in 4 |
| Quadrance | `Q = (Δx)² + (Δy)²` mod p between two points, from 0 to `p − 1`. It takes the place of the distance |

Where −1 is a square, for `p` = 5, 13 and 17, there are directions that are perpendicular to themselves, and different points with the quadrance 0. A circle has `p − 1` points there and `p + 1` for the other primes. Of quadrance 0 it is the two lines of those directions, `2p − 1` points, or only its centre.

Another `p` keeps every free point at its two numbers as long as the square has them, and puts it on the side when it does not. A drag of the slider is one undo step, worked out from where it began, so a small `p` on the way moves nothing for good.

## What is drawn

The plane is a square of dots, one unit apart. A line leaves the square on one side and comes back on the opposite one. Its points are joined along the shortest of its directions, with thin strokes that help the eye and hold no points of their own. Circles and conics are only their points: nothing says in what order to join them.

The points a curve is made of are open rings in its colour, small ones on a line and larger ones on a circle or a conic, so that both are seen where they share a point. The points of the figure, placed or constructed, are filled.

With its sides glued the square is a torus, and the 3D view shows it as one. There every line is one closed curve.

## What is not there

- No order, so no segments, rays, polygons, angles, arcs or areas, and no lengths. A circle is drawn through a point and not by a radius.
- No constraints, loci, reflections or rotations, and no points held on a line: a point goes in whole steps.
- Coming from another plane, what has no meaning here is named and asked about first. Points go to the nearest place, those outside the square to its side, and two may come to the same one.
- GeoGebra export is not offered. SVG, PDF, TikZ and PNG show the square.

## In the engine

`crates/pnm-core/src/finite.rs`. A point is two residues, a line a point and a direction, and a circle or conic six numbers mod p. The conic through five points is the solution of five equations for these six, by elimination mod p, and there is none unless it is the only one. With at most 529 points, those of a curve and those two curves share are found by trying each. The meetings of two curves are counted from left to right, and one above the other from the bottom up. Curves that have a whole line in common do not meet.

A line is drawn from the sides it crosses, which are found in whole parts of a step, so one that goes through a corner is cut there once.

The tests go through every prime from 3 to 23: lines, parallels, the number of points on a circle, midpoints, perpendiculars, meetings, conics and the pieces that are drawn.

In a `.pnm.json` document:

```json
"geometry": { "family": "finite", "model": "finite_grid", "finite": { "p": 7 } }
{ "id": 4, "kind": { "type": "circle", "data": { "center": 1, "through": 2 } } }
{ "id": 5, "kind": { "type": "conic_five", "data": { "points": [1, 2, 3, 6, 7] } } }
{ "id": 8, "kind": { "type": "measure", "data": { "quantity": "quadrance", "targets": [1, 2] } } }
```

The other kinds are `point`, `midpoint`, `intersection`, `line`, `parallel`, `perpendicular` and `text`. A file without `p`, with one that is no prime from 3 to 23, with a point off the grid or outside the square, or with any other kind of object is refused.
