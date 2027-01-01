# Event horizon

One direction of space through the middle of a black hole, and time. An event is a place `x` and a time `T`; its distance from the middle is `r = |x|`, and the metric on either side is

`ds² = −dT² + (dr + β·dT)²`, with `β = √(2M/r)`

Space flows into the hole with the speed `β`, and light goes through it with the speed 1: `dr/dT = −β ± 1`. Near the hole its cones lean inwards. At `r = 2M` the flow is as fast as light, and light that is sent outwards stays where it is. This is the horizon, drawn as a dashed line. Farther in, everything goes to the middle. `T` is the time on the clocks of all who fall from rest far away (the chart of Painlevé and Gullstrand).

With `M = 0` this is exactly Minkowski's plane. An interval is written `σ` when it is a length, `τ` when it is a time, and is 0 along light.

## Tools

| Tool | What it makes |
|---|---|
| Point | An event. With a hole none is nearer to the middle than 0.01: one that is dragged there stays there |
| Falling body | The way of one who falls from rest far away, through an event. Without a hole it stands still |
| Hovering clock | What stays at the distance of an event. It needs a rocket for that, and there is none for an event on the horizon or inside |
| Light cone | The two ways of light through an event |
| Line, Segment, Ray | The way of something that falls freely, through two events; or, when no clock can go from one to the other, the shortest way between them. Nothing joins the two sides of a hole |
| Signals | From one clock to another: five signals, one in each unit of the first clock's time. Once one has arrived, those after it that fall into the hole are drawn up to where they end. Pull a signal where it is sent and all leave more often, or less |
| Midpoint, Intersection, Point on | The middle of a segment by its length, the meetings of two curves, a point on one |
| Distance, Length | `σ` or `τ`, along the free way |

The tool for signals also writes their **redshift** `1 + z`. It is measured on the first of them.

In the order of picking, as objects of the engine:

| Object | Kind | Picked |
|---|---|---|
| Falling body, Hovering clock | `built`, `{"what": "faller", "of": [1], "numbers": []}` and `hovering` | an event |
| Signals | `built`, `{"what": "signals", "of": [3, 4], "numbers": [1, 5]}` | the curve that sends, the one that receives. The numbers are the time between two signals and how many there are, 40 at most |
| Light | `null_line`, `index` 0 to the right and 1 to the left | an event |
| Redshift | `measure`, `redshift` | signals |

## Falling and hovering

From the horizon to the middle it takes `4M/3` of one's own time, and from the distance `r` it takes `(2/3)·r·√(r/2M)`. This is said when the body is made.

Between two who hover at `r₁` and `r₂` light is stretched by `1 + z = √((1 − 2M/r₂)/(1 − 2M/r₁))`. What one who falls sends when he is at `r₁` is stretched by `√(1 − 2M/r₂)/(1 − √(2M/r₁))`, which has no end as he comes to the horizon.

## The two views

`{"horizon": {"mass": 1, "penrose": 0}}`: `mass` is from 0 to 2, and `penrose` is 0 for the chart above and 1 for the diagram of Penrose. The numbers between are for the way from one to the other.

In the diagram light goes at 45° everywhere, and all of space and time is in sight. With

`V = e^(T/4M)·e^(y²/2 − y)·(1 + y)`, `U = −e^(−T/4M)·e^(y²/2 + y)·(y − 1)`, `y = √(r/2M)`

`V` stays the same along light inwards and `U` along light outwards. Each is squeezed into an angle, `p = atan(2.078·asinh(V/2))` and `q` from `U` in the same way, and an event is drawn at `p − q` across and `p + q` up. The number 2.078 makes the upper border, the middle of the hole, nearly level. The left side is the mirror image of the right one, and the two touch only in the one corner at the top.

On the way from one view to the other everything goes sideways first, and then up or down. So two events are never drawn at one place. Every event keeps its time and its distance, when the view changes and when the mass does.

For masses below 0.1 the diagram turns into that of Minkowski's plane. The slider only passes through them.

## In space

The chart stands upright through the axis, and round it is the horizon, a tube with the radius `2M`. Every event that has both of its lines of light gets a light cone, and five more stand round the hole at the same distance. A cone is as high as light stays nearly straight, 0.9 at most, and its middle is carried inwards by `β` in each unit of time.

## What is left out

- The white hole and the other universe of the full solution: a star that collapses makes neither.
- Angles, circles, areas, polygons, and export to GeoGebra.
- More than one direction of space. The cones in 3D are the only thing that shows a second one.
- Two events that are beside each other may have no line that joins them, or more than one; then one of them is drawn.
