# Inversive geometry: circles, lines and Möbius maps

**Inversive** is in the Geometry list, in the folder **Without lengths**. It is the plane with one more point, infinity, and with one kind of curve: a line is a circle that goes through infinity. What counts are angles and what touches what; distances and centres do not, for the maps of this geometry change them.

Choosing it keeps the points, lines, circles, polygons and angles that are there. What has no meaning in it, such as a length or a midpoint, is named and asked about first, and undo brings everything back.

## Tools

| Tool | What it makes |
|---|---|
| Point, Line, Segment, Ray, Polygon, Circle | As drawn on the plane. A line goes on through infinity, and a segment or a ray is part of one |
| Circle through 3 points | The one circle or line through them. With infinity among them it is a line |
| Point at infinity | The point ∞. It is marked at the edge of the picture, and can be chosen wherever a tool asks for a point |
| Intersection | Up to two points. Two lines also meet at infinity |
| Angle | Between two curves, or at a point |
| Circle at right angles to three circles or points | Three circles have one circle that crosses each at a right angle. "At right angles to a point" means through it |
| Circles touching three circles or points | The problem of Apollonius: all solutions, up to 8. Lines count as circles |
| Chain of circles between two | A ring of circles that each touch the next, inside a circle and round a point of your choice (Steiner). It closes wherever it starts: move **Start** to see it |
| Circles packed between three | Three circles that touch at the three points, and in every gap the circle that touches its neighbours, down to the chosen depth (Apollonius) |
| Invert a point or figure in a circle | Its mirror image in the circle or line. Twice gives the figure back |
| Möbius map from three pairs of points | The image of a point or a figure under the one Möbius map that takes three points to three others |
| Cross-ratio of four points | A complex number, `λ = a + bi`. Every Möbius map keeps it, and it is real exactly when the four points lie on one circle |
| Flow from one point to another | The two fixed points of the slider below, with the ways things take between them |

## The Flow slider

The slider carries the whole plane along a Möbius map with two fixed points, the poles of the flow. The first one is the point it flows from, the second the point it flows to.

- **Turn**: round the poles, along the circles that separate them. One whole turn at each end of the slider.
- **Stretch**: from one pole to the other, along the circles through both.
- **Spiral**: both at once, along curves that wind out of one pole and into the other.

The figure keeps the place where it was built. Only the picture moves, with its grid, so a drag of the slider is not an undo step, and **0 as drawn** brings it back. Everything can be built, picked and dragged while it is moved. The grid shows where infinity has gone: all its lines meet there.

## The Riemann sphere

The 3D button puts the plane on a ball. Its top is infinity, and light from there throws the figure on the ball onto the plane through its middle, where it is seen as in 2D. Every circle and every line is a circle on the ball.

With **Move**, dragging the ball turns it, and the picture in the plane changes with it: every turn of the ball is a Möbius map. Dragging beside the ball looks at it from another side. Points are placed and dragged on the ball too, and the Flow slider works there.

## What is not there

- No distances, midpoints, perpendiculars, parallels or areas: a Möbius map keeps none of them. The centre of a circle is where it was drawn; the centre of its image is another point.
- No conics, arcs, loci or constraints.
- A chain has 3 to 36 circles, and a packing is filled to a depth of 9 at most. Circles smaller than about a pixel are left out.
- GeoGebra export is not offered. SVG, PDF, TikZ and PNG show the picture as it is moved.

## In the engine

`crates/pnm-core/src/inversive.rs`. A point is a pair of complex numbers `z : w` that counts as `z / w`, so infinity is `1 : 0` and needs no case of its own. A circle or line is

```
a |z|² + 2 Re(b̄ z) + d = 0
```

and two of them have the product `b · b′ − (a d′ + a′ d) / 2`. For two circles of size 1 this is the cosine of the angle they cross at, and ±1 where they touch. A point is such a form of size 0, so *through a point* and *at right angles to a circle* are the same linear condition, and the circles of Apollonius are the roots of one quadratic equation for each choice of sides. A Möbius map is a complex 2 × 2 matrix.

The tests check that inverting twice gives the figure back, that maps keep angles and cross-ratios, that the circles of Apollonius touch all three, that chains close and packings touch, that the flow keeps its poles, and that the ball turns as a ball does.

In a `.pnm.json` document:

```json
"geometry": { "family": "inversive", "model": "inversive_plane", "motion": { "flow": 0.4, "kind": "spiral", "ball": [1, 0, 0, 0] } }
{ "id": 7, "kind": { "type": "infinity" } }
{ "id": 8, "kind": { "type": "steiner_chain", "data": { "circle": 3, "point": 4, "count": 8, "turn": 0 } } }
{ "id": 9, "kind": { "type": "gasket", "data": { "a": 1, "b": 2, "c": 4, "depth": 6 } } }
{ "id": 10, "kind": { "type": "flow", "data": { "from": 5, "to": 6 } } }
```

`motion` is how the picture is moved: the place of the slider from −1 to 1, its kind (`turn`, `spiral` or `stretch`), and the turn of the ball as a quaternion of length 1. It is left out while nothing is moved and the kind is `spiral`. The other kinds are `orthogonal`, `apollonius`, `curve_inversion`, `mobius_image` and `mobius_curve`. A document has one flow; a new one takes the place of the old. A file with two, or with numbers outside these limits, is refused.
