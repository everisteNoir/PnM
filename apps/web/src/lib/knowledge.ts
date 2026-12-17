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
      { title: 'The Klein disk', body: 'The same plane, drawn so that lines are straight chords: k = 2p / (1 + |p|²). Which points are on which lines, and every distance and angle, stay what they were, but the picture no longer keeps angles, so a right angle need not look like one, and circles are drawn as ellipses. The button in the top bar names the model on screen; click it to turn one picture into the other.' },
      { title: 'The upper half-plane', body: 'The same plane again, above a straight boundary: w = i(1 + z) / (1 − z). Lines are half circles standing on the axis, or vertical lines, angles are true, and the metric is |dw| / Im w, so the same step is longer the nearer it is to the axis. The point z = 1 of the disk has gone to infinity above.' },
      { title: 'The hyperboloid', body: 'In 3D, the button in the top bar lifts the plane onto the sheet z² − x² − y² = 1: the point p goes to (2p, 1 + |p|²) / (1 − |p|²). A line is where the sheet meets a plane through the origin, and distance is the one of space-time, −dz² + dx² + dy². The sheet goes on forever, so only its lower part is shown and a note says how many points are beyond it.' },
      { title: 'The hemisphere', body: 'The third 3D picture: (2p, 1 − |p|²) / (1 + |p|²), on the unit sphere above the disk. Lines are upright half circles, angles are true, and looking straight down shows the Klein chords. The boundary circle is the equator. Points can be built and dragged on either surface.' },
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
      { title: 'The gnomonic view', body: 'The sphere seen from its centre on the plane touching the north pole: g = 2p / (1 − |p|²). Every great circle is a straight line, so the shortest path looks straight, but angles and circles are bent. Only the northern hemisphere fits: the equator is at infinity and what lies beyond it is left out, with a note saying how many points that is.' },
      { title: 'Work on unit vectors', body: 'Every construction is computed with 3D unit vectors; the plane position is only how a point is stored and drawn. The south pole has no plane position and cannot be placed.' },
      { title: 'Lines are great circles', body: 'The shortest path between two points lies on the great circle through them. In the plane these are circles that cut the equator at opposite points, or lines through the origin. Any two great circles meet twice, at antipodes: there are no parallels.' },
      { title: 'Distance', body: 'The angle between two unit vectors, arccos(u · v), in radians: the radius is 1.' },
      { title: 'Isometries are rotations', body: 'Reflections, rotations and translations are elements of O(3). Turning the sphere to put a point at the centre is one of them, so all distances, angles and areas stay the same.' },
      { title: 'Area from angles', body: 'A polygon has area (sum of its angles) − (n − 2)π (Girard\'s theorem, the excess); the whole sphere has area 4π.' },
      { title: 'Poles and polars', body: 'Every point has an antipode and every great circle a pair of poles; the polar of a point is the great circle perpendicular to it.' },
    ],
    missing: 'No parallels and no dilation. A great circle through the south pole is drawn as a straight line. 3D objects other than the globe and GeoGebra export are not offered.',
    code: 'crates/pnm-core: spherical.rs (kernel), sconstruct.rs (constructions and the globe).',
  },
  {
    id: 'projective',
    name: 'Projective',
    model: 'Real projective plane · no curvature',
    summary: 'Projective geometry keeps only incidence: points on lines. There is no distance, angle, circle or "between". The whole plane is shown as a disk whose rim is the line at infinity; the Disk button switches to an ordinary affine chart of the same document, and the 3D button shows it on the closed half sphere it comes from.',
    ideas: [
      { title: 'Homogeneous coordinates', body: 'A point is a triple (x : y : z) up to scale, a line a triple (a : b : c); the point lies on the line when ax + by + cz = 0. The chart is z = 1, so (x : y : 1) is the plane point (x, y).' },
      { title: 'Points at infinity', body: 'A triple with z = 0 is a point at infinity, an ordinary point of this plane: the direction of a family of parallel lines. The line z = 0 is the line at infinity. In the disk these are the rim points and the rim itself; in the chart, which cannot place them, they are drawn as rings on the rim of the view, in their direction.' },
      { title: 'Join and meet are one operation', body: 'The line through two points and the point where two lines cross are both the cross product of the two triples. Parallel lines therefore meet, at a point at infinity; any two lines meet in exactly one point.' },
      { title: 'Cross-ratio', body: 'Four collinear points have the number (A, B; C, D) = (AC · BD) / (BC · AD), which no projective map changes. Cross-ratio −1 makes C and D harmonic conjugates with respect to A and B.' },
      { title: 'Projective maps', body: 'A map is a 3×3 matrix, defined up to scale. Four points (no three collinear) and their four images fix it completely; the engine solves it with Cramer\'s rule. Lines and incidence are preserved, distances and parallelism are not.' },
      { title: 'Conics, poles and polars', body: 'A conic is the set of points with pᵀMp = 0 for a symmetric matrix M; five points no three collinear determine it. The polar of p is the line Mp and the pole of a line is M⁻¹ times it. Ellipse, parabola and hyperbola are one curve here, told apart only by how they meet the line at infinity.' },
      { title: 'The half-sphere model', body: 'A point of the plane is a line through the centre O of the unit sphere, and that line meets the sphere in two opposite points P and −P. So the plane is the sphere with P ~ −P, and it is enough to keep the closed upper hemisphere z ≥ 0. A point with z > 0 is an ordinary point and appears once; a point on the rim z = 0 is a point at infinity and is the pair of opposite rim points. A line is the cut of a plane through O: a half great circle whose two ends are opposite rim points, so it closes up into a circle. The rim itself is the line at infinity.' },
      { title: 'The complete quadrangle', body: 'Four points, no three on a line, are joined in pairs by six lines. Opposite sides (AB and CD, AC and BD, AD and BC) meet in the three diagonal points. The line through two of them cuts a side through the third in the harmonic conjugate of that third point, a fact that needs no distance, only incidence.' },
      { title: 'Why two lines always meet', body: 'Two different planes through O share exactly one line through O. It meets the hemisphere in one point, or on the rim in a pair of opposite points, when the two lines of the plane are parallel in the chart.' },
      { title: 'The disk view', body: 'Look at the half sphere from above: orthographic projection onto z = 0 gives the closed unit disk, with opposite points of its boundary identified. A line becomes half an ellipse between two opposite rim points, and a rim point is drawn at both of its places because it is one point. A point near the rim is far away in the chart, so a point you drag to the rim stops just inside it.' },
    ],
    missing: 'No distance, angle, midpoint, circle, ray, segment or transformation other than projective maps, and no constraints or 3D objects. Export to image formats and GeoGebra is refused. The disk shows angles and shapes distorted (only the incidences are meaningful), and the chart has no picture of the line at infinity; the disk and the sphere do.',
    code: 'crates/pnm-core: projective.rs (kernel), pconstruct.rs (constructions and the sphere model).',
  },
];
