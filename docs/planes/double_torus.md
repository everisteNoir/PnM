# Two-holed torus

An octagon whose opposite sides are glued: what leaves over one side comes back over the side opposite. All eight corners
are one point, and the surface that comes out has two holes.

A torus can be flat everywhere. A surface with two holes cannot: by the theorem of Gauss and Bonnet it has the curvature
−4π in all. That curvature can lie anywhere, and here there is a slider for it:

- `flat` 0 (**curved**): it is spread evenly. The surface is a piece of the hyperbolic plane, the angles of the octagon are
  45° and its corner is a point like any other. The shortest closed way is 2·arcosh(1 + √2) ≈ 3.057 long.
- `flat` 1 (**flat**): all of it sits in the corner. The octagon is the regular one of Euclid, and round its corner there
  are 6π instead of 2π. The shortest way between two points may go through that corner, and then it is two straight pieces.
- In between, a part of it sits in the corner. The area is 4π whatever `flat` is.

Lengths, areas and radii are in the unit in which the area is 4π; the octagon is drawn larger than that.

## Setting

| Name | From | To | Usual | Marks |
| --- | --- | --- | --- | --- |
| `flat` | 0 | 1 | 0 | 0 curved, 1 flat |

`{"double_torus": {"flat": 0}}`. When it changes, every point keeps its direction from the middle and its share of the way
to the side, so that the sides stay glued.

## Tools

All of them are the objects of the flat plane; there is nothing that only this geometry has.

| Tool | Object | Here |
| --- | --- | --- |
| Point | `point` | A place outside the octagon is taken over the sides until it is inside. |
| Segment | `segment` | The shortest way, which may leave over a side or go through the corner. |
| Line, ray | `line`, `ray` | The segment carried straight on, 12 units and to the next side. One that closes up is drawn once. Where the corner is sharp a line ends at it. |
| Perpendicular | `perpendicular` | Through the point, at a right angle to the nearest part of the line. |
| Perpendicular bisector, angle bisector | `perpendicular_bisector`, `angle_bisector` | |
| Circle | `circle`, `circle_radius`, `circle_compass` | Everything that is reached by going that far straight on in every direction; it may run over itself. Behind a sharp corner it goes on round the corner. The radius is at most 5. |
| Midpoint, centre, intersection, point on a curve | | Two curves may meet many times; the first 64 are counted, from the start of the first one outwards. |
| Polygon | `polygon` | It is filled and has an area when its sides close up round a piece without a hole or a sharp corner; otherwise only its sides are drawn. |
| Angle | `angle` | At a sharp corner it can be larger than a full turn. |
| Distance, length, perimeter, area, radius | `measure` | |

Conics, parallels and constraints are not here.

## What the app can ask

| `ask` | Numbers | Answer |
| --- | --- | --- |
| `sides` | none | The eight sides as runs. Side `k` and side `k + 4` are glued and run the same way. |
| `grid` | `x0, y0, x1, y1, step` | The ways from the middle to the corners and the sides, and rings about the middle `step` apart. Each run is begun by NaN and then 1 for a ring, which fades where there are too many, or 0. The four places of the view are not needed. |
| `copies` | `x, y` | Every place that is the same point: one inside, two on a side, eight at the corner. |
| `preview` | `kind, ax, ay, bx, by` | The curve from `a` to `b` before it is built; `kind` is 0 segment, 1 line, 2 ray, 3 circle about `a` through `b`. |

## In space

The octagon lies on the ground (`lies`: 3 units of the plane to one of space) and folds down from its middle into the real
surface with two holes, smooth and closed exactly. Its long axis is upright: half a turn about it is half a turn of the
octagon about its middle. The middle is the top, and the other five points that stay where they are, the corner and the
middles of the four pairs of sides, are where the axis goes through the surface. What is seen from above on the flat octagon
is seen from outside on the surface. On the whole sphere under it the octagon is laid with all angles kept; the surface
itself stretches some parts much more than others.

## Examples

**A way through the wall.** Points A (3.4, 0.4) and B (−3.3, 0.6), segment AB, distance AB. The segment leaves over the
right side and comes back over the left one.

**The sharp corner.** `flat` 1, points A (4.5, 1.8) and B (−4.5, −1.8), segment AB: it goes through the corner. At
`flat` 0 the same figure has a straight way there.

## Not done yet

- The tests are written and compile, but have not been run.
