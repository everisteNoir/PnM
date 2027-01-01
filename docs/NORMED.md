# Normed planes and Hilbert geometry

Beside the nine Cayley–Klein planes, the **Geometry** list has, in the folder **Finsler**, two more kinds of geometry whose lines are the straight lines of the picture and whose distances are their own:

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
| **Shaped norm** | regular hexagon, or the polygon you make of it | the distance of a hexagonal grid; a Radon plane, where perpendicularity goes both ways |

In an ℓp plane the bottom panel has a **p** slider. Its marks are **1 taxicab**, **2 Euclid** and **∞ Chebyshev**. The slider is linear in 1/p, so ∞ sits at its right end. Circles change shape as it moves. As with the K and Time sliders, the lengths drawn keep their measures where the new norm allows it, and the points move as little as they must. One drag is one undo step.

**Shape it on the canvas.** With the Select tool in hand one circle is marked, about the selected point or the origin, of a size that is easy to reach round at any zoom. Its corners are faint dots that light up as the pointer comes near:

- Drag a corner, and the one across from it follows, since a unit circle must be symmetric.
- Pull out the middle of a side to make a corner there (and one across), up to 16.
- Push a corner onto the line between its neighbours, and it is gone (down to four).
- On an ℓp circle there is one dot, on the diagonal: dragged in or out it changes p.

The shape stays convex. A corner that can go no further stops there and slides along the limit. Points keep their places while the circles, the distances and the grid change; one drag is one undo step, and a point, name or text that lies on a dot is taken before it. **Regular hexagon** in the panel goes back. (The p slider moves the points instead, to keep the lengths drawn.)

### Wind

Drag the **middle** of the marked circle off, and there is a wind that way. Distance is then the time of a journey at speed one through air that moves along evenly (Zermelo's problem): `t` is the least time with

```
‖(b − a) − t·w‖ = t
```

for the wind `w`. In a unit of time one gets anywhere in the unit ball carried off by `w`, so circles are still copies of one shape, but they are no longer centred on their centres, and from `a` to `b` and back again take different times. Over the round unit circle this is the metric of Randers.

- The arrow is the wind. It is never stronger than 0.9 of the speed, so one gets on against it too. A unit circle that is made too small for its wind takes the wind down with it.
- Lines stay straight, and midpoints, translations and dilations are the usual ones.
- A **distance** counts from the first point to the second, a segment from its start to its end, and a circle from its centre outwards. Its dimension line has one arrow, and stands on the right of the way, so there and back can be seen side by side. (Funk's distance is drawn so too.)
- The **perpendicular** is the quickest way from the point to the line, another direction from each side of it. The **bisector** holds the places reached at the same time from both points.
- The p slider and **Regular hexagon** leave the wind; **Still air** in the panel lets it die down. While a point lies in the middle of the marked circle, the mark hangs below it.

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

Choose **Hilbert** in the folder **Finsler**. Only the inside of the **domain** is the geometry, and its edge is infinitely far away. The domains to choose from are a triangle, a square and a hexagon.

**Shape it on the canvas** as a unit circle: drag a corner, pull out the middle of a side to make another (up to 16), push a corner onto the line between its neighbours to be rid of it (down to three). The domain stays convex, keeps some room inside, and reaches at most 4 units from the origin; **Fit** shows all of it. Choosing a domain from the row goes back to that one.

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

- `crates/pnm-core/src/norm.rs`: the norms, still or in a wind, their unit circles, Birkhoff normals and bisectors, and the shapes between two of them.
- `crates/pnm-core/src/hilbert.rs`: domains, their distances and their grid.
- `crates/pnm-core/src/nconstruct.rs`: constructions and measures in both, and the circles at equal steps.
- `crates/pnm-core/src/shape.rs`: where a unit circle or a domain can be taken hold of, and what a drag makes of it: every condition on a corner is linear in its place, so the nearest allowed place is found exactly.

In a `.pnm.json` document the geometry is stored as follows:

```json
"geometry": { "family": "normed", "model": "normed_plane", "gauge": { "kind": "lp", "q": 0.5 } }
"geometry": { "family": "hilbert", "model": "hilbert_domain", "domain": { "kind": "hexagon", "funk": true } }
```

`q = 1/p` runs from 1 (taxicab) to 0 (Chebyshev, left out of the file). A `gauge` in a wind has `"wind": { "x": 0.5, "y": 0 }` as well. A norm or domain shaped by hand is a `"polygon"` and lists its `corners`; files with a *Drawn* unit circle or a *Selected polygon*, which earlier versions had, open as such.
