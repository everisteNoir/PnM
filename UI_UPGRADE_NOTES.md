# PnM UI upgrade notes

- Refreshed the dark appearance with a midnight navy palette, violet/cyan accents, softer surfaces, and clearer contrast.
- Added smoother UI transitions and a subtle loading animation; respects `prefers-reduced-motion`.
- Improved responsive layouts for desktop, laptop, tablet, and phone widths. On compact layouts, the Properties inspector opens as a slide-in panel rather than disappearing.
- Added local draft autosave and restore using browser local storage, plus persistent light/dark theme preference.
- Preserved the existing geometry engine, project JSON import/export, SVG export, keyboard shortcuts, and construction tools.

Build the web app from `apps/web` with the project's existing instructions. The Rust WebAssembly build is still required before running the application.
