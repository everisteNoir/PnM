# Changelog

All notable changes to PnM are documented here.

## [Unreleased]

### Added

- **Always true**, in the panel of the objects: the figure is tried in 24 other positions, and what held in all of them is listed, such as three heights through
  one point, three centres on one line or six points on one circle. What is so by how the figure is made is left out. Pick one to see it. It is a trial and not a
  proof, in the Euclidean and the hyperbolic plane and on the sphere.
- **Regions nearest to each point** (Voronoi) and **Triangles between neighbours** (Delaunay), under Polygon: choose any number of points and press Enter, or select
  them first and take the tool. They go by the distance of the geometry in use: the Euclidean and the hyperbolic plane, the sphere, planes between them, the normed
  planes, also in a wind, and the Hilbert geometries. They are in the globe and in exports too.
- **A map of the geometries.** Beside the list there is now a **Map**: the nine planes stand in the middle, and a frame round each larger kind, Riemann,
  Finsler and Lorentz, shows what belongs to what. In every tile the same triangle stands in its circle, built by the engine in that geometry. Point at
  one and those it is related to light up, with a line that says why. What is planned is there too, dimmed.
- **Affine.** Euclid without ruler and angles. Drag one of the two arrows and the whole figure follows, as if it were seen at a slant: circles and
  ellipses are one, and what is parallel, a middle or a ratio on a line stays. Tools for the ratio of lengths on one line or on parallels and of areas,
  for the affine map that takes three points to three others, and for the ellipse of Steiner in a triangle. Exports that show a grid have it at the
  same slant. The coordinates of a point are counted along the arrows, so they stay while an arrow is dragged.
- **Moulton.** Falling lines break at the axis. Two points still have one line, but the theorem of Desargues fails. The slider **Bend** goes from
  straight lines to ones three times as steep. See `docs/planes/moulton.md`.
- **Two-holed torus.** An octagon whose opposite sides are glued. The slider **Flat** says how much of its curvature lies in the one corner: none, and it
  is a piece of the hyperbolic plane; all, and it is flat with an angle of 6π there. In 3D it folds into the surface with two holes. See
  `docs/planes/double_torus.md`.
- **Tropical.** The larger of two numbers takes the place of their sum. A line is three rays from one point, two lines always meet once, and five points
  have one conic. Conics and cubics can be pulled by an edge or a vertex, and points on them go along without a jump; the slider **Thin** goes there
  from ordinary lines on logarithmic paper, and in 3D the curve is the edge of a roof. See `docs/planes/tropical.md`.
- **p-adic.** Two numbers are close when their last digits agree. Every triangle has two equal sides, every point of a circle is its centre, and two
  lines can miss each other though they are not parallel. The plane is made of squares in squares, and zoomed in, up to 64 times, smaller and smaller
  ones come in. A duplicate is as large as its original and lands beside it. For p = 2, 3, 5 or 7, and in 3D the tree of digits. See
  `docs/planes/padic.md`.
- **Carry an arrow round.** In the hyperbolic plane, on the sphere and in every curved Riemann space the group Measure has a tool that carries an arrow
  round a polygon without ever turning it. It comes back turned all the same, by just the curvature inside, and the picture shows it on its way.
- **Expanding universe.** A new folder, **Lorentz**, for geometries of space and time. Galaxies stand still and yet drift apart, for space grows under them,
  and you shape by hand how fast. Light cones, signals between two galaxies with their redshift, and both horizons: how far one sees, and what will never
  be seen. In 3D the universe is rolled up and as wide as it is at each time. See `docs/planes/universe.md`.
- **Event horizon.** A black hole stands in the middle and space flows into it, so that light cones lean inwards and past the horizon nothing comes out. A
  body falls in, a clock hovers outside, and the signals between them come ever more slowly until they stop. The slider **Mass** goes down to 0, which is
  Minkowski's plane, and **Penrose** turns the picture into the diagram in which light goes at 45° everywhere. In 3D the cones stand round the hole. See
  `docs/planes/horizon.md`.
- **Laguerre.** Circles and lines go in a direction, and a point is a circle of radius 0. The slider **Grow** lets all radii grow together, and what touches
  goes on touching. Three lines have exactly one circle that goes along all of them, two circles have at most two common tangents, and a tool turns a
  direction round. In 3D a circle is a point as high as its radius. See `docs/planes/laguerre.md`.
- **Car.** A new folder, **Sub-Riemannian**, for geometries where only some ways are open. A place is a car with a heading, which never goes sideways and turns no
  more sharply than on its **turning circle**. Move cars and turn them by hand: the shortest way from one to another follows, forwards only or with
  reverse, and so does the region that is in reach. In 3D the heading is the height. With no turning circle it is Euclid. See `docs/planes/car.md`.
- **Limit sets.** In the inversive plane choose some circles and lines as mirrors: their images in one another, again and again, and the set where these
  pile up. **Repeat a figure** has the mirrors repeat points, circles, lines or polygons of your own instead. **Add a map** puts a
  Möbius map among the mirrors, or takes maps alone. See `docs/planes/limit_set.md`.
- **Origami.** A new geometry, in the folder **Constructions**: the plane is a sheet of paper, and every line is a crease. Its button **Fold** has a tool
  for each of the seven axioms, **O1** to **O7**, on the keys F and 2 to 7: drag what is to land to where it lands, or tap the one and then the other,
  and the paper is folded under the hand. Every fold there is gets found, up to three; each can be tried before it is taken. So paper can cut an
  angle in three and double a cube, which ruler and compass cannot. The sheet is a square, A4, golden, a strip, any rectangle, a triangle, a pentagon,
  a hexagon, an octagon, a circle or one of your own, with a colour on each side. Creases are dashed, in 2D, in 3D and in exports; the sheet tilts
  from the flat view into space and is folded there too. **Where it lands** gives the image of a point. **Show why** draws the parabolas, ellipses and
  hyperbolas that a crease has to touch, with the two equal lengths at the place it touches, and **Trace** makes every fold that brings a point onto a
  line or a circle, with the curve they sweep out. A sheet has no coordinates, so there is no grid, there are no axes and nothing is typed as a
  formula. See `docs/ORIGAMI.md`.
- **Creases drawn by hand.** With **O1** drag across the paper or tap two places. The ends are caught by corners, points, crossings, midpoints and
  edges, with a word that says by what; Alt lets them lie anywhere. Then click the side that is to fold over: as you point at it, it lifts a little,
  and a small arrow shows where it goes. A crease through a crossing or a midpoint follows it when the figure changes. In 2D, in 3D, and through the
  layers of folded paper.
- **A slider for the crease you have just made.** The slider **Fold** is there with the first crease, and folds the last one as far as you like.
  Choose a crease, and it folds that one, whatever else is on the paper; with none chosen it folds everything that is marked at once.
- **Folded paper without its creases.** When the paper is folded its creases hide, and only its edges and faces are seen. The switch **Creases** shows
  or hides them, and is remembered separately for the flat sheet and for folded paper.
- **Mountains, valleys, and the whole pattern folded.** **Mountain / valley** marks a line, or the part of it between two others, and the
  slider then folds all that is marked at once, in 2D with its layers and in 3D. **Vertex check** says whether the paper can lie flat round a point:
  every other angle makes 180° (Kawasaki), mountains and valleys differ by two (Maekawa), and what fails is red until one button puts it
  right. **Two colours** paints the faces so that none is like its neighbour. A presentation can fold the paper as one of its steps.
- **Paper that stays folded, repeated and cut.** With **Keep folded** the next fold goes through all the layers, or as many as you say, over or under
  the rest, and the slider opens it fold by fold; paper that would tear is not folded. **Repeat a cell of creases** fills the sheet with what is
  marked in one cell, so that eight short creases make a Miura fold. **Cut** cuts the folded paper along a line, the smaller part falls off, and what
  is left opens to a star. SVG, PDF, TikZ and PNG show the sheet as it was cut.
- **Creases that stop at an angle.** **Folded by**, in Properties of a crease that is marked, says how far it goes when all is folded: 180° or less. What
  closes flat without such creases closes first, and then they bend what lies beyond them; `.fold` files keep the angle. So the example **Crane** is a
  crane in the end, standing with its wings spread, and there is a second one, **Lonely crane**, that sits and hugs its knees: a star out of a square, folded in half
  four times and cut once, with eight limbs that each go their own way.
- **Crease patterns as `.fold` files.** The menu opens and writes the format that other origami programs share, and says what could not be kept. A
  pattern whose tips are turned inside out, as the neck and the tail of a crane, folds those after the rest, as hands do.
- **A fold is a step of a presentation.** **+ Fold selected** folds the paper along the crease that is chosen and opens it again, and with none chosen
  there is one step for each crease, one by one. The crease comes with its fold. A step can also leave the paper folded; the next one then opens it
  first. While the presentation is open its panel stands beside or below the sheet, not on it, captions stand under the sheet, and the sheet in
  space shows an object no sooner than its step.
- **Folded paper in SVG, PDF, TikZ and PNG.** The sheet is drawn as it lies on the screen: its layers, front and back, and its creases only if they are
  shown. Pictures of one fold at different angles have the same frame, so they can follow each other on slides.
- **Arrows of a fold.** With **Arrows** on in the panel of the paper, the crease that is being folded stays dashed and an arrow goes from each
  thing that the fold moves to where it comes to lie, with a dot where that is a place on a line, as in the drawings of the axioms: from where
  it is now, so a sheet that is folded a quarter of the way shows both. In 2D and in 3D, and in every picture that is exported.
- **Creases and points by what they are.** A crease is called by its axiom and what it brings together, `O2 · A → E`, and a point on a side of the sheet
  says which part of the side is before it, `1/3 of AB`. The right-click menu of a crease folds the paper along it and makes it a mountain or a valley.
- **Six examples of folding**: three folds that solve a cubic, an angle cut in three, thirds after Haga, four creases round a point, Miura-ori and a crane.
- **More solids, and any of them opened to its net.** In flat space there are tools for the tetrahedron, octahedron, dodecahedron, icosahedron,
  cuboctahedron and truncated octahedron on an edge of your own, and **Polyhedron on chosen points** makes the solid that four or more points
  span; move a point and its faces follow. A solid with flat faces that is selected has a slider **Unfold**, which turns its faces about their edges until they lie
  flat, none on another, and back; the right-click menu does it too. A cube or one of these solids stands on the plane of its points,
  whichever way round they are chosen. The geometry **Polyhedra** has the surfaces of nine solids now instead of three.
- **A figure of any geometry on a web page or a slide, with one line of HTML.** **Copy embed code** in the menu copies an `<iframe>` whose address holds
  the whole figure, so no file has to lie on a server. It opens as it was seen: in 2D or 3D, in the same theme, with or without grid and
  axes. `scale` keeps the lines sharp on slides that are enlarged to the screen, and `fold`
  says how far paper is folded. `docs/EMBEDDING.md` has a part on Slidev.
- **The sliders of a geometry in a frame.** Paper has its slider **Fold** there, and a tap on a crease chooses the one it folds; with `controls=1`, which
  **Copy embed code** writes while the panel is open, the other geometries have theirs too: *K* and Time, the norm, the surfaces, the solids. A button
  changes between 2D and 3D. `crease` names the one crease that `fold` folds, and `arrows=1` shows the way it goes.
- **From the plane into space and back without a break.** It takes about a second and a half. First the plane is seen from straight above: its axes
  and its grid become those of space, the negative halves of the axes going back into the origin, and one picture takes over from the other in its
  place. Then the view tilts, the z-axis grows out of the origin, and what is curved rises: the torus and the Möbius strip are rolled up from their
  rectangle, the globe grows out of the plane it is projected to, pottery, wormhole and the hyperbolic surfaces bend up, and a solid is folded from
  its net. In the six lower planes of the table of nine, where each point is two opposite ones in space, one half of the surface bends out of the
  picture, and then the other spreads from the rim they share, or from its middle where they share none. Anti-de Sitter and co-Euclidean make a
  quarter turn in their own plane before that. The way back is the exact reverse. Until the view has changed it can only be watched: mouse, touch,
  wheel and keys do nothing. What the graphics card needs is made ready beforehand, so the first way into space no longer stops for up to half a
  second.
- **Points by their coordinates.** `(1, 2)` or `P = (c - a, b)` in the formula bar makes a point whose coordinates are formulas: of sliders, and of
  what they name in the figure, as `(x(A), 0)`. Properties shows both formulas and takes others. It goes into and out of `.ggb` files. Euclidean plane
  only.
- **A presentation goes on step by step.** While presenting, → plays the next step and stops, ← goes back; Page Down and Page Up do the same,
  so a clicker works, and there are two buttons for it.
- **Inner angles.** The Angle tool gives the angle between two rays, from 0° to 180°, whichever ray is clicked first; Properties
  turns it into the angle that opens anticlockwise, up to 360°, as all were before. The arc, the number beside it and `{α}` in a text
  say the same in every geometry and on the sphere in 3D. Angles of older drawings and of `.ggb` files stay as they are, and an
  inner angle goes into a `.ggb` file with its own size.
- **Names of segments, lines, vectors, circles and graphs on the figure**, turned on in Properties or by a right click; one without
  a name gets the next free letter. The name of a segment stands beside its middle, outside the polygon it is a side of, also when the
  polygon is turned over; that of a line, a ray or a graph stands where it leaves the picture. A name keeps clear of its line, can
  be dragged, and turns with a segment. It is in SVG, PDF, TikZ, PNG and embedded figures, and goes into and out of `.ggb` files.
  In 3D the lines and vectors of space have names too, and **Rename…** in the menu names any object there.
- **Formulas in texts on the figure.** What stands between `$…$` in a text is set as LaTeX, among other words and over several lines, with
  values that follow the figure as `\val{BC^2:2}`. It is drawn on the canvas like the rest: in its place among the objects, in Manim's
  Write, in videos, in embedded figures and in the corner of the 3D view. SVG, PDF and PNG have it as on the screen, TikZ in LaTeX. A formula
  that cannot be read shows as typed, with the reason in Properties. `\$` is a dollar sign, and texts of older drawings keep theirs. LaTeX
  texts go into and out of `.ggb` files.
- **Points moved with the keys.** Tab goes to the canvas and through the points that can be dragged, with a ring round the one it is at, and
  on to what comes next. The arrows move that point, or the selection, by 10 pixels, with Shift by 1, or to the next node of the grid
  while points snap to it; a point on a curve runs along it, and in 3D a point moves in the plane that faces the eye. Holding a key is one
  undo step. A screen reader is told the point's name and place. Embedded figures have Tab, the arrows and Escape too, and nothing else.
- **Sliders with a step.** `n = 3, 1..10, 1` in the formula bar makes a slider of whole numbers, and any step will do. Dragged, typed, moved
  by the keys or driven by a presentation, it stays on its steps and between its ends. Another step can be undone, and `.ggb` files now
  carry sliders both ways.
- **Cylinders, cones, frustums and solids of revolution.** Three tools of space take the centres of the two bases and a radius each, a
  number or a formula of sliders; the fourth turns the graph of a function about Ox, from one `x` to another, by up to 360°, so a slider can
  sweep it out. They are drawn as solids: the outline follows the eye, and what is behind is dashed. Volume and total area are measured, and a point can be
  put on the surface. A graph with a gap or a pole on the way is refused, with the place where it breaks; when a slider leads there the solid goes
  and the view says why. GeoGebra's `Cylinder` and `Cone` of two points and a radius come in from `.ggb` files. Euclidean space only.
- **Derivatives and integrals.** `f(x) = x^2` is called f from then on, and `f'(x)`, `f''(x)` and `integral(f, a, b)` can be used wherever a formula
  is read: in graphs, equations, texts, curves, sliders' formulas and solids. Derivatives follow the rules, not small differences, so the
  second is as exact as the first, and the graph of the derivative of `|x|` breaks at 0. The ends of an integral are any
  formulas, `x(A)` included; one that does not converge is undefined; and `integral(f, 0, x)` is a graph that keeps up with a drag. A function cannot
  be made from itself. Formulas take over the new name of a function they call.
- **The region under a graph,** or between two: click where it begins on a graph, a number or a point, and where it ends. What lies
  below the axis has another colour. Its number is the integral or, with every part counted as positive, the area, and says which; Properties
  also makes it a left, right, middle, lower, upper or trapezoid sum of up to 1000 strips, whose number may be a slider. Lower and upper sums
  take the least and the greatest value on each strip, wherever it is, and **any point ξ** lets you choose the place: one for all strips, which a
  slider can move, another on every strip, or places at random. Dots on the graph show where the heights are taken. A region called S is `{S:3}` in a text. SVG, PDF,
  TikZ, PNG and embedded figures have it. Euclidean plane only. See `docs/LIVE_TEXT.md`.
- **Measures of space in texts.** `{AB}`, `{∠BAC}`, `{z(A)}`, `{area(T)}`, `{volume(T)}` and `{radius(S)}` work for the objects of the 3D view, and
  `{distance(A, P)}`, `{distance(d, e)}`, `{angle(d, P)}` and `{angle(P, Q)}` give what lies between points, lines and planes, skew lines included. The text
  stands in the corner of the 3D view, follows every drag and takes over new names. A name that means something on the plane and in space
  shows `?`, and Properties says why. See `docs/LIVE_TEXT.md`.
- **PDF and TikZ of the 3D view,** and dashed hidden lines in its SVG and PNG as well, as on the screen.
- **Marks for equal, parallel and right.** Properties gives a segment one to three ticks, a line one or two arrows in its middle, and an
  angle one to three arcs; the size of an angle can be hidden while its mark stays. An angle of exactly 90° has a square, which
  angles of older drawings get when asked. Arrows of parallel lines point the same way however the lines were drawn. The marks are only to
  look at, keep their size at every zoom, are in SVG, PDF, TikZ, PNG and embedded figures, and go into and out of `.ggb` files.
- **Figures from a web address, and figures inside other pages.** `?src=` opens a `.pnm.json` or `.ggb` file from the web in
  the app; with `embed=1` as well, only the figure is shown, with its sliders, zoom and a **Reset** button, for an
  `<iframe>`. `view`, `grid`, `axes` and `theme` choose how it is first shown. A figure that is only looked at leaves the
  draft alone, and an embedded one keeps nothing on the device and lets the page around it scroll, by wheel and by finger.
  `docs/EMBEDDING.md` says how to put a figure on any web page.
- **An embedded figure on the colour of its page.** `bg=fcfdff` puts it on that colour instead of black. Lines, letters, the grid,
  the axes and the sliders turn as dark or as light as it takes to read them there, and keep their hue.
- **Angles and texts on the sphere in 3D.** The 3D view of spherical geometry shows the arcs and sizes of angles on the sphere, and
  the texts in its top left corner, where their numbers follow what is dragged. Its SVG and PNG have both.
- **A larger flat sphere in embedded figures:** as large as the frame allows with all points and texts in view, clear of the sliders and buttons.
- **Cones in 3D, and what a plane cuts from them.** Three tools of space: a cone of two nappes from its apex, a point on its axis and
  the angle between them and a generator; a plane through a point, tilted from standing across the axis; and the **Dandelin
  spheres**, which touch the cone along a circle and the plane at a focus. Both angles take a number or a formula of sliders.
  Intersect gives the section of a plane and a cone (circle, ellipse, parabola, hyperbola, or the lines and the point of a plane
  through the apex), on which a point can run, and where a generator meets a circle. A sphere goes when the circle it touches
  leaves the cone that is drawn. While a slider moves such a figure the view keeps its size, and its texts stand in the top left
  corner. Euclidean space only. See `examples/dandelin.pnm.json`.
- **Equations that follow the points of the figure.** An equation or an inequality can use what a text with values can: `MF`,
  `∠BAC`, `area(ABC)`, `x(M)`, as in `x^2 + y^2 = (MF/MH)^2*(x + 2)^2`. Its curve follows them as they are dragged, renaming a
  point renames it there, and deleting it deletes the equation. What the formula bar understood before means what it did. Where
  something in the equation is not defined, the curve fades out until it is again. A function knows no points, so
  `y = MF*x^2` is kept as an equation. GeoGebra files get the numbers of the moment, and say so. See
  `examples/conic.pnm.json`.
- **Points on the curve of any equation.** The Point tool puts a point on it, which stays at the place of the curve nearest to where
  it was dropped, also while an ellipse turns into a parabola and a hyperbola. It has no tangent and no locus yet.
- **Where graphs meet.** Intersect takes the graph of a function, with another graph or with a line, a ray or a segment, vertical
  ones too. Of two polynomials all the points are made at once, from left to right. Of other functions, such as `sin(x)`, each
  click makes the point nearest to it, which stays the nearest one as sliders move the graph. Where the graphs no longer meet
  the points fade out, and they come back. GeoGebra files keep them, both ways.
- **Values in a text.** What stands between braces is worked out from the figure and changes as it is dragged: `a² = {BC^2}`,
  `{∠BAC}`, `{area(ABC):2}`, `{x(A)}`, sliders, functions, and formulas of all these. What has no value shows as `?`, and
  Properties says why. Renaming an object renames it in the texts, and SVG, PDF, TikZ and PNG have the numbers of the
  screen. Texts of older projects say what they said. See `docs/LIVE_TEXT.md`.
- **Inequalities in x and y**, typed where functions are: `x + 2y <= 4`, `y > x^2`, or a system such as
  `x >= 0, y >= 0, x + y < 5`. What they have in common is hatched and what is left out has red crosses; the border is solid
  where it belongs to the region and dashed where it does not. Sliders may stand in them. The new tool **Corners of a
  region** puts points on the corners of a polygon. Exports have the same region and texture.
- **Points, tangents and secants on the graph of a function.** The Point tool puts a point on a graph, along which it can be
  dragged, and Tangent takes it. Where the function has no value the point is undefined, and where it has no derivative
  (`abs(x)` at 0) there is no tangent. A line through two points of the graph turns into the tangent as they meet.
- **Vector operations**, in a group of their own: the sum as a parallelogram or tip to tail, a vector times a number, the projection of
  one onto another, and the dot product. The results follow the vectors. The zero vector is drawn as a small ring.
- **The factor of a dilation or a multiple may be a formula of sliders**, such as `k` or `2k`.
- **Sliders are made by typing** `k = 2`, or `k = 2, 0..3` with their ends, in the formula bar of the Function graph tool; the × beside one
  removes it, unless a formula needs it. Both can be undone.
- In the command palette, names that begin with what is typed come first.
- **Riemann: the plane round black holes**, in the Geometry table. Lines are rays of light, bent by each hole or swallowed
  by it, and distances are the time light takes, after an exact solution of general relativity. Choosing it keeps the
  figure, puts a hole in the view and lets the plane bend round it. A slider sets the masses, the **Black hole** tool adds
  up to 8, and **Light fan** sends rays past them. With points, lines, circles, polygons, angles and measures, a grid of
  light, a bright photon ring and, in the Space theme, stars that are seen beside where they stand. Two examples are in the
  menu; see `docs/RIEMANNIAN.md`.
- **Riemann: a wormhole and a round torus**, beside the black holes: two planes joined by a neck, and the torus of space,
  curved like a ball outside and like a saddle inside. The figure stays on the plane as it turns into them; each has a
  slider for its size, and can be coloured by its curvature. In 3D the surface is glass, with the figure, its measures,
  angles and texts on it; points are placed and dragged there. **Twist** turns the wormhole into
  a helicoid without changing any length on it. Two examples are in the menu.
- **Symmetry: a kaleidoscope for the sphere, the plane and the hyperbolic plane.** The switch beside the curvature slider
  puts the figure between mirrors and repeats it without end. Two sliders choose the pattern (polygons of p sides, q at
  each corner), and the plane bends to the curvature it needs. Any copy can be dragged, and all the others follow. With
  the mirrors or with their turns only, on tinted tiles or without them. The copies cover the ball and the hyperbolic
  surfaces in 3D too, and are part of SVG, PDF, TikZ and PNG exports. Two examples are in the menu; see `docs/SYMMETRY.md`.
- **Inversive geometry: circles, lines and Möbius maps**, in the Geometry table. Infinity is a point like any other, and a
  line is a circle through it. With tools for the circles that touch three others (up to 8), the circle at right angles to
  three, chains and packings of circles, the inverse of a point or a whole figure, Möbius maps from three pairs of points
  and complex cross-ratios. The **Flow** slider carries the whole plane between two poles, along circles or spirals, and in
  3D the plane is the Riemann sphere: turn the ball, and the picture in the plane changes with it. Two examples are in the
  menu; see `docs/INVERSIVE.md`.
- **The shape of distance in the normed planes and in Hilbert geometry.** With the grid on, circles at equal steps spread out
  from the middle, or from the point that is selected, and follow it as it is dragged: diamonds, squares, hexagons, or the
  polygons of a domain. A Hilbert domain has a grid of its own, whose lines crowd towards the edge without end.
- **Arcs, sectors, half circles, tangent lines, loci and constraints on the torus, the Möbius strip and the Klein bottle.**
  They go over the sides like everything else, in 2D and in 3D, and a constrained distance is the shortest way round.
  What a figure of the plane is held to comes along when its plane is glued, and what cannot be kept there is named first.
- A polygon on the torus, the Möbius strip or the Klein bottle whose sides go round the surface, and so enclose nothing, is no longer
  drawn as if it lay on the plane.
- **Minkowski spacetime has a 3D view**, like the other planes of the table: two flat sheets, on which each event is a
  pair of opposite points. Points, lines, light lines, polygons and hyperbolas are shown, and it is built on with the
  plane's own tools.
- **Measurements, angles and texts in the 3D view of the Cayley–Klein planes**, spacetime included. A dimension line and the
  arc of an angle are the same size wherever they are on the surface. Each point is two opposite points there, so the words
  are written at the one nearer the eye, and move to the other as the view turns.

- **Another picture of the Cayley–Klein planes, with true angles.** The button beside the geometry changes between the chart, where
  lines are straight, and a conformal picture, like the Poincaré disk of the hyperbolic plane, for the other planes with K ≠ 0. Light
  lines keep their slope there, grid and axes bend, and a line that leaves over the rim comes back on the other side. Points
  are placed and dragged in it, and the picture turns smoothly from one to the other. Exports show the one on the screen.
- **Points at infinity in the Cayley–Klein planes.** Lines that are parallel in the chart meet there, and lines, circles and
  measures use the point like any other.
- **Points on arcs and sectors of the Cayley–Klein planes, and on Galilean circles**, and intersections with those arcs.
- **Hyperbolic space in 3D.** The list of 3D models of a hyperbolic document has **3D space**, the whole of hyperbolic space in the
  Poincaré ball, which had been taken out of the app. It has nearly all tools of flat space now: new are pyramids and cubes, circles, arcs
  and sectors, lines and planes perpendicular to one another, bisectors, tangents to a sphere, and the areas, perimeters and volumes of
  what is built. In place of one parallel through a point there are the two **limiting parallels**, which meet the line at infinity; the
  angles of a cube are below 90° and get smaller as it grows. Drawings that have objects in space open in it.

- **A circle that is swept while the app loads,** about the origin, as far as the geometry engine has arrived. When the app is ready it closes and
  shrinks into the dot at the origin, and the axes and the title grow out from there. It is there as soon as the page is, before the scripts and
  the style sheet, and has the colours of the theme. `?skip` in the address leaves it out, for tests; links to a figure, embedded figures and
  benchmarks never show it. The letter O beside the origin is gone.
- **Shape the space with your hands.** The unit circle of a normed plane and the domain of a Hilbert geometry have faint dots on them that light up as
  the pointer comes near. Drag a corner, pull out the middle of a side to make another, push a corner in to be rid of it; on an ℓp circle one dot on
  the diagonal changes p. Circles, distances and the grid follow at once, the points stay, and one drag is one undo step. The shape stays convex: a corner
  that can go no further slides along the limit. It takes the place of the **Drawn** norm and of **Selected polygon**; drawings made with them still open,
  and can be shaped on. See `docs/NORMED.md`.
- **Wind in a normed plane.** Drag the middle of the marked unit circle off, and distance is the time of a journey in a steady wind: shorter with it
  than against it, with circles carried off like rings on a stream. A perpendicular is the quickest way to the line, a bisector the places
  reached at the same time from two points. **Still air** lets it die down. The example *There and back in a wind* shows it.
- **Polyhedra**, among the spaces of Riemann: the surface of a box, whose edges you choose, a regular tetrahedron or a regular octahedron, cut
  open and laid flat as its net. A line goes straight on over every edge, and where the net ends it goes on from the edge that is glued there;
  pointing at a cut edge lights up its partner. A segment takes the shortest way of all, over whichever faces that leads, as for the ant
  on the box. In 3D the net folds itself up from the ground to the solid with the figure on it, and the **Fold** slider lays it flat again without
  changing a length. Two examples: Dudeney's spider and fly, and a triangle with three right angles round a corner.
- **Spherical space**, the 3-sphere, in 3D beside the globe (the *Model* button). A straight line comes back to where it began, a plane is a
  sphere, two planes always meet, and nothing is farther than half a turn away. The **Turn** slider brings the far half of the space near. It has
  the tools of hyperbolic space: points, lines, planes, spheres, circles, polygons, pyramids, cubes, tangents, bisectors, reflections, rotations,
  translations, and lengths, angles, areas and volumes. The figure of the plane lies in it and can be dragged there. The example *Four corners, all
  of them right* shows a tetrahedron sixteen of which fill the space.
- **The finite plane**, in the Geometry table: the coordinates are whole numbers mod a prime p, so the p² dots of a square are all the points
  there are. A line leaves the square on one side and comes back on the other, passes exactly p of them, and meets every line that is not
  parallel to it once; a circle is a pattern of dots. A slider chooses p from 3 to 23. **Quadrance**, the square of the distance, takes the place
  of lengths. In 3D the square is rolled up into a torus, where every line is one closed curve. Two examples: seven parallels that have every
  point once, and three heights that meet. See `docs/FINITE.md`.
- **A 3D view that stands clear of the panel.** While the geometry panel is open in 3D, the scene moves up into the room that is left.
- **A potter's wheel**, among the spaces of Riemann (**Pottery**): the plane is a surface turned about an axis, and its outline is yours to shape. Drag the dots on
  the outline in the panel, or on the rim of the body in 3D; pull out the small ones between them for more. Lines, circles, angles and areas follow at
  once: over a bulge lines come together again, at a neck they drift apart. Cone, bowl, bell, vase and horn to begin with, and a slider that rolls the
  surface out into the flat plane. See `docs/RIEMANNIAN.md`.
- **The dual of a projective figure**: the switch **Dual** in the panel of the projective plane draws a line for every point and a point for every line,
  thin and in rose, in the chart, the disk and on the half sphere. Points on one line have lines through one point, and the points of a conic lines that
  touch another. It follows the figure while it is dragged and is no part of the document. The example *Points and lines change places* shows it.
- **Cosmic strings**, among the spaces of Riemann: a flat plane where a part of the full turn is missing round each string, as in a cone of
  paper. Light that goes by on both sides crosses behind it, so a thing there is seen twice, and a triangle round a string has 180° and what
  is missing. Up to 8 strings stand at free points and can be dragged; a slider sets the angle. See `docs/RIEMANNIAN.md`.

### Changed

- **Examples** are in the same folders as the geometries, each with the icon and the name of its own; the folder of the geometry you are in is open. An example
  says what it shows and what to drag when it opens.
- The command palette (`Ctrl K`) finds every geometry and every example by name.
- **The list of geometries is in new folders:** Riemann goes from place to place and Finsler from direction to direction, then come those
  without lengths, those of other numbers, and the constructions. In each folder they go from the nearest to Euclid outwards. What was called
  Hexagonal is now **Shaped norm**. Old drawings open as before.
- **An embedded figure hides its buttons and sliders** until the mouse comes to the foot of the frame, or a finger taps there. They fade in, stay while
  they are used, and fade away. This goes for the frames that are on web pages already.
- **The geometry button is always there,** in 3D and in the curved planes too, and so is the list of all geometries behind it. From space the
  figure is laid flat first and then takes on the geometry that is chosen.
- **Pyramids and prisms are easier to make.** The base ends when its first corner is chosen again; then choose the apex, or click beside it, and it is
  raised over the middle of the base and can be dragged up and down at once. In spherical space, where every click falls on one plane, this used to give a flat one.
- **In a finite plane the points that a line or a circle is made of are open rings** in the colour of the curve, those of a circle larger than those of
  a line. Filled and bright are only the points you place. It is the same in 3D and in exports.
- **The panel of the polyhedra is as small as that of the paper.** The solids and the edges of the box are unfolded from the name of the solid, in the
  place of the slider **Fold**.
- **One toolbar for every geometry.** It is the toolbar of the Euclidean plane with what has no meaning in a geometry taken out and what only
  that geometry has put in: at the end of a family, below a thin line, or, for black holes, in a family of its own at the end. A tool that two
  geometries share is in the same place in both. Each page of the guide starts with one line that says what is missing and what is new.
- **Tools that were missing for no reason are there now:** a circle by its radius, a segment by its length, medians and the foot of a
  perpendicular in the normed planes and among black holes (the first three in Hilbert geometry too), the half turn of a normed plane, medians
  and feet on all nine planes, feet on the elliptic plane, texts and segments of a given length on the torus, the Möbius strip and the Klein bottle,
  and perspectivities and involutions of the projective plane.
- **What cannot be used is not shown.** Buttons used to go dim. The axes, the grid, the choice of a model at K = 0, the geometry button in 3D,
  **Snap to grid** and **Export GeoGebra** now fold away where they do nothing, and their lines in the menus and their keys go with them. The buttons
  beside them slide into the room. Whether the grid and the axes are on is remembered for when they come back.
- **K, Time and the p slider keep all lengths of much larger figures.** They used to in figures of up to 16 points; now in
  figures of up to 250 points and 400 lengths. Points move as evenly as before, and what does not fit is counted as before.
- **The Time slider reaches all nine planes.** It stands beside K wherever the table of nine does, also in the hyperbolic,
  Euclidean and spherical plane. Dragged to +1 a plane of the lower rows becomes the one above it, and dragged down it goes back, with
  the figure, its lengths and the picture as they are at that moment. Such a drag is one undo step.
- **The Klein disk has a grid,** of straight lines as far apart as those of the Poincaré disk, and it bends with it from the one
  model into the other.
- **The tools of 3D space are grouped by what they make:** lines, planes, circles, solids (the spheres among them), and the cone with
  its sections. The bisector plane and the tangent plane are with the planes. On the hemisphere and the other surfaces of the hyperbolic
  plane the toolbar has the cube and the pyramid too: choosing one goes to the 3D space, tool in hand. **Customize the toolbar** lists
  the tools of the view that is open.
- **The ball of hyperbolic space, and the spheres in it, look like the spheres of flat space** in the Space theme: glass under a finer
  grid, instead of a few bare lines.
- **A shorter menu.** The examples are one row, which unfolds into the list when it is clicked.
- **Every geometry is in one list,** beside the table of the nine Cayley–Klein planes, in folders by the larger kind it belongs to:
  **Riemann** (black holes, wormhole, pottery, cosmic strings, polyhedra, torus, Möbius strip, Klein bottle), **Finsler** (ℓp, hexagonal,
  Hilbert) and **Incidence** (projective, inversive, finite). The folders are closed at first and stay as they are left; that of the
  geometry in use is open. The list scrolls and opens at that geometry, whose name is on the button. In 3D it has the surfaces that can be seen there. It is one tap from any geometry to
  any other; there is no **Riemann** or **More** to open first, and the row of spaces in the panel is gone, which is lower now.
- **Every grid comes and goes in one manner.** In the Space theme it goes out from the origin like a ripple with a soft, brighter front; in
  the Manim look each line draws itself from its middle to both ends, those near the origin first. That is so when it is switched
  on or off, when one geometry, model or theme takes the place of another, when the square grid gives way to the polar one as K
  passes 0, and in 3D for the floor and the grid on a surface. No grid is cut off by a hard circle on its way any more.
- **One grid all the way from one model to the next.** When a disk, a sphere or a Cayley–Klein chart turns into another model, its grid turns
  with the figure instead of going away and coming anew. The upper half-plane, and the elliptic plane seen from its middle, have a grid too.
- **Bending flat from any model is one movement.** From the Klein disk, the upper half-plane or the gnomonic view the figure no longer jumps
  at K = 0, the camera arrives together with the plane, and undo goes back the same way.
- **The Time slider closes to the side when Symmetry is switched on,** while the panel narrows, and opens again from there. The first
  kaleidoscope comes without a halt.
- **The 3D scene changes its size smoothly** when a figure grows or shrinks, and the cells of its floor halve little by little, as those of the
  grid of the plane do, instead of jumping from 1 to 2, 5 and 10.
- **Sliders, scrollbars, lists and boxes look the same in every browser.** Each mark of a slider is a tick where the handle stops, with
  its number right under it. What scrolls has a thin bar over its edge that takes no room, and dissolves at the end that goes on.
- **No panel lies over another.** On a tablet and in a small window the list of objects, the timeline, the functions and the sliders of
  the drawing stand above the panel of the geometry; on a phone that panel makes way for them and comes back when they close or its
  button is pressed. The bar of formulas fits a phone, a long name of a model no longer covers the menu button, opening an example no
  longer pushes the page up, and the caption of a presentation keeps clear of the panels.
- **The torus, the Möbius strip and the Klein bottle are Riemannian spaces** like the black holes and the
  wormhole, in 2D and in 3D. The **Shape** list is gone. There is one torus, with a switch between **Flat** and **Round**
  that leaves every point in its place in the rectangle, and one page in the guide for all of these spaces.
- **Hilbert geometry no longer offers the disk**, in which it is the hyperbolic plane. A drawing made in the disk still opens
  in it, Funk's distance included.
- The cells of the Geometry table have their picture and name in the middle, and the whole table shows without scrolling in
  a window 700 px high.
- Choosing another domain, another unit circle, or Funk's distance instead of Hilbert's changes the shape smoothly from the
  one to the other, circles and all, as one undo step.
- A Hilbert domain can be looked at from much nearer, up to 16 times the size that fills the window.
- **The 3D view of the Cayley–Klein planes goes on without end.** The surface used to stop at a hard edge; now it, its
  grid and the lines on it run far out and dissolve. The lines of the grid are evenly spaced along the surface, and the
  Co-Minkowski plane has a grid of its straight lines and profiles.

### Performance

- Scenes in space with very many lines are drawn on the graphics card, in one stroke for all lines that look alike: the limit set, the packing of circles, and
  the finite and the p-adic planes.
- A limit set whose mirrors overlap is worked out faster, and what falls on the same pixel is drawn once.
- **Folding paper is lighter.** What of the figure lies on which part of the paper is found once and kept until the drawing changes, and creases that
  are hidden are not worked out. The engine takes about a quarter of the time for each frame of a fold, and the picture is the same.
- **Dragging K and choosing a geometry are smoother in Firefox.** Every grid is drawn by the graphics card now, with the wave it comes and goes
  with, instead of being cut into thousands of pieces on the processor for each frame. In a window as large as the screen, frames lost in a drag
  of K fell from about 27% to 8%, and those in the second after a geometry is chosen from about 45% to 20%. The picture is the same.
- **Firefox no longer drops to 30 frames a second at times.** It moved the canvas from the graphics card to the processor when too much on it was
  painted with gradients, as the dark edge of the screen was, and from then on every frame waited 20 ms for the lines to be copied onto it. The
  edge is painted without gradients now, and nearly nothing is copied: the lines, the words and what lies under them are canvases of their own, which the browser
  lays over each other, in 2D and in 3D. The picture is the same. With 1,000 objects, and on screens of twice the resolution, zooming is smoother in
  Firefox as well.
- **Hyperbolic space is quick to drag in:** the many small faces of its bent planes and solids reach the page as numbers instead of text, and
  the ball itself is worked out once instead of in every frame.
- Moving K or Time over a figure takes the solver about half the time it took: how a length changes with its ends is a formula now,
  where it was measured eight times.
- **The first visit to the web app downloads less:** the engine is 14% smaller (7% compressed), since it had several copies of the code that
  reads 3D objects.
- **The solver behind constraints and bending works with the size of a figure instead of its cube.** It takes a figure apart into
  the pieces that hang together, and leaves out of its equations what they do not name. Moving K or Time
  over 200 objects takes about 8 ms of work a frame and over 400 about 13 ms, with all lengths kept, so it stays within a
  frame of the display.
- **Dragging and orbiting in that view take a fraction of the time**, and keep up with the display with a few dozen
  objects. The grid is made once for each plane instead of on every move of the pointer, with corners only where it
  bends; its lines and those of the figure are drawn by the graphics card, and reach the page as numbers, not as text.
- In every 3D view the scene is read once for each move instead of twice, and the flat drawing behind it, which is out of
  sight, is no longer drawn.

### Fixed

- Numbers in space can be read where a line runs behind them, and in the tree of the p-adic plane a distance stands where the branches part.
- On the Manim globe a filled figure that reaches behind the ball ended in teeth. It now ends where the ball does.
- The area of a circle that goes round a black hole was a number far too large. It is now that of the ring between the circle and the hole, whose inner edge
  is drawn too.
- With a panel open, the surfaces of the 3D view lay lower than the lines on them.
- In the Manim theme the prime of a name such as A′ is small and raised; it was as large as a letter.
- A name hidden in the plane is hidden on the Riemann sphere too.
- Conics through five points or given by an equation were missing in exports.
- Menus give the key that fits the view, **0**: **F** takes a tool. It works in 3D too.
- On a sheet of paper the menu no longer offers **Functions & equations**, which are not drawn there.
- The row **Examples** of the menu had a switch beside its number, which switched nothing.
- The globe opened in 3D while the copies of a figure were still spreading, or their tiles fading, came out tiny in the middle of the
  screen. It now has its full size at once.
- In 3D the buttons **Done** and **Cancel** of a tool stand above the panel at the bottom instead of over it.
- A folder in the list of geometries that is opened near the end of the list is brought into sight; its rows used to open below the edge, so that nothing
  seemed to happen.
- **The words under the sliders no longer run into each other.** A name stands under its number, not beside it: *0 Minkowski* used to touch
  *Anti-de Sitter +1*, and *0 Newtonian* touched *+1 rotation*.
- **A phone held sideways has its own arrangement.** The panel of the geometry stands at the right and the figure is centred beside it; it used
  to lie over the toolbar. On phones down to 320 pixels wide all buttons at the top and at the bottom are on the screen, and the list
  of geometries stays on it when the phone is turned while the list is open.
- **The panel stays as high as it is while Time leaves +1.** The Symmetry switch, which the planes there do not have, dropped into a row of its
  own before it was gone.
- **A plane of the lower rows dragged to Time = +1 got stuck.** The figure could fall outside the hyperbolic or spherical plane it had
  come to, where circles were gone and points hollow, until that plane was chosen in the table.
- **The page and its geometry engine always belong together.** After an update a browser could run the new page with the engine of the old one,
  kept in its cache, and a function was missing. The addresses of both engine files now carry a hash of what is in them. WebKit,
  which Safari is built on, fetched the engine twice at every visit; now it does so once.
- **A figure of a normed plane opens framed by its points.** It was shown several times too large, with most of it off the screen.
- **Texts keep their place when the plane bends.** They were drawn together near the middle of a hyperbolic or spherical plane that a
  figure was bent into; now a text goes with the place of the plane it stands on, and one that belongs to a point stays beside it. In 3D a
  text of the conformal picture of a Cayley–Klein plane stands at the place it has in 2D.
- On touch screens the names of the models on their button (Chart, 3D space) ran over its edge, and at some widths the hint of the 3D
  view lay under the zoom buttons.
- In spacetime and the other planes with light through the origin, the names of points stood a little to the left of their place.
- Coming back from the 3D view, the plane was blurred and a little off its place until the pointer moved.
- TikZ files with a point in the colour of the theme can be compiled: they named a colour that LaTeX does not know.
- A saved SVG, PDF, TikZ or PNG of a flat figure has room for its texts, which were cut off when they stood outside its points.
- A short presentation recorded as a video came out empty while the browser was still starting its encoder.
- **A project in which two points stand on one spot opens again** when a line, a segment or a vector runs between them. It was
  saved, but refused when it was opened.
- A point on a line, a circle or another curve can be dragged along it.
- A drawing is framed with its texts when it opens and by **Fit to view**; those beside the points used to be cut off.
- Moving a slider moves everything that hangs on it, not only the graphs, and undoing a change of curvature or of plane no longer
  puts the sliders back.
- **In an embedded figure, pressing on the name of a point drags the point.** It used to move the name and leave the point where it
  was. Names stay in their places there; in the app they are still moved by dragging them.
- A dragged point no longer sticks to lines and circles that are hidden, by themselves or with their layer. In 3D the same goes for
  planes and points.
- On the Möbius strip and the Klein bottle, the header of the panel at the bottom no longer runs out of it on both sides,
  and the rectangle and the words under it stand between the tools and the panel instead of behind them.
- The names of the geometries at the top of the guide no longer run out of their buttons, nor the tip of its own button out
  of the window.
- A Hilbert domain stands between the tools and the panel at the bottom instead of partly behind them, in windows of any
  height.
- Redo is no longer lit when a new canvas is begun by choosing another geometry, or a file or an example is opened, after
  something was undone: there was nothing it could bring back.
- Entering the Galilean and the hexagonal plane for the first time no longer stops the picture for a moment, and a norm or a
  domain on its way to another shape is drawn once a frame instead of three times.
- Zooming in on a Hilbert domain made it smaller at first.
- Circles in a polygonal Hilbert domain have their exact corners, which were slightly cut off.
- Circles, conics and arcs on those surfaces are smooth, and have no gap where the flat chart is infinitely far away.
- **A saved drawing with an angle between two lines opens again:** the file was written, but opening it, and the draft kept
  in the browser, was refused.
- In the 3D view of the Galilean plane, a figure a few units wide no longer dissolves with the far part of the sheets: they
  are shown in a unit that fits it.

## [0.4.0] — 2026-12-23

### Summary

- One plane of any curvature, with the nine Cayley–Klein planes, normed planes, Hilbert and Funk geometry, Minkowski spacetime and glued surfaces beside it.
- Lines, curves and points are drawn by the graphics card, so a drawing of 1,000 objects moves with the display.
- Two themes, Space and Manim; selections that move as one; coordinates that can be typed; names of points that can be placed.
- Projects saved by 0.3.1 open unchanged. Older builds refuse a project that uses what is new here.

### Added

- The web app has an **icon**, "P&M", in the browser tab.
- **Move a selection as one.** Drag any object of a selection in the Euclidean plane and the points all of it is built from move together, as one undo step; with grid snap on it goes by the grid. Points that are fixed or on a locked layer stay, and the app says how many.
- **Type the coordinates of a free point** in Properties: it glides there and everything built on it follows, as one undo step.
- **Names of points can be hidden and placed.** Drag a name to where it does not get in the way, or hide it from the right-click menu or Properties. SVG, PDF, TikZ and PNG exports draw it there, and `.ggb` files keep it both ways; the names GeoGebra hides now stay hidden on import. Older builds refuse a project that uses this.
- **Ellipses and hyperbolas from two foci in the nine Cayley–Klein planes and Minkowski spacetime.** They are measured with the distance of the plane, so they change shape with K and Time as a circle does. Where the point is not measured alike from both foci there is no such curve, and the status line says why. Points can be put on them, on conics through five points, and lines and circles meet them.
- The **conic through five points** is also offered in Minkowski spacetime.
- **Manim theme:** a picked, let go or hovered object turns yellow and a little thicker, and back, over a moment on Manim's smooth rate, instead of changing at once, and no light runs along it. In 3D the floor is a faint cream grid, and new and deleted objects come and go like Manim's Create and FadeOut. A **Manim scene** export preset writes SVG, PDF, PNG and TikZ on white paper, like every export, with each kind of object in darker shades of the theme's colours so they read on white.

- **A measurement is picked by its number.** Clicking or right-clicking the number of a length, distance, area or other measurement on the canvas selects it, as the Objects tab does, and its style has a **Text size** (8–40 px) besides its colour. The size is saved with the document and kept in SVG, PDF and TikZ exports.

- **A right-click menu and Duplicate in the 3D view.** Right-clicking an object of space offers Duplicate, Hide and Delete; on a globe or a surface it offers the plane's object menu, and on empty space the menu of the view. `Ctrl D` duplicates the selection in 3D too: the copy takes what it is built from along, sits a little to the side and moves on its own, as one undo step. A right drag still turns the view and opens no menu.

- **Customize the toolbar** (menu or command palette): untick a tool to take it off the toolbar, move tools up and down within their family, and **Reset** to go back. The arrangement is kept on this device; a hidden tool still answers to its shortcut and to the command palette, and Move always stays.

- **Hyperbolic space does more.** In the 3D ball a line now meets a plane or a sphere, two planes meet in a line, a point can be held on a line, segment, ray, plane or sphere and slid along it, and a point can be reflected in a plane, turned about a line or carried along a line from one point to another. Distances, lengths, angles, perimeters, areas of polygons and spheres, radii and volumes of spheres are measured as hyperbolic space counts them: a triangle's area is what its angles fall short of 180°.
- **Hyperbolic conics take part in constructions.** An ellipse, hyperbola or parabola of the hyperbolic plane can now be crossed with a line, a circle, a horocycle or hypercycle, or another conic, carry a point that slides along it, and have a tangent at that point.
- **Conics through five points on the sphere and in the elliptic plane.** On the sphere the conic is two opposite ovals; in the elliptic plane it is one. Every conic there, by five points or by foci, can now be crossed with a line, a circle or another conic, carry a point, and have a tangent at that point.
- **Arcs, sectors, tangents and loci in the elliptic plane.** An arc measures its share of the circle's length, and a sector its share of the area. A tangent from a point outside a circle touches it, and that tangent touches the opposite circle too. A locus that goes over the rim is cut where it comes back on the other side, not drawn across the disk.
- **A 3D view of every Cayley–Klein plane** on its quadric: the sphere, the hyperbolic bowl, and the hyperboloids of de Sitter and anti-de Sitter. Each point is a pair of opposite points, so the time-like lines of anti-de Sitter visibly close up round the waist. You can build on it with the plane's tools.
- **Rotations, translations and parallels** in the Cayley–Klein planes. A rotation turns by the plane's own angle: a turn, a rapidity or a Galilean shear. A translation moves along a line by an interval; it is built from two half-turns, so it works in all nine planes. At K = 0 a line has one parallel through a point. Wherever the absolute has real points, two limiting parallels run from the point to where the line meets the absolute.
- The **conic through five points** works in every Cayley–Klein plane. The chart is a projective plane, so it is the same conic whichever cell the plane is in.
- The **area** of a polygon is measured in every Cayley–Klein plane, not only at K = 0. It is the integral of the chart's area element, so in the hyperbolic and elliptic cells it agrees with the angle defect and the spherical excess.
- Four new **examples** in the menu: **The twin paradox** in Minkowski spacetime, where each worldline measures its own proper time; **One triangle, nine planes**, a measured triangle to carry across the Cayley–Klein planes with the K and Time sliders; **Light in de Sitter space**, with a time-like and a space-like interval and a circle that is a hyperbola; and **Circles of a normed plane**, three taxicab circles that round off and square up as p moves.
- **Normed planes.** Beside the Geometry table, *Normed planes* now opens planes whose distance is a norm other than the Euclidean one. **ℓp** has a **p** slider from 1 (taxicab: circles are diamonds) through 2 (Euclid) to ∞ (Chebyshev: circles are squares), and the lengths drawn keep their measures while it moves. **Hexagonal** has the norm of a hexagonal grid. **Drawn** turns the selected polygon into the unit circle, mirrored through its centre so it is symmetric. Lines, segments, rays, midpoints, intersections, parallels, circles, compass circles, centres, polygons, translations, dilations, text and the measures of distance, length, perimeter, radius, area and slope all work. Perpendicular means nearest (Birkhoff), and the perpendicular bisector is the curve of points equally far from both ends. The figure exports to SVG, PDF, TikZ and PNG.
- **Hilbert and Funk geometry**, under *Other geometries*: the inside of a triangle, square, hexagon, disk or selected convex polygon, measured by the cross-ratio along each chord. In the disk this is the Klein model of the hyperbolic plane. A switch gives Funk's one-way distance instead. Points, chords, segments, rays, midpoints, intersections, circles, centres, polygons and the measures of distance, length, perimeter and radius all work; a point outside the domain is drawn hollow. The guide and the docs (`docs/NORMED.md`) have a page on both.
- **The nine Cayley–Klein planes.** The Metric list beside the curvature slider becomes a **Geometry** table of nine planes: one for each way of measuring distance (K < 0, = 0, > 0) and angle (a turn, a Galilean shear or a Lorentz boost). Hyperbolic, Euclidean, sphere and Minkowski are the planes already there; **Galilean**, **co-Euclidean**, **co-Minkowski** (the Newton–Hooke spacetimes), **de Sitter** and **anti-de Sitter** are new. A **Time** slider moves the plane from rotation through Galilean to relativistic, and the light lines lie down and stand up again with it; both sliders keep the lengths drawn as they measured, moving the points as little as they must, and say how many the new plane has no room for. A chosen point shows its light cone; an **Absolute** switch draws the conic that distances are measured against. Points, lines, segments, rays, midpoints, perpendiculars, circles, polygons, angles, reflections and measures work in all nine, and export to SVG, PDF, TikZ and PNG. The Geometry guide has a page on them, and so do the docs.
- Choosing a geometry happens in one place. The **geometry button** at the top right names the plane on screen (*Galilean* or *de Sitter* rather than *Cayley–Klein*) and opens or folds the panel at the bottom (⇧ K); its menu, whose rows repeated the Geometry table and the marks of the K slider, is gone, and so is the small K pill that stood in for the folded panel. **Projective** is chosen under *Other geometries* beside the table, and the panel stays there in projective geometry to come back to a plane. The **Time** slider is only in the panel, where it now stays in every Cayley–Klein plane, also at Time = 1, and the marks under the K slider name the three planes of the row, such as *de Sitter · Minkowski · Anti-de Sitter*.
- The curvature panel **folds** into a small pill that still shows K and the plane's name (⇧ K, or the arrow on the panel); it opens by itself when something stands in the way of a bend, and remembers whether it was open.
- **Bending keeps the measure of lengths.** A segment 5 long at K = 0 is still 5 long at K = −0.5 or +0.5, measured with the ruler of the new plane, so the points move to make it so; the same holds for polygon sides, circle radii, measured distances and the distance of each piece of the figure from the origin, and for the way back to K = 0. A figure with more lengths than the plane has room for keeps what it can and the status line says how many it let go. Above 16 free points only the distance from the origin is kept, so the bend stays smooth.
- Constraints (fix, distance, perpendicular, equal length, on an ellipse, hyperbola or parabola) now work on the **sphere** and in the **elliptic plane**, and bending carries them across.
- In the hyperbolic, spherical and elliptic planes: **segment of given length** (the far end is dragged about the start, keeping the length), the four **triangle centres** (centroid, circumcentre, incentre, orthocentre) and **text notes**; in the spherical and elliptic planes also the **ellipse, hyperbola and parabola** by foci and directrix.
- The square grid of the plane gives way to a **polar grid** (circles about the origin and lines through it) when K goes above zero, and back, with a cross-fade; the curvature slider travels with the plane when K is chosen by name instead of jumping.
- The angle tools that measure (between three points, between two lines) are in the **Measure** group of the dock.
- The far end of a **segment with given length** can be dragged: it turns about the start and keeps the length, and is coloured like a point that slides on a curve.
- **New** leaves nothing of the old canvas: its view, zoom, 3D camera, selection, presentation and history go with the drawing.
- A plane bent away from K = 0 fades its axes out (and back in at K = 0); the bend into and out of a flat plane no longer stutters, because the grid near K = 0 is drawn only as far as the screen reaches; the Metric and Shape lists and the toolbar lists stay centred while they open and close, and the toolbar glides when it drops to its own row.
- When the machine lags, the glows fade away and so does the starry sky, and both fade back when the motion stops. The dissolve at the edge of the screen now always stays.
- The bottom-left view controls have their zoom labels on the middle line, and the curvature panel no longer lies over them in a narrow window.
- **One plane of any curvature**: Euclidean, hyperbolic, spherical and elliptic geometry are one entry of the geometry menu, **Constant curvature**. A slider sets K anywhere from −1 to +1 and the figure follows: each point keeps its direction and distance from the origin, so the farther out, the more it moves. The tools on the dock change with the sign of K, the grid thins out or fills in by itself, and everything comes and goes with an animation. Lengths stay measured in the same unit, which is chosen when the plane first bends so that the figure fits. A switch beside the slider goes between the sphere and the elliptic plane. What has no meaning on the other side stops the slider and is named, with one button to delete it in an undoable step. Hyperbolic, spherical and elliptic files open as before; one bent to another curvature cannot be opened by older builds.
- **Minkowski spacetime** (one space, one time dimension): proper distance and proper time, Minkowski perpendiculars, circles that are hyperbolas, rapidities, light lines and animated boosts. At K = 0 it is chosen from the **Geometry** table beside the slider; Taxicab (Manhattan) and Chebyshev are listed there as coming soon.
- **Glued surfaces**: the flat **torus**, the **Möbius strip** and the **Klein bottle**, chosen at K = 0 from the **Shape** list beside the curvature slider, which carries what is built from the plane and from one surface to another (one undo step); what a surface has no place for, such as a point outside its rectangle, is named and can be deleted. The canvas shows the rectangle that is the whole surface; segments and distances take the shortest way, lines wind round, the Intersect tool makes the meeting you click near, and a point dragged over a side comes in on the glued one. The torus and the strip can also be shown and built on in 3D. A project of any of the new geometries cannot be opened by older builds.
- **Elliptic geometry** (K = +1), a fifth geometry: the sphere with opposite points counted as one, so two points lie on exactly one line, no two are farther apart than a right angle, and what leaves the disk over its rim comes back on the other side. Points, lines, segments, midpoints, intersections (two circles can meet four times), perpendiculars, bisectors, circles, polygons, angles, measurements, reflections, rotations, poles and polars. It is shown as a disk or in the gnomonic view (straight lines), and in 3D as a hemisphere you can build on. SVG, PDF, TikZ and PNG export it; `.ggb` is refused. A project of this geometry cannot be opened by older builds.
- The **Klein model** of the hyperbolic plane, beside the Poincaré disk: lines are straight chords. The button in the top bar names the model on screen and turns one picture into the other; the document, its measurements and its angles are the same in both, you can build and drag in either, and exports show the model on screen. The Disk and Chart button of projective geometry now names the view on screen too.
- The **upper half-plane** of the hyperbolic plane and the **gnomonic view** of the sphere (great circles are straight lines), chosen with the same button. You can build and drag in both. In the half plane the boundary is a straight line, and a point near it becomes a point at infinity. The gnomonic view shows one hemisphere and says how many points are on the other one. Turning one model into another is animated by a true projection or Möbius map, so every frame of it is a correct picture.
- The **hemisphere**, the **hyperboloid** and the **pseudosphere**: in 3D a hyperbolic document can show its plane on any of these surfaces, chosen from a list next to the ball. Points are built and dragged on the surface itself. Every change of model is one continuous movement: the lower half of the ball fades and its equator stays as a white rim while the disk rises into the dome; the dome sags into the bowl of the hyperboloid; the bowl closes into the lower half of the ball again; the dome opens into an upright half plane that rolls up into the horn. The pseudosphere goes on forever and fades out into the distance (up to 64 times the height of its edge). The pseudosphere holds only the part of the plane above one horocycle, its lines winding round it; the note says how many points are beyond what is shown. 3D solids stay in the ball.
- The 2D/3D button now names the view on screen, like the model buttons beside it, and clicking it switches.
- Hyperbolic tools: **horocycles** (about a point on the boundary), **hypercycles** (of a line, through a point) and the **angle of parallelism** of a point and a line.
- Hyperbolic tools: **horocycles** (about a point on the boundary), **hypercycles** (of a line, through a point) and the **angle of parallelism** of a point and a line.
- 3D: **points on objects** (the Point tool on a line, plane, sphere or circle; they stay on it and slide when dragged), **tangent lines** from a point to a sphere, and **arcs, sectors and semicircles**.
- **Duplicate** (`Ctrl D`): copies the selection with what it is built from, a step to the side, as one undo step.
- **Right-click menu** on objects and on the empty canvas, and a **command palette** (`Ctrl K`) listing every action and tool available now.
- **Lock and hide drawing layers** (from the menu, or the Objects tab grouped by layer); objects on a locked layer cannot be moved or deleted, and hidden layers are left out of exports.
- A **light theme** (menu or command palette), and drafts of documents too large for localStorage are kept in IndexedDB.
- A pinned point shows a **pushpin**: it is pushed in when you pin the point, fades away, and comes back under the pointer; unpinning pulls it out.
- **Ctrl A** selects everything on the canvas, in 3D too (Delete removes it in one undo step), also while a checkbox, slider or menu has the focus. Hidden and locked objects are left out of it in 2D. The hyperbolic 3D view no longer draws Euclidean coordinate axes.
- Hyperbolic **conics** (ellipse, hyperbola, parabola, as loci of hyperbolic distance), **constraints** (fix, distance, perpendicular, equal length, point on a conic), and **3D** in the Poincaré ball: points, midpoints, segments, lines, rays, planes, polygons and spheres, with the flat 2D construction as its equatorial plane.
- **Texts** (Text tool, edited in Properties, dragged like a point, following a point they are placed on by an import) and **parametric curves**, both in SVG, PDF, TikZ and PNG; read from and written to `.ggb`. A `.ggb` list is reported as a grouping rather than a failure.
- **Record the presentation as a video** (Presentation panel → Record video): the timeline plays once, with the drawing and its captions, and is saved as WebM or MP4.
- Interaction tests for the web app (`npm run test:ui`, also in CI).
- Projective tools: **perspectivity** from a centre onto a line, the **involution** with a given centre and axis, and the meets of **two conics** (up to four points).
- Spherical plane view: a **latitude and longitude grid** (the grid button), and turning the sphere to bring a point to the centre is now **animated**.
- Euclidean tools: **inversion** of a point in a circle, the **centroid, circumcentre, incentre and orthocentre** of a triangle, and **pole and polar** for circles and conics (before, only in projective geometry).
- `.ggb` export now writes translations, compass circles, fixed offsets, tangents at a point, inversions, triangle centres, polars and measurements, which it used to leave out; import reads them back, including `Translate` by a vector between two points.
- Angle arcs and measurements (with their dimension lines) are now part of SVG, PDF, TikZ and PNG exports in every geometry; they were left out before.
- SVG, PDF, TikZ and PNG export of hyperbolic, spherical and projective documents in the 2D view: geodesics, circles, polygons and sectors as they are drawn, with the disk rim, the equator or the line at infinity. As on screen there is no grid or axes. On the sphere, what lies more than 20 units out in the plane view falls outside the picture.
- A documentation site at `/PnM/docs/` (docsify), published with the app; new Markdown files in `docs/` appear in its sidebar by themselves.
- A search box in the Objects tab (shown from nine objects up): it matches names, descriptions, kinds and numbers, and opens the groups that hold a match.
- A list of keyboard shortcuts, opened with `?` or from the menu.
- Default colours after things in the night sky, the same in every geometry and in 3D: free points and plain lines stay white; a pinned point is red-giant orange, a point sliding on a curve aurora green, a constructed point and an angle Sun gold, a constructed line Neptune blue, a circle Saturn sand, a conic nebula violet, a polygon Jupiter tan, a function graph pink, a locus Uranus cyan. A colour you pick still wins, the white swatch now means white, and **Reset style** returns the default colour. Exports from the engine are unchanged.

### Changed

- **The 3D view of the hyperbolic plane shows it on a surface only**: it opens on the hemisphere, and the list offers the hemisphere, the hyperboloid and the pseudosphere; hyperbolic 3D space in the Poincaré ball is no longer offered. The hyperboloid is now a solid, glossy bowl like the other surfaces, cut off at a height of 6 with a light rim instead of fading out (what lies farther out in the plane is counted in the status line), and the view rises to look into it.
- **Arcs and sectors in the Cayley–Klein planes**: about a centre from one point to the side of another, as a turn of that plane goes. Where Time is zero or below a turn is a shear or a boost, which does not reach every side, and the app says so.
- **A conic through five points of the hyperbolic plane**, which carries points, has tangents and meets the other curves. A flat drawing with one can now be bent below K = 0.
- **Projective conics by their tangents, and the line at infinity in the chart**: a tool draws the conic that touches five lines and follows them. The line at infinity, which the chart had no picture of, is drawn round the edge of the view and can be picked; as one of the five tangents it makes the conic a parabola.
- **Points on arcs of the sphere, and intersections with them**: arcs, the arcs of sectors and semicircles take a point that slides between their two ends, a tangent there, and meet lines, circles, conics and each other where they run. Turning the sphere carries such points along.
- **Points on elliptic arcs, and intersections with them**: in the elliptic plane the point tool puts a point on an arc or the arc of a sector, where it slides between the two ends, and the intersection tool finds where an arc meets a line, a circle, another arc or a conic, keeping only the points on the part the arc runs over.
- **Two themes, Space and Manim, in place of the light theme** (menu or command palette). Space is the look PnM has always had and stays the default. Manim draws like the Manim videos of the Anphia channel: a plain charcoal stage without stars, grid or axes (both can be turned back on, and come back in Space), brick-red circles, jade lines and polygons filled almost solid under every stroke, amber points named in upright Computer Modern (Greek letters in math italic), angles as filled jade wedges with their name inside, cream lettering and an orange highlight. In 3D every solid is plain shaded grey, a sphere a smooth grey ball, the globe of spherical geometry too, and what a solid or the globe hides is dashed. The hyperbolic models follow the same rules: the hemisphere, the hyperboloid and the pseudosphere are smooth, glossy grey surfaces like the globe's ball, rims light grey, and what a surface hides is dashed or left out. The grid on a model (the globe or a hyperbolic surface) is off and comes back with the Grid button: its lines draw themselves along the surface as they brighten, in one second, and fade out when it is turned off. A picked sphere keeps its grey and its outline turns orange. The surfaces are shaded on the GPU (WebGL), so turning them stays smooth. The panels, buttons and their effects are those of Space. Its motion is Manim's: a new object is drawn in by Create in one second on Manim's `smooth` rate, a point grows out of its centre, a text is written (Write), a deleted object fades out (FadeOut), transforms move on `smooth`, a picked object turns yellow and an indicated one swells in yellow. The 3D view follows the same look. Changing theme dips the stage to black and back; a light theme saved before opens as Space.

- When a figure has more than 16 points, a bend now keeps each point's distance from the origin exactly, and says how many drawn lengths change. Before, a large figure only followed the radial map.

### Performance

- **Large drawings move smoothly:** lines, curves, points and their glows are now drawn by the graphics card (WebGL 2). With 1,000 objects, hovering, panning and placing a circle keep up with the display, where a frame of the flat plane took about 100 ms on an integrated GPU. The look, the glows and the animations of both themes are kept, and where WebGL 2 is missing the app draws as before.
- **The K and Time sliders** are much smoother in a large drawing: the closed Objects panel and the unseen 3D view no longer work along at every step, and each step is drawn once instead of three times. The status line keeps its place while a count in it runs, so it can be read.
- **Ten thousand objects:** the names of points that stand still are kept drawn between frames, so hovering over such a drawing takes less than half the time.
- **Bending the plane** no longer stops for a moment when the slider leaves or crosses K = 0. The closed guide laid out all its formulas then, and a font was loaded for a switch without text. The engine also computes lengths faster in the browser.

### Fixed

- The Objects and Properties panel no longer shows a scrollbar along its bottom edge.
- **Fitting the view** leaves points at infinity of the projective chart out; it went off to where nothing is drawn.
- **A saved elliptic drawing opens again** when it has a point on an arc, or the third or fourth point where two circles meet: the file was written, but opening it, and the draft kept in the browser, was refused. The same held for the later meeting points of conics on the sphere, in the elliptic and in the hyperbolic plane, and of circles in the Cayley–Klein planes.
- The lighter effects of a lagging machine now also come on in a very large drawing, where a frame takes a second or more: such frames used to be taken for a hidden page and ignored. A frame that spans a hidden page is still left out.
- **A large drawing opens in less than half the time:** a 10,000-object draft took about 15 s to reach the canvas and now takes 6–7 s, and the page holds 9 MB of JavaScript memory instead of 51 MB. The **Objects list** shows the first 200 rows of each group and the next 200 each time its end is scrolled near, marked by a "… more" line, instead of putting every row on the page at once, each gliding in. The canvas is no longer drawn while it is hidden behind the landing page, which held up the click on the origin.
- A document that opens **on the sphere or in the elliptic plane** shows the grid of circles and rays about the origin at once, instead of cross-fading to it from the square grid as if the plane were being bent.
- Making a circle in the **Galilean and co-Euclidean planes** no longer slows the app to a few frames a second. Its dashed guide (two lines of simultaneous events) reached ten thousand units past the screen, and a dashed stroke costs its whole length; the guide, and the dashed absolute of a Cayley–Klein plane, are now cut to the view first (about 180 ms a frame before, one frame of 16.7 ms now).
- A curve that is deleted or undone in the **hyperbolic, spherical, elliptic or Cayley–Klein** planes now fades out as it does in the flat plane, instead of vanishing at once. The fading copy used to be drawn from the engine's shapes, which no longer held the deleted object; it now keeps the shapes the engine last gave every curve, arc, conic and angle.
- A **Galilean circle** (two lines of simultaneous events) is no longer drawn with a third, slanting line joining its two lines, and the lines of a Cayley–Klein plane no longer end short of the screen after the view has been moved far.
- The **Cancel** button of a construction under way stands above the panel at the bottom instead of over the marks of its K slider, and slides along when the panel grows or shrinks.
- On a narrow screen the **Geometry table** no longer runs off the left edge: it is centred on the panel rather than on its button.
- **Circles of the Cayley–Klein planes** are sampled for the size they are drawn at, so they cost far less to compute, send and draw: where Time is below zero a circle is a hyperbola, and it now takes about 40 points instead of 800.
- Every object a step creates now draws itself in (or pulses, for a point), not only the one the tool selects: the second light line of a light cone, the other tangent, the sides and diagonal points of a complete quadrangle, and objects that come back on undo.
- Lines of a **Cayley–Klein plane** draw in the way lines of the flat plane do, out from between their two points and only as far as the screen shows. They used to be sent thousands of units long, so their draw-in happened almost entirely off screen and they seemed to appear at once. Dragging the **Time** slider near 0, where a circle becomes a very long ellipse or two lines of simultaneous events, no longer stutters either. A reflection there now slides its point to its image along the line through the mirror's pole.
- The dimension line of a **distance on the sphere** (and in the elliptic plane) whose arc runs through the far side no longer flies off across the screen: its stand-off and gauge lines are scaled by the largest stretch of the map along the arc.
- The pulsing ring around the origin of the landing page is centred on the point again, stays one thin line and comes less often.
- Two circles of **spherical** geometry that are asked for their intersection now meet on both of them: unless their centres were a right angle apart, the point was put off the circles.
- Hyperbolic limiting parallels could swap their numbers when the reference line was moved across the centre of the disk, carrying whatever was built on one over to the other.
- Several keys did not do what the toolbar said: `O` picked the Locus tool instead of toggling object snap, `=` picked the 3D plane tool instead of zooming in the 2D view, and `-` picked a parabola constraint instead of zooming out. Hints for keys that were taken by another tool (arc, sector, ellipse, parabola, five-point conic) are gone.
- A draft edit made just before the page is hidden or closed is now saved, and a draft that cannot be written is reported instead of being dropped silently.

### Testing

- A new interaction test draws a sample with WebGL 2 and with Canvas 2D in both themes and fails when the pictures differ, or when the drawing does not come back after the graphics card drops it. `--bench-interact` no longer reads the canvas back every frame, which cost more than the drawing.

- CI also runs the tests of the `.ggb` importer and lints it and the WebAssembly bridge. The web app is published only after CI has passed on `main`; before, it was published beside CI, even when a check failed.

- `--bench` also times the WebAssembly boundary (the snapshot as JS objects and as JSON, the geometry arrays) and the raster cost of its scene, whole and by kind of object. Results, a Canvas 2D experiment and a WebGL 2 comparison are in `docs/PERFORMANCE.md`.

- `node scripts/ui-test.mjs --bench-open 10000` times opening the app with a draft of that many objects and reads the JS heap after it. A new interaction test opens a 1,500-object draft and fails when the hidden canvas is drawn behind the landing page or when every row of the Objects list is on the page at once.

- `node scripts/ui-test.mjs --only <text>` runs only the tests whose name contains the text.

- `node scripts/ui-test.mjs --bench-interact 1000` loads the same scene of about that many objects in the flat plane and in the Galilean, de Sitter and co-Euclidean planes and reports how long the app's frames take while hovering, panning, placing a circle and dragging the K or Time slider, raster included. A new interaction test fails when placing a Galilean circle takes more than 50 ms a frame.

## [0.3.1] — 2026-12-12

### Summary

- PnM now constructs in four geometries, chosen in the geometry menu: Euclidean, hyperbolic (Poincaré disk, K = −1), spherical (K = +1) and projective (the real projective plane, with no curvature). The same tools, animations and effects apply in each, so a figure is drawn, hidden and deleted the same way everywhere.
- A **Geometry guide** (book button at the bottom right) explains what each non-Euclidean model is built from.
- Projective documents are shown as a disk (the closed upper half sphere seen from above, opposite rim points being one point), switchable with the affine chart, and as the same half sphere in 3D.
- Version 0.3.1 also carries the measurement tools and the other additions listed below. Older builds cannot open documents that use the new object kinds or a non-Euclidean geometry; Euclidean files open and save unchanged (schema version 2).

### Added

- **Complete quadrangle** (projective geometry): four points with no three on a line give the six lines through them in pairs and the three diagonal points where opposite sides meet, in one gesture. The line through two diagonal points cuts each side in the point harmonic to the third one (checked by a test, also after dragging a vertex).
- **Projective disk and half-sphere model**: a new projective document opens as the whole plane in a disk. The model is the closed upper hemisphere of the unit sphere with opposite rim points counted as one (a point of the plane is a line through the centre, which meets the sphere twice), seen from above by orthographic projection: the rim is the line at infinity (amber), a line is half an ellipse between two opposite rim points, a conic is a closed curve inside, and a point on the rim is drawn at both of its places with every effect twice. The **3D button shows the same half sphere** (no lower half, rim points twice, lines as half great circles, the rim as the line at infinity), and clicks on it work in the active view. The **Chart / Disk button** switches the same document between the disk and the affine chart (the view is saved with the file as `projective_disk`). A point dragged to the rim stays just inside it, because a point at infinity has no place in the chart.
- **Geometry guide**: a book button at the bottom right of every hyperbolic, spherical or projective document opens a panel that says what the model is built from (Poincaré disk and Möbius maps; stereographic projection, unit vectors and rotations; homogeneous coordinates, cross-ratio, projective maps, conics and the sphere model), what the picture means, what is missing in that geometry and which files hold the code. It opens on the current geometry and has a tab for each of the three; Esc closes it.
- Projective geometry, to see what makes it different from the plane: the **3D button shows the model on the closed half sphere** (see below). New in the plane: **conic through five points** (ellipse, parabola and hyperbola are one curve here), **polar of a point and pole of a line** for a conic (the tangent when the point is on it), and **intersection of a line with a conic** (up to two points, one of them may be at infinity). New object kinds `conic_polar` and `conic_pole`; older builds cannot open files that use them.
- **Projective geometry** (the real projective plane), unlocked in the geometry menu. Every point and line is a homogeneous triple (`pconstruct.rs`, on the `projective` kernel), so a point at infinity is as ordinary as any other and two parallel lines meet in one. The canvas is an affine chart: free points are placed in it, lines are the straight lines of the chart (drawn, hit-tested and animated by the same code as Euclidean lines, so they grow in, fade, sweep and leave a ghost in exactly the same way), and a point at infinity is drawn as a hollow ring on the **rim of the view** in its direction (it takes the same pulse, glow, selection and ghost ring as any point). Tools: **Point**, **Line** (the join of two points), **Intersect** (the meet of two lines, a point at infinity for parallels), **Point at infinity of a line**, **Harmonic conjugate** (of a point on the line of two others), **Projective map** (the image of a point under the projectivity fixed by four pairs of points, which slides from the point to its image like any transformation) and **Cross-ratio** of four collinear points (the label λ). A point can be put on a line and slid along it. There is no distance, angle, circle, segment or grid here, so those tools are not offered; 3D and `.ggb` export are off. The line at infinity (the join of two points at infinity) exists and can be intersected, but the chart has no picture of it. New object kinds `point_at_infinity`, `harmonic_conjugate` and `projective_image` and the measure quantity `cross_ratio`; older builds cannot open files that use them.
- Tools for every geometry: **Reflect about a point** (half-turn), **Regular polygon from its centre** (centre, one corner, number of sides: works in the plane, the disk and on the sphere, where the polygon is built from rotations of the corner), **Median** (a vertex to the midpoint of the opposite side), and **Reflect / Rotate / Translate / Dilate now carry a whole figure** (segment, line, ray, polygon or circle) as well as a single point: click the figure's edge instead of a vertex, and the image is rebuilt on transformed points, so it follows the original when that is dragged.
- Hyperbolic: **common perpendicular** of two lines that never meet (the line orthogonal to both; refused for lines that meet or end together at infinity) and **foot of the perpendicular** from a point to a line (also in the plane). **Locus** now works in the disk and on the sphere (the path of a point as another goes round a circle, line, arc or geodesic).
- The globe (3D view of a spherical document) now starts without the Oxyz grid and axes; the grid and axes buttons turn them on, and its work-plane height box is gone.
- The globe is no longer view-only: **build and move the figure on it** with the same dock as the plane. A click on the globe is turned into a plane position by the engine (`globe_to_plane`), a point or curve under the pointer is the one the 3D view finds on the near side, and the same tools run (every spherical tool, including tangent at a curve, point on a curve, polygons and measurements); drag a free point over the sphere and its great circles follow; drag empty space to turn the globe. Polygons are filled on the globe, and each measurement shows its number and dimension line on the sphere.
- Spherical, finishing touches: **Turn the sphere** (Transform group): choose a point and the whole figure is rotated so that it sits at the centre of the plane view, which brings the far side within reach (the south pole used to be out of reach). It is an isometry, so every distance, angle and area is unchanged, and it is one undo step. It is refused when a point would land on the south pole, and when a point slides on a circle given by its radius. **Sectors are filled on the globe**, and a **circle through (or very near) the south pole** is drawn as the line it is in the plane instead of an enormous circle.
- **Export GeoGebra** is refused for hyperbolic and spherical documents (GeoGebra has no such plane, so the file would have meant something else); the menu item is disabled there. Save as `.pnm.json` or export an image.
- Spherical **dimension line**: the distance between two points and the length of a segment are drawn as in the plane and the disk, a small circle standing the same angle off the great arc with a gauge line at each end (an antipodal pair has no single arc, so only the number is shown).
- One set of effects in every geometry: the white sweep that runs along a picked object and the glow riding the tip of a growing curve now play in the disk and on the sphere as in the plane, and a closed curved polygon draws its outline in the same first 55% of the draw-in before the fill blooms.
- **Spherical geometry** (K = +1), unlocked in the geometry menu. A point is stored as its stereographic image on the plane (the origin is the north pole, the unit circle is the equator, the south pole is the one point at infinity and cannot be placed), so the canvas keeps its panning, zooming and dragging and angles are drawn true. Lines are great circles (every pair meets in two opposite points, so there is no Parallel), segments are the shorter arc, rays run half way round, perpendiculars, perpendicular and angle bisectors, circles (centre and point, centre and radius, three points, compass), arcs, sectors, semicircles, tangents, polygons, angles, midpoints, centres, points on objects, reflections, rotations and translations are all spherical. Measurements are in radians and steradians: distance and length are angles, a polygon's area is its angle sum minus (n − 2)π, a circle of radius r has circumference `2π sin r` and area `2π(1 − cos r)`. New tools exist only here: **Antipode**, **Pole** of a line and **Polar** of a point. The **3D** button shows the document as a globe (graticule plus the figure drawn on the unit sphere); it is view-only, so points are moved and constructions built in the 2D view. No dilation, constraints or 3D objects in a spherical document; older builds cannot open its files.
- Hyperbolic: **limiting parallels** (the two lines through a point that approach the ends of a given line without meeting it; the tool sits in the Relations group, and the Euclidean-only Parallel stays hidden). Older builds cannot open files that use it.
- **Centre** of a circle, ellipse or hyperbola (Euclidean and hyperbolic circles; it reads and writes GeoGebra's `Center`), **segment with given length** and **angle with given size** (an angle is made from a rotated point, so it works in hyperbolic geometry too). The segment's end is a new kind of point, offset from the start by a length and a direction; it is not exported to `.ggb` and is listed as skipped.
- A 2D vector's head now rides the growing tip and swells in as the vector is drawn, instead of appearing at the end.
- 3D: **vector** (a segment ending in a small white cone, slender (about 2.4 times as long as wide) and the same size on screen whatever the vector's length or the zoom, usable wherever a line is) and **tangent plane** to a sphere at a point on it.
- 3D: more of the 2D toolset now works in space. **Bisector plane** (the perpendicular bisector of a segment is a plane in 3D), **angle bisector** (a line; undefined for opposite arms), **reflect** a point in a plane, **rotate** a point about a line (the axis direction sets the sense), **translate** by a vector, **dilate** about a point, and **sphere with radius**. The Measure group works on 3D objects: distance, angle (at the middle of three points), length of a segment or circle, perimeter and area of a polygon, area of a sphere, cube, pyramid or prism, **volume** (new, 3D only) of a sphere or solid, and radius. A measurement is a live 3D object shown as a number standing in space; it follows the figure while you drag, is deleted with what it measures, and is saved with the document. Rotation angle, scale factor and radius are typed in the same boxes as in 2D. Vectors are not drawn in 3D yet.
- Hyperbolic geometry: **arcs, sectors, semicircles, tangents, points on objects, vectors and the compass**. An arc is part of a hyperbolic circle, from its start point round the centre to the direction of the end point (a semicircle runs from its second point half way round the midpoint); a sector adds the two geodesic radii. Lengths and areas are hyperbolic: an arc of angle θ on a circle of radius r has length `θ sinh r` and its sector has area `θ (cosh r − 1)`. Tangents from a point to a hyperbolic circle (two from outside, one from a point on it, none from inside) and the tangent at a point on a circle are geodesics that touch it and are perpendicular to the radius there. A point placed on a line, segment, ray, circle or tangent slides along it by hyperbolic projection (it stops at the ends of a segment). The vector tool works in the disk (the head follows the curve) and the compass makes a circle of the distance between two points.
- **Regular polygon** tool (Euclidean): choose the two ends of the first side and the number of sides (3–64); the polygon turns anticlockwise. Its other corners are rotations, so the whole figure follows the two points when they are dragged. **Compass** tool: a circle whose radius is the distance between two points (the construction already existed and could be imported; it now has a button).
- Hyperbolic geometry: **ray, perpendicular bisector, angle bisector, reflection, rotation and translation**. A ray runs from its start through a second point to the boundary circle (its rubber band is drawn as the true geodesic ray). The perpendicular bisector is the geodesic perpendicular to a segment at its hyperbolic midpoint, so every point of it is equally far from both ends; the angle bisector splits the angle at its vertex (a straight angle by the perpendicular). Reflection in a line, rotation about a point and translation along the geodesic from one point to another are isometries of the disk, so distances, angles and areas are preserved; points at infinity stay on the boundary circle. They follow the figure when points are dragged. There is no dilation (the hyperbolic plane has no similarities) and no single parallel through a point: it has two limiting parallels and many ultraparallels, so *Parallel* is still not offered.
- Hyperbolic geometry: **circles, angles and polygons**. A circle is the set of points at one hyperbolic distance from its centre (centre and point, centre and radius, three points); it is drawn as the smaller Euclidean circle it is in the disk (its centre is *not* the hyperbolic centre) and the engine refuses a circle that would not fit in the disk, a centre or radius point at infinity, and three points that lie on a line, horocycle or hypercycle instead. Circles can be intersected with lines, segments and each other (two points each; the classic two-circle construction works). Polygons are bounded by geodesic segments, may have vertices at infinity and are refused when they cross themselves; Angle and Angle between two lines are read at the vertex from the conformal disk, and a vertex at infinity is refused. The Measure group now also measures perimeter (infinite with a vertex at infinity), area (Gauss–Bonnet, π for an ideal triangle) and radius, and the length and area of a circle (`2π sinh r`, `2π(cosh r − 1)`); slopes still do not exist in the disk. The circle tool shows its rubber band as the true hyperbolic circle.
- Distances to infinity are drawn as an open dimension: the line standing off a segment runs on to the boundary circle and dissolves there instead of stopping, there is no gauge line at an end at infinity, and the length is written as an upright **∞** a little larger than ordinary numbers (a whole line is open at both ends).
- Hyperbolic geometry: points at infinity. A point placed or dragged within a few pixels of the boundary circle snaps onto it and becomes an ideal point (drawn hollow). Lines and segments may end at one, so a segment can be a ray or a whole line running between two points of the boundary; the distance to an ideal point is infinite (shown as ∞), its midpoint does not exist, two lines sharing an ideal end never meet, and the perpendicular from an ideal point to a line is built by reflecting the point. Points still cannot lie between the disk and its boundary. The old rule that kept a dragged point just inside the circle (which made lengths near the rim look finite) is gone.
- Measure tools (new **Measure** group in the dock): distance between two points, length of a segment, arc or circle, perimeter of a polygon, area of a polygon, circle or sector, radius of a circle and slope of a line. A measurement is a real object (it can be hidden, styled, undone, saved, and is deleted with what it measures), shown as a small label that follows the figure while you drag. Distance and segment length are drawn like a technical dimension: a faint line standing off the segment with a gauge line at each end and the number written under it, turned along the line (kept a fixed distance away on screen, whatever the zoom); the other quantities are a small label. Values are computed in the engine (`pnm-core::measure`), per geometry; in a hyperbolic document the quantities are hyperbolic lengths and areas, and the dimension line of a distance or segment length is curved (it stays the same hyperbolic distance from the segment). Measurements are not written to `.ggb` yet (they are listed as skipped in the export report), and a `.pnm.json` containing them cannot be opened by older builds.
- The tools each geometry offers now come from one table (`TOOLS_BY_GEOMETRY` in `lib/geometries.ts`), so the dock of a geometry grows as the engine learns its constructions.
- Geometry button next to the 3D button, named after the current geometry (**Euclidean**, **Hyperbolic**): its menu lists each geometry with its curvature (K = 0, K = −1, K = +1, none for projective) and picks the geometry of the document. The picker reads from one table (`lib/geometries.ts`) and takes K from the document when it has one, so real-valued curvature can reuse it later. *Hyperbolic* (K = −1) works in the Poincaré disk: the boundary circle is drawn, lines and segments are geodesics (diameters or arcs orthogonal to the boundary), and the Point, Line, Segment, Midpoint, Intersection, Perpendicular, Circle, Polygon and Angle tools use hyperbolic meaning (the perpendicular is orthogonal in the disk, a midpoint is the hyperbolic midpoint). Other tools, the grid, axes and 3D are unavailable in a hyperbolic document, and exports are refused rather than drawn as Euclidean. Switching geometry starts a new empty construction after a confirmation. Spherical and projective are listed but disabled until their constructions exist; projective geometry is shown as "not a curvature".
- Engine: hyperbolic, spherical and projective geometry kernels in `pnm-core` (`hyperbolic`, `spherical`, `projective`), with the document's family and model stored in an optional `geometry` field (absent means Euclidean; existing files are unchanged). Only the hyperbolic one is reachable from the app so far.
- 3D: hidden edges are dashed by default (switch "Hidden edges dashed" in the menu off to get the plain view). It draws a technical-drawing view: edges that show are solid, edges hidden behind a face are dashed (found along each line, so a line that passes behind a face changes style exactly where it crosses its outline), and faces lose their own outline in favour of their edges.
- Presentation: two new steps. *Draw* grows the selected objects stroke by stroke (hidden until its step) instead of fading them in, and *Indicate* swells a soft accent glow around them once, like a "look here". Captions now write themselves in word by word.
- Landing page: the title assembles itself from points of light over the starry sky and then settles into smooth Garamond-style lettering with *et* in italic accent colour (the first of EB Garamond, Garamond, Iowan Old Style, Palatino Linotype, Georgia that the system has; no font is bundled), and the origin of a coordinate plane is the way in. Clicking it opens your latest local draft (or a blank canvas); "New canvas" starts empty. A ring spreads from the origin and the grid and axes grow out of it. The animation runs for about two seconds and then stops drawing. The four examples (a slider-driven wave, a triangle and its circumcircle, a stretching ellipse, a 3D point circling a sphere) stay in the menu under *Examples*, which now scrolls on a short window.
- Presentation: an "Animate slider" step runs a slider from one value to another over time (smooth, linear, ease-in or ease-out), so graphs, equation curves and 3D points that depend on it move during playback. Leaving the presentation puts the sliders back, and the saved file keeps the value they had before. Still-frame exports show the slider at that moment. The presentation panel also opens in 3D (slider, pause and camera steps), so 3D points and objects driven by a slider can be animated. In 3D, "Camera here" turns the view to where it is now and "Spin 360°" turns once around the scene (yaw is interpolated without taking the short way round); leaving the presentation restores the view. Every step's duration, and a slider step's start and end values, can be edited in the panel.
- Objects tab: grouped by kind by default (Points, Constructed points, Lines, Circles & arcs, Conics, Polygons, Functions & curves, Angles, Loci), with other views — creation order, a built-from tree, drawing layers, and shown/hidden. Groups collapse; each row shows its definition and has eye and delete buttons.
- With the Function tool, the functions and equations you have plotted are listed at the bottom, attached to the formula bar (show/hide, delete, select); the zoom bar moves up above them and the side tab shows only properties.
- About 40 more functions for formulas: `sinc`, `sind/cosd/tand`, `haversin`, `exp2`, `expm1`, `ln1p`, `pow`, `quotient`, `clamp`, `lerp`, `smoothstep`, `heaviside`, `sawtooth`, `triangle`, `logistic`, `relu`, `lgamma`, `erfc`, `lambertW`, `nPr`, `fib`, `isPrime`, `totient`, `sumDigits`, `mean`, `median`, `stdev`, `normalPDF`, `normalCDF`, `binomialPMF`, `poissonPMF`, `exponentialPDF`, `distance`, and `round(x, digits)`. The reference in the menu shows them all, with a page icon.
- Curves given by an equation in `x` and `y`, such as `x^2 + y^2 = 1`, `x*y = 1` or `(x - a)^2 + y^2 = r^2` (sliders allowed): type them in the Function tool. They are drawn live at the screen's resolution, can be selected, exported (SVG, PDF, TikZ, PNG, `.ggb`) and are imported from GeoGebra files.
- *Functions & equations* in the menu: a searchable reference of every built-in function, constant and notation.
- 3D points given by a formula or by `Rotate` in a `.ggb` import as live points driven by sliders, with the path of a traced point drawn; the parameter sliders now also show in the 3D view. Opens `Magnus.ggb`-style files that were empty before.
- Constraints can name derived points as well as free ones (the free points they depend on move), and a new constraint keeps a point on the conic through five points.
- Angle between two lines (tool, and import of `Angle[line, line]`), and free vectors from GeoGebra files (drawn from their start to a movable end point).
- Drawing layers 0–9 per object (Layer in the inspector; imported from GeoGebra), drawn back to front.
- *Export GeoGebra (.ggb)* in the menu. Objects with no GeoGebra command, and constraints, are listed rather than dropped silently.
- PDF export: choose Helvetica, Times or Courier (Latin-1 accents now work), or embed your own TrueType font so labels can use any glyph it has.
- Transformed points (reflection, rotation, dilation, translation) travel from source to image when created, and can be replayed from the inspector.
- 3D: a Done/Cancel chip while a shape is half-built; hold a finger on a control to see its tooltip. The dock icon of a tool group now follows the tool you picked.
- 3D lines no longer stop short when seen along their length: the camera's near cut is much closer, and an end that is cut by the camera or runs to infinity fades out instead of ending.
- Select and Pan are one **Move** tool: drag a point to move it, drag the empty canvas to pan, and a new *Select area* button in the bottom-left pill (or Shift-drag) draws a selection box. Touch: pinch to zoom and two fingers to pan in 2D, pinch and two-finger orbit in 3D, larger touch targets, a dock that wraps instead of overflowing, long-press to open a tool group, Done/Cancel chip for multi-point tools, and the object list as a bottom sheet on phones. 2D lines and rays are clipped to the canvas rather than at a fixed distance from their origin, so they never visibly end.
- 3D lines, rays and planes are now cut against the camera and the screen instead of at a fixed distance: they run on indefinitely, no longer vanish when the camera looks along them, and dissolve at the screen border. README rewritten to match what the app does today.
- Everything that runs off the edge of the view dissolves instead of stopping: a soft fade along the borders of the 2D and 3D canvases, lines and rays that fade out at their far ends in 3D, a 3D ground grid whose lines fade towards the edges, and a 2D grid that appears with a soft band instead of a hard ring. New tools: Vector (a segment with an arrowhead, also exported to SVG) and Angle (an arc at the vertex with its size in degrees); both import from GeoGebra's `Vector` and `Angle` commands.
- Locus and Envelope: the Locus tool traces a point while another point runs along a curve, the Envelope tool draws the curve a family of lines or circles wraps around (the perpendicular bisectors of a point and a point on a circle give an ellipse). Both follow the construction live, export to SVG, and import from GeoGebra's `Locus` and `Envelope` commands, so the sample `envelope.ggb` now imports completely.
- Smart snapping: in 3D a dragged point is pulled onto a nearby plane (or, going up and down, onto the Oxy plane, a horizontal plane or another point's height) and says so; in 2D snapping to objects is now on by default (toggle in the menu). The plane drag guide is a dashed grid that fades out with distance, so it reads as an infinite plane. All nine sample `.ggb` files open; non-geometric objects (lists, statistics, Envelope, complex expressions) are listed in the import report.
- One undo/redo timeline for 2D and 3D: Undo steps back through edits in the order they were made, whichever view they were made in (3D point, then 2D point, and so on).
- 3D polish and 2D↔3D link: deleted 3D objects fade out, the 3D grid and axes fade and grow when toggled like in 2D, switching 2D/3D cross-fades with the camera swinging in, and the 2D construction (points, lines, circles, conics, polygons) now appears flat on the Oxy plane in the 3D view. Every 2D object can be selected and dragged across the Oxy plane from 3D (a line, circle or polygon moves its free points together) (one undo step, constraints re-solve), and 3D points show in 2D as faint dashed rings with their height. Points deleted in 2D now really fade out (the glow was resetting the fade).
- The bottom-left pill is the same in 2D and 3D (zoom, fit, grid, axes; presentation stays 2D-only). In 3D the perspective switch and show-hidden live in the menu, the object count and work-plane height next to the file name, and exports use the menu. The starry sky has fewer, steady stars with an occasional single pulse.
- 3D performance: the ground grid is capped at about thirty lines however large the scene, projection constants are computed once per frame, point glows use one cached sprite per colour, hover picking runs once per frame, and the view no longer spins by itself while objects exist. The 3D controls moved into the bottom-left pill shared with 2D. The starry sky is drawn at a quarter of the resolution at 24 fps.
- The 3D view shares the 2D toolbar (same groups, icons and shortcuts; tools without a 3D behaviour are hidden and a Space group adds planes and solids). Points move in the Oxy-parallel plane on a drag; clicking a selected point again switches to dragging along Oz, with an on-screen plane or axis guide.
- Conics, continued: hyperbolas draw and accept points on both branches, touching curves are found as intersections, conics through five points and conics given by an equation (also imported from `.ggb` `Conic[...]` commands and conic matrices), more formula functions (asec, acsc, acot, sech, csch, coth, fact). The toolbar groups are reordered with the function graph last.
- 3D construction like the 2D tools: live 3D points, lines, planes, spheres, circles, polygons, pyramids, prisms, cubes and their intersections, dragging, undo/redo, hiding, deleting, draw-in animation, SVG and PNG export of the 3D view (see `docs/3D_PROTOTYPE.md`).
- Conics: ellipse and hyperbola (two foci and a point), parabola (focus and directrix) with draw-in animation, points that slide on them, tangent at a point, line, conic and circle intersections (up to four points), export to every format, and three constraints that keep a free point on a conic.
- Formula language rewrite: GeoGebra function names and aliases, `if` chains, comparison chains, named parameters (sliders) and references to earlier functions; formula bar with autocomplete (signatures, docs, Tab/Enter), live errors with position and "did you mean".
- Parameter panel with sliders; GeoGebra numeric elements import as parameters.
- 3D view with a 2D/3D toggle: orbit/zoom, perspective or orthographic, hidden items, SVG export. 3D .ggb content (points, lines, planes, polygons, quadrics, circles) imports as static geometry.
- Grid and axes now animate when toggled; new graphs grow outward from the origin; slower draw-in; smoother point fade-out.
- Constraints are solved live while dragging (display only, one undo step on release) and drawn as badges on the canvas.
- Presentation: Focus step and still-frame export at the current timeline position.
- `pnm_core::space`: a scoped 3D prototype (points, segments, orbit camera, projection, SVG) with measurements in `docs/3D_PROTOTYPE.md`.
- **Phase 3:** native schema v2 with an explicit migration from v1, document metadata, optional object labels and an undoable hidden flag (colour styles and layers are still open). New `pnm-import` crate with a GeoGebra `.ggb` importer (`docs/COMPATIBILITY.md` lists exactly what maps) that returns a per-object compatibility report, shown in the app; skipped source XML is preserved in the document. Open `.ggb` from the menu or drop it on the canvas. New dependency: `roxmltree` (MIT OR Apache-2.0).
- **Phase 4:** more constructions (circle through three points, fixed-radius circle, tangents, perpendicular and angle bisectors, polygon, reflection, rotation, translation, dilation) and a deterministic constraint solver (fixed, horizontal, vertical, distance, parallel, perpendicular, equal length on free points) that reports fully / under / over-constrained or inconsistent systems in plain language. Constraint edits and solves are undoable.
- **Phase 5:** TikZ, PDF and PNG export next to SVG, sharing one scene so all formats agree, with publication presets (paper, worksheet, slide, as on screen).
- **Phase 7 (presentation mode):** an optional timeline stored in the document (`timeline` in the project JSON): show, hide, highlight, camera move and pause steps with captions. `timeline::evaluate` is a pure function of the time, so playback, scrubbing and still frames agree. Edit it from the Present button.
- **Phase 3/4 follow-ups:** point on object (click a line, segment, ray or circle with the Point tool; it slides along it), arc, sector, semicircle, compass circle (radius = a distance), function graphs `y = f(x)` (safe built-in expression parser, no `eval`), all in SVG/TikZ/PDF/PNG export. The GeoGebra importer now reads Point(path), OrthogonalLine, IntersectPath, Semicircle, CircleSector, functions, built-in axes, inline commands such as `Segment[A, B]`, numeric inputs, free lines and two-output intersections; 3D objects, lists, loci, envelopes and curves are reported as unsupported. Tested against real sample files kept locally and not committed.
- **Phase 6:** `pnm_import::detect` recognises PnM, GeoGebra archives and GeoGebra XML by content; everything else is reported as unknown (see `docs/COMPATIBILITY.md`).
- The tool bar now sits at the top of the window.
- Per-object styles (line style solid / dashed / dotted / dash-dot, thickness, opacity, colour, point size), edited in the Properties panel, saved in the document, imported from GeoGebra (dark colours are skipped because they would be invisible on the black canvas) and honoured by SVG, PDF, PNG and TikZ export.
- New animations: polygons draw their outline edge by edge and then bloom their fill; deleted objects (and undone creations) fade out with a ring; hiding and showing cross-fade; undo/redo of a deletion redraws the objects in.
- Exports are clean figures: no glow, stars or screen effects, only the chosen preset (paper, worksheet, flat dark slide).
- Added marquee selection: dragging on empty canvas in the Select tool selects every point inside the rectangle and every object whose defining points are all inside. Delete removes the selection as a single undo step (`History::record_remove_many`, `delete_objects`).
- Added object snap (`Construction::snap_to_object`, key O / Settings toggle): new and dragged points are projected onto the nearest line, segment, ray or circle within 8 px. The dragged point's own constructions are ignored. The result is still a free point.
- Selecting a line, segment, ray, circle or derived line now rings its defining points with dashed handles.
- Added a documented numeric tolerance policy (`RELATIVE_TOLERANCE`, `PARAMETER_TOLERANCE`) with near-tangent, near-parallel, segment end-point and out-of-range tests.
- Added grid snapping (`Vec2::snapped`, `snap_to_grid`, key G / Settings toggle) for point creation and dragging.
- Added a direct third-party dependency notice inventory and a documented dependency-license review policy.
- Added `cargo-about` configuration/template for Rust core/WASM and Tauri dependency reports.
- Added npm dependency license scanning, HTML rendering, and a generated report index.
- Added `.gitattributes` for consistent LF normalization, binary asset handling, and generated-file classification, plus `.editorconfig` defaults.
- Added third-party notice copying to web builds and Tauri bundle metadata for the project license and dependency notices.
- Added a manual/PR-triggered license-audit workflow and documented lockfile/release requirements.
- Explicit `DependencyGraph` in `pnm-core` (`parents`, `children`, `ancestors`, `descendants`), exposed to the web app. Deleting an object now uses it (linear time instead of repeated full scans), and the properties panel shows what an object is built from, what uses it, and how many objects a delete would remove.
- Perpendicular and parallel lines through a point (tools N, A). They follow their reference line, segment, ray or another derived line, and can be intersected like any line. `pnm-wasm` exposes `straight_geometries()` so the renderer no longer recomputes line geometry.
- Segment, ray, midpoint and intersection constructions in `pnm-core`, exposed through `pnm-wasm` and the web UI (tools S, R, M, X). Midpoints and intersections are derived points that follow their parents; an intersection that no longer exists is hidden, not an error.
- Project files may now contain `segment`, `ray`, `midpoint` and `intersection` objects (schema version stays 1; older PnM versions cannot open files that use them). Objects may only reference objects with smaller IDs, which rules out dependency cycles.
- `scripts/check-license-reports.mjs` and `scripts/license-policy.json`: verify reports against lockfiles, `cargo tree` and an npm license policy.
- A "Licenses" link in the web app status bar pointing to the deployed third-party license index.
- `docs/COPYRIGHT_AUDIT.md`: dependency inventory, open owner decisions and distribution-readiness verdict.

### Changed

- 3D: a sphere is drawn with fewer and thinner lines: five parallels and five meridian circles as hairlines (a faint grid, not dashed when behind the surface) and no outline on its facets, so it reads as a ball without a dense wire mesh. Zooming in adds finer grid layers (the spacing halves at about 110 px and again at about 240 px of on-screen radius, fading in), so a large sphere does not look sparse; the engine offers them as extra layers (`Item.detail`) and the view decides which to draw.
- 3D: the dissolve at the borders of the view is now a CSS gradient mask on the canvas instead of four gradient strips painted every frame; an empty frame went from about 10 ms to 3-4 ms in the benchmark, and the dissolve no longer drops out while the machine is struggling. Hidden-edge lookups always go through the screen grid (30% less occlusion time on sparse scenes), and colour parsing is cached.
- 3D: where a face covers an edge is now solved exactly along the edge (`lib/hiddenLines.ts`) instead of sampled at 13 or 49 points, so the dashed/solid change falls exactly where the edge crosses the face's outline. In the benchmark, 30 cubes drawn with hidden edges dashed went from 24 to about 10 ms of drawing work per frame (spread out) and from 50 to about 10 ms (overlapping). Dashes keep their rhythm across a hidden stretch, a face's own edges no longer count it as covering them, and hidden edges stay dashed while the machine is too slow for the other effects. The 3D benchmark gained cube scenes (`/?bench=100`).
- 3D: a sphere now swells out of its centre when it is made and shrinks back as it fades when deleted. A deleted solid made of several pieces (a sphere's faces and rings) used to leave only its first piece fading while the rest vanished at once.
- Look: a very faint cold-blue nebula drifts behind the stars (painted once into a cached canvas and slid with `drawImage`), and the stage has a soft lighter centre fading to black at the edges.
- Look: one accent colour (a cold light blue, `--accent` in `app.css` and `ACCENT` in `renderer.ts`) now marks what you are touching: the selected or hovered object (unless you gave it a colour), its handles, the pulse when a point is placed, focus rings, active tools and sliders. A picked curve also gets a spark of white-hot light that runs once along it (about 0.9 s, skipped on a slow machine). Everything else stays black and white.
- View bar: the presentation button is now the last one, and grid and axes sit next to each other.
- 3D: the ground grid keeps its dissolve towards the distance at all times (it was dropped while a slow machine was moving). Its lines are cut into five pieces drawn in eight opacity levels instead of one gradient per line, which is also cheaper (the grid-and-axes-only frame went from 18-29 ms to about 11 ms in the benchmark). Points keep their glow unless the scene has over 200 items and the machine is slow.
- Narrow screens, 3D: the slider panel sits above the hint line instead of touching it.
- 3D: a sphere is now a polyhedron of translucent faces (24 x 12, 15 degrees each) like the faces of any other solid, with its meridians and parallels drawn faint like the ground grid instead of bright wire. Lines with a low opacity are now drawn that faint (the floor was 35%).
- 3D: points and lines that lie behind a translucent face are dimmed by it, and a line that passes through a face is dimmed only where it is behind (faces were always drawn under every line and point, so depth was hard to read). It is skipped while a slow machine is moving.
- Mobile: double-tapping no longer zooms the page (`touch-action: manipulation`, `maximum-scale=1`, and iOS gesture events blocked), so there is nothing to reload to undo.
- 3D: the viewer uses the same adaptive quality as 2D (no point glows, line halos or edge fade, and a flat ground grid, while a slow machine is moving; an orbit frame in the benchmark takes about a third as long), and dragging a 3D point no longer re-reads the object definitions on every move.
- Adaptive drawing quality: on a machine that cannot keep about 28 fps, the curve halo and the edge fade are skipped while panning, zooming or dragging and drawn again when you stop (a pan frame in the curve benchmark takes about half as long). Fast machines are unaffected.
- Panning and hovering over function graphs and equation curves no longer resample them: samples are cached over a box slightly larger than the screen (pan about 15x faster in the curve benchmark). Curve halos use one wide stroke instead of two.
- Function graphs and equation curves are evaluated through a compiled stack program (`Expr::compile`) instead of walking the expression tree for every sample; values are identical, and zooming a curve-heavy scene is about 25% faster.
- 3D: dragging a point and refreshing the object count no longer serialise the whole scene to JSON (`space_item_count`, `space_point`).
- The geometry engine's WebAssembly file is preloaded so it downloads while the page scripts load.
- `?bench=N` also measures startup, point drag, curve pan/zoom and hover hit-testing; results in `benchmarks/README.md`.
- Enabled `serde_json`'s `float_roundtrip` feature so saving and reloading a project is bit-exact (it previously shifted some coordinates by one ulp, e.g. 1.16 → 1.1600000000000001). Found by a new randomized round-trip test; no new dependencies.
- Restored `LICENSE` to the exact text of the repository's initial commit: the later edit had cut the MIT liability disclaimer and altered the holder line. The copyright holder line is `PnM contributors`, confirmed by the owner.
- The Tauri bundle now installs the full license set (`LICENSE`, notices, all generated reports, npm license texts, licensing guide) under `licenses/`, not only the notices and the index.
- CI and Pages deployment use `npm ci`; the license-audit workflow runs on every pull request, on `v*` tags and on relevant pushes, requires committed lockfiles, uses `--locked`, and fails when reports are stale.
- `THIRD_PARTY_NOTICES.md` now lists the MPL-2.0 components with source locations and no longer describes the reports as unverified.
- Undo/redo is now operation-based (`pnm_core::History`) instead of storing a full copy of the document per step. A drag is one step, merely pressing on a point no longer creates an empty undo step, and history keeps up to 500 steps. Randomized tests check that undoing and redoing arbitrary edit sequences restores the exact construction.
- The tool rail can be scrolled by dragging with the mouse (a drag never triggers a tool click), and by the mouse wheel when it overflows horizontally. Its scrollbar is hidden.

### Fixed

- **Tangent at a point on a curve** only worked after attaching a point to the curve with the Point tool and then clicking that point. Click the circle or conic itself (or a point that sits on it) and the tangent is made there.
- A hyperbolic dimension line **broke into a polygon when its points were dragged near the boundary circle**. It is now sampled again where it bends, so it stays round, and its number sits on a point of its own instead of the middle vertex.
- Going to the globe and back left dashed "shadow" rings with heights (`P3 z=0.28`) over the 2D sphere; the globe's points are the document's own and have none.
- A 2D vector's arrowhead vanished unless the vector was hovered or selected. Points (2D and 3D) are drawn a little smaller.
- Toolbar layout: on windows too narrow to hold the toolbar between the buttons on either side of it (roughly 760–1250 px wide, depending on the tools), it covered the undo, redo, geometry and 3D buttons. It now drops to a row of its own below them whenever it would overlap, and the hints and panels that hang under it move down with it. The file menu and the geometry menu are drawn above the toolbar instead of under it.
- Long menus scroll: a tool family's menu (for example Constraints) that is taller than the window now scrolls with the mouse wheel, its scrollbar, a mouse drag or a swipe, instead of running off the screen; the file menu can also be dragged. Entries no longer squash into each other, and the menu is a little wider so long names wrap less.
- Lag while working in 2D: the 3D view kept redrawing itself behind the 2D canvas on every frame (its idle orbit never stopped), about 1,500 canvas strokes a second doing nothing. A hidden 3D view now draws nothing, and the background sky drops to 10 frames a second once it has settled. Measurement dimension lines also no longer recompute every point's position once per measurement.
- Narrow screens: with the function tool open, the slider panel no longer covers the function list, and the zoom bar now sits above both instead of behind them.

## [0.3.0] — 2026-12-05

### Product direction

- Made PnM a web-first, local-first application: open the site and start using it without an account, login, registration, backend, or cloud service.
- Clarified that local autosave is browser-profile storage, not cloud synchronization or a substitute for downloading project files.

### Added

- Automatic local draft save and restoration using browser local storage.
- First-run welcome workspace with a one-click sample triangle and immediate access to the point tool.
- Pointer-centered wheel zoom, Space/middle/right-drag pan, zoom controls, reset view, and fit construction.
- Drag-and-drop `.pnm.json` project opening.
- Local theme persistence, file/tool keyboard shortcuts, and a visible autosave state.
- Explicit privacy and data ownership notes in the app and documentation.

### Notes

- The web app still runs entirely in the user's browser; local autosave is not synchronized between browsers or devices.
- No authentication, analytics, telemetry, API calls, or cloud storage are included in this release.
- Static JSON/TOML/YAML and targeted TypeScript/viewport checks passed; full Rust/WASM/Svelte builds remain unverified in this environment (see `docs/VERIFICATION.md`).
- Rust/WASM and frontend production builds have not been executed in this environment; see the handoff notes for the verification status.

## [0.2.0] — 2026-12-05

### Changed

- Replaced the experimental Dioxus-only application UI direction with a Rust-first hybrid architecture.
- Adopted Svelte + TypeScript for the UI and Canvas 2D for the initial live renderer.
- Kept mathematical and document logic in a standalone Rust core.
- Added a WebAssembly boundary so the same Rust geometry engine runs in the browser and Tauri WebView.
- Added an initial Tauri 2 desktop shell.
- Updated the project plan, architecture documentation, compatibility matrix, and roadmap.

### Added

- `pnm-wasm` WebAssembly bridge with a small typed engine API.
- Browser UI for selection, point, line, and circle construction.
- Canvas 2D renderer for supported objects.
- Project new/open/save flow for `.pnm.json` files.
- Rust-generated SVG export.
- Rust-side project input-size and object-count limits.
- Tauri capability configuration with no native plugin permissions enabled by default.
- Web, WASM, and desktop CI jobs.

### Notes

- 0.2.0 is an experimental foundation, not a feature-complete geometry editor.
- External format import, constraints, advanced geometry, GPU renderers, and publication exports beyond SVG remain future work.
- CI configuration is included, but this source handoff has not been verified by running Rust, WASM, npm, or Tauri builds in the current environment.

## [0.1.0] — 2026-12-05

### Added

- First experimental Rust geometry core.
- Initial Dioxus/WebAssembly UI prototype.
- Point, line, and circle construction.
- Basic project JSON support, undo/redo, and SVG export.

### Superseded

- The Rust-only Dioxus UI prototype has been superseded by the 0.2.0 hybrid architecture. The independent Rust geometry model remains the foundation.
