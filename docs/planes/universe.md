# Expanding universe

One dimension of space and one of time, `ds² = -dt² + a(t)²·dx²`. A galaxy stays at its `x`; what grows is `a`.

## Not done yet

Nothing of this can be used in PnM yet. Two files are written but not part of the build, and have never been compiled:

- `crates/pnm-core/src/planes/lorentz.rs`: free paths, light, intervals, meetings and signals for any spacetime of this kind.
- `crates/pnm-core/src/planes/universe.rs`: the universe itself, with its curve of `a`, both charts, horizons, grid and 3D view.

What is left:

- Their lines in `planes/mod.rs` and `geometry.rs`; the kinds `galaxy`, `light_cone`, `particle_horizon`, `event_horizon` and
  `signals` in `Built`, with their roles; the helpers `fits` and `exact` that `universe.rs` calls.
- `Quantity::Redshift` (the ratio of `a`), and light lines (`NullLine`) outside Minkowski's plane.
- `universe.rs` calls the shared file `raised`; on `claude/geometry-map` it is `laid`.
- `under` in the 3D view, and cutting the surface off where it cannot be embedded without a jump while it rises.
- Conformal times should be added up outwards from the time 1, and as far as about 1e8, so that the horizons are exact.
- Tests, and the rest of this page.
- The black hole (`horizon`), which is to use `lorentz.rs` too, is not begun.
