# The affine plane: Euclid without ruler and angles

Take away from the Euclidean plane what is measured with a ruler or a protractor, and keep what parallels can say. What is left is the **affine plane**. Whoever looks at a figure at a slant, or at its shadow in the sun, still sees everything that is true in it: lines, parallels, middles, ratios on a line, and ratios of areas.

A circle and an ellipse are the same there. There is one ellipse, one parabola and one hyperbola, and all triangles are alike.

## The two arrows

The coordinates go by two arrows from the origin. Drag one and the whole figure follows, as if it were seen at a slant: points, curves and the grid. Nothing that is said about the figure changes. Arrows that are nearly parallel are refused.

`{"affine": {"u": {"x": 1, "y": 0}, "v": {"x": 0, "y": 1}}}` is the usual frame.

## Tools

Those of the Euclidean plane, less distance, length, angle, area, circle and perpendicular. And four of its own:

| Tool | Picked | What it makes |
|---|---|---|
| Ratio on a line | three points of one line | `AC : CB`; it is undefined when they leave the line |
| Compare | two parallel segments, or two polygons | How many times as long, or as large, the one is |
| Affine map | a point, three points, and where these three go | Where the point goes |
| Ellipse of Steiner | three points | The ellipse that touches the sides of the triangle in their middles |

## What is not there

- The axes are not in exports. The grid is, along the arrows, where an export shows one.
- There is no 3D view.
- The coordinates in the panel are those of the usual frame.

## In the engine

`crates/pnm-core/src/planes/affine.rs`. The figure is computed by Euclid's own code (`Plane::flat`), and what has no affine meaning is refused. `ask_plane`: `grid`, `numbers` (a place in the frame) and `place` (the other way).
