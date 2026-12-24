# Opening and embedding figures from a web address

PnM can open a figure from its address, either in the whole app or as a bare picture inside another page.

| Address | What it shows |
| --- | --- |
| `https://everistenoir.github.io/PnM/?src=<figure>` | The whole app with that figure open |
| `https://everistenoir.github.io/PnM/?embed=1&src=<figure>` | Only the figure, for an `<iframe>` |

`<figure>` is the full address of a `.pnm.json` or `.ggb` file, passed through `encodeURIComponent`:

```js
const figure = 'https://example.org/figures/circle.pnm.json';
const address = `https://everistenoir.github.io/PnM/?embed=1&src=${encodeURIComponent(figure)}`;
```

```html
<iframe src="https://everistenoir.github.io/PnM/?embed=1&amp;src=https%3A%2F%2Fexample.org%2Ffigures%2Fcircle.pnm.json"
        title="A circle through three points" width="100%" height="420" style="border: 0" loading="lazy"></iframe>
```

## Parameters

| Parameter | Values | Meaning |
| --- | --- | --- |
| `src` | an address | The figure to open |
| `embed` | `1` | Show only the figure |
| `view` | `3d` | Open in the 3D view, also when the figure has objects in the plane. A geometry without a 3D view stays in 2D |
| `grid` | `0`, `1` | Hide or show the grid |
| `axes` | `0`, `1` | Hide or show the axes |
| `theme` | `space`, `manim` | The look |

`view`, `grid`, `axes` and `theme` work with `src`, with or without `embed=1`, and only say how the figure is first shown. Left out, an
embedded figure has the Space theme with its grid and axes (the Manim theme has neither unless asked), and the whole app
uses what the reader has set. A figure made only of 3D objects opens in 3D by itself.

## The server of the figure

- The address starts with `https:`. `http:` is accepted for `localhost` and `127.0.0.1` only, for development.
- The server must let other sites read the file (CORS), for example with the header `Access-Control-Allow-Origin: *`.
  GitHub Pages sends it. Cookies are never sent with the request, so a file behind a sign-in cannot be opened.
- The file is at most 16 MiB. It is read as GeoGebra when its path ends in `.ggb`, and as a PnM project otherwise.

When the figure cannot be opened, the reason is shown in its place.

## In a frame

The reader can drag points, move the sliders, zoom, and press **Reset** to go back to the figure as it was opened. The
toolbar, the menus, the panels, the keyboard shortcuts and dropping files are off, and so are the stars behind the figure.

- **Scrolling.** The mouse wheel scrolls the page around the frame. It zooms the figure while Ctrl or Cmd is held.
  On a touch screen a finger moved up or down scrolls the page, unless it started on a point; two fingers zoom and move
  the figure.
- **Points that must stay.** Before saving the figure, right click on them, choose **Bring forward** to put them on another
  layer, then **Lock layer**. Points of 3D space have no layers and can always be dragged.
- **Nothing is kept.** An embedded figure reads and writes no draft and no settings on the device.
- **Not shown.** What a `.ggb` file has that could not be imported is listed only in the whole app, and a presentation
  timeline is not played.

## In the whole app

A figure that is only looked at leaves the reader's own draft alone. The first change makes it the draft, as when any other file
is opened: `src` and the options above then leave the address, and reloading the page brings back the changed figure. If the
page is reloaded within about a third of a second of the first change, the address may still name the original; the
change is in the draft then, and opening PnM without parameters shows it.
