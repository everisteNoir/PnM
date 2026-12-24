# Normed planes and Hilbert geometry

Beside the nine Cayley–Klein planes, the **Geometry** table lists, under *More*, two more kinds of geometry whose lines are the straight lines of the picture and whose distances are their own:

- **normed planes**, where the distance from `a` to `b` is `‖b − a‖` for a norm other than the Euclidean one;
- **Hilbert geometry**, the inside of a convex domain measured by cross-ratios, and its one-way cousin, **Funk geometry**.

With the grid on, both show the **shape of their distance**: circles at equal steps about the point that is selected, or about the middle when none is. They spread out from it, follow it while it is dragged, and leave when another point is chosen. Every other circle is a fainter one half a step on, which comes and goes as you zoom.

Neither has curvature in the sense of the K slider, and neither has angles. Their circles, distances and perpendiculars are what change.

## Normed planes

A norm is fixed by its **unit circle**, the points at distance 1 from the origin. Any convex shape that is symmetric about its centre will do. Every circle of the plane is a copy of that shape, scaled by its radius and moved to its centre.

| Entry | Unit circle | Notes |
|---|---|---|
| **ℓp**, p = 1 | diamond | the taxicab (Manhattan) distance `|Δx| + |Δy|` |
| **ℓp**, p = 2 | round circle | the Euclidean distance |
| **ℓp**, p = ∞ | square | the Chebyshev distance `max(|Δx|, |Δy|)` |
| **ℓp**, other p | rounded square | `(|Δx|^p + |Δy|^p)^(1/p)` |
| **Hexagonal** | regular hexagon | the distance of a hexagonal grid; a Radon plane, where perpendicularity goes both ways |
| **Drawn** | the selected polygon | mirrored through its centre, made convex, and scaled to the area of the round unit circle |

In an ℓp plane the bottom panel has a **p** slider. Its marks are **1 taxicab**, **2 Euclid** and **∞ Chebyshev**. The slider is linear in 1/p, so ∞ sits at its right end. Circles change shape as it moves. As with the K and Time sliders, the lengths drawn keep their measures where the new norm allows it, and the points move as little as they must. One drag is one undo step.

To draw your own unit circle, draw a polygon in the flat plane, select it by one of its sides, and choose **Drawn**. A triangle becomes a hexagon, since a unit circle must be symmetric. The result has at most 16 corners.

Between two unit circles that are not both of the ℓp kind, the plane goes through shapes that are a mean of the two (Minkowski's sum of the convex shapes, each scaled by its share), so every one on the way is a norm too. The lengths drawn are kept on the way as well.

### What works

Points, lines, segments, rays, midpoints, intersections, parallels, circles (centre and point, or compass), centres, polygons, translations, dilations, the perpendicular bisector and text all work. So do the measures of distance, length (a circle's circumference too), perimeter, radius, slope and area.

- **Midpoints, translations and dilations** are the usual ones: in a normed plane they keep every distance or scale it.
- **Perpendicular** means *Birkhoff perpendicular*. The foot of the perpendicular from a point to a line is the point of the line nearest to it. The direction is the point of the unit circle where the circle touches a line parallel to the given one. Where the unit circle has a straight edge parallel to the line, the middle of that edge is used.
- **The perpendicular bisector** of two points is the set of points equally far from both. It is in general not straight. Where the unit circle has edges it can even be a whole region, and then the curve drawn runs through the middle of it.
- **Area** is the area of the coordinates. A norm has no area of its own to measure by.
- **Intersections**: two lines meet once, and a line and a circle, or two circles, at most twice.

Angles, rotations other than a half turn, reflections in a line, arcs, conics and constraints have no meaning here, and their tools are not offered. A file that holds them is refused with a message. GeoGebra export is not offered.

## Hilbert and Funk geometry

Choose **Hilbert** under *More*. Only the inside of the **domain** is the geometry, and its edge is infinitely far away. The domains are a triangle, a square, a hexagon, or a convex polygon of the document (*Selected polygon*).

For two points `a` and `b` inside, let the line through them leave the domain at `a⁻` beyond `a` and at `b⁺` beyond `b`. Then

```
Hilbert   d(a, b) = ½ ln( |a b⁺| · |b a⁻| / (|a a⁻| · |b b⁺|) )
Funk      F(a, b) = ln( |a b⁺| / |b b⁺| )
```

Hilbert's distance is the mean of the two Funk distances `F(a, b)` and `F(b, a)`. The **Hilbert · Funk** switch chooses between them. Funk's distance is not symmetric, so a Funk circle is not centred on its centre.

- In a **disk** the Hilbert distance is that of the **Klein model** of the hyperbolic plane with curvature −1, and the engine's tests check it against the hyperbolic plane. That plane is chosen in the table, so the disk is not among the domains offered. A drawing made in it still opens in it.
- In a **triangle** the geometry is a normed plane in disguise: its circles are hexagons.
- In a **polygon** its circles are polygons, with corners on the lines through the centre and the corners of the domain. It is flat in places.

The **grid** of a domain is made of the horizontal and vertical chords that follow one another at equal distances: the least distance between two that are neighbours is always the same, so they crowd towards the edge without end. The step is chosen for the part in view, so there are always more of them when you come nearer; a domain can be looked at up to 16 times larger than it is when it fills the window.

Another domain, or the other distance, is reached smoothly: the domains on the way are means of the two, convex like both, and the distances between Hilbert's and Funk's are weighted means. This is a matter of the picture alone. The document holds the new shape from the start, and the whole change is one undo step.

Lines are the chords of the domain. A segment or ray must stay inside it. Points, lines, segments, rays, midpoints (the point halfway along the chord, by distance), intersections, circles, compass circles, centres, polygons and the measures of distance, length, perimeter and radius all work. A point outside the domain is drawn hollow and has no distance, and the status line says so.

## In the engine

- `crates/pnm-core/src/norm.rs`: the norms, their unit circles, Birkhoff normals and bisectors, and the shapes between two of them.
- `crates/pnm-core/src/hilbert.rs`: domains, their distances and their grid.
- `crates/pnm-core/src/nconstruct.rs`: constructions and measures in both, and the circles at equal steps.

In a `.pnm.json` document the geometry is stored as follows:

```json
"geometry": { "family": "normed", "model": "normed_plane", "gauge": { "kind": "lp", "q": 0.5 } }
"geometry": { "family": "hilbert", "model": "hilbert_domain", "domain": { "kind": "hexagon", "funk": true } }
```

`q = 1/p` runs from 1 (taxicab) to 0 (Chebyshev, left out of the file). A drawn norm or domain lists its `corners`.
