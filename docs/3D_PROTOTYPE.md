# 3D construction

The 3D view works like the 2D one: free points carry `(x, y, z)`, every other object is derived from earlier objects, and moving a point moves everything built on it.

## Model

- `pnm_core::solid`: live objects (`Construction.solids`, saved in the project file). Points, midpoints, segments, lines, rays, planes (through three points, perpendicular to a direction, parallel to a plane), perpendicular and parallel lines, spheres (centre + point, centre + radius), circles through three points, polygons, pyramids, prisms, cubes, and the intersections line/plane, plane/plane, line/sphere (both points) and plane/sphere (a circle).
- Cones (Euclidean space only): a cone of two nappes from its apex, a point on its axis and the angle between axis and generator; a plane tilted against its axis; the section of any plane and a cone, on which a point can be held; and the Dandelin spheres with the circles and points where they touch. The height drawn is the distance from the apex to the point on the axis. The section is worked out exactly, as the direction of a generator on the circle of directions, so it goes through circle, ellipse, parabola and hyperbola without a change of kind. A sphere counts as gone when the circle it touches is off the cone that is drawn: near a parabola one of the two grows without end.
- Objects are validated like 2D ones (ids in dependency order, right kind of input, degenerate input rejected, such as a plane through collinear points).
- `pnm_core::space`: static geometry imported from `.ggb` files (not live), plus the projection helpers. `Construction::solid_items` turns the live objects into drawable items.
- Undo and redo for 3D keep snapshots of the object list in the engine (Ctrl+Z / Ctrl+Y or the bar buttons while the 3D view is open).

## Using it

Press **3D** (top right). Tools are on the left: click empty space to place points on the work plane (height `z` in the bar), click existing points to reuse them. **Move** drags points on their horizontal plane; hold Shift to move up and down. Drag empty space to orbit, scroll to zoom. Delete removes the selected object and everything built from it. Polygon, pyramid and prism take points until Enter (pyramid and prism then take the apex or the translated first vertex).

Export writes the view as SVG, PDF, TikZ or PNG with a white background and no glow.

## Not done

- Intersections of two spheres, two circles, a circle with a plane, or a line or a sphere with a cone.
- Points on a 3D line, plane or sphere (sliding), angles, distances and measurements.
- Prisms and pyramids are made from the points you pick; there is no regular-polygon base, no net/unfolding and no volume or area read-out.
- Hidden-surface removal is a painter's sort, so interpenetrating faces can draw in the wrong order.
- Imported `.ggb` 3D geometry stays static.
