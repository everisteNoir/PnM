# 3D prototype (Phase 8)

`pnm_core::space` is a deliberately small prototype, kept apart from the 2D document model.

**What exists:** free 3D points and segments, an orbit camera (yaw, pitch, orthographic or perspective), projection to the screen plane with depth, flat SVG export of the projected view, JSON round-trip, and limits (100,000 objects, finite coordinates).

**Measured:** projecting 99,999 points with a perspective camera takes about 1 ms natively (`cargo test -p pnm-core projection_cost -- --nocapture`). Projection is linear in the number of points. Browser rendering cost was not measured because there is no 3D view in the app yet.

**Limits, stated plainly**
- No 3D view or editing tools in the web or desktop app; the 2D document, undo history, constraints and exports do not know about 3D.
- No planes, spheres, surfaces, hidden-line removal or shading.
- GeoGebra 3D objects are still reported as *unsupported* on import, not converted.
- No 3D file format is read or written.

**Next steps if 3D is wanted:** a renderer abstraction shared by the Canvas 2D and a 3D view, 3D object kinds in the document model (with schema migration), then import mapping from a spec or authorised samples.
