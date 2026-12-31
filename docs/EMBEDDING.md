# Putting figures on a web page or a slide

PnM can put a live figure on any page that takes HTML: a web site, or slides made with Slidev, reveal.js and the like. There is
nothing to install and no key to ask for. Every geometry can be embedded, in 2D and in 3D.

## With one line

1. Draw the figure in [the app](https://everistenoir.github.io/PnM/), or open one of its **Examples**.
2. Choose **Copy embed code** in the menu.
3. Paste it into the HTML of the page.

This is a whole line, a triangle with three right angles at the corner of a box, to paste and try:

```html
<iframe src="https://everistenoir.github.io/PnM/?embed=1&amp;view=3d&amp;theme=space#figure=xZVLbtswEIb3PsVg1oKhR_zSMbotAmMsTWy2EumS49Sq4TvlDDlZIdl6OBLiOHAbLSTyp4b8fg7BOYwA0CUbzmn5zNYpozGG0CtlzXtZqhRjCPxKyFkoJSGM4XCsFLP6wYk4jOH7CADgUL0B8BTm1d2fSpdCPQyAUmwZY8CtUVrQawfqBRoFyp-ckhNaVwfAfbnM2Pcu1QJj8MeTjngcvW2dvkdvgDv8P9zRvbmjr9zv8PPcDx_gdrzO-Tq5E7LSPXqVytWs4S1Mk_szhQNM0S1M0_szRQNMwS1Msw8wkV5nfI2Iejv0zFZ430vmqoettGaLMYjdcZ-9AXRSZHxJ6H7tyPJl6Dtm5_c0Gw2bDXtmg68xu7in2WDYbNQzG_57syOAx6p6ico5U5r75YuS8_WHqaXfjUEUsmvu1LvyeWiJJ21zem49NrHpzlI56zIv48Op39yimNC2Xu-b2ekUCBJjNVswTyAbhpXZe2A0yMYyl6ISB06l7HAwgS2_0qlKSPh9D7MWfN42F1c8BJNhD-HMf32JIZj7ry9AOq0sLMqObEiALEOunFN6DSTV4MktvsnPmk3OYosms_hEucqKUx3Lig2nlrKzM8xNyll3yOil5vom7Kidg1IfbVyZfbtDTv3hyxR3K95F2Q7Hfr1JDfxxdPwL" title="A triangle with three right angles" width="100%" height="420" style="border: 0"></iframe>
```

What stands after `#figure=` is the figure itself, packed. So there is no file to put on a server, and nothing to set up there. The
reader's browser unpacks it, and it is not sent anywhere. The page itself may lie on a server or be opened as a file from the
disk. Most figures take less than a thousand letters, a crane of folded paper three thousand.

- The frame shows the figure as you saw it: in 2D or 3D, in the same theme, with or without the grid and the axes, with its dual if that is shown, and
  the paper folded as far, along the crease you had chosen and with its arrows if they are on. The panel of the geometry comes along if it is open: close it
  before you copy, and the frame has none. The view fits itself to the frame, and a figure in 3D is seen from the usual side.
- To change the figure, change it in the app and copy the line again. Save the figure as a file too: that is the one to go on working with.
- Change `width`, `height` and `title` as you like. A screen reader says the title.
- Without `embed=1&amp;` the same address opens the whole app with the figure in it, with all the tools. That works in a frame as well, for drawing
  in the middle of a talk, and as a link.

## In slides

Paste the same line into a slide. In [Slidev](https://sli.dev) it goes straight into `slides.md`, as HTML does there, and it is still there in the pages
that `slidev build` writes:

```md
---

# The angle cut in three

<iframe src="https://everistenoir.github.io/PnM/?embed=1&amp;scale=2&amp;theme=space#figure=…"
        title="An angle cut in three" width="100%" height="400" style="border: 0"></iframe>
```

- **Add `scale=2&amp;`** after `embed=1&amp;`. Slides are laid out small and enlarged to fill the screen, and a picture that is enlarged is blurred. `scale`
  says by how much, from 1 to 3, and the figure is drawn that much finer. Letters and points keep the size they have on the slide.
- **The colour of the slide:** `bg=ffffff&amp;`, or whatever it is, puts the figure on it instead of on black.
- **The keys.** After a click into the figure the keys belong to it. Click the slide beside it, and the arrows turn the slides again.
- **The network.** The page loads PnM from `everistenoir.github.io`, so the slides need the internet while they are shown. To do without, put PnM among the
  files of the slides: build it (`npm run build` in `apps/web`), copy the folder `dist` to `public/pnm`, and let the line begin with
  `src="/pnm/index.html?embed=1`. The slides then have to be served, by `slidev` or another server: from a file on the disk the browser does not load
  PnM's engine.

## From a file on a server

A page with many figures, or with figures that change, can name files instead.

| Address | What it shows |
| --- | --- |
| `https://everistenoir.github.io/PnM/?embed=1&src=<figure>` | Only the figure, for an `<iframe>` |
| `https://everistenoir.github.io/PnM/?src=<figure>` | The whole app with that figure open |

`<figure>` is the full address of a `.pnm.json` or `.ggb` file, passed through `encodeURIComponent`.

### 1. Make the figure and save it

Draw it in [the app](https://everistenoir.github.io/PnM/) and choose **Save** in the menu, or press `Ctrl S`. The browser downloads
a `.pnm.json` file. A `.ggb` file from GeoGebra works too, as far as it can be imported (see [COMPATIBILITY.md](COMPATIBILITY.md));
open it in the app first, which lists what it leaves out.

Before saving:

- Leave out what the reader does not need. The view fits itself to the figure when it opens.
- **Points that must stay:** right click on them, choose **Bring forward** to put them on another layer, then **Lock layer**. Points of 3D
  space have no layers and can always be dragged.
- **Sliders** come along with their ends and values. Type `k = 2` or `k = 2, 0..3` in the bar of the **Function graph** tool to
  make one, and `n = 3, 1..10, 1` for one that takes only whole numbers.

### 2. Put the file on a server

Any server will do that sends files over `https` and lets other sites read them. The second is called CORS: the answer has to carry the
header `Access-Control-Allow-Origin`. GitHub Pages and `raw.githubusercontent.com` send it already. Elsewhere it is
set once, for the folder of the figures:

```nginx
# nginx
location /figures/ {
    add_header Access-Control-Allow-Origin "*";
}
```

```apache
# Apache, in the .htaccess file of the folder (needs mod_headers)
Header set Access-Control-Allow-Origin "*"
```

```text
# Netlify and Cloudflare Pages, in the file _headers
/figures/*
  Access-Control-Allow-Origin: *
```

```js
// Express
app.use('/figures', (request, response, next) => {
  response.set('Access-Control-Allow-Origin', '*');
  next();
}, express.static('figures'));
```

`*` lets every site read the files. To let PnM alone read them, write `https://everistenoir.github.io` instead.

- The address starts with `https:`. `http:` is accepted for `localhost` and `127.0.0.1` only, to try things out.
- Cookies are never sent with the request, so a file behind a sign-in cannot be opened.
- The file is at most 16 MiB. It is read as GeoGebra when its path ends in `.ggb`, as a crease pattern when it ends in `.fold`, and as a PnM project otherwise.

### 3. Frame it

```html
<iframe src="https://everistenoir.github.io/PnM/?embed=1&amp;src=https%3A%2F%2Fexample.org%2Ffigures%2Ftangent.pnm.json"
        title="A tangent to a parabola" width="100%" height="420" style="border: 0" loading="lazy"></iframe>
```

With many figures, let a script write the addresses, so that none is encoded by hand:

```html
<div class="figure" data-src="/figures/tangent.pnm.json" data-title="A tangent to a parabola"></div>

<script>
  for (const place of document.querySelectorAll('.figure')) {
    const address = new URL('https://everistenoir.github.io/PnM/');
    // The address of the figure has to be a full one; searchParams encodes it.
    address.searchParams.set('embed', '1');
    address.searchParams.set('src', new URL(place.dataset.src, location.href).href);
    const frame = document.createElement('iframe');
    frame.src = address.href;
    frame.title = place.dataset.title;
    frame.loading = 'lazy';
    frame.style.cssText = 'width: 100%; height: 420px; border: 0';
    place.append(frame);
  }
</script>
```

- Give each frame a `title`: a screen reader says it.
- `loading="lazy"` lets a page with many figures load each one as the reader comes to it.
- If the page has a `Content-Security-Policy`, allow the frame: `frame-src https://everistenoir.github.io`.

A figure stands on black unless it is told the colour of the page around it, with `bg`. A page with a light and a dark look
gives the colour of the one in use. In the script above:

```js
// The background of the page, as six hex digits without the #.
const dark = matchMedia('(prefers-color-scheme: dark)').matches;
address.searchParams.set('bg', dark ? '101820' : 'ffffff');
```

A page that changes its look while it is open sets `frame.src` again with the other colour. The figure is loaded anew then, and
what the reader had dragged goes back to where it was.

Four figures to try, all from the `examples` folder of the repository:

- [a tangent and a secant](https://everistenoir.github.io/PnM/?embed=1&src=https%3A%2F%2Fraw.githubusercontent.com%2FeveristeNoir%2FPnM%2Fmain%2Fexamples%2Ftangent.pnm.json)
- [a system of inequalities](https://everistenoir.github.io/PnM/?embed=1&src=https%3A%2F%2Fraw.githubusercontent.com%2FeveristeNoir%2FPnM%2Fmain%2Fexamples%2Finequalities.pnm.json)
- [a conic, by its focus and its directrix](https://everistenoir.github.io/PnM/?embed=1&src=https%3A%2F%2Fraw.githubusercontent.com%2FeveristeNoir%2FPnM%2Fmain%2Fexamples%2Fconic.pnm.json)
- [a cone, a plane and the Dandelin spheres](https://everistenoir.github.io/PnM/?embed=1&view=3d&src=https%3A%2F%2Fraw.githubusercontent.com%2FeveristeNoir%2FPnM%2Fmain%2Fexamples%2Fdandelin.pnm.json)

## Parameters

| Parameter | Values | Meaning |
| --- | --- | --- |
| `src` | an address | The figure to open |
| `#figure=` | what **Copy embed code** writes | The figure itself. It comes last, after all the others |
| `embed` | `1` | Show only the figure |
| `view` | `3d` | Open in the 3D view, also when the figure has texts or other objects of the plane. A geometry without a 3D view stays in 2D |
| `grid` | `0`, `1` | Hide or show the grid |
| `axes` | `0`, `1` | Hide or show the axes |
| `theme` | `space`, `manim` | The look |
| `controls` | `0`, `1` | With `embed=1` only: leave out or show the panel of the geometry, with its sliders. Left out, paper has it and nothing else |
| `fold` | `0` to `1` | How far paper with creases is folded at first |
| `crease` | the number of a crease | The one crease that `fold` folds. Left out, all that are marked, or else the last one. **Copy embed code** writes it |
| `arrows` | `1` | Show with arrows which way the paper goes |
| `dual` | `1` | Show the dual of a projective figure beside it |
| `bg` | six hex digits, `fcfdff` | The colour behind the figure, with `embed=1` only |
| `scale` | `1` to `3` | How much the page enlarges the frame, as slides do, with `embed=1` only |

`view`, `grid`, `axes`, `theme`, `fold`, `crease`, `arrows` and `dual` work with `src` and `#figure=`, with or without `embed=1`, and only say how the figure is first shown. Left out, an
embedded figure has the Space theme with its grid and axes (the Manim theme has neither unless asked), and the whole app
uses what the reader has set. A figure made only of 3D objects opens in 3D by itself.

`bg` is written without `#`, in small or capital letters; anything else is passed over. It takes the place of the black of the Space theme and
the grey of the Manim theme, and fills the frame to its edges. Lines, letters, the grid, the axes and the sliders become as dark
or as light as it takes to read them on it. That goes for colours chosen in the figure too: a pale yellow vector is a dark
yellow on white, and a colour that can be read already stays as it is.

## What moves in an embedded figure

The reader can drag the free points and move the sliders, and everything built on them follows. A point can be taken by its name as
well. A figure in 3D can be turned. What else a geometry has to show is moved with the sliders in its panel (`controls=1`):

- **Paper:** the slider **Fold** folds all creases that are marked, or else one. A tap on another crease chooses that one. **Creases**, **Arrows** and **Two
  colours** can be turned on and off.
- **The planes of the table of nine:** the curvature *K* and **Time** bend one plane into the next, with the figure in it.
- **The others:** the unit circle of a norm and the domain of Hilbert's metric can be shaped by hand, the potter's wheel turned and a solid folded from
  its net. The geometry itself stays the one you chose.

These tools are made for lessons, and work in a frame as they do in the app.

**Values in a text.** Take the **Text** tool, click where the words begin and write them in Properties. What stands between braces is worked out
from the figure and changes as it is dragged:

```text
a² = {BC^2}
b² + c² − 2bc·cos A = {AC^2 + AB^2 - 2*AC*AB*cos(∠BAC)}
S = {area(ABC):2}
```

`:2` asks for two decimals, and what has no value shows as `?`. All that can be written is in [LIVE_TEXT.md](LIVE_TEXT.md).

**Systems of inequalities.** Type them in the bar of the **Function graph** tool, one at a time or together: `x >= 0, y >= 0, x + 2y < 8`. What
they have in common is hatched, and what is left out has red crosses. The border is solid for `<=` and `>=` and dashed
for `<` and `>`. A slider may stand in them, `x + 2y <= m`, and the region follows it. **Corners of a region of inequalities**, beside the
Function graph tool, puts a point on each corner of a polygon, which a text can then name.

**Points and tangents on a graph.** Click a graph with the **Point** tool: the point runs along it when it is dragged. **Tangent at a point on a
curve** gives the tangent there, which is gone where there is none, as at the corner of `abs(x)`. For a secant, draw a **Line** through two
points of the graph; as one is dragged to the other, it turns into the tangent.

**Integrals and sums.** Take **Region under a graph** in the group of the **Function graph** tool, click the graph where the region begins and
where it ends, and choose a sum in Properties. With a slider made by `n = 6, 1..100, 1` as its number of strips, readers watch the
sum come close to the integral. A text such as `{S:3}` or `{integral(f, 0, 3):3}` puts both numbers beside it.

**Vectors.** The **Vectors** group has the sum of two vectors as a parallelogram or tip to tail, a vector times a number, the
projection of one onto another, and the dot product. The number may be a formula of sliders, such as `k` or `2k`. The results hang on the
vectors they were made from.

**Equations with points.** An equation or an inequality can use the same values as a text: `x^2 + y^2 = (MF/MH)^2*(x + 2)^2` is the conic
through M with its focus at the origin and the directrix `x = -2`, and it goes from an ellipse to a hyperbola as M is dragged. Click the curve
with the **Point** tool for a point that runs on it. The numbers in such an equation know nothing of the points: here F has to stay at the
origin, so it is on a locked layer.

**Where graphs meet.** With **Intersect**, click a graph, and then a line or another graph. Of polynomials all the points are made at once;
of a function such as `sin(x)` the one nearest to the click is, so click near the one that is wanted.

**A cone and the plane that cuts it.** In the 3D view, **Cone** takes the apex, a point on the axis and the angle between the axis and a
generator, and **Tilted plane** the cone, a point and the tilt, which is 0° across the axis. Give the angles as formulas of sliders, such as `α` and
`θ`, and the reader can turn the plane. **Intersect** gives the section, on which a point can run, and **Dandelin spheres** the spheres inside the
cone that touch the plane at the foci. The section is a circle at θ = 0°, a parabola at θ = 90° − α, an ellipse in between and a hyperbola
beyond. Texts can say what follows from the sliders, such as the eccentricity `{sind(θ)/cosd(α):2}`; lengths in space are written by the
tool **Distance**.

## Formulas in texts

A text can hold formulas between dollar signs, `$a^2 = \val{BC^2:2}$`, whose numbers follow the figure (see [LIVE_TEXT.md](LIVE_TEXT.md)). KaTeX is
fetched only for a figure that has one.

## In a frame

With the keyboard, Tab goes through the points that can be dragged and the arrow keys move the one with the ring, by 10 pixels or with
Shift by 1; Escape lets go of it. A screen reader is told its name and place. No other key does anything in the frame, and while no point
is selected the arrows scroll your page.

Besides dragging points and moving sliders, the reader can zoom, and press **Reset** to go back to the figure as it was opened. Where the panel of the
geometry is there, a button beside Reset changes between 2D and 3D. The toolbar, the menus, the keyboard shortcuts and dropping files are off, and
so are the stars behind the figure.

- **The bars hide themselves.** At first only the figure is seen. The buttons, the sliders and the panel fade in when the mouse comes to the foot of
  the frame, stay as long as it is at them or holds a slider, and fade away when it leaves. On a touch screen a tap at the foot
  shows them, and one elsewhere on the figure sends them away. With the keyboard they are there while one of them has the focus.
- **Scrolling.** The mouse wheel scrolls the page around the frame. It zooms the figure while Ctrl or Cmd is held.
  On a touch screen a finger moved up or down scrolls the page, unless it started on a point; two fingers zoom and move
  the figure.
- **The sphere.** Seen flat, it is as large as the frame allows with all points and texts in view. In the 3D view the texts of the figure
  stand still in the top left corner, and so do those of a figure with a cone or with a text about space.
- **Nothing is kept.** An embedded figure reads and writes no draft and no settings on the device.
- **Not shown.** What a `.ggb` file has that could not be imported is listed only in the whole app, and a presentation
  timeline is not played.

## In the whole app

A figure that is only looked at leaves the reader's own draft alone. The first change makes it the draft, as when any other file
is opened: `src` and the options above then leave the address, and reloading the page brings back the changed figure. If the
page is reloaded within about a third of a second of the first change, the address may still name the original; the
change is in the draft then, and opening PnM without parameters shows it.

## When a figure does not open

The reason is shown in its place.

| It says | What to do |
| --- | --- |
| cannot be reached, or does not let other sites read this file (CORS) | Open the address of the file by itself. If that works, the server does not send the header of step 2 |
| answered with error 404 | The address is wrong, or the file is not there |
| Only https addresses can be opened | Serve the file over `https` |
| The figure in this link is not whole | A part of the address was lost. Copy the line again, and paste all of it |
| Its address is not a full web address | Give the whole address, `https://…`, not a path such as `/figures/a.pnm.json` |
| The file is too large | Keep the file under 16 MiB |
