# Riemannian geometry: black holes, cosmic strings, solids, curved and glued surfaces

Every other geometry of PnM is the same in every place. A **Riemannian** plane need not be: how far apart two nearby points are can depend on where they are, and going far enough can lead back to where one started. The list beside the **Geometry** table has them in the folder **Riemann**:

- **Black holes**: the plane as light measures it.
- **Wormhole**: two planes joined by a neck.
- **Pottery**: a surface turned on a potter's wheel, its outline shaped by hand.
- **Cosmic strings**: the flat plane with the tips of cones in it.
- **Polyhedra**: the surface of a box, a prism, a pyramid or one of six solids with equal corners, cut open and laid flat.
- **Torus**, flat or round, **Möbius strip** and **Klein bottle**: a rectangle whose sides are glued.

The wormhole, the pottery, the solids, the torus and the strip can also be seen and built on in 3D.

In all but the nets and the flat rectangles, where lengths are those of the plane, a small step of the length `|dx|` on the picture measures `ds = λ |dx|`, with a factor `λ` that changes from place to place but is the same in every direction. So **angles on the picture are true**, and lengths are not.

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

## Cosmic strings

A straight string of very dense matter, seen from its end, leaves the plane flat but takes a part `δ` of the full turn away round it: cut a wedge out of paper, join its edges, and the string is the tip of that cone. With strings at the distances `r₁, r₂, …`

```
ds = λ |dx|,   λ = r₁^(−δ₁) · r₂^(−δ₂) · …
```

which is an exact solution of general relativity for any number of parallel strings at rest.

- **The curvature is 0 everywhere** but in the tips, so the **Colour** switch is not shown. Lines are straight, and near any other point this is the Euclidean plane.
- **Seen twice.** Two lines that start side by side and pass a string on either side of it meet behind it, at the angle that is missing. From there a thing beyond the string is seen in two directions. The grid shows it: it is light that came side by side from the left and from below.
- **A triangle** has 180° and what is missing inside it. A figure with strings in it still has an area, found on paper.
- **A segment** takes the shortest way, on whichever side of each string that is, and goes over to the other side when a point is dragged behind one. Along the way right through a string there is no shorter one on either side, and a line that hits a string goes on straight, with the string on its left.
- The ring that marks a string is open by the angle that is missing. The slider changes it, for the string that is selected or for all: from 0 to 180°, and at most 342° for all of them together, since with a whole turn missing the plane would close up far out.

The **Cosmic string** tool adds more, up to 8. Everything else is as among black holes, and choosing the strings keeps the figure and takes the black holes away.

## The curved surfaces

| Surface | On the picture | Slider | Curvature |
|---|---|---|---|
| **Wormhole** (the catenoid) | `λ = 1 + a²/r²`; the bright circle `r = a` is the neck, and what lies inside it is the other plane | the neck `a`, 0 to 3 | negative, strongest at the neck |
| **Pottery** (an outline turned about an axis) | `λ = r/ρ`, the axis in the middle; `ρ` as below | how far the outline is turned up from the flat plane, 0 to 1 | `−r''/r`: positive over a bulge, negative at a neck |
| **Round torus** (the torus of space) | a rectangle whose opposite sides are one, the outer rim along its middle | the ratio `ρ` of the two radii, 0.2 to 0.8 | positive outside, negative inside, 0 in all |

- With `a = 0` the plane is flat, so choosing the wormhole keeps the figure and lets the neck grow. Going to another surface keeps the figure too, and all of it is one undo step. The torus has room for its rectangle only: a point outside it is named, and deleted only when asked.
- **Colour** in the panel paints the curvature: blue where it is negative, orange where it is positive.
- On the round torus there are many lines between two points. A segment is the shortest of all of them, and a line that goes round for ever fades out where it is no longer followed. A polygon whose sides go round the torus encloses nothing and is undefined.
- A drawing made on the **saddle** (Enneper's surface, `λ = 1 + s² r²`, with `s` from 0 to 0.5) still opens on it, with its slider. The saddle is no longer offered to others: what is seen on it is much what the hyperbolic plane shows.

## The potter's wheel

The panel shows the outline beside its axis. It is a smooth curve through 3 to 8 nodes: it leaves the axis at right angles, so the surface has no tip there, and after the last node it goes on straight, as a cone without end.

- **Drag a node** to shape the surface; everything built on it follows at once. A small dot between two nodes makes another when it is pulled out, and a node pushed onto its neighbour is gone. The first node, on the axis, only goes up and down. The outline stops where there is no such surface, at the axis or where it would fold back too far, and slides along that limit. One drag is one undo step.
- With the keyboard: Page up and Page down choose a node, the arrow keys move it, Delete takes it away.
- **Cone, Bowl, Bell, Vase, Horn** are outlines to begin with.
- In 3D the same dots are on the rim of the body itself.
- The slider rolls the surface out. At `size` the outline is tilted by that part of its tilt `θ` at every place, so at 0 the surface is the flat plane, at the same distances from the middle.

The picture keeps angles. With `s` the length of the outline from the axis and `r` the distance from the axis there, the circle at `s` is drawn with the radius `ρ`, where `d ln ρ = ds / r` and `ρ ≈ s` in the middle.

What to look for: lines over a bulge come together again, so there are two shortest ways between places on opposite sides of it, and a segment takes the shorter; a line runs along the outline or round the axis so that `r sin α` stays the same (Clairaut), `α` being its angle to the outline, and turns back where `r` is less than that. The circle round a neck is a line that closes.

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

## Polyhedra

The plane is the **net** of a box, whose three edges are chosen from 0.5 to 6, or of a solid whose edges are all alike: a prism of two triangles and three squares, a pyramid of a square and four triangles, a regular tetrahedron, octahedron, dodecahedron or icosahedron, a cuboctahedron or a truncated octahedron. The name of the solid in the panel unfolds the others, and the edges of the box. Its lengths and angles are those of the surface. Dashed edges are folds. Along the others the net is cut, and pointing at one of them lights up the edge it is glued to, with arrows that lie on one another when the solid is closed.

- **A line goes straight on over every edge**: where the net ends it goes on from the edge that is glued there. It is followed as on the glued rectangles, and ends when it hits a corner, where no way is straighter than another.
- **A segment is the shortest way of all.** Straight ways through every row of faces are tried, and the shortest is kept, so it may cross faces that one would not expect; when two are equally short, it is always the same one. The example *The spider and the fly* is a riddle by Henry Dudeney of 1903.
- **All curvature is in the corners.** At a corner of a box 90° of the full turn are missing, at one of the tetrahedron 180°, at one of the octahedron 120°, at one of the icosahedron 60°, at one of the dodecahedron 36°, and it adds up to 720° on each solid (Descartes). A triangle has 180° and what is missing at the corners inside it.
- **A circle** is every place at that distance, so it has corners where two ways round a corner of the solid are equally long.
- **In 3D the net folds up from the ground to the solid**, with the figure on it: the first face is the bottom, and the others rise round it; the **Fold** slider lays it flat again. No length changes on the way. Tools work on the solid as on the net, at every fold.

The tools are point, line, segment, ray, perpendicular and its foot, midpoint, intersection, circles, compass, a point on a curve, angle, measures (distance, length, radius, area of a circle) and text. There are no polygons yet.

## Using it

Choosing **Black holes** keeps the figure of the flat plane, puts a hole in the middle of the view and lets its mass grow. All of that is one undo step. The panel at the bottom has a slider for the **mass**: of the hole that is selected, or of all of them. The **Black hole** tool adds more, up to 8. A hole stands at a free point; drag it and the plane follows.

The **Black hole** and **Cosmic string** tools exist only in their planes; all others work on every curved surface.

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

Going back to a flat plane leaves the holes behind and keeps the rest; a fan of light stands in the way and is asked about. Parallels, reflections, rotations, translations, arcs, conics and constraints are not offered, since a plane that is curved differently in every place has no motions. Black holes and strings have no 3D view, and there is no GeoGebra export.

## In the engine

- `crates/pnm-core/src/conformal.rs`: the metric; rays by a fifth-order Dormand–Prince method, with the spreading of their neighbours (the Jacobi field); the quickest way between two points, found by pulling a path tight on either side of each hole and then hitting the end exactly by shooting; feet of perpendiculars, areas and photon rings. Among strings the plane is laid out on paper along a path instead, where the way to go can be read off, and a line that comes within a millionth of a string goes round its cone in one step.
- `crates/pnm-core/src/gconstruct.rs`: constructions, circles as fronts of light, meetings, measures and what is drawn.
- `crates/pnm-core/src/wheel.rs`: the outline of the potter's wheel, the chart of its surface, its nodes and what a drag does. The factor of the chart is kept as polynomials between a few hundred places on the outline, as lines ask for it very often. A shortest line goes round the axis by half a turn at most, so beside the direct way only one round the axis and one by way of each neck have to be tried.
- `crates/pnm-core/src/surfaces.rs`: the curved surfaces in space, the twist, what of them is shown, and the place of the plane under the pointer.
- `crates/pnm-core/src/polyhedron.rs`: the nets, every straight way over their faces, circles and perpendiculars, and the folding.
- `crates/pnm-core/src/quotient.rs`: the glued rectangles and the maps that take the plane back into them.

The tests check the photon ring, distances that are the same both ways and no longer than any ray of a dense fan, the angle sum against the integral of the curvature (Gauss–Bonnet), and that everything agrees with the Euclidean plane when there is no mass. For one string they compare distances and areas with a cone unrolled by hand, for several with every ray of a dense fan. For the surfaces they check that lengths in space are those of the plane, for every twist, and that the curvature of the round torus adds up to 0. The potter's wheel is compared with a cone unrolled on paper, with a ball, and with every ray of a dense fan for all five outlines. The shortest ways over a solid are compared with those found by trying every row of faces, and folding is checked to keep every length.

In a `.pnm.json` document a hole is an object at a free point:

```json
"geometry": { "family": "riemannian", "model": "conformal_plane" }
{ "id": 2, "kind": { "type": "hole", "data": { "center": 1, "mass": 0.6 } } }
{ "id": 5, "kind": { "type": "beam", "data": { "source": 3, "toward": 4 } } }
```

With `"strings": true` in the geometry the holes are cosmic strings, and `mass` is the part of a full turn that is missing, from 0 to 0.5 and at most 0.95 in all.

A surface is named in the geometry, and has no holes:

```json
"geometry": { "family": "riemannian", "model": "conformal_plane", "surface": { "kind": "wormhole", "size": 1.5 } }
```

`kind` is `wormhole`, `saddle`, `ring` (the round torus) or `wheel`, and `size` is `a`, `s`, `ρ` or the part of the tilt as above. A wheel has an `outline` too, its nodes from the axis outwards as distances from the axis and heights: `"outline": [{ "x": 0, "y": -2 }, { "x": 1.9, "y": -1.6 }, …]`. A file with an outline that makes no surface is refused. The flat glued surfaces are families of their own, `torus`, `mobius` and `klein_bottle`. How far the wormhole is twisted belongs to the view and is not saved.

A mass is from 0 to 4. A file with other masses, with more than 8 holes, with a hole that is not at a free point or with two at the same one is refused.
