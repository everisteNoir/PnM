# The p-adic plane: close means many last digits in common

Take a prime `p` and write whole numbers with the digits 0 to `p − 1`. In the **p-adic plane** two numbers are close when many of their *last* digits agree: for `p = 3`, 1 and 10 are close, for their difference is 9, and 1 and 82 are closer still. If the difference can be divided by `p` just `k` times, the distance is `1/pᵏ`. Of two points it is the larger of the distances of their coordinates.

It is a distance, but one that we do not know from paper. No side of a triangle is longer than the longer one of the other two, so the two longest sides are always equal. Every point of a circle is its centre. And two circles never cross: one is inside the other, or they have nothing in common.

## The picture

The plane is a square of `p × p` squares, one for each last digit of `x` and of `y`. Each of them is again `p × p` squares, for the digit before the last, and so on, as deep as one zooms in. The smaller ones come in as one gets closer, and fade away again as one goes back. Two points are `1/pᵏ` apart when the smallest square that has both is `k` levels deep. For an odd `p` the digits are laid out from `−(p − 1)/2` to `(p − 1)/2`, so that 0 is in the middle; for 2 it is at the lower left corner.

The squares of the first level stand as the points of the [finite plane](../FINITE.md) do, and a figure seen by its last digits alone is a figure there.

The plane is 10 units wide for every `p`, and there is nothing beyond its sides.

## Tools

| Tool | What it makes |
|---|---|
| Point | Two whole numbers, to 30 digits for `p = 2`, 19 for 3, 13 for 5 and 11 for 7. A point that is placed takes the digits that can be seen at that scale, and then 0 |
| Line | All points of the line with whole coordinates: `p` squares in the first level, `p` in each of them, and so on. Two points have one line |
| Parallel, Perpendicular | Through a point. Directions `u` and `v` are perpendicular when `u · v = 0` |
| Intersection | Of two lines. It is not there when its coordinates have `p` in the denominator, so lines that are not parallel may miss each other |
| Point on | A line |
| Midpoint | Half of the sum. For `p = 2` only when both sums can be halved |
| Circle | A centre and a point: the square of all points no farther than that one |
| Triangle | Its three corners, with the smallest square that has all of them, and the one that has the two closest. They are one when all sides are equal |
| Distance, Radius | `1/pᵏ` |

In the order of picking, as objects of the engine:

| Object | Kind | Picked |
|---|---|---|
| Line | `line` | two points |
| Parallel, Perpendicular | `parallel`, `perpendicular` | a point, then a line |
| Intersection | `intersection`, number 0 | two lines |
| Midpoint | `midpoint` | two points |
| Circle | `circle` | its centre, then a point |
| Triangle | `built`, `{"what": "padic_triangle", "of": [1, 2, 3], "numbers": []}` | three points. It can be looked at only: nothing is built on it |
| Distance, Radius | `measure`, `distance` and `radius` | two points; a circle |

Each number has the count of its digits that are known. Dividing by `p` costs one, so the meeting of two lines whose directions are close is known to fewer digits than the points. The engine says how many, and never draws or measures more: two points that agree in all digits that are known of them have no distance.

**Duplicate** adds the same small multiple of a power of `p` to all numbers of the figure. That changes no distance, so the copy is as large as the figure; it lands where the two can be told apart on the screen, and never on a point that is there.

## Setting: p

`{"padic": {"p": 3}}`, one of 2, 3, 5 and 7, and 3 to begin with. A free point keeps its two numbers, the ones closest to 0 that have its digits, and is drawn where these are to the other base. Nothing lies between two primes, so the figure goes from one picture to the other in one step.

## In 3D: the tree

The height is the count of digits. Every square has a node over its middle, tied to the nodes of the squares in it, and the points are at the top. The ways up to two points are one until their digits begin to differ: the lower they part, the farther the points are from each other. A line is the part of the tree that leads to its points, and a circle one node with all above it. At `rise` 0 it is the flat picture, and the branches fade in as it rises.

## What is not there

- No order, so no segments, rays, polygons, angles or areas.
- No circle with a line or another circle in common: they share whole squares and not single points.
- GeoGebra export is not offered. SVG, PDF, TikZ and PNG show the squares down to 12 pixels.

## What the app can ask

`ask_plane(what, with)`.

| What | With | Answer |
|---|---|---|
| `grid` | `x0, y0, x1, y1, pixels per unit` | The outlines of the squares of the plane in that window, the largest first, of every level whose squares have at least 12 pixels. Each begins with NaN and then minus its strength: squares come in from 12 pixels on and are there in full at 24 |
| `squares` | `pixels per unit, x0, y0, x1, y1` | Every line in that window: its `id`, how many places follow, and these. They are the outlines of its squares, each after NaN and minus its strength: the smallest ones, which come in from 2 pixels on, and while they do, the ones they are in. `curves` has the same for the whole plane, with no more than 800 squares of a line, so for what is zoomed in ask here |
| `squares` | `id, pixels per unit, x0, y0, x1, y1` | The squares of one line in that window, as small as 3 pixels, as `x, y, half, level`: the middle, half the side, and how deep it is; of a circle its square; of a triangle its one or two, the larger first |
| `place` | `x, y, pixels per unit` | The point that a place of the picture means: the digits that can be seen there, and then 0. Ask this before a point is added or dragged, so that it has simple numbers |
| `preview` | `kind, x0, y0, x1, y1` | The line (`kind` 1) through two places that are not in the figure yet, or the circle (3), as outlines with NaN, NaN between them |
| `number` | `id` of a point | How many digits are known, and then `x, y` for each of them, the last one first |
| `sides` | `id` of a triangle | The `k` of the sides `1/pᵏ`, from the first corner to the second, the second to the third, the third to the first |

## Examples

- **Two sides are equal.** For `p = 3` the points (0, 0), (9, 0), (3, 6), their triangle, and the three distances 1/9, 1/3, 1/3.
- **Every point is a centre.** Points (1, 1), (4, 1), (1, 4): the circle about the first through the second, and the one about the third through the first. They are the same.
- **Lines that miss each other.** For `p = 3` a line through (0, 0) and (1, 0), and one through (0, 1) and (3, 2): they would meet at x = −3, and do. With (0, 1) and (1, 4) they would meet at x = −1/3, and do not.

A whole number `n` is drawn at `h · (d₀ + r (d₁ + r (d₂ + …)))`, with its digits `d₀, d₁, …` from the last one on, `r = 0.85/p` and `h = 10 (1 − r)/(p − 1)`; for `p = 2` each digit is `−1/2` or `1/2`.

## In the engine

`crates/pnm-core/src/planes/padic.rs`. All of it is whole numbers mod a power of `p`, as large as leaves room for the product of two in 64 bits. A direction is divided by `p` as often as it can be, so that one of its two numbers has an inverse, and the points of a line are then the places `a + t·v` for all whole `t`.

The tests go through the four primes: the two equal sides, circles that are nested or apart, meetings against the same ones in fractions, and the last digit against the finite plane.
