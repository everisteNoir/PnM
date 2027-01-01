# Expanding universe

One direction of space, and time. An event is a place `x` and a time `t`, and the metric is

`ds² = −dt² + a(t)²·dx²`

A galaxy stays at its `x`. It is at rest, and yet two galaxies that are `x` apart in the picture are `a(t)·x` apart at the time `t`: what grows is space itself. The curve of `a` is shaped by hand. Time goes up, and light goes one unit of length in one unit of time, which in the picture is `dx/dt = ±1/a`.

It is written as in [Minkowski's plane](../CAYLEY_KLEIN.md): an interval is `σ` when it is a length, `τ` when it is a time, and 0 along light. Where `a` stays the same the universe is a part of that plane.

## Tools

| Tool | What it makes |
|---|---|
| Point | An event. None is earlier than the time 0.01: one that is dragged below, or comes from below in another plane, stays there |
| Galaxy | The way of a galaxy at rest, through an event |
| Light cone | The two ways of light through an event |
| Line, Segment, Ray | The way of something that falls freely, through two events; or, when no clock can go from one to the other, the shortest way between them. It is not always there: see below |
| Signals | From one clock to another: five signals, one in each unit of the first clock's time. Both clocks are curves, galaxies or others. Pull a signal where it is sent and all leave more often, or less |
| Particle horizon | Of an event: the light that arrives there, back to the beginning, the two farthest galaxies that it comes from, and how far away they are at the time of the event |
| Event horizon | Of an event: the last light that still comes to its galaxy, though only at the end of time, and how far away it is at the time of the event. It is there only when growth speeds up |
| Midpoint, Intersection, Point on | The middle of a segment by its length, the meetings of two curves, a point on one |
| Distance, Length | `σ` or `τ`, along the free way |

The tool for signals also writes their **redshift** `1 + z`, and the one for a horizon its size.

In the order of picking, as objects of the engine:

| Object | Kind | Picked |
|---|---|---|
| Galaxy | `built`, `{"what": "galaxy", "of": [1], "numbers": []}` | an event |
| Particle horizon, Cosmic event horizon | `built`, `particle_horizon` and `event_horizon` | an event |
| Signals | `built`, `{"what": "signals", "of": [3, 4], "numbers": [1, 5]}` | the curve that sends, the one that receives. The numbers are the time between two signals and how many there are, 40 at most |
| Light | `null_line`, `index` 0 to the right and 1 to the left | an event |
| Redshift | `measure`, `redshift` | signals |
| Size of a horizon | `measure`, `radius` | a horizon |

`pull_built(id, [fromX, fromY, toX, toY], reach)` pulls signals: the one that was sent within `reach` of `from` is then sent at `to`, and the others follow.

## The curve of `a`

`{"universe": {"nodes": [{"x": 0.5, "y": 0.63}, …]}}`: 2 to 16 nodes, `x` a time from 0.1 to 10 and `y` the size then, from 0.05 to 6.5. Later nodes are never lower. Between two nodes the logarithm of `a` is a cubic of the logarithm of `t`, with no dips. Before the first node and after the last one `a` goes on as a power of the time.

In the panel the curve is drawn with its nodes. Drag one and the whole figure follows; pull the dot between two nodes and there is another one; drag a node onto its neighbour and it is gone. By hand there are from 2 to 6.

Three curves to begin with:

| Name | `a` | What it is |
|---|---|---|
| Matter | `t^(2/3)` | Matter alone holds back the growth |
| Radiation | `t^(1/2)` | Light alone holds it back more |
| Faster | as with matter up to `t = 4`, then `t²` | Growth that speeds up, as that of our own universe does. Only here is there an event horizon |

## Redshift and horizons

Light that leaves at `t₁` and arrives at `t₂` has been stretched by `1 + z = a(t₂)/a(t₁)`. It is measured on the first of the signals. Two signals sent a short time apart arrive that many times as far apart. When a clock moves against the galaxies, its speed counts too.

The particle horizon is `a(t)·∫₀ᵗ dt'/a(t')` away: `3t` with matter and `2t` with radiation. It is not `t`, because the way behind the light has grown as well. The event horizon is `a(t)·∫ₜ^∞ dt'/a(t')` away, and there is none when that has no end.

## Lines that are not there

On a sphere any two points have a shortest way, and here they need not. Two events of the same time can be so far apart that every free path that leaves one of them, however fast, turns back before it has come to the other. A segment or line between them is then undefined, and so is their distance, until one of them is dragged nearer.

## In 3D

The universe is rolled up into a body of revolution. The height is the time, and round it is as large as space is then. That is a picture of the sizes only: along the height a time is not a length. At `rise` 0 it is the flat picture.

## What is not there

- Only one direction of space. No angles, circles, polygons or areas.
- No universe that shrinks again, and none that is closed: what is rolled up in 3D has no end in the plane.
- Growth that is exponential from the beginning is a part of de Sitter's plane, which the table of the nine planes has.
- GeoGebra export is not offered.

## What the app can ask

`ask_plane(what, with)`.

| What | With | Answer |
|---|---|---|
| `grid` | `x0, y0, x1, y1, step` | Galaxies and moments in that window, as lines. Each begins with NaN and then 1 for one that fades in, else 0 |
| `sides` | | The part that is shown first: −7 to 7, from the time 0 to 8 |
| `preview` | `kind, x0, y0, x1, y1` | The segment (`kind` 0), line (1) or ray (2) through two events that are not in the figure yet |
| `horizons` | `x, y` | How far away the particle horizon and the event horizon of an event are, NaN for one that is not there |
| `outline` | `until, count` | `count`, then so many places `t, a` of the curve, then the places to take hold of as `t, a, kind`: 0 for a node, 1 for one between two |
| `dragged` | `handle, t, a`, and the nodes before the drag | Where the handle is then, and the nodes |
| `toward` | `which, part`, and the nodes before the change | The nodes on the way to the preset `which`, 0 to 2; at `part` 1 they are its own |
| `name` | | Which preset it is, or nothing |

## In the engine

`crates/pnm-core/src/planes/universe.rs`, and `planes/lorentz.rs` for what every spacetime of one direction of space has in common: free paths, light, meetings and signals.

Free paths are followed with a method of the fifth order whose steps are as long as the error allows, and the two numbers that such a path keeps are put right after each step. The path between two events is found between two directions: the more a path that leaves the first event leans to one side, the later it crosses the light that runs through the second, so there is one direction that crosses it in the right place.

The tests: redshift against the ratio of `a`, also in a universe shaped by hand; `3t` and `2t`; an event horizon only where growth speeds up; intervals with `a = 1` against Minkowski's plane.
