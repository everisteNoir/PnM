# Symmetry: the kaleidoscope

The **Symmetry** switch stands beside the curvature slider in the panel at the bottom, on the Euclidean plane, the hyperbolic plane and the sphere. Turned on, it puts the figure between three mirrors and draws all its images. The figure itself is not changed, and every tool works as before: whatever is built is repeated at once. Turned off, the copies draw back into the figure and the slider returns.

## Two numbers

The mirrors are the sides of a triangle with the angles `π/2`, `π/p` and `π/q`. Its images cover the plane, and `2p` of them round one corner make a polygon with `p` sides, of which `q` meet at each corner. This pattern is written `{p, q}`. The two sliders choose `p` and `q`, each from 3 to 12.

The angles of the triangle decide which plane it fits in:

| `1/p + 1/q` | Plane | Copies |
|---|---|---|
| more than ½ | sphere | `{3, 3}`: 24; `{3, 4}` and `{4, 3}`: 48; `{3, 5}` and `{5, 3}`: 120 |
| exactly ½ | Euclidean: `{4, 4}`, `{3, 6}`, `{6, 3}` | without end |
| less than ½ | hyperbolic, all others | without end |

When the numbers need another plane, K slides there first with the figure on it. All of that is one undo step. If something on the canvas cannot cross, it is named, as when K is changed by hand.

## What can be done with it

- **Drag any copy.** The pointer is taken back through the mirrors to the point it belongs to, and all the images move. A copy that is a mirror image moves the figure the other way round, as a mirror does.
- **Turns only.** Two reflections one after the other are a turn. With this switch every second copy is left out, and none is a mirror image.
- **Tiles.** Triangles that are mirror images are tinted, and the mirrors are drawn. The first tile, where the figure belongs, is in the accent colour. The figure may be larger than its tile; then the copies overlap.
- Names, measurements, angles and texts are written at the figure only. Every copy has the same ones: a copy is the image under a motion of the plane, which keeps all distances and angles.
- **In 3D** the copies cover the ball, and in hyperbolic geometry the hemisphere, the hyperboloid or the pseudosphere. They can be dragged there too. In hyperbolic space they lie in the plane through its middle, and only the figure itself can be dragged. The switch and the sliders are in the 2D view.

## What is drawn

In the flat and the hyperbolic plane there is no end of copies. On the screen those smaller than a few pixels are left out, and they fade before that, so no edge is seen. At most 3000 are drawn at a time. Where the browser has no WebGL 2, the largest 150 are drawn, without tints.

**Exports** (SVG, PDF, TikZ, PNG) have the copies in the frame of the picture, at most 1500. In the hyperbolic plane some are always missing, and the status line then says "without the smallest copies". GeoGebra files get the figure alone, and the report says so.

The elliptic plane, the glued surfaces and the other geometries of the table have no such switch.

## In the engine

`crates/pnm-core/src/symmetry.rs`. A point `p` of the document is lifted to

```
X = (2p, 1 − K |p|²),   N = 1 + K |p|²
```

On `X` every reflection, and so every element of the group, is one 3×3 matrix, for all three planes alike; `p = X.xy / (X.z + N)` leads back. The elements are found by walking from tile to tile, and each tile is met once. A place is brought into the first tile by reflecting it in the mirrors it is behind.

The tests check that `{3, 3}`, `{3, 4}` and `{3, 5}` have 24, 48 and 120 elements, that copies keep distances, that a place on a copy leads back to the figure, and that exports and the 3D view show the copies.

In a `.pnm.json` document it is a part of the geometry:

```json
"geometry": { "family": "hyperbolic", "model": "poincare_disk", "symmetry": { "p": 7, "q": 3, "turns": true } }
```

`turns` leaves the mirror images out and `plain` the tiles; both are left out when false. A file with numbers outside 3 to 12, or whose curvature is not the one they need, is refused.
