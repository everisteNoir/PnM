# Values in a text

A text can say what the figure measures. What stands between `{` and `}` is worked out again whenever the figure changes, and is the
same on the canvas and in SVG, PDF, TikZ and PNG. Take the **Text** tool, click, and write in Properties:

```text
a² = {BC^2}
```

## What can be written

| Write | It says |
| --- | --- |
| `{BC}`, `{distance(B, C)}` | The distance between two points |
| `{∠BAC}`, `{angle(BAC)}`, `{angle(B, A, C)}` | The angle at A, from 0° to 180° |
| `{area(ABC)}`, `{area(A, B, C)}` | The area of the polygon with these corners |
| `{perimeter(ABC)}`, `{perimeter(A, B, C)}` | How long its sides are together |
| `{area(T)}`, `{perimeter(T)}` | The same of a polygon or a circle called T |
| `{radius(c)}`, `{length(s)}`, `{slope(t)}` | A circle's radius, a segment's length, the slope of a line, a segment or a tangent |
| `{dot(u, v)}` | The dot product of two vectors |
| `{A}`, `{x(A)}`, `{y(A)}` | Where a point is: `(1.5, 2)`, or one of its coordinates |
| `{s}` | The length of the segment s, or the value of the measurement or angle s, as it is written on the figure |
| `{k}`, `{f(3)}` | A slider, and a function at a place |
| `{2k + 1}`, `{BC^2 + AC^2}`, `{cos(∠BAC)}` | Any formula of these, with the functions listed under **Functions & equations** in the menu |
| `{BC:2}` | With two decimals, 0 to 10 |

Without a number of decimals, a value is written as measurements are: with four significant digits and no zeros at the end. A slider
with a step is written in full: `{n}` is 3, and 12345, but never 3.00.

An angle is written in degrees, and so are sums of angles and their multiples: `{∠BAC + ∠ABC}`. A plain number is not an angle, so what is left of a
half turn is `{180° - ∠BAC}`, with the sign for degrees.

## Names

An object is called what Properties says under **Name**; a point without a name goes by the one it is drawn with, such as `P3`. A name that is the whole word
comes first, so `{AB}` is the object called AB if there is one, and else the distance from A to B. A word that can be split into names in two ways
is not guessed at: write `{distance(A, BC)}` then.

When an object gets another name, the texts that write a value of it take it over.

## The question mark

A value shows as `?` when it is not defined now (a point where two lines meet, while they are parallel), when what it names was
deleted or never was there, and when the formula cannot be read. The rest of the text stays, and Properties says why
while the text is selected.

## In equations

The same names and values can stand in an equation or an inequality, without braces: `x^2 + y^2 = (MF/MH)^2*(x + 2)^2`. `x` and `y` by themselves are
the coordinates of the plane, and a word the formula language already knew keeps its meaning. The curve is not drawn while one of the values is not
defined. Deleting an object an equation uses deletes the equation too, as with everything built on it.

## In space

The texts of a figure with a cone stand in the top left corner of the 3D view. They know sliders and formulas, not the points of space: the
tool **Distance** writes a length there.

## Formulas

What stands between two dollar signs is a formula in LaTeX, among other words or by itself:

```text
so $a^2 = \val{BC^2:2}$ and
$\frac{BC}{\sin A} = \val{BC/sin(∠BAC):2}$
```

Braces belong to LaTeX there, so a value is written `\val{…}` instead of `{…}`; everything else about values is the same, names included.
A formula stands on one line, and a text can have several lines. PnM sets the formulas KaTeX knows. One it cannot read is shown as it was
typed, and Properties says what is wrong with it. `\$` writes a dollar sign; one by itself on its line is a dollar sign too.

SVG, PDF and PNG have the formulas as they are on the screen, as outlines, so they need no font. TikZ has them in LaTeX with the numbers of
the moment; some need `\usepackage{amsmath,amssymb}`. A `.ggb` file gets a LaTeX text, and a LaTeX text of a `.ggb` file becomes a formula.

## Braces, dollar signs and older drawings

`\{` and `\}` write plain braces. A text from a project made before texts had values or formulas says exactly what it said, braces and
dollar signs included, until its words are edited: "Cost: $5 and $7" stays that, and typed today it is written `Cost: \$5 and \$7`.

The values are those of the geometry that is open: on the hyperbolic plane `{AB}` is the hyperbolic distance. A `.ggb` file gets the words
as they are when it is written, which its report says.
