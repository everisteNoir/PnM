# Origami: constructing by folding

In **Origami** (folder **Constructions** of the geometry list) the plane is a sheet of paper. Lines are not drawn with a ruler: each is the crease that a fold leaves. Points, segments, rays, circles, conics, polygons and measurements are the pencil of the Euclidean plane. What a fold does by itself, such as bisectors, perpendiculars, feet and mirror images, has no second tool here.

## The sheet

A square to begin with; also A4, the golden rectangle, a strip or any other rectangle, an equilateral triangle, half a square, a regular pentagon, hexagon or octagon, a circle, or a sheet of one's own whose corners are dragged with the Move tool. The button with its name, in the panel, unfolds all of these with its size and its two colours, and folds them away again. The corners A, B, C, D… and the sides are objects that belong to the sheet: they are folded from and onto, and cannot be moved or deleted. Points go on with the next letters.

Another sheet has other corners. When something was built on one that the new sheet does not have, it is named and asked about first.

Ctrl A chooses everything that was put on the paper, hidden or not, and Delete then leaves the blank sheet.

## The seven folds

The button **Fold** has seven tools, one for each of the axioms that say what a single fold can do (keys F and 2 to 7):

| Tool | What it is told | Folds |
|---|---|---|
| **O1** · Through two points | two points, or any two places | 1 |
| **O2** · Point onto point | a point and the point it lands on | 1 |
| **O3** · Line onto line | a line and the line it lands on | 1 or 2 |
| **O4** · Through a point, square to a line | a point and a line, in either order; the line is folded onto itself | 1 |
| **O5** · Point onto line, through a point | a point and the line it lands on, then a point the crease goes through | 0 to 2 |
| **O6** · Two points onto two lines | a point and its line, then another point and its line | 0 to 3 |
| **O7** · Point onto line, square to a line | a point and the line it lands on, then a line that is folded onto itself | 0 or 1 |

The words under the tools say what comes next. The paper is folded over and opens again, unless it is to stay folded, and leaves its crease, dashed. All seven work in 2D and in 3D, on paper that is kept folded, with the mouse and with a finger. A small arrow shows where the part that turns will land, and the paper takes it up on its way over. Its head is filled for a valley and hollow for a mountain.

### O1: a crease from place to place

Drag across the paper, or tap two places. The line is shown dashed over the whole sheet while it is drawn, and each end is caught by what is near it, with a small ring and a word that says by what:

- a **corner** of the sheet, or another **point**;
- a **crossing** of two lines;
- a **midpoint**, of a side, of a line or of a part of one;
- else an **edge**: a side, or any other line or circle.

Hold Alt, and an end lies wherever it is put.

Then point at one of the two parts of the paper: it lifts a little, and an arrow shows where it goes. Click it, and it folds over; with a finger, tap it. Esc drops the line, and so does drawing another one. A line that does not go across the paper is not taken.

The two ends are points of the figure. One that is there already is used; at a crossing or a midpoint that very point is made, so the crease follows when the figure changes; on an edge it is a point that runs along it, and anywhere else a free one.

### O2 to O7: what has to meet

Drag a point or a line to where it is to land, or tap the one and then the other; the paper is folded under the hand on the way. What was tapped first has a ring round it, and is let go of when it is tapped again. The sides of the sheet are lines too, and a point lands on a circle as well. An empty place that is tapped where a point is asked for becomes one.

What has been said is written over the panel and can be taken back piece by piece. When it is enough for a crease, the number of folds stands beside the name of the axiom; **no fold** means that there is none. A single fold is made at once. Of several, the one pointed at is tried on the paper, and a click takes it; **Take all** takes them all. A crease that would miss the paper is not offered.

The example **Three folds that solve a cubic** solves `t³ + at² + bt + c = 0` after Beloch with O6: `(0, 1)` goes onto `y = −1` and `(c − a, b)` onto `x = −a − c`. The slopes of the creases are the roots, and they follow the three sliders a, b and c.

**Where it lands** gives the mirror image of a point across a crease.

## Keeping it folded

With **Keep folded**, in the bar of the tool, the paper does not open again, and the next fold is made on it as it lies: through all of its layers, with points and lines where the paper has brought them. The bar says which way it goes:

- **Over** lays the part that turns on top of the rest, a valley as one looks at it; **Under** lays it beneath, a mountain;
- **All layers**, or only so many of them, counted from the side they turn to. Where the layers hang together in such a way that the paper would have to tear, it stops there and stays as it was.

One fold through several layers leaves a crease in each. They belong to that fold: they go with it, and follow when a point is dragged. In the layers that lie with their backs up a valley is a mountain, which is how a crease pattern comes to have both. The slider **Fold** then opens and closes the folds one after another, and says which of them is on its way. This is exact at every moment, for each fold turns stiff paper about one line. Undoing the last fold opens it.

A new fold goes on from the paper as it lies when that is folded all the way; on the open sheet it is one on the open sheet. At most 24 folds are kept, and 256 layers.

## Why a crease is where it is

**Show why**, in the panel with the tools O5 to O7 and for a crease made by them, draws the curves that a crease has to touch, while a fold is being said, for the crease made last and for one that is selected:

- a point onto a line: the parabola with that focus and directrix;
- a point onto a circle: an ellipse when the point is inside, a hyperbola when it is outside, with the point and the centre as foci;
- through a point as well: the circle about it on which the other point lands, so there are as many folds as it meets the line.

Where the crease touches, two equal lengths are marked: to the point, and to the place where it lands. The folds of O6 are the common tangents of two parabolas, which is why there can be three.

**Trace**, in the bar of a fold that has only one point brought onto a line or a circle, makes all those folds: a point that runs along the target, its crease, and the curve that the creases touch. Drag that point to go through them one by one. Other traces are made with the Locus and Envelope tools.

## Mountains and valleys

**Mountain / valley** says which creases stay folded, and which way: a valley is dashed, a mountain has a dash and a dot, and a crease that is not folded stays thin. Tap a line, or a segment or a ray drawn with the pencil. A part of it goes from one line that crosses it to the next, so the parts round a point can go different ways; **Whole line** marks them all. Tapping a part again the same way takes the mark off. A part is kept by the lines that end it, so it stays the same part while the figure is dragged.

**Folded by**, in Properties of a line that is marked, is the angle it is folded by when all is folded: 180° until it is changed, where the paper lies on itself. At less the crease stops there, as the wings of a crane do, which are only bent down. The slider keeps to it also when that crease is folded alone. When everything else can close flat without them, such creases wait for it: the slider first closes the paper, up to 0.8, and then turns what lies beyond them. Otherwise all creases go to their angles together, like the pleats of an umbrella. Paper with such creases that meet in the middle of the sheet is turned so that this middle stays level, and a crane stands upright.

**Vertex check** looks at a point where creases meet and says whether the paper can lie flat round it. It colours every other angle, and writes both sums and the difference of mountains and valleys:

- **Kawasaki**: the angles taken in turn, every other one, add up to 180°. That needs an even number of creases.
- **Maekawa**: mountains and valleys differ by two.
- Both can hold and the paper still not fold: beside a smallest angle one crease has to be a mountain and the other a valley, or else the two sides run into each other. That is checked too.

What does not hold is red. **Make it fold flat**, in Properties, turns or adds one crease, or marks some of them another way, whatever is enough. A crease it adds stays the right one while the others are dragged.

**Repeat a cell of creases** takes three points, a corner of a cell and the two corners beside it, and repeats what is marked inside that parallelogram over the whole sheet. So eight short creases make a Miura fold. The copies are no objects: they follow the cell while its creases are dragged or marked another way. Properties says how many **Columns** and **Rows** there are, from the cell on, or fills the paper. A crease that is not longer than the cell belongs to it when its middle is inside, and may stick out; of a longer one the part inside is taken. Where a crease is marked already no copy is laid over it.

**Two colours**, in the panel as soon as something is marked, paints the faces between the creases so that no two along a crease are alike. That works whenever the paper folds flat, and the second colour then shows the faces that lie with their backs up.

**Creases**, in the panel as soon as there are any, shows or hides them. Folded paper hides them by itself, whether the slider **Fold** is above 0 or the paper is kept folded, so that only its edges and faces are seen. What you choose is remembered separately for the flat sheet and for folded paper. A new crease is always shown on the flat sheet, and one that is selected stays visible.

## Folding all of it

As soon as there is a crease, the panel has the slider **Fold**: 0 is the flat sheet, and at 1 it is folded all the way. It works in 2D and in 3D. What it folds is said beside it:

- **The chosen crease**, when one is selected with the Move tool, whatever else is on the paper. The part turns that turned when it was made; after the figure was opened again, the one that holds the point brought over, or else the smaller part. A crease that is a mountain goes beneath the rest.
- **All marked creases** at once, when none is selected and something is marked as a mountain or a valley. Esc or a click beside the paper lets go of the one that is selected. Steps of a presentation do either: **+ Fold the paper** folds everything that is marked, and **+ Fold selected** goes over one crease and back again, or, with no crease selected, there is one such step for each crease. A step for one crease shows it from then on, and can leave the paper folded; what is folded otherwise opens first.
- **Arrows** (off at first) shows the fold of one crease as the drawings of the axioms do: its crease dashed, also while the other creases of folded paper are hidden, and an arrow from each thing that it brings onto another to where that comes to lie, with a dot when that is a place on a line. A crease through two points, or through a point and square to a line, has one arrow across it. The arrow begins where the thing is now, so at 0.25 the paper, the crease and the way that is left are seen together, and it goes as the paper lands. The head is hollow for a mountain. Pictures that are exported have the arrows that are shown.
- **The last crease**, when none is selected and nothing is marked.
- On paper that is kept folded, its folds, one after another.

On the way it says what is seen of all that is marked:

- **Simulated**: on the way all creases turn at once, and the paper comes to rest where it is strained least. That is a simulation, and the paper is stretched by a few parts in ten thousand. Where a tip of several layers is turned inside out, as the neck of a crane is, those creases begin when the rest is more than half closed, as they would by hand; paper cannot do it sooner, and there it is stretched by up to one part in a hundred.
- **Folded flat**: this state is exact, for every face is put there by the reflections in the creases before it.
- **Folded**: the same with creases that stop at an angle. What has waited for the rest to close is exact as well; what is folded together with it is simulated.
- **Does not fold flat**: round the points with a red ring the paper would have to tear. It is folded as far as it goes.
- **A crease stops short**: at the red rings a marked segment ends where no other crease goes on, and paper cannot be folded along such a line.

The face in the middle of the sheet lies still. Points can be dragged with the Move tool while the paper is folded; any other tool opens it first. Whether faces run through each other is not looked at, except round each point.

## Cutting

**Cut** takes the scissors: a straight line drawn across the paper cuts it there as it lies, through every layer, and the smaller part falls off. What is going to go is shaded while the line is drawn. Fold a square to a quarter and once more to an eighth, cut the closed corner off, and open it: that is a star. The line may begin and end beside the paper; its two ends are points, and dragging one moves the cut in every layer. **Keep the other part**, in Properties, changes the sides. Paper that has been cut goes on being folded, and a part that has come loose lies where it was.

## In 2D and 3D

The flat view shows the paper from above: the part that is folded over lies on the rest, with its back up, and what it covers is faint. In 3D the same sheet lies in space, is folded there with the same tool, and can be looked at from all sides; beside the paper the pointer turns the view. On the way into space the sheet is first seen from straight above, as in the flat view, and then the view tilts; the way back is the reverse. Until it is there it can only be watched.

## Crease patterns from other programs

**Open** in the menu also takes a `.fold` file, the format of [FOLD](https://github.com/edemaine/fold) that Origami Simulator, ORIPA, Rabbit Ear and others write, and **Export crease pattern (.fold)** writes one. The outline becomes the sheet, 8 along its longer side, and each crease a segment that is folded as a mountain or a valley, or not at all. What cannot be kept is said: cuts and joins, creases that are folded to an angle in between, and other frames of the same file. A sheet with an outline that goes in, with holes, or with more than eight corners is refused. In the file that is written, lines that are not folded are unassigned creases; circles, texts, measurements and what is hidden are left out, and that is said too. [COMPATIBILITY.md](COMPATIBILITY.md) has the details.

## What is not there

- Only one crease is made at a time, so constructions that need two at once, such as the eleven-sided polygon, are not possible, and neither are reverse, squash and petal folds. A pattern that has them can be marked and folded as a whole.
- A cell is not repeated on paper that is kept folded.
- No lines, perpendiculars, parallels and bisectors, for a fold makes each of them; no constraints, no graphs and no solids.
- No coordinates: no grid, no axes and no snapping to a grid, on the page, in space or in exports, and no points, lines or sliders by their formulas. A drawing that has such points, lines and sliders still opens, and they still move.
- GeoGebra export is not offered. SVG, PDF, TikZ and PNG show the sheet as it lies: opened, with its creases dashed, or folded, with its layers in the colours of front and back; on white these are pale, so that the creases and arrows on them stand out. The frame holds the opened sheet, every point that is shown and, for a fold along one crease, all of its way, so pictures of that fold at different angles fit over each other. Creases that are hidden on the screen are left out, and so are measurements and angles of folded paper, which belong to the opened sheet.

## In the engine

`crates/pnm-core/src/origami.rs` has the sheet and the folds, `fold.rs` the paper on its way over, `aim.rs` what catches the ends of a crease that is drawn, `creases.rs` the curves that creases touch, and `coordinates.rs` points by their coordinates. `pattern.rs` has the marked parts, the faces between them and what holds round a corner, `simulate.rs` the folding of all of them at once, with the equations of `sparse.rs`, and `layers.rs` what is seen of the folded sheet and of the figure on it. `stack.rs` has the layers of paper that is kept folded, `repeat.rs` the copies of a cell and `cut.rs` what the scissors take. Layers as parts of the sheet, each with the motion that brings it to its place, are how [Origamio](https://github.com/hannesgao/Origamio) (MIT) by Hannes Gao holds folded paper too; that code is written anew as well. The simulation is the bar-and-hinge model of [Origami Simulator](https://github.com/amandaghassaei/OrigamiSimulator) (MIT), written anew: it looks for each place of rest from the one before.

A crease is the line `n · x = d` with `|n| = 1`. Each thing that is said is an equation for `n` and `d`:

- through `Q`: `d = n · Q`;
- `P` onto the line `m · x = c`: `d = n · P + (c − m · P) / (2 n · m)`;
- `P` onto a circle: a quadratic for `d`;
- a line onto itself: `n` runs along it.

Two of them leave an equation for the direction of `n`, of the third degree at most, so there are up to three creases. This is where folding goes beyond ruler and compass: with `P₁ = (0, 1)` onto `y = −1` and `P₂ = (c − a, b)` onto `x = −a − c` the slopes of the creases are the roots of `t³ + at² + bt + c`.

A crease keeps what was said of it and which of the solutions it is, so it follows when a point is dragged. The solutions are counted by where the point lands along the line, and one that comes or goes does not make the others change places.

In a `.pnm.json` document:

```json
"geometry": { "family": "origami", "model": "paper_sheet", "paper": { "kind": "square", "size": 8, "colours": "blue" } }
{ "id": 1, "label": "A", "kind": { "type": "paper_corner", "data": { "index": 0 } } }
{ "id": 9, "kind": { "type": "paper_edge", "data": { "index": 0 } } }
{ "id": 20, "kind": { "type": "fold", "data": { "conditions": [{ "type": "onto", "point": 1, "target": 11 }, { "type": "through", "point": 2 }], "index": 0 } } }
```

A line that is folded for good lists its parts in `folds`, as `[{ "way": "mountain", "from": 21, "to": 23 }]`: `way` is `mountain` or `valley`, and `from` and `to` are the lines that end the part; without one of them it goes on to the end of the line. `angle`, between 0 and 180, is how far a part is folded that stops short of lying on the rest.

A fold that is kept, or was made on folded paper, says so in `folded`; its creases in the other layers, a repeated cell and a cut are objects of their own:

```json
{ "id": 21, "kind": { "type": "fold", "data": { "conditions": [{ "type": "onto", "point": 1, "target": 2 }], "index": 0, "folded": { "on": [19], "layer": 0, "keep": { "way": "valley" } } } } }
{ "id": 22, "kind": { "type": "fold_layer", "data": { "fold": 21, "layer": 1 } } }
{ "id": 30, "kind": { "type": "repeat", "data": { "corners": [23, 24, 25], "columns": 0, "rows": 2 } } }
{ "id": 33, "kind": { "type": "cut", "data": { "from": 31, "to": 32, "on": [19, 21], "other": false } } }
```

`on` lists the kept folds that lie under this one, the oldest first. `keep` has the `way`, `layers` when not all of them turn, and `other` when it is the larger part. `columns` and `rows` are 0 for as many as the paper takes.

A condition is `through` (`point`), `onto` (`point`, `target`), `align` (`line`, `target`) or `itself` (`line`). A file whose corners and sides do not belong to its sheet, or with a kind of object the Euclidean plane does not have, is refused.
