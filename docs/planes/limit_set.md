# Limit sets: a figure repeated by a group of mirrors

An object of the inversive plane (see [INVERSIVE](../INVERSIVE.md)). Take a few circles and lines as mirrors. A figure between them has an image in each, that image has its images in the others, and so on without end. The copies get smaller and smaller and pile up at certain places: these are the **limit set** of the group that the mirrors generate. Möbius maps can be among the generators too, each given by three points and their images.

What comes out depends on how the mirrors lie:

| Mirrors | Limit set |
|---|---|
| Two that are apart | Two points, those that both inversions exchange |
| Two that touch | The point where they do |
| Two that cross at 180°/n | None: there are 2n copies, a kaleidoscope |
| Three, all apart or touching | Points of the circle that is at right angles to all three. When each touches both others it is all of that circle |
| Four or more that are apart | A dust of points |
| Four that touch one another | A packing of circles, the one that the Packing tool draws from three of its places of contact |

Three mirrors that touch one another do *not* give the packing: there is always a circle at right angles to three, and it keeps all of their limit points. The fourth one makes the difference.

## The tool

Picked: the mirrors, that is circles, lines or parts of them, and for each Möbius map its three points and their three images; then what is to be repeated, if anything: points, circles, lines, segments and polygons. The mirrors themselves are a good figure. Without one there is only the limit set.

In the app the mirrors come first, and with **Done** or Enter they repeat themselves. **Repeat a figure**, beside it, is for something else: what is picked from then on, up to 8 objects, is repeated in their place. **Add a map** takes the next six points for a Möbius map: three points, and where each of them goes, which can be one of the three as well. It can come before any mirror, for maps alone make a group too. Together there are up to 8.

As an object of the engine, added by `add_inversive`:

```json
{ "type": "limit_set", "data": { "mirrors": [7, 8, 9], "maps": [[1, 2, 3, 4, 5, 6]], "figure": [7, 8, 9], "depth": 3 } }
```

`maps` and `figure` may be left out. There are 1 to 8 mirrors and maps together, all of them different, and at most 8 objects in the figure.

`depth` is a slider, 0 to 60: how many steps the figure is repeated, a step being one mirror or map more. 3 is good to begin with. At 0 only the figure itself is drawn, with the limit set. It is set by `set_circle_count(id, depth, 0)`, as the depth of a packing. The limit set does not depend on it.

## What is drawn

`view_curves` has all of it in the colour of the object: the copies, each circle once however often the group comes back to it, points as small rings, and the limit set as dots of one pixel, with short strokes up to the places where two mirrors touch, for there the dots come too slowly. On the Riemann sphere it is the same, infinity included.

The search stops where copies are smaller than half a pixel, after 20 000 maps, or 6000 copies. Mirrors that cross at any other angle than 180°/n have no end of maps, and every place is near a copy. What is seen then is where the search has come to.

The flow and the turn of the sphere move the picture as they do the rest.

## Examples

- **A necklace.** Circles about (−3, 0), (3, 0) and (0, 3) through (−1, 0), (1, 0) and (0, 1); the three as mirrors and as the figure, 4 steps.
- **A circle out of three.** Circles of radius 1 about (−1, 0), (1, 0) and (0, √3), which touch. The limit set is the circle through the places where they do.
- **The packing out of four mirrors.** These three and the circle about (0, 1/√3) with the radius 1 + 2/√3, which touches all of them from outside. Drag one of them: the packing falls to dust.

## In the engine

`crates/pnm-core/src/inversive/limit.rs`. Each map is known by where it takes one place of the hyperbolic space over the plane, four numbers, so that two words for the same map are found out. The height of that place is the size of things under it. The place is chosen near the middle of the group, by moving it again and again to the middle of its images.

The tests have the cases of the table: two limit points at ±√8 for circles of radius 1 about (±3, 0), limit points on the circle at right angles, kaleidoscopes of 2n copies, and the packing, compared circle by circle with the one of the Packing tool.
