# Performance

Measured 2026-12-19, and again on 2026-12-23 where it says so, on the development machine: Windows 10, Intel UHD Graphics 620 (integrated GPU, Direct3D 11 through ANGLE), headless Microsoft Edge, canvas 1280×800 at 1×. Numbers are milliseconds as median / 90th percentile (or mean / p50 / p95 where the line says so). 16.7 ms is one frame at 60 Hz. A faster GPU changes the raster numbers most; the JavaScript and WebAssembly numbers move less.

How to repeat them (after `npm run build` in `apps/web`):

```powershell
node scripts/ui-test.mjs --bench 1000          # built-in benchmark (lib/bench.ts); also 100, 10000
node scripts/ui-test.mjs --bench-interact 1000 # real frames while hovering, panning, previewing, sliding
node scripts/ui-test.mjs --bench-open 10000    # opening the app with a draft of that many objects
```

## The scene

Half points, the rest segments and circles between consecutive points (`scene()` in `scripts/ui-test.mjs`, the same in `lib/bench.ts`). In the flat plane the points spread over ±14 × ±9 units, so many circles are larger than the screen. The Cayley–Klein scenes of `--bench-interact` keep their points within ±0.7, so they are smaller on screen and not comparable with the flat one.

## Startup and memory

From navigating to the app until the landing page has gone, the origin clicked as soon as it can be (`--bench-open`): the first visit, with nothing cached, then two more. The JS heap is read after the first, following a garbage collection.

| Objects | Open the app with the draft, before | After (2026-12-19) | JS heap after GC, before → after |
|---|---|---|---|
| 0 | 3.1 · 1.5 · 1.4 s | 2.6 · 1.4 · 1.4 s | 3.7 → 3.7 MB |
| 1,000 | 3.7 · 2.5 · 2.0 s | 3.3 · 1.8 · 1.7 s | 8.9 → 6.9 MB |
| 10,000 | 15.6 · 14.5 · 14.9 s | 6.7 · 7.3 · 5.9 s | 51.0 → 9.1 MB |

The WebAssembly module is 3.2 MB as served by the test server (uncompressed). Startup to a ready engine is about 1.3 s.

**Where the 10,000-object opening went** (CPU profile of an unminified build; the engine's part, reading the draft and the first snapshot, is under 0.1 s):

- **The Objects list put all 10,000 rows on the page,** behind the landing page, each with its own glide-in. Every glide reads the row's computed style while the rows before it are still being added, so the style of the whole list was worked out again for each row, and the toolbar's unfold transitions then laid out a page of 10,000 rows. That was about 4.6 s before the origin could be clicked. A group now shows 200 rows and 200 more each time its end is scrolled near (a "… more" line marks it), so a row still glides in when it comes.
- **The canvas was drawn behind the landing page,** where it is invisible (opacity 0), at the unfitted view. The display took about 4 s to rasterise that frame, and the click on the origin waited for it. Nothing is drawn there now until the origin is clicked.
- **What is left is raster.** Entering takes three frames (the landing page's fade has to start and to finish while the grid spreads and the camera glides to the drawing), and at 10,000 objects one frame takes about 1.5–1.8 s to rasterise on this machine (about 0.12 s at 1,000): the Canvas 2D cost described under Raster below, which only a change of renderer (E4) would cut. With the WebGL 2 layer (2026-12-23) the same draft opens in 3.6 · 1.9 · 1.8 s.

A UI test opens a 1,500-object draft and fails when the hidden canvas has been drawn on or when every row is on the page at once.

## Drawing (JavaScript side) and the WASM boundary

| | 1,000 objects | 10,000 objects |
|---|---|---|
| Redraw while panning and zooming, commands only (p50) | 2.7 | 23.6 |
| Point drag, per pointer event (p50) | 1.0 | 11.1 |
| Snapshot as JS objects (serde-wasm-bindgen, p50) | 0.8 | 12.0 |
| The same document as JSON text + `JSON.parse` (p50) | 2.1 | 18.9 |
| Geometry arrays: points, straights, circles, arcs, conics (p50) | 0.8 | 9.6 |
| Geometry arrays read into maps (p50) | 0.4 | 4.2 |

**E3, the boundary:** the snapshot crosses once per edit, not per frame, and serde-wasm-bindgen is already about 1.6–2.6× faster than the JSON route. A drag reads only the flat geometry arrays. At 10,000 objects an edit costs about 12 ms and a drag event about 11 ms, under a frame. Sending only what changed would save little next to the raster cost below, so it is not done.

## Raster: where the frames went on Canvas 2D

This section and E4 describe the app as it was before the WebGL 2 layer; the section after them, as it is now.

`--bench-interact 1000` (median / p90 / worst, raster included):

| Plane | Hover | Pan | Circle preview | K / Time slider |
|---|---|---|---|---|
| Euclidean | 116.6 / 133.3 / 149.9 | 116.6 / 149.8 / 183.3 | 116.6 / 133.2 / 149.9 | 199.5 / 249.8 / 416.2 |
| Galilean | 16.7 / 49.9 / 66.5 | 16.7 / 33.2 / 33.4 | 33.2 / 33.4 / 49.9 | 133.2 / 183.2 / 233.1 |
| de Sitter | 116.6 / 183.1 / 216.5 | 116.5 / 149.8 / 149.9 | 116.5 / 133.3 / 149.8 | 133.2 / 166.6 / 199.9 |
| Co-Euclidean | 17.0 / 66.5 / 83.3 | 16.7 / 33.2 / 50.1 | 16.8 / 33.4 / 50.0 | 133.2 / 183.2 / 249.7 |

The build before the Space/Manim themes gives the same numbers (Euclidean hover 133 ms), so they are not a regression. A CPU profile of a Euclidean hover shows about 0.3 s of our own JavaScript in 60 frames; the rest is rasterisation.

The same 1,000-object flat scene, raster-timed in `--bench` (mean / p50 / p95):

| Drawn | Time |
|---|---|
| Everything | 109.1 / 107.3 / 125.6 |
| Only the 500 points | 45.2 / 20.1 / 105.8 |
| Only the 333 segments | 46.9 / 47.2 / 54.8 |
| Only the 167 circles | 58.5 / 57.9 / 73.8 |
| Everything, glows off (what a lagging machine gets) | 70.7 / 65.7 / 92.2 |

Canvas 2D experiments on the same shapes, outside the app (frames by `requestAnimationFrame`, so in steps of 16.7):

- An empty frame or the 500 points alone: 16.6. Segments as thin translucent strokes: 33.3; as 1 px opaque lines: 16.7.
- The 167 circles' core stroke: 49.9. **Drawing only the arc of each circle that faces the screen gives the same 49.9:** the cost is the coverage of large overlapping anti-aliased strokes, not the parts off the screen.
- Reading one pixel back each frame (as the benchmarks do) does not change the frame time (133 with, 150 without).

**E2, culling:** objects off the screen already cost little: the recorded commands for 1,000 objects take 2.7 ms, and Skia clips cheaply. Cutting curves to the screen did not help where the time really goes, so no culling was added. Hover hit-testing is well under a millisecond at 1,000 objects, so no spatial index was added either.

## E4: Canvas 2D or WebGL 2

A WebGL 2 prototype drew the same scene: 333 segments, 167 circles as 128-sided polylines (21,581 pieces in all), each as an instanced quad with a soft edge, a halo pass and a core pass like the app's, and 500 round points.

| | Frame | Draw + read one pixel back |
|---|---|---|
| Canvas 2D (the app's way) | 133–150 | — |
| WebGL 2 prototype | 16.6 (held at 60 Hz) | 10.3 |

**WebGL 2 is clearly faster on this machine, at least eight times.** The prototype leaves out round caps and joins, dashes, per-object colours and the finer anti-aliasing of Canvas 2D. Moving the line and point layer to WebGL 2 would mean drawing those, the glows and every effect of both themes again, while texts, labels and exports stay as they are. That is a change of renderer, not a fix, so it waited for a decision. The owner chose it on 2026-12-23.

## The WebGL 2 layer (2026-12-23)

Lines, circles, curves, points and their glows are drawn on a hidden WebGL 2 canvas (`lib/glLayer.ts`) and copied onto the main canvas where they used to be drawn, so the order of the layers, the dark screen edge, the texts and the recorded video are as before. Straight pieces and arcs are instanced shapes whose edge is worked out per pixel. Without WebGL 2, or where it would run on the processor, Canvas 2D draws the same picture. (Since 2026-12-26 the layer lies under the canvas instead of being copied onto it; see the last section.)

`--bench-interact 1000`, median / p90 / worst. 16.7 (17.5–18 in some runs of the headless browser) is one frame of the display, so nothing in the table can be lower:

| Plane | Hover | Pan | Circle preview | K / Time slider |
|---|---|---|---|---|
| Euclidean | 16.7 / 16.7 / 16.8 | 16.7 / 16.7 / 16.8 | 16.6 / 16.7 / 16.9 | 16.8–33.1 / 33.4 / 66.6 |
| Galilean | 17.5 / 17.9 / 18.2 | 17.5 / 18.0 / 18.3 | 17.5 / 17.8 / 18.3 | 17.7 / 18.1 / 18.3 |
| de Sitter | 17.9 / 18.0 / 18.1 | 18.0 / 18.0 / 18.1 | 17.9 / 18.0 / 18.1 | 17.9 / 18.0 / 18.3 |
| Co-Euclidean | 17.5 / 17.9 / 18.4 | 16.7 / 17.5 / 276.8 | 16.6 / 16.7 / 16.8 | 16.7 / 33.3 / 49.9 |

**This benchmark no longer reads a pixel back every frame.** With the WebGL 2 layer the reading itself cost about a frame (33 instead of 17), which the app never pays. So the table is not measured the same way as the one above. Measured the new way, on the same day, the old Canvas 2D build gives 100 / 133 / 150 for a Euclidean hover, 83 / 100 / 183 for a pan and 100 / 117 / 117 for the preview; in the Galilean plane its median was already one frame.

With the display's limit lifted, a frame of the Euclidean scene (mean):

| | Hover | Pan |
|---|---|---|
| 1,000 objects, Canvas 2D | 111.5 | 168.8 |
| 1,000 objects, WebGL 2 layer | 8.4 | 8.2 |
| 1,000 objects in three styles, with dashes and polygons, WebGL 2 layer | 10.1 | 9.1 |
| 1,000 objects, Manim theme, WebGL 2 layer | 7.2 | 7.4 |
| 10,000 objects, WebGL 2 layer | 43.7 | 40.5 |
| 10,000 objects, with still names kept drawn | 18.1 | 24.2 |

At 10,000 objects most of a frame was the 5,000 names, drawn as text on Canvas 2D so that they look the same. While they stand still they are now drawn once, on a canvas of their own, and copied; an interaction test checks that the pixels are the same. A pan that is moving still writes them all.

**The K and Time sliders** had three more costs, none of them visible: the closed Objects panel measured each of its rows at every step, the 3D scene was built only to count its items, and the canvas was drawn three times a frame. The list now waits while its panel is closed, the count is taken when the 3D view shows, and a step is drawn once.

A profile of the K slider in the flat plane found four more:

- `f64::hypot`, behind every length: WebAssembly has no instruction for it, and the software version took 0.4 s of the 1.45 s the engine worked. `Vec2::length` is now a plain square root, safe within the coordinate limit.
- The guide "How these geometries are built" laid out all its formulas behind its closed panel whenever the plane changed (about 0.2 s, once). Its page is now set when it is opened.
- The Sphere / Elliptic switch, drawn with an empty `<i>`, had the browser load the italic system font (0.13 s, once) for a line without text.
- The status line glided in anew at every step, because the count in it ran.

**Same picture:** a sample drawing with all dash patterns, an arrow, fills and an arc, drawn both ways, has the same light within 0.5 % in both themes, at 1× and 2×; the differences are in the smoothing of the edges. An interaction test compares the two, and checks that the picture comes back after the graphics card drops the layer.

## The Cayley–Klein quadrics in 3D (2026-12-23)

Release build, 1920 × 1080, headless Edge on the Intel UHD 620, with a dev server running beside it, so the numbers are for comparing. Script time in ms per step of an orbit and of a drag of one point:

| 24 objects | 0.4.0, orbit / drag | Now, orbit / drag |
|---|---|---|
| Co-Minkowski | 9.5 / 40.8 | 3.7 / 9.0 |
| Galilean | 13.0 / 48.4 | 3.8 / 7.3 |
| Co-Euclidean | 14.8 / 61.6 | 2.6 / 6.2 |

With 200 objects, the median time between frames in ms (one frame of the display is 17):

| 200 objects | 0.4.0, orbit / drag | Now, orbit / drag |
|---|---|---|
| Galilean | 33 / 67 | 17 / 17 |
| de Sitter | 100 / 250 | 17 / 17 |

What it was, from a profile:

- The grid was made, sent and cut to the screen again on every move. It depends on the plane alone, so it is now read when K or Time changes.
- Each line was stroked in up to twelve stretches of different strength on Canvas 2D. They are now one stroke per colour on the WebGL 2 layer, where every piece carries its own strength; the seams between the stretches went with it.
- The points of the lines crossed from the engine as JSON, most of `space_json`'s time. They now cross as one array of numbers (`space_lines`).
- The scene was read twice per move, because assigning to a field of the viewer counted as a change of it, and the flat canvas behind the 3D view was drawn although it cannot be seen.
- Looking for the edges of faces made two strings for every piece of every line, also when no face was there.

## Bending with every length kept, and the conformal picture (2026-12-25)

K, Time and p used to keep the lengths of figures of up to 16 free points, and only distances from the origin in larger ones, because the solver built full matrices. It now works on each connected piece with sparse ones, for up to 250 free points and 400 lengths.

Work of the main thread per frame in ms, release build, 1280 × 800, headless Edge, nothing else running: half points, joined in one chain of segments and some circles, with K and Time at ±0.8 in the Cayley–Klein planes. One frame of this display is 17.8 ms:

| Objects | Plane | Drag a point | Drag K | Drag Time |
|---|---|---|---|---|
| 40 | Euclidean | 2.1–2.2 | 5.7–8.0 | |
| 40 | de Sitter, chart | 4.2 | 3.4 | 3.1 |
| 40 | de Sitter, conformal | 3.2 | 3.7 | 3.4 |
| 40 | anti-de Sitter, conformal | 3.3 | 3.6 | 4.5 |
| 200 | Euclidean | 5.1–5.5 | 8.0–9.5 | |
| 200 | de Sitter, conformal | 3.9–4.1 | 7.4–7.7 | 7.8–8.6 |
| 400 | Euclidean | 5.2 | 10.9 | |
| 400 | de Sitter, conformal | 4.4 | 12.3 | 13.6 |
| 400 | anti-de Sitter, conformal | 4.2 | 9.4 | 12.8 |

With the solver before, which kept no lengths at that size, 200 objects took 7.4 (Euclidean, K), 5.1 and 5.4 (de Sitter, K and Time). The middle and the 90th percentile between frames are one frame of the display in every row; the worst is up to four frames, once in a drag, where it is decided which lengths fit.

- A figure of 1000 objects is past the limit and keeps distances from the origin only, as before: 13–15 ms of work a frame while K or Time is dragged and 6 ms while a point is, the same with both solvers. Those are the quietest of four runs; in the others both builds took up to twice as long, because the machine was doing something else.
- A chain of 50 points takes 0.6–0.9 ms a frame in the engine (native, release), a net of 50 points and 119 lengths 1–2 ms, a net of 100 points 3–4 ms.
- Keeping distances from the origin that nearly follow from the lengths made the solver crawl (17 ms for the chain of 50). They are asked for only where a tenth of their equation is new.
- Which lengths fit is decided once, with the slider at a new place that has no room for them, and then kept while the drag goes on.

## Hyperbolic space, the solver's slopes and the size of the engine (2026-12-25)

**Online or on this machine.** The web app at its address runs as fast as a local build: the engine takes 3.3 ms for a step of K in both, and a frame of 200 objects 9–10 ms. What differs is the first visit, 4.5 s against 2.8 s, nearly all of it the download of the engine; later visits take 1.5 s in both. So two things were done: the engine became smaller, and a frame shorter everywhere.

- **Size.** 4.95 MB (1,446 kB compressed) became 4.23 MB (1,350 kB). The code that reads a 3D object from JSON was compiled four times, for text and for values and in two crates. Everything is read through `serde_json::Value` in `pnm-core` now. Built for size (`opt-level = "s"`) the engine would be 1,213 kB, but a step of K would take a quarter longer, so it is not.
- **The solver.** Of a step of K over 200 objects, half went into measuring every length eight times for its slopes. `Signature::slopes` has them as a formula: 2.23 → 1.26 ms a step at 200 objects and 5.48 → 2.75 ms at 400 (de Sitter, conformal; the engine alone, in Node).
- **Hyperbolic space.** The bent planes and solids of the ball are up to 800 small faces each. As text they were 752 kB a frame; as numbers in `space_lines`, with equal faces told once, the text is 2 kB. A volume is integrated by Gauss's rule of eight points instead of Simpson's (1.4 → 0.2 ms for a cube). In the Manim theme the glass of the ball is worked out once for each size it is shown in, since it looks the same from every side.

A corner dragged in the ball that a cube with its volume, a pyramid, a sphere, two planes and their sections hang on, work of the main thread per move in ms:

| | Before | After |
|---|---|---|
| `space_json` | 9.1 | 2.0 |
| Reading it | 4.3 | 0.1 |
| All, Space theme | 23 | 14 |
| All, Manim theme | 32 | 17 |

Both columns are of a quick build (`opt-level = 1`); as released, `space_json` takes 1.6 ms. The middle between frames is one frame of the display.

## Firefox and Safari: canvases over each other (2026-12-26)

Everything above was measured in Edge. In Firefox the same app was at times twice as slow, and at times not: it was decided anew each time the page loaded.

- **Why.** Firefox draws Canvas 2D on the graphics card, but cannot fill a gradient there, or stretch a picture. A canvas with a few of those in every frame is moved to the processor, and stays there. The four strips that dissolve the edge of the screen were gradients. From then on, each copy of the WebGL layer onto the canvas had to bring its pixels back: about 20 ms a frame, 60 at twice the resolution.
- **What changed.** The strips are pictures now, made once for each size and as large as they are drawn. And nothing is copied: what lies under the lines, the lines, and the words are canvases of their own, which the browser lays over each other (`Stack` in `lib/layers.ts`). Each dissolves at its own edge, the WebGL ones in a shader. In space one case is left: a line that comes after something already in front is copied over it.
- **The grid** is on the WebGL layer too, each line by itself. As one stroke it went over every pixel of the screen twice, which at twice the resolution was a quarter of what the graphics card did.
- **Tried and left out:** a CSS mask for the edge was slower in both browsers, and strips painted row by row were up to eight times slower on the processor.

Zooming, window of 1440 × 860, the UHD 620, release build, Firefox with a window; median / 90th percentile between frames in ms. The display shows a frame every 17 ms:

| | Before | After |
|---|---|---|
| 150 objects, canvas on the processor | 33 / 33 | 17 / 17 |
| The same at 2× | 83 / 100–117 | 17 / 33 |
| 1,000 objects | 17 / 33 | 17 / 17 |
| 1,000 objects, canvas on the processor | 33 / 50 | 17 / 17 |
| Angles, formulas, a region and an integral, at 2× | 17 / 33 | 17 / 17 |

`gfx.canvas.accelerated` set to `false` gives "on the processor" every time. Without a window Firefox puts the page together on the processor, so times taken there say little.

The load of the graphics card in Edge at 2×, from the counters of Windows, was 12–16 ms a frame before and is 12–13 now with 150 objects; frames came every 20–25 ms and come every 17.

**Safari has not been measured.** WebKit's build for Windows, the only one at hand, puts the page together on the processor: a frame takes 45–55 ms there before and after, of which the app's own work is 1–3 ms.

An interaction test zooms and fails when a layer is copied onto the canvas or a gradient is filled there.

### Every grid on the WebGL layer (2026-12-27)

The square grid was on the layer already; the bent ones, the polar one, distance circles, the rim and every grid on its way in or out were still Canvas 2D paths. Firefox cuts such paths into triangles on the processor, some 2,000 pieces a frame while a grid moves. Now they are pieces on the layer, and the shader works out the wave that lights them, the rim they end at and the window they are seen in. Straight pieces without a halo go right onto the layer instead of through the texture of the strokes, which spares two passes over the screen.

Window of 1900 × 930, 24 objects, Space, release builds, the UHD 620. The share of the display's frames that were lost, since medians hide this:

| | Before | After |
|---|---|---|
| Firefox, K dragged | 22–32% | 7–8% |
| Firefox, the second after a geometry is chosen | 45% | 18–22% |
| Edge, K dragged | 2% | 1% |
| WebKit for Windows, K dragged | 79–81% | 79–81% |

WebKit for Windows still says nothing about Safari: whatever is left out of the picture, it loses as many. An interaction test compares every kind of grid with its Canvas 2D fallback, at rest and halfway.

## Folding paper (2026-12-31)

A frame of the slider **Fold** worked out everything anew: the crease pattern, where its creases cut each stroke, and on which pieces of paper each part lies. All of that depends on the drawing alone. `Simulation` keeps it with the drawing it comes of, and `OnSheet` keeps the strokes, points and insides cut to the pieces; both go as soon as the drawing is no longer equal to that one. A frame is left with the shape for its share, the order of the layers and what they hide.

- Two faces are only compared if their boxes meet, and a stroke only with the layers over it whose boxes it reaches.
- Creases that folded paper does not show are named to `folded_view`, which leaves them out. They still hide what goes along them in a lower layer, or an edge would be seen there that was not before.

The slider in Firefox, in a window, three runs of each version in turn; milliseconds of the main thread per frame:

| | Before | After |
|---|---|---|
| Miura-ori, `folded_view` | 5.6–6.2 | 1.5–1.7 |
| Miura-ori, all scripts | 8.7–9.7 | 5.7–6.3 |
| Crane, `folded_view` | 3.9–4.1 | 1.0–1.2 |
| Crane, all scripts | 7.1–7.3 | 5.0–5.5 |

Frames lost vary too much from run to run on this machine to tell the versions apart in 2D (Miura-ori 5–12 % before and 3–11 % after, crane 1–3 % and 0–2 %). Both engines give the same numbers for the eight papers among the examples at 256 shares and settings, and the pictures in 2D are the same pixel by pixel.
