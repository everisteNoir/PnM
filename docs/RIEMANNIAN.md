# Riemannian geometry: the plane round black holes

Every other geometry of PnM is the same in every place. A **Riemannian** plane is not: how far apart two nearby points are depends on where they are. Choose **Riemann** in the **Geometry** table. The surface offered so far is the space round **black holes**.

## The model

At a point at the distances `r₁, r₂, …` (on the picture) from holes of masses `m₁, m₂, …`, a small step of the length `|dx|` on the picture measures

```
ds = λ |dx|,   λ = (1 + Σ mᵢ / rᵢ)²
```

This is how long light takes for that step among the black holes of Majumdar and Papapetrou, an exact solution of general relativity: holes that carry so much electric charge that their repulsion balances their gravity, so that any number of them can stand still. What PnM shows is the plane through their centres **as light measures it**, not the whole spacetime. In particular nothing here says how a slower body falls.

- **Angles are true.** The step is stretched equally in all directions, so an angle on the picture is the angle of the plane.
- **Lines are rays of light**, and a distance is the shortest time light takes.
- **The curvature is negative everywhere**, strongest near the holes, and fades far away.
- **The photon ring.** Round one hole of mass `m` light circles for ever at `r = m`. A ray that comes closer falls in; one that passes farther out may go round once or more, and leaves again. The ring is drawn round each hole, and follows it when other holes pull it out of shape.
- **A hole is infinitely far away.** No line reaches its centre in a finite time.
- With no mass the plane is Euclidean.

## Using it

Choosing **Riemann** keeps the figure of the flat plane, puts a hole in the middle of the view and lets its mass grow. All of that is one undo step. The panel at the bottom has a slider for the **mass**: of the hole that is selected, or of all of them. The **Black hole** tool adds more, up to 8. A hole stands at a free point; drag it and the plane follows.

| Tool | What it makes |
|---|---|
| Line, segment, ray | the ray of light through two points, the quickest one where several pass the holes on different sides |
| **Light fan** | rays that leave one point in neighbouring directions, the middle one towards a second point |
| Perpendicular, midpoint, intersection | as in the plane; two lines round a hole can meet more than once |
| Circle, compass | the points light reaches at the same time |
| Polygon, angle, text | sides are rays; angles are true |
| Measures | distance, length (a circle's circumference too), perimeter, area, radius |

- For **each way of passing the holes** there is exactly one line between two points, since the curvature is negative. When a point is dragged behind a hole, the quickest way goes over to the other side; the old line fades out as the new one comes.
- The angles of a triangle add up to **less than 180°**, by its total curvature.
- A region with a hole in it has **no area**: its inside is infinitely large. The same goes for a circle that goes round a hole.
- Behind a hole the two parts of a circle run into one another. What light has reached earlier is left out, so the circle has a **corner** there.
- The **grid** consists of rays of light too: they run evenly spaced past the middle of the holes, and are the square grid when there is no mass.

Going back to a flat plane leaves the holes behind and keeps the rest; a fan of light stands in the way and is asked about. Parallels, reflections, rotations, translations, arcs, conics and constraints are not offered, since a plane that is curved differently in every place has no motions. There is no 3D view, and no GeoGebra export.

## In the engine

- `crates/pnm-core/src/conformal.rs`: the metric; rays by a fifth-order Dormand–Prince method, with the spreading of their neighbours (the Jacobi field); the quickest way between two points, found by pulling a path tight on either side of each hole and then hitting the end exactly by shooting; feet of perpendiculars, areas and photon rings.
- `crates/pnm-core/src/gconstruct.rs`: constructions, circles as fronts of light, meetings, measures and what is drawn.

The tests check the photon ring, distances that are the same both ways and no longer than any ray of a dense fan, the angle sum against the integral of the curvature (Gauss–Bonnet), and that everything agrees with the Euclidean plane when there is no mass.

In a `.pnm.json` document a hole is an object at a free point:

```json
"geometry": { "family": "riemannian", "model": "conformal_plane" }
{ "id": 2, "kind": { "type": "hole", "data": { "center": 1, "mass": 0.6 } } }
{ "id": 5, "kind": { "type": "beam", "data": { "source": 3, "toward": 4 } } }
```

A mass is from 0 to 4. A file with other masses, with more than 8 holes, with a hole that is not at a free point or with two at the same one is refused.
