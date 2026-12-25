/**
 * What each non-Euclidean geometry is built from, in words: the model, the mathematics the engine relies on, what
 * the picture means and where the code lives. It is documentation for people using the app; the numbers themselves
 * come from the Rust engine, never from here.
 */
export interface Idea { title: string; body: string }
export interface Knowledge {
  id: 'hyperbolic' | 'spherical' | 'curvature' | 'symmetry' | 'minkowski' | 'cayley_klein' | 'normed' | 'hilbert' | 'riemannian' | 'inversive' | 'elliptic' | 'projective';
  name: string;
  /** One line: the model the canvas shows. */
  model: string;
  /** What is different from the flat plane, in one paragraph. */
  summary: string;
  ideas: Idea[];
  /** What does not exist in this geometry, so the missing tools are explained. */
  missing: string;
  /** Where to read the implementation. */
  code: string;
}

export const KNOWLEDGE: Knowledge[] = [
  {
    id: 'hyperbolic',
    name: 'Hyperbolic',
    model: 'Poincaré disk · curvature $K = -1$',
    summary: 'The whole hyperbolic plane is drawn inside the open unit disk. The boundary circle is infinitely far away: no point of it belongs to the plane, but lines can end on it (ideal points).',
    ideas: [
      { title: 'The Klein disk', body: 'The same plane, drawn so that lines are straight chords: $k = 2p/(1 + |p|^2)$. Which points are on which lines, and every distance and angle, stay what they were, but the picture no longer keeps angles, so a right angle need not look like one, and circles are drawn as ellipses. The button in the top bar names the model on screen; click it to turn one picture into the other.' },
      { title: 'The upper half-plane', body: 'The same plane again, above a straight boundary: $w = i(1 + z)/(1 - z)$. Lines are half circles standing on the axis, or vertical lines, angles are true, and the metric is $|dw| / \\operatorname{Im} w$, so the same step is longer the nearer it is to the axis. The point $z = 1$ of the disk has gone to infinity above.' },
      { title: 'The hyperboloid', body: 'In 3D, choosing Hyperboloid in the top bar lifts the plane onto the sheet $z^2 - x^2 - y^2 = 1$: the point $p$ goes to $(2p,\\ 1 + |p|^2)/(1 - |p|^2)$. A line is where the sheet meets a plane through the origin, and distance is the one of space-time, $-dz^2 + dx^2 + dy^2$. The sheet goes on forever, so it fades out into the distance and a note says how many points are beyond what is shown.' },
      { title: 'The pseudosphere', body: 'Choose Pseudosphere in the same list: the part of the plane above one horocycle is rolled into a horn whose curvature is $-1$ everywhere, so lengths on it are true. Lines wind round it, one place on the horn standing for many places of the plane, and what lies below the horocycle is left off.' },
      { title: 'The hemisphere', body: 'The third 3D picture: $(2p,\\ 1 - |p|^2)/(1 + |p|^2)$, on the unit sphere above the disk. Lines are upright half circles, angles are true, and looking straight down shows the Klein chords. The boundary circle is the equator. Points can be built and dragged on either surface.' },
      { title: 'Lines are geodesics', body: 'A line is an arc of a circle that meets the boundary at right angles, or a diameter. Two points always have exactly one such line through them.' },
      { title: 'Distance', body: '$d(p, q) = \\operatorname{arcosh}\\bigl(1 + 2|p - q|^2/((1 - |p|^2)(1 - |q|^2))\\bigr)$. Distances grow without bound near the rim, which is why equal steps look smaller and smaller towards it.' },
      { title: 'Conformal', body: 'Angles are measured as they appear on screen (the model preserves them), so perpendicularity can be checked by eye. Lengths and areas cannot.' },
      { title: 'Isometries are Möbius maps', body: 'Reflections, rotations and translations are the maps of the disk ($z \\mapsto (az + b)/(\\bar b z + \\bar a)$, and conjugates) that keep the boundary. The engine builds every transformation from them.' },
      { title: 'Circles', body: 'A hyperbolic circle is an ordinary circle inside the disk, but its hyperbolic centre is not its drawn centre. Circumference $2\\pi \\sinh r$, area $2\\pi(\\cosh r - 1)$.' },
      { title: 'Area from angles', body: 'A polygon with $n$ corners has area $(n - 2)\\pi - \\textstyle\\sum$ (its angles): the angle sum is always less than a flat polygon\'s.' },
      { title: 'Parallels', body: 'Through a point off a line there are many lines that never meet it. Two of them are the limiting parallels that touch it at the boundary; lines that never meet at all have one common perpendicular.' },
      { title: 'Conics by foci', body: 'An ellipse keeps the sum of the distances to its foci, a hyperbola their difference, and a parabola is as far from its focus as from its line. Each is found along the rays from a focus, so a point on it is held by its direction from there; where it meets another curve is where that distance rule changes sign along the other curve.' },
      { title: 'A conic through five points', body: 'In the Klein disk lines are straight, so a conic there is an ordinary conic, and five points, no three on a line, give exactly one. What lies inside the disk is drawn. It may run out of the plane at up to four points at infinity.' },
      { title: 'Surfaces in 3D', body: 'In 3D the plane lies on a surface: the hemisphere, where lines are upright half circles; the hyperboloid, a sheet of space-time whose lines are cut by planes through the point below; or the pseudosphere, a strip of the plane rolled into a horn. Points are built and dragged on the surface itself.' },
      { title: 'Hyperbolic space', body: 'Choose 3D space in the same list: the whole of hyperbolic space inside the unit ball, whose sphere is infinitely far away. Lines are arcs and planes are parts of spheres that meet it at right angles, so the flat faces of a cube look hollow. Its angles are below 90°, and the larger the cube the smaller they are.' },
      { title: 'Volume', body: 'A ball of radius $r$ has volume $\\pi(\\sinh 2r - 2r)$, far more than in flat space, and most of it is near its skin. Solids with flat faces are the opposite: however far their corners go, their volume stays finite. No tetrahedron has more than $1.0149$, and no cube more than $5.0747$.' },
    ],
    missing: 'There are no similar figures of different sizes, so no dilation. Points are kept a small margin away from the boundary and are refused, not clamped, if they would leave the disk.',
    code: 'crates/pnm-core: hyperbolic.rs (kernel), hconstruct.rs (constructions), hconic.rs (conics), hsolid.rs (space).',
  },
  {
    id: 'spherical',
    name: 'Spherical',
    model: 'Stereographic sphere · curvature $K = +1$',
    summary: 'The plane you build in is the unit sphere seen through stereographic projection: the origin is the north pole, the unit circle is the equator and the south pole is the one point at infinity. The globe (3D button) shows the same figure on the sphere itself.',
    ideas: [
      { title: 'Stereographic projection', body: 'A plane point $p = (x, y)$ is sent to the sphere point $(2x,\\ 2y,\\ 1 - |p|^2)/(1 + |p|^2)$. It keeps angles and turns circles into circles, so the picture can be panned and zoomed like any plane.' },
      { title: 'The gnomonic view', body: 'The sphere seen from its centre on the plane touching the north pole: $g = 2p/(1 - |p|^2)$. Every great circle is a straight line, so the shortest path looks straight, but angles and circles are bent. Only the northern hemisphere fits: the equator is at infinity and what lies beyond it is left out, with a note saying how many points that is.' },
      { title: 'Work on unit vectors', body: 'Every construction is computed with 3D unit vectors; the plane position is only how a point is stored and drawn. The south pole has no plane position and cannot be placed.' },
      { title: 'Lines are great circles', body: 'The shortest path between two points lies on the great circle through them. In the plane these are circles that cut the equator at opposite points, or lines through the origin. Any two great circles meet twice, at antipodes: there are no parallels.' },
      { title: 'Distance', body: 'The angle between two unit vectors, $\\arccos(u \\cdot v)$, in radians: the radius is 1.' },
      { title: 'Isometries are rotations', body: 'Reflections, rotations and translations are elements of $\\mathrm{O}(3)$. Turning the sphere to put a point at the centre is one of them, so all distances, angles and areas stay the same.' },
      { title: 'Area from angles', body: 'A polygon has area $\\textstyle\\sum$ (its angles) $- (n - 2)\\pi$ (Girard\'s theorem, the excess); the whole sphere has area $4\\pi$.' },
      { title: 'Poles and polars', body: 'Every point has an antipode and every great circle a pair of poles; the polar of a point is the great circle perpendicular to it.' },
      { title: 'Conics are cones', body: 'A conic of the sphere is where it meets a cone with its apex at the centre, $v^{\\mathsf T} M v = 0$. Through five points there is one such cone. It has two opposite nappes, so the conic is two ovals, each the antipode of the other, and a line can cross it four times.' },
    ],
    missing: 'No parallels and no dilation. A great circle through the south pole is drawn as a straight line. 3D objects other than the globe and GeoGebra export are not offered.',
    code: 'crates/pnm-core: spherical.rs (kernel), sconstruct.rs (constructions and the globe), sconic.rs and scone.rs (conics).',
  },
  {
    id: 'curvature',
    name: 'One plane, any curvature',
    model: 'Euclidean, hyperbolic, spherical and elliptic · $K$ from $-1$ to $+1$',
    summary: 'The Euclidean plane, the hyperbolic plane and the sphere are one plane whose curvature you choose with the slider at the bottom. What you build follows: below zero the tools of hyperbolic geometry appear, at zero the Euclidean ones, above zero those of the sphere, with a switch to the elliptic plane.',
    ideas: [
      { title: 'The same figure', body: 'Each point keeps its direction and its distance from the origin while K changes, so what is near hardly moves and what is far moves most. Lengths are measured in a unit chosen when the plane first bends, so that the figure fits.' },
      { title: 'The boundary and the equator', body: 'At $K < 0$ the plane is the Poincaré disk of radius $2u / \\sqrt{-K}$, where $u$ is that unit. At $K > 0$ it is the stereographic picture of a sphere of radius $u / \\sqrt{K}$, whose equator is the dashed circle of radius $2u / \\sqrt{K}$. Both come in from infinity as K leaves 0.' },
      { title: 'What cannot cross', body: 'Some things belong to one side only: a single parallel to the flat plane, horocycles to the hyperbolic one, antipodes to the sphere. The slider stops at the boundary, says what stands in the way, and offers to delete it in one undoable step.' },
      { title: 'Angles of a triangle', body: 'Build a triangle with its three angles and drag the slider: the angle sum minus $180^\\circ$ is $K / u^2$ times the area, in radians. Below zero triangles are thin, above zero they are fat, and only the flat plane gives exactly a half turn.' },
      { title: 'Sphere or elliptic', body: 'Both have $K > 0$. On the sphere two lines cross twice, at opposite points; in the elliptic plane those two are one point. The switch beside the slider goes between them and keeps what is built.' },
    ],
    missing: 'Each side keeps what only it has. At $K = 0$ the Geometry list beside the slider also chooses another plane. Functions, 3D solids of the flat room and GeoGebra export need $K = 0$; in 3D a curved document shows the ball and surfaces of hyperbolic geometry or the sphere.',
    code: 'crates/pnm-core: bend.rs, over hconstruct.rs, sconstruct.rs and elliptic.rs.',
  },
  {
    id: 'symmetry',
    name: 'Symmetry: the kaleidoscope',
    model: 'Mirrors of the triangle $\\left(\\tfrac{\\pi}{2}, \\tfrac{\\pi}{p}, \\tfrac{\\pi}{q}\\right)$ on the sphere, the plane and the hyperbolic plane',
    summary: 'The Symmetry switch beside the slider puts the figure between three mirrors and draws every image of it. Two whole numbers say how the mirrors stand: the plane is covered by polygons with $p$ sides, $q$ of them at each corner. The figure stays what it was, and everything built from it is repeated too.',
    ideas: [
      { title: 'Which plane they need', body: 'The angles of the triangle between the mirrors add up to $\\pi\\left(\\tfrac12 + \\tfrac1p + \\tfrac1q\\right)$. That is more than $\\pi$ on the sphere, exactly $\\pi$ in the flat plane and less in the hyperbolic one. So $\\tfrac1p + \\tfrac1q$ against $\\tfrac12$ decides, and the plane bends along when the numbers change.' },
      { title: 'How many copies', body: 'On the sphere there is an end of them: 24 for $\\{3, 3\\}$, 48 for $\\{3, 4\\}$ and 120 for $\\{3, 5\\}$, the mirrors of the tetrahedron, the cube and the icosahedron. In the other two planes they never end, and those too small to see are left out.' },
      { title: 'Any copy will do', body: 'A copy can be dragged like the figure itself: the pointer is taken back through the mirrors to the point it belongs to, and all the images follow. Names and measurements are written at the figure only.' },
      { title: 'Turns only', body: 'Two reflections one after the other are a turn. With the turns alone every second copy is left out, and none is a mirror image.' },
      { title: 'All of the same size', body: 'Towards the rim of the hyperbolic disk the copies look smaller and smaller, but each move of the plane keeps every distance, so all are equally large. That is how the Circle Limit pictures of M. C. Escher are made.' },
    ],
    missing: 'Not on the elliptic plane, the glued surfaces or the other geometries of the table. The numbers go from 3 to 12. Copies cannot be selected one by one, and points built on a copy belong to the figure. GeoGebra files get the figure without its copies.',
    code: 'crates/pnm-core: symmetry.rs. The copies are drawn by the graphics card: lib/copies.ts and lib/spaceCopies.ts.',
  },
  {
    id: 'minkowski',
    name: 'Minkowski spacetime',
    model: 'One space and one time dimension · $s^2 = \\Delta x^2 - \\Delta t^2$',
    summary: 'The geometry of special relativity, with space across and time upwards. Lines, midpoints, parallels and areas are those of the ordinary plane; what changes is what needs a metric: lengths, right angles, circles, angles and turns.',
    ideas: [
      { title: 'Three kinds of interval', body: 'Between two events the interval is a proper distance $\\sigma$ (space-like), a proper time $\\tau$ (time-like) or zero (along light, the dashed lines at $45^\\circ$).' },
      { title: 'Right angles', body: 'A line of direction (x, t) is perpendicular to the direction (t, x): the two lean towards the light line by the same amount. A light line is perpendicular to itself, so no perpendicular to it is drawn.' },
      { title: 'Circles are hyperbolas', body: 'All events at one interval from a centre lie on a hyperbola. On the light cone itself that interval is zero: draw the cone with its own tool.' },
      { title: 'Rapidity and boosts', body: 'The angle between two directions of one kind, on the same side, is a rapidity $\\varphi$. A boost turns the plane by a rapidity and keeps every interval, every area and the light lines: it is the change to a moving observer.' },
    ],
    missing: 'No arcs, sectors or loci, no rotation, no constraints and no 3D solids. In 3D spacetime is two flat sheets, each event a pair of opposite points. A hyperbola has no length or area, and a polygon no perimeter, since times and distances do not add. GeoGebra export is not offered.',
    code: 'crates/pnm-core: minkowski.rs.',
  },
  {
    id: 'cayley_klein',
    name: 'Cayley–Klein',
    model: 'Nine planes in one chart · $1 + \\kappa_1\\kappa_2 x^2 + \\kappa_1 y^2$ · $K = \\kappa_1$ across, $\\mathrm{Time} = \\kappa_2$ down',
    summary: 'Every plane geometry with a measure of distance and a measure of angle, each elliptic, parabolic or hyperbolic, is one of nine. Two numbers decide how far apart points are: K, the curvature (distances), and Time (angles: a turn, a Galilean shear or a Lorentz boost). Moving them keeps the lengths drawn where the new plane has room for them. The Geometry table at the foot of the screen chooses a cell; both sliders move between them, so the Euclidean plane turns into Galilean and then Minkowski spacetime without a jump.',
    ideas: [
      { title: 'The table', body: 'Columns: $K < 0$, $K = 0$, $K > 0$. Rows: rotation ($\\mathrm{Time} = +1$) — hyperbolic, Euclidean, sphere; Galilean ($\\mathrm{Time} = 0$) — co-Minkowski, Galilean, co-Euclidean (the expanding and oscillating Newton–Hooke spacetimes); boost ($\\mathrm{Time} = -1$) — de Sitter, Minkowski, anti-de Sitter. Names follow Herranz, Ortega and Santander (1999), with time up the screen.' },
      { title: 'The absolute', body: 'The points with $1 + \\kappa_1\\kappa_2 x^2 + \\kappa_1 y^2 = 0$ make the absolute, a conic that may be empty, a pair of lines or a hyperbola. Distances and angles are measured against it, as in the Klein disk, whose rim is the absolute of the hyperbolic cell. The Absolute switch draws it. A point beyond it has no distance and is drawn hollow.' },
      { title: 'True angles', body: 'In the conformal picture a point stands at $2(x, y)/(1 + \\sqrt{1 + \\kappa_1\\kappa_2 x^2 + \\kappa_1 y^2})$, as in the Poincaré disk. Angles look as large as they are and light lines keep one slope, while lines bend. The line at infinity of the chart is the dashed rim, where opposite points are one: a line that leaves there comes back on the other side. At $K = 0$ both pictures are the same.' },
      { title: 'Points at infinity', body: 'Lines that are parallel in the chart meet at a point of the line at infinity. It is drawn hollow, at the edge of the view or on the rim, and lines can be drawn through it. For $K > 0$ it is as near as any other point, and is measured.' },
      { title: 'Duality', body: 'Swapping the two numbers swaps points and lines: Euclidean and co-Euclidean, Minkowski and co-Minkowski, hyperbolic and anti-de Sitter are dual pairs; the elliptic, Galilean and de Sitter planes are their own duals.' },
      { title: '$\\mathrm{Time} = 0$: Galilean', body: 'Time is absolute: two events at the same height are simultaneous and measured by their distance in space; any other two by the time between them. A circle is two lines of simultaneous events, and a perpendicular is vertical.' },
      { title: '$\\mathrm{Time} < 0$: spacetime', body: 'With a boost for an angle the plane is a spacetime with light lines, of slope $\\sqrt{-\\mathrm{Time}}$. Choose a point to see its light cone. Intervals are proper distances $\\sigma$ or proper times $\\tau$, as in Minkowski spacetime.' },
    ],
    missing: 'No loci, parabolas, tangents or constraints. An arc or a sector goes the way a turn about its centre does, so where angles do not turn it needs both ends on one side and of one kind. A free point cannot be put at infinity. GeoGebra export is not offered.',
    code: 'crates/pnm-core: ck.rs (kernel, cross-checked against hyperbolic.rs, sphere and minkowski.rs), ckconstruct.rs (constructions).',
  },
  {
    id: 'normed',
    name: 'Normed planes',
    model: 'The flat plane with another unit circle · $d(a, b) = \\lVert b - a \\rVert$',
    summary: 'Lines are straight and translations keep every distance, but the circle of radius one is another convex shape symmetric about its centre: a diamond for taxicab distance ($\\ell_1$), a square for Chebyshev distance ($\\ell_\\infty$), a rounded square for $\\ell_p$ in between, a regular hexagon, or a polygon you draw. Every circle is a copy of it. The p slider moves from taxicab through Euclid to Chebyshev, keeping the lengths drawn where it can.',
    ideas: [
      { title: 'The shape of distance', body: 'With the grid on, circles at equal steps spread out from the point you select, or from the middle. They are what distance looks like in this plane: a step in any direction takes you from one to the next.' },
      { title: 'Perpendicular means nearest', body: 'With no angles, a line is perpendicular to another in the sense of Birkhoff when its foot is the nearest point of the other line. Its direction is where the unit circle touches a line parallel to the other one. Only for the Euclidean norm, and in Radon planes such as the hexagonal one, does this go both ways.' },
      { title: 'Bisectors bend', body: 'The points as far from a as from b form a curve that is straight only for the Euclidean norm. Where the unit circle has a straight edge, a whole region can be equally far, and the curve drawn runs through its middle.' },
      { title: '$\\pi$ is not $\\pi$', body: 'Measured with its own norm, the circumference of a unit circle is between 6 (the hexagon) and 8 (the square and the diamond): $2\\pi$ only for the Euclidean circle.' },
    ],
    missing: 'No angles, rotations other than a half turn, reflections in a line, arcs, conics, constraints or 3D view. Area is that of the coordinates. GeoGebra export is not offered.',
    code: 'crates/pnm-core: norm.rs (norms, Birkhoff normals, bisectors), nconstruct.rs (constructions).',
  },
  {
    id: 'hilbert',
    name: 'Hilbert and Funk',
    model: 'Inside a convex domain · $d = \\tfrac12 \\ln$ of a cross-ratio along the chord',
    summary: 'Only the inside of the domain is there, and its edge is infinitely far away. The distance of two points is half the logarithm of the cross-ratio of the two points and the two places where their line leaves the domain. In a disk this is the Klein model of the hyperbolic plane, which has a place of its own, so the disk is not offered here; in a triangle its circles are hexagons; in a polygon, polygons. Funk\'s distance uses one end of the chord only and is not symmetric: Hilbert\'s is the mean of the two ways.',
    ideas: [
      { title: 'The edge is infinitely far', body: 'With the grid on, circles at equal steps spread out from the point you select, or from the middle, and the lines of the grid follow one another at equal distances. Both crowd towards the edge without end: zoom in on it, and there are always more.' },
      { title: 'Lines are chords', body: 'A line is the chord of the domain through two points, and a segment or ray must stay inside it. The midpoint lies halfway along the chord by distance, so it slides towards the nearer edge.' },
    ],
    missing: 'No angles, perpendiculars, transformations, arcs, constraints or 3D view. A point outside the domain has no distance and is drawn hollow. GeoGebra export is not offered.',
    code: 'crates/pnm-core: hilbert.rs (domains, distances), nconstruct.rs (constructions).',
  },
  {
    id: 'riemannian',
    name: 'Riemann: black holes, curved and glued surfaces',
    model: 'Curved from place to place · $ds = \\lambda(x)\\,|dx|$',
    summary: 'Lengths are stretched by a factor that changes from place to place, and equally in every direction, so angles are true. The row at the bottom chooses the space: that round black holes, a wormhole, or a rectangle whose sides are glued to make a torus, a Möbius strip or a Klein bottle. The wormhole, the torus and the strip can also be seen and built on in 3D. Among black holes $\\lambda = \\left(1 + \\sum_i m_i / r_i\\right)^2$: every hole of mass $m$ stretches the plane round it, and what is measured is the time light takes. A line is a ray of light, a segment the quickest way between two points. This is space as light sees it, not the whole spacetime. The holes are those of Majumdar and Papapetrou, an exact solution of general relativity in which several black holes with electric charge stand still: their repulsion balances their gravity.',
    ideas: [
      { title: 'The photon ring', body: 'Round one hole of mass $m$ light can circle for ever at the distance $r = m$ on the picture, the photon ring drawn round each hole. A ray that comes any closer is swallowed; one that passes a little farther out goes round once or more and leaves again. Send a Light fan past a hole to see both.' },
      { title: 'One line for every way round', body: 'Among black holes the curvature is negative everywhere, so for each way of passing them there is exactly one line between two points. A segment takes the quickest of them. Drag a point behind a hole and the segment goes over to the other side.' },
      { title: 'Triangles', body: 'The angles of a triangle add up to less than $\\pi$, by the curvature inside it. A triangle drawn round a hole or a neck has no area: its inside is infinitely large.' },
      { title: 'Circles', body: 'The points that light reaches at the same time. Behind a hole the two parts of the wave run into one another, so the circle has a corner there, and the hole itself is never reached.' },
      { title: 'The wormhole', body: 'Two planes joined by a neck, the catenoid: $\\lambda = 1 + a^2/r^2$. The bright circle $r = a$ is the neck, and what is drawn inside it lies on the other plane. A line can go through, turn back, or circle the neck. In 3D, Twist opens it into a helicoid, a spiral staircase, without changing one length or angle on it.' },
      { title: 'Glued sides', body: 'The canvas shows the rectangle, which is all there is: what leaves one side comes in on the one it is glued to. Torus: $(x, y)$ is the same point as $(x + 12, y)$ and $(x, y + 8)$. Möbius strip: $(x, y)$ is $(x + 12, -y)$, and the other two sides are its edge. Klein bottle: $(x + 12, -y)$ and $(x, y + 8)$. All three are flat, $\\lambda = 1$ and $K = 0$ everywhere, so near any point they are the ordinary plane. Going from one to another leaves every point in its place in the rectangle.' },
      { title: 'The torus, flat or round', body: 'The same rectangle, measured in two ways. The flat torus cannot sit in space without stretching, so its picture in 3D keeps which point is where but not lengths. The round one is the torus of space, with a true size at every place: its outside is curved like a ball ($K > 0$) and its inside like a saddle ($K < 0$), and the two balance exactly, so that the curvature adds up to $0$, as on the flat one. The middle line of the rectangle is the outer rim.' },
      { title: 'The shortest way round', body: 'On a glued surface a segment takes the shortest way, which may leave through one side and enter through another. A straight line comes back again and again, so two lines can meet many times; Intersect makes the meeting nearest your click. A line is followed for about 30 units each way, or once round when it closes. Constraints count the shortest way too, so a distance may be kept through a side.' },
      { title: 'One-sided', body: 'On the strip and the bottle, going once across returns a figure as its mirror image: there is no consistent clockwise. A polygon has to close up without going round the surface, or its outline bounds no region.' },
      { title: 'Colour', body: 'Blue where the curvature is negative, orange where it is positive. The sum of the angles of a triangle differs from $\\pi$ by exactly the curvature inside it.' },
      { title: 'The mass', body: 'With all masses at $0$ this is the Euclidean plane, distances and angles too. The slider makes the chosen hole heavier, or all of them when none is chosen.' },
    ],
    missing: 'Among black holes, on the wormhole and on the round torus: no parallels, reflections, rotations, arcs, conics or constraints, since a plane that is curved differently in every place has no motions that keep distances. On the flat glued surfaces: no slope and no conics. Black holes have no 3D view, and there are at most 8, of mass up to 4; the Klein bottle has none either, since it cannot sit in space without crossing itself. GeoGebra export is not offered.',
    code: 'crates/pnm-core: conformal.rs (rays, shortest ways, areas), gconstruct.rs (constructions), surfaces.rs (the surfaces in space), quotient.rs (flat rectangles with sides glued).',
  },
  {
    id: 'inversive',
    name: 'Inversive',
    model: 'The plane and one point at infinity · $a|z|^2 + 2\\operatorname{Re}(\\bar b z) + d = 0$',
    summary: 'Circles and lines are one kind of thing here: a line is a circle through the point at infinity. Its maps are the Möbius maps, $z \\mapsto (az + b)/(cz + d)$, and mirror images in circles. They keep angles, circles and what touches what, but no distance and no centre. The Flow slider carries the whole plane along such a map, and the 3D button shows it as the Riemann sphere.',
    ideas: [
      { title: 'Infinity is a point', body: 'Every line passes through it, and two lines meet there. The tool Point at infinity marks it at the edge of the picture; choose it wherever a tool asks for a point. Slide Flow and it comes into the picture, where all lines of the grid meet.' },
      { title: 'Inversion', body: 'The mirror image in the circle with centre $c$ and radius $r$ is $c + r^2/(\\bar z - \\bar c)$. The centre goes to infinity, a circle to a circle or a line, and doing it twice gives the figure back. In a line it is the ordinary reflection.' },
      { title: 'Right angles', body: 'Two circles of size 1 have a product, the cosine of the angle they cross at. A point is a circle of size 0, so going through a point and crossing a circle at a right angle are the same condition: three circles or points always give one circle.' },
      { title: 'Three circles to touch', body: 'The problem of Apollonius has up to 8 solutions, two for each choice of sides. Points and lines count as circles.' },
      { title: 'Three points decide a map', body: 'There is exactly one Möbius map that takes three points to three others. Choose a figure, then the three points, then where they go, and drag any of them.' },
      { title: 'The cross-ratio', body: '$\\lambda = \\dfrac{(z_1 - z_3)(z_2 - z_4)}{(z_1 - z_4)(z_2 - z_3)}$ is a complex number that every Möbius map keeps. It is real exactly when the four points lie on one circle or line.' },
      { title: 'Steiner chains', body: 'Between two circles a ring of circles, each touching the next, closes for one start or for every start. The reason is a Möbius map that makes the two circles concentric, where the ring can simply be turned.' },
      { title: 'Packings', body: 'Three circles that touch leave two gaps, and each circle put into a gap leaves three smaller ones. All packings of this kind are the same up to a Möbius map, so three points are enough to choose one.' },
      { title: 'The flow', body: 'A Möbius map has two fixed points, or one. Between two poles it turns, stretches, or does both on spirals. Turn moves along one family of circles and Stretch along the other; the two families cross at right angles.' },
      { title: 'The Riemann sphere', body: 'Light from the top of the ball throws it onto the plane through its middle, and the top itself is infinity. Every circle on the ball is a circle or a line in the plane. Drag the ball and the picture in the plane moves by a Möbius map.' },
    ],
    missing: 'No distances, midpoints, perpendiculars, parallels, areas, conics, arcs or constraints: a Möbius map keeps none of them. A chain has 3 to 36 circles, and a packing is filled to a depth of 9 at most. GeoGebra export is not offered.',
    code: 'crates/pnm-core: inversive.rs.',
  },
  {
    id: 'elliptic',
    name: 'Elliptic',
    model: 'Sphere with opposite points counted as one · curvature $K = +1$',
    summary: 'Two opposite points of the sphere are taken to be a single point, so the whole plane fits in one hemisphere: the unit disk seen by stereographic projection. The rim of the disk is not an edge. Its opposite points are one point, and what leaves on one side comes back on the other. The 3D button shows the same figure on the hemisphere.',
    ideas: [
      { title: 'One line through two points', body: 'On the sphere two great circles meet twice, at opposite points. Once those are one point, two lines meet exactly once and two points lie on exactly one line: the sphere without its doubling.' },
      { title: 'No farther than a right angle', body: 'The distance between two points is the smaller of the angles to the two copies, $\\arccos |u \\cdot v|$, so it is never more than $\\pi/2$. A line has length $\\pi$ and returns to where it began.' },
      { title: 'Segments and their limit', body: 'A segment is the shorter of the two ways along the line between its ends, and it may go over the rim. When the ends are exactly $\\pi/2$ apart both ways are equal, so the segment and its midpoint are undefined.' },
      { title: 'The gnomonic view', body: 'Seen from the centre of the sphere on the plane at the north pole, $g = 2p/(1 - |p|^2)$, every line is straight. Opposite points are one point there without any gluing, and the rim of the disk has gone to infinity.' },
      { title: 'Area from angles', body: 'A polygon has area $\\textstyle\\sum$ (its angles) $- (n - 2)\\pi$. The whole plane has area $2\\pi$, half the sphere. An outline that comes back to the other copy of its first corner bounds no region and is refused.' },
      { title: 'One-sided', body: 'Going once along a line brings a small figure back as its mirror image: the elliptic plane cannot be given a consistent clockwise. That is why a line does not cut it in two.' },
      { title: 'Poles and polars', body: 'Every line has one pole, the point a right angle from all of it, and every point one polar. Every perpendicular to a line passes through its pole.' },
      { title: 'A conic is one oval', body: 'The cone through five points meets the sphere in two opposite ovals, and here those are one curve. A line crosses it at most twice, a circle or another conic at most four times.' },
    ],
    missing: 'No ray, semicircle or translation, no parallels and no dilation. A circle needs a radius under $\\pi/2$ (at $\\pi/2$ it is a line). Constraints, 3D objects and GeoGebra export are not offered.',
    code: 'crates/pnm-core: elliptic.rs, on the sphere mathematics of sconstruct.rs; conics in sconic.rs and scone.rs.',
  },
  {
    id: 'projective',
    name: 'Projective',
    model: 'Real projective plane · no curvature',
    summary: 'Projective geometry keeps only incidence: points on lines. There is no distance, angle, circle or "between". The whole plane is shown as a disk whose rim is the line at infinity; the Disk button switches to an ordinary affine chart of the same document, and the 3D button shows it on the closed half sphere it comes from.',
    ideas: [
      { title: 'Homogeneous coordinates', body: 'A point is a triple $(x : y : z)$ up to scale, a line a triple $(a : b : c)$; the point lies on the line when $ax + by + cz = 0$. The chart is $z = 1$, so $(x : y : 1)$ is the plane point $(x, y)$.' },
      { title: 'Points at infinity', body: 'A triple with $z = 0$ is a point at infinity, an ordinary point of this plane: the direction of a family of parallel lines. The line $z = 0$ is the line at infinity. In the disk these are the rim points and the rim itself; in the chart, which cannot place them, the points are drawn as rings on the rim of the view, in their direction, and a line at infinity as that rim.' },
      { title: 'Join and meet are one operation', body: 'The line through two points and the point where two lines cross are both the cross product of the two triples. Parallel lines therefore meet, at a point at infinity; any two lines meet in exactly one point.' },
      { title: 'Cross-ratio', body: 'Four collinear points have the number $(A, B; C, D) = (AC \\cdot BD)/(BC \\cdot AD)$, which no projective map changes. Cross-ratio $-1$ makes C and D harmonic conjugates with respect to A and B.' },
      { title: 'Projective maps', body: 'A map is a $3 \\times 3$ matrix, defined up to scale. Four points (no three collinear) and their four images fix it completely; the engine solves it with Cramer\'s rule. Lines and incidence are preserved, distances and parallelism are not.' },
      { title: 'Conics, poles and polars', body: 'A conic is the set of points with $p^{\\mathsf T} M p = 0$ for a symmetric matrix $M$; five points no three collinear determine it. The polar of $p$ is the line $Mp$ and the pole of a line is $M^{-1}$ times it. Ellipse, parabola and hyperbola are one curve here, told apart only by how they meet the line at infinity. The dual holds too: five lines, no three through one point, determine the conic that touches them all; with the line at infinity among them it is a parabola.' },
      { title: 'The half-sphere model', body: 'A point of the plane is a line through the centre O of the unit sphere, and that line meets the sphere in two opposite points $P$ and $-P$. So the plane is the sphere with $P \\sim -P$, and it is enough to keep the closed upper hemisphere $z \\ge 0$. A point with $z > 0$ is an ordinary point and appears once; a point on the rim $z = 0$ is a point at infinity and is the pair of opposite rim points. A line is the cut of a plane through O: a half great circle whose two ends are opposite rim points, so it closes up into a circle. The rim itself is the line at infinity.' },
      { title: 'The complete quadrangle', body: 'Four points, no three on a line, are joined in pairs by six lines. Opposite sides (AB and CD, AC and BD, AD and BC) meet in the three diagonal points. The line through two of them cuts a side through the third in the harmonic conjugate of that third point, a fact that needs no distance, only incidence.' },
      { title: 'Why two lines always meet', body: 'Two different planes through O share exactly one line through O. It meets the hemisphere in one point, or on the rim in a pair of opposite points, when the two lines of the plane are parallel in the chart.' },
      { title: 'The disk view', body: 'Look at the half sphere from above: orthographic projection onto $z = 0$ gives the closed unit disk, with opposite points of its boundary identified. A line becomes half an ellipse between two opposite rim points, and a rim point is drawn at both of its places because it is one point. A point near the rim is far away in the chart, so a point you drag to the rim stops just inside it.' },
    ],
    missing: 'No distance, angle, midpoint, circle, ray, segment or transformation other than projective maps, and no constraints or 3D objects. Export to GeoGebra is refused. The disk shows angles and shapes distorted: only the incidences are meaningful.',
    code: 'crates/pnm-core: projective.rs (kernel), pconstruct.rs (constructions and the sphere model).',
  },
];
