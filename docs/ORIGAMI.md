# Origami: constructing by folding

In **Origami** (folder **Constructions** of the geometry list) the plane is a sheet of paper. Lines are not drawn with a ruler: each is the crease that is left when something is folded onto something else. Everything else, such as segments, circles, polygons and measurements, is the pencil of the Euclidean plane.

## The sheet

A square to begin with; also A4, the golden rectangle, a strip or any other rectangle, an equilateral triangle, half a square, a regular pentagon, hexagon or octagon, a circle, or a sheet of one's own whose corners are dragged with the Move tool. Its size and its two colours are set in the panel. The corners A, B, C, D… and the sides are objects that belong to the sheet: they are folded from and onto, and cannot be moved or deleted. Points go on with the next letters.

Another sheet has other corners. When something was built on one that the new sheet does not have, it is named and asked about first.

## Fold

One tool makes every fold. What has to meet is said by tapping and dragging, and the paper is folded under the hand while something is dragged:

| Gesture | What it says |
|---|---|
| Tap a point | The crease goes through it |
| Drag a point onto a point | The two meet |
| Drag a point onto a line, a side or a circle | It lands on it |
| Drag a line onto a line | The two meet |
| Tap a line | It is folded onto itself: the crease is perpendicular to it |

An empty place of the paper that is tapped, or where a point is dropped, becomes a point. What has been said is written over the panel and can be taken back piece by piece. When it is enough for a crease, the app names the axiom and how many folds there are:

| Said | Axiom | Folds |
|---|---|---|
| through a point, through a point | O1 | 1 |
| a point onto a point | O2 | 1 |
| a line onto a line | O3 | 1 or 2 |
| through a point, a line onto itself | O4 | 1 |
| through a point, a point onto a line | O5 | 0 to 2 |
| a point onto a line, twice | O6 | 0 to 3 |
| a point onto a line, another line onto itself | O7 | 0 or 1 |

A single fold is made at once. Of several, the one pointed at is tried on the paper, and a click takes it; **Take all** takes them all. A crease that would miss the paper is not offered. After the fold the paper opens again and the crease stays, dashed.

**Where it lands** gives the mirror image of a point across a crease.

## Points and lines by their formulas

The formula bar (**Point, line or slider by its formula**) takes on paper

- a point, `(1, 2)` or `P = (c - a, b)`, whose coordinates are formulas of sliders and may name what is in the figure, as `(x(A), 0)`; Properties shows both and takes others;
- the equation of a straight line, `y = -1`, `x = -a - c` or `y = x/2 + 1`, which can be folded onto like a side. It is drawn as far as the paper goes;
- a slider, `a = 1`.

So the cubic `t³ + at² + bt + c = 0` is solved after Beloch with three sliders, `(0, 1)` onto `y = -1` and `(c - a, b)` onto `x = -a - c`: the slopes of the creases are its roots, and they follow the sliders.

## Why a crease is where it is

**Show why**, in the panel, draws the curves that a crease has to touch, while a fold is being said, for the crease made last and for one that is selected:

- a point onto a line: the parabola with that focus and directrix;
- a point onto a circle: an ellipse when the point is inside, a hyperbola when it is outside, with the point and the centre as foci;
- through a point as well: the circle about it on which the other point lands, so there are as many folds as it meets the line.

Where the crease touches, two equal lengths are marked: to the point, and to the place where it lands. The folds of O6 are the common tangents of two parabolas, which is why there can be three.

**Trace**, in the bar of a fold that has only one point brought onto a line or a circle, makes all those folds: a point that runs along the target, its crease, and the curve that the creases touch. Drag that point to go through them one by one. Other traces are made with the Locus and Envelope tools.

## In 2D and 3D

The flat view shows the paper from above: the part that is folded over lies on the rest, with its back up, and what it covers is faint. In 3D the same sheet lies in space, is folded there with the same tool, and can be looked at from all sides; beside the paper the pointer turns the view. The sheet tilts from one view into the other.

## What is not there

- Fold makes the crease and opens the paper again. Only one crease is made at a time, so constructions that need two at once, such as the eleven-sided polygon, are not possible.
- No lines, perpendiculars, parallels and bisectors, for a fold makes each of them; no constraints, no graphs and no solids.
- GeoGebra export is not offered. SVG, PDF, TikZ and PNG show the opened sheet with its creases dashed.

## In the engine

`crates/pnm-core/src/origami.rs` has the sheet and the folds, `fold.rs` the paper on its way over, `creases.rs` the curves that creases touch, and `coordinates.rs` points by their coordinates.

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

A condition is `through` (`point`), `onto` (`point`, `target`), `align` (`line`, `target`) or `itself` (`line`). A file whose corners and sides do not belong to its sheet, or with a kind of object the Euclidean plane does not have, is refused.
