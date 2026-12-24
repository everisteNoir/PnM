# Riemannian geometry: black holes, curved and glued surfaces

Every other geometry of PnM is the same in every place. A **Riemannian** plane need not be: how far apart two nearby points are can depend on where they are, and going far enough can lead back to where one started. Choose **Riemann** in the **Geometry** table. A row in the panel at the bottom then chooses the space:

- **Black holes**: the plane as light measures it.
- **Wormhole**: two planes joined by a neck.
- **Torus**, flat or round, **Möbius strip** and **Klein bottle**: a rectangle whose sides are glued.

The wormhole, the torus and the strip can also be seen and built on in 3D.

In all but the flat rectangles, where lengths are those of the plane, a small step of the length `|dx|` on the picture measures `ds = λ |dx|`, with a factor `λ` that changes from place to place but is the same in every direction. So **angles on the picture are true**, and lengths are not.

## Black holes

At a point at the distances `r₁, r₂, …` (on the picture) from holes of masses `m₁, m₂, …`, a small step of the length `|dx|` on the picture measures

```
ds = λ |dx|,   λ = (1 + Σ mᵢ / rᵢ)²
```

This is how long light takes for that step among the black holes of Majumdar and Papapetrou, an exact solution of general relativity: holes that carry so much electric charge that their repulsion balances their gravity, so that any number of them can stand still. What PnM shows is the plane through their centres **as light measures it**, not the whole spacetime. In particular nothing here says how a slower body falls.

- **Lines are rays of light**, and a distance is the shortest time light takes.
- **The curvature is negative everywhere**, strongest near the holes, and fades far away.
- **The photon ring.** Round one hole of mass `m` light circles for ever at `r = m`. A ray that comes closer falls in; one that passes farther out may go round once or more, and leaves again. The ring is drawn round each hole, and follows it when other holes pull it out of shape.
- **A hole is infinitely far away.** No line reaches its centre in a finite time.
- With no mass the plane is Euclidean.

## The curved surfaces

| Surface | On the picture | Slider | Curvature |
|---|---|---|---|
| **Wormhole** (the catenoid) | `λ = 1 + a²/r²`; the bright circle `r = a` is the neck, and what lies inside it is the other plane | the neck `a`, 0 to 3 | negative, strongest at the neck |
| **Round torus** (the torus of space) | a rectangle whose opposite sides are one, the outer rim along its middle | the ratio `ρ` of the two radii, 0.2 to 0.8 | positive outside, negative inside, 0 in all |

- With `a = 0` the plane is flat, so choosing the wormhole keeps the figure and lets the neck grow. Going to another surface keeps the figure too, and all of it is one undo step. The torus has room for its rectangle only: a point outside it is named, and deleted only when asked.
- **Colour** in the panel paints the curvature: blue where it is negative, orange where it is positive.
- On the round torus there are many lines between two points. A segment is the shortest of all of them, and a line that goes round for ever fades out where it is no longer followed. A polygon whose sides go round the torus encloses nothing and is undefined.
- A drawing made on the **saddle** (Enneper's surface, `λ = 1 + s² r²`, with `s` from 0 to 0.5) still opens on it, with its slider. The saddle is no longer offered to others: what is seen on it is much what the hyperbolic plane shows.

## The glued rectangles

| Surface | The same point as `(x, y)` |
|---|---|
| **Torus** | `(x + 12, y)` and `(x, y + 8)` |
| **Möbius strip** | `(x + 12, −y)`; the other two sides are its edge |
| **Klein bottle** | `(x + 12, −y)` and `(x, y + 8)` |

All three are flat, `K = 0` everywhere, and have the tools of the plane that make sense there, parallels and reflections among them. A point stays where it is in the rectangle when one of them is turned into another.

Arcs, sectors, half circles, tangent lines and loci go over the sides like everything else, and constraints count the shortest way round: two points held at a distance may keep it through a side. A distance longer than any two points can be apart is refused. On the Möbius strip and the Klein bottle anticlockwise is what it is where the centre stands, so an arc shows its other part once its centre has been carried over the side that is turned over. Conics are not offered on the three.

The torus has a switch between **Flat** and **Round**: the same rectangle measured in two ways, only a little higher or lower. The flat one has no true picture in space, so its 3D view keeps which point is where but not lengths. The round one has, which is why its curvature cannot be 0 everywhere. The Klein bottle cannot sit in space without crossing itself and is shown flat only.

## The curved surfaces in 3D

The **3D** button shows the surface as glass, with a net of its own lines, the figure, its numbers, angles and texts. What is behind the surface is dimmer. Points can be placed and dragged on it, and every length in this picture is true. The wormhole has no end: it dissolves some way out.

**Twist** opens the wormhole: the catenoid turns into the **helicoid**, a spiral staircase, and at every moment between the two all lengths and angles on the surface are the same. Whoever lives on it cannot notice. A helicoid covers the neck again and again, so three turns of it are shown, each with the figure on it.

## Using it

Choosing **Riemann** keeps the figure of the flat plane, puts a hole in the middle of the view and lets its mass grow. All of that is one undo step. The panel at the bottom has a slider for the **mass**: of the hole that is selected, or of all of them. The **Black hole** tool adds more, up to 8. A hole stands at a free point; drag it and the plane follows.

The **Black hole** tool exists only in the plane of the holes; all others work on every curved surface.

| Tool | What it makes |
|---|---|
| Line, segment, ray | the ray of light through two points, the quickest one where several pass the holes on different sides |
| **Light fan** | rays that leave one point in neighbouring directions, the middle one towards a second point |
| Perpendicular, midpoint, intersection | as in the plane; two lines round a hole can meet more than once |
| Circle, compass | the points light reaches at the same time |
| Polygon, angle, text | sides are rays; angles are true |
| Measures | distance, length (a circle's circumference too), perimeter, area, radius |

- Among black holes there is exactly one line between two points for **each way of passing the holes**, since the curvature is negative. When a point is dragged behind a hole, the quickest way goes over to the other side; the old line fades out as the new one comes.
- The angles of a triangle differ from 180° by **its total curvature**: less where it is negative, more on the outside of the torus.
- A region with a hole or the neck in it has **no area**: its inside is infinitely large. The same goes for a circle that goes round a hole.
- Behind a hole the two parts of a circle run into one another. What light has reached earlier is left out, so the circle has a **corner** there.
- The **grid** consists of rays of light too: they run evenly spaced past the middle of the holes, and are the square grid when there is no mass.

Going back to a flat plane leaves the holes behind and keeps the rest; a fan of light stands in the way and is asked about. Parallels, reflections, rotations, translations, arcs, conics and constraints are not offered, since a plane that is curved differently in every place has no motions. Black holes have no 3D view, and there is no GeoGebra export.

## In the engine

- `crates/pnm-core/src/conformal.rs`: the metric; rays by a fifth-order Dormand–Prince method, with the spreading of their neighbours (the Jacobi field); the quickest way between two points, found by pulling a path tight on either side of each hole and then hitting the end exactly by shooting; feet of perpendiculars, areas and photon rings.
- `crates/pnm-core/src/gconstruct.rs`: constructions, circles as fronts of light, meetings, measures and what is drawn.
- `crates/pnm-core/src/surfaces.rs`: the curved surfaces in space, the twist, what of them is shown, and the place of the plane under the pointer.
- `crates/pnm-core/src/quotient.rs`: the glued rectangles and the maps that take the plane back into them.

The tests check the photon ring, distances that are the same both ways and no longer than any ray of a dense fan, the angle sum against the integral of the curvature (Gauss–Bonnet), and that everything agrees with the Euclidean plane when there is no mass. For the surfaces they check that lengths in space are those of the plane, for every twist, and that the curvature of the round torus adds up to 0.

In a `.pnm.json` document a hole is an object at a free point:

```json
"geometry": { "family": "riemannian", "model": "conformal_plane" }
{ "id": 2, "kind": { "type": "hole", "data": { "center": 1, "mass": 0.6 } } }
{ "id": 5, "kind": { "type": "beam", "data": { "source": 3, "toward": 4 } } }
```

A surface is named in the geometry, and has no holes:

```json
"geometry": { "family": "riemannian", "model": "conformal_plane", "surface": { "kind": "wormhole", "size": 1.5 } }
```

`kind` is `wormhole`, `saddle` or `ring` (the round torus), and `size` is `a`, `s` or `ρ` as above. The flat glued surfaces are families of their own, `torus`, `mobius` and `klein_bottle`. How far the wormhole is twisted belongs to the view and is not saved.

A mass is from 0 to 4. A file with other masses, with more than 8 holes, with a hole that is not at a free point or with two at the same one is refused.
