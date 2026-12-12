/**
 * What each non-Euclidean geometry is built from, in words: the model, the mathematics the engine relies on, what
 * the picture means and where the code lives. It is documentation for people using the app; the numbers themselves
 * come from the Rust engine, never from here.
 */
export interface Idea { title: string; body: string }
export interface Knowledge {
  id: 'hyperbolic' | 'spherical' | 'projective';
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
    model: 'Poincaré disk · curvature K = −1',
    summary: 'The whole hyperbolic plane is drawn inside the open unit disk. The boundary circle is infinitely far away: no point of it belongs to the plane, but lines can end on it (ideal points).',
    ideas: [
      { title: 'Lines are geodesics', body: 'A line is an arc of a circle that meets the boundary at right angles, or a diameter. Two points always have exactly one such line through them.' },
      { title: 'Distance', body: 'd(p, q) = arcosh(1 + 2|p − q|² / ((1 − |p|²)(1 − |q|²))). Distances grow without bound near the rim, which is why equal steps look smaller and smaller towards it.' },
      { title: 'Conformal', body: 'Angles are measured as they appear on screen (the model preserves them), so perpendicularity can be checked by eye. Lengths and areas cannot.' },
      { title: 'Isometries are Möbius maps', body: 'Reflections, rotations and translations are the maps of the disk (z → (az + b)/(b̄z + ā), and conjugates) that keep the boundary. The engine builds every transformation from them.' },
      { title: 'Circles', body: 'A hyperbolic circle is an ordinary circle inside the disk, but its hyperbolic centre is not its drawn centre. Circumference 2π sinh r, area 2π(cosh r − 1).' },
      { title: 'Area from angles', body: 'A polygon with n corners has area (n − 2)π − (sum of its angles): the angle sum is always less than a flat polygon\'s.' },
      { title: 'Parallels', body: 'Through a point off a line there are many lines that never meet it. Two of them are the limiting parallels that touch it at the boundary; lines that never meet at all have one common perpendicular.' },
    ],
    missing: 'There are no similar figures of different sizes, so no dilation. Points are kept a small margin away from the boundary and are refused, not clamped, if they would leave the disk.',
    code: 'crates/pnm-core: hyperbolic.rs (kernel), hconstruct.rs (constructions).',
  },
  {
    id: 'spherical',
    name: 'Spherical',
    model: 'Stereographic sphere · curvature K = +1',
    summary: 'The plane you build in is the unit sphere seen through stereographic projection: the origin is the north pole, the unit circle is the equator and the south pole is the one point at infinity. The globe (3D button) shows the same figure on the sphere itself.',
    ideas: [
      { title: 'Stereographic projection', body: 'A plane point p = (x, y) is sent to the sphere point (2x, 2y, 1 − |p|²) / (1 + |p|²). It keeps angles and turns circles into circles, so the picture can be panned and zoomed like any plane.' },
      { title: 'Work on unit vectors', body: 'Every construction is computed with 3D unit vectors; the plane position is only how a point is stored and drawn. The south pole has no plane position and cannot be placed.' },
      { title: 'Lines are great circles', body: 'The shortest path between two points lies on the great circle through them. In the plane these are circles that cut the equator at opposite points, or lines through the origin. Any two great circles meet twice, at antipodes: there are no parallels.' },
      { title: 'Distance', body: 'The angle between two unit vectors, arccos(u · v), in radians: the radius is 1.' },
      { title: 'Isometries are rotations', body: 'Reflections, rotations and translations are elements of O(3). Turning the sphere to put a point at the centre is one of them, so all distances, angles and areas stay the same.' },
      { title: 'Area from angles', body: 'A polygon has area (sum of its angles) − (n − 2)π (Girard\'s theorem, the excess); the whole sphere has area 4π.' },
      { title: 'Poles and polars', body: 'Every point has an antipode and every great circle a pair of poles; the polar of a point is the great circle perpendicular to it.' },
    ],
    missing: 'No parallels and no dilation. A great circle through the south pole is drawn as a straight line. 3D objects other than the globe, SVG/PDF export and GeoGebra export are not offered.',
    code: 'crates/pnm-core: spherical.rs (kernel), sconstruct.rs (constructions and the globe).',
  },
  {
    id: 'projective',
    name: 'Projective',
    model: 'Real projective plane · no curvature',
    summary: 'Projective geometry keeps only incidence: points on lines. There is no distance, angle, circle or "between". The whole plane is shown as a disk whose rim is the line at infinity; the Chart button shows the same document in an ordinary affine chart, and the 3D button shows it on the sphere, where opposite points count as one.',
    ideas: [
      { title: 'Homogeneous coordinates', body: 'A point is a triple (x : y : z) up to scale, a line a triple (a : b : c); the point lies on the line when ax + by + cz = 0. The chart is z = 1, so (x : y : 1) is the plane point (x, y).' },
      { title: 'Points at infinity', body: 'A triple with z = 0 is a point at infinity, an ordinary point of this plane: the direction of a family of parallel lines. The line z = 0 is the line at infinity. In the disk these are the rim points and the rim itself; in the chart, which cannot place them, they are drawn as rings on the rim of the view, in their direction.' },
      { title: 'Join and meet are one operation', body: 'The line through two points and the point where two lines cross are both the cross product of the two triples. Parallel lines therefore meet, at a point at infinity; any two lines meet in exactly one point.' },
      { title: 'Cross-ratio', body: 'Four collinear points have the number (A, B; C, D) = (AC · BD) / (BC · AD), which no projective map changes. Cross-ratio −1 makes C and D harmonic conjugates with respect to A and B.' },
      { title: 'Projective maps', body: 'A map is a 3×3 matrix, defined up to scale. Four points (no three collinear) and their four images fix it completely; the engine solves it with Cramer\'s rule. Lines and incidence are preserved, distances and parallelism are not.' },
      { title: 'Conics, poles and polars', body: 'A conic is the set of points with pᵀMp = 0 for a symmetric matrix M; five points no three collinear determine it. The polar of p is the line Mp and the pole of a line is M⁻¹ times it. Ellipse, parabola and hyperbola are one curve here, told apart only by how they meet the line at infinity.' },
      { title: 'The sphere model', body: 'A point (x : y : z) is the pair ±(x, y, z)/|(x, y, z)| of opposite points of the unit sphere and a line is a great circle, so the plane is the whole sphere with every point counted once for each of its two copies. The equator is the line at infinity, and parallel lines are great circles that meet on it. Build and drag on either side.' },
      { title: 'The disk view', body: 'Look at the sphere from above through stereographic projection from the south pole and keep one point of each opposite pair, the one in the upper hemisphere: you get the unit disk. A line becomes an arc of a circle between two opposite points of the rim; a rim point is drawn at both of its places, because it is one point. Moving a point across the rim brings it back in from the other side.' },
    ],
    missing: 'No distance, angle, midpoint, circle, ray, segment or transformation other than projective maps, and no constraints or 3D objects. Export to image formats and GeoGebra is refused. The disk shows angles and shapes distorted (only the incidences are meaningful), and the chart has no picture of the line at infinity; the disk and the sphere do.',
    code: 'crates/pnm-core: projective.rs (kernel), pconstruct.rs (constructions and the sphere model).',
  },
];
