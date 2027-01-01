# The Moulton plane: lines that break at an axis

The points are those of the ordinary plane. Lines that rise, and those that are level or upright, are ordinary lines. A line that falls is steeper on the right of the y-axis than on the left, like light that enters water there.

It is still a plane as Euclid's first postulates want it: two points have one line, and through a point there is one parallel to a line. But the **theorem of Desargues fails**. Of two triangles that are in perspective from a point, the three meetings of their sides need not lie on one line. So no numbers can stand behind these lines the way they stand behind the ordinary ones.

## Setting: Bend

`{"moulton": {"bend": 2}}`, from 1 to 3: how many times as steep a falling line is on the right of the axis. At 1 every line is straight. 2 is the usual plane of F. R. Moulton, 1902.

## Tools

Points, lines, segments, rays, parallels, polygons, intersections, and points on all of these. There are no lengths, angles or circles.

## What the app can ask

`ask_plane("preview", [kind, x0, y0, x1, y1])`: the curve before it is built, `kind` 0 segment, 1 line, 2 ray.

## Example

**Desargues fails.** Two triangles in perspective from O. Two of the three meetings lie on the orange line and the third does not. Slide Bend to 1, and all three do.

## In the engine

`crates/pnm-core/src/planes/moulton.rs`.
