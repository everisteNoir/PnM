# PnM UI upgrade notes

- "Universe" redesign: the window is a black sky; the canvas fills it and all controls float on glass (tool dock bottom-centre, view pill bottom-left, menu/undo/objects top). No logo or site name in the UI.
- Constructions render as white light with a soft glow. Parallax stars twinkle behind with the odd shooting star, a soft light follows the cursor, objects brighten on hover, creation sends out a ring, and the camera glides (ease-out-expo) on zoom, fit and reset. Effects are always on; there is no reduced-motion option.
- Tools are grouped GeoGebra-style: Move (Select, Pan) · Points (Point, Midpoint, Intersect) · Lines (Line, Segment, Ray) · Relations (Perpendicular, Parallel) · Circle. Click the active button (or right-click) for the flyout.
- Conveniences: rubber-band preview while drawing, drag any free point with any tool, Fit (0), +/- zoom, Ctrl+A, Ctrl+S, Esc to cancel or return to Select, Shift+G / Shift+A for grid and axes, contextual delete button.
- Improved responsive layouts for desktop, laptop, tablet, and phone widths. On compact layouts, the Properties inspector opens as a slide-in panel rather than disappearing.
- Added local draft autosave and restore using browser local storage, plus persistent light/dark theme preference.
- Preserved the existing geometry engine, project JSON import/export, SVG export, keyboard shortcuts, and construction tools.

Build the web app from `apps/web` with the project's existing instructions. The Rust WebAssembly build is still required before running the application.
