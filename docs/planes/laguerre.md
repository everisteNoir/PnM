# The Laguerre plane: circles and lines with a direction

A circle is a centre and a radius r with a sign: above 0 it goes round anticlockwise, below 0 clockwise. A point is a circle of radius 0. A line goes in a direction too. A circle and a line **touch** when they go the same way where they meet; two circles touch when their centres are |r₁ − r₂| apart.

So every radius can grow by the same number, with each line going as far to its right, and **whatever touches goes on touching**. This is the geometry of direction that Edmond Laguerre described in 1880.

- Three lines have exactly one circle that touches them, unless two of them go in the same direction. Without directions there are four round a triangle.
- Two circles have at most two common tangents: one goes from the first to the second, one back. There is one when the circles touch, and none when they are closer than that.

## Setting: Grow

`{"laguerre": {"grow": 0}}`, from −3 to 3: what is added to every radius. A point then shows the circle it has grown to, with the dot in its middle. Points, and the intersections of curves, are those at 0; grown, an intersection is a circle that touches both curves.

## Tools

Points, lines, parallels, circles by centre and point, centres, intersections, and points on all of these. A line goes from its first point to its second, and a circle anticlockwise. And:

- **Turn the direction round**, of a circle or a line. What has its direction from what it touches cannot be turned.
- **Circle touching three lines**.
- **Common tangents** of two circles or points.

There are no segments or measurements, and no circle that touches three others. On leaving for another geometry the directions are dropped.

## In 3D

A circle is a point over its middle, as high as its radius, at the top of a cone at 45° whose foot is the circle. Those that go clockwise are below the ground. A line is a plane at 45° through it, and what touches the line lies in that plane. Grow lifts all of it.

## What the app can ask

`ask_plane("preview", [kind, x0, y0, x1, y1])`: the curve before it is built, `kind` 1 line, 3 circle about the first place.

## In the engine

`crates/pnm-core/src/planes/laguerre.rs`. The example is **What touches goes on touching**, two wheels with their belt. The figure is solved once, at Grow 0. Objects of its own are `built` with `what`: `turned_line` (two points), `turned_circle` (centre, point), `touching_circle` (three lines), `common_tangent` (two circles or points, and 0 or 1).
