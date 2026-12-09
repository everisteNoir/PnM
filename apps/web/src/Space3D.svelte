<script lang="ts">
  import { ICONS } from './lib/icons';
  import { onDestroy, onMount } from 'svelte';
  import { Viewer3D, type SpaceData } from './lib/viewer3d';
  import type { PnmEngine } from './lib/types';

  /** The 3D view: canvas, tool palette and view controls. App owns the engine and the 2D/3D switch. */
  export let engine: PnmEngine | null = null;
  export let visible = false;
  export let filename = 'construction';
  export let onstatus: (text: string) => void = () => {};
  export let onchange: () => void = () => {};

  type Cat = 'point' | 'straight' | 'plane' | 'sphere';
  interface Tool { id: string; label: string; title: string; picks: Cat[]; hints: string[]; variable?: boolean; build: (ids: number[]) => object[]; }

  const kind = (type: string, data: object) => ({ type, data });
  const TOOLS: Tool[] = [
    { id: 'select', label: 'Move', title: 'Select and drag points · Shift+drag moves up and down', picks: [], hints: [], build: () => [] },
    { id: 'point', label: 'Point', title: 'Point on the work plane', picks: ['point'], hints: ['Click to place a point on the work plane'], build: () => [] },
    { id: 'segment', label: 'Segment', title: 'Segment', picks: ['point', 'point'], hints: ['Choose the first end', 'choose the second end'], build: ([a, b]) => [kind('segment', { a, b })] },
    { id: 'line', label: 'Line', title: 'Line through two points', picks: ['point', 'point'], hints: ['Choose a point on the line', 'choose a second point'], build: ([a, b]) => [kind('line', { a, b })] },
    { id: 'ray', label: 'Ray', title: 'Ray', picks: ['point', 'point'], hints: ['Choose the start', 'choose a point on the ray'], build: ([a, b]) => [kind('ray', { a, b })] },
    { id: 'midpoint', label: 'Midpoint', title: 'Midpoint', picks: ['point', 'point'], hints: ['Choose the first point', 'choose the second point'], build: ([a, b]) => [kind('midpoint', { a, b })] },
    { id: 'plane', label: 'Plane', title: 'Plane through three points', picks: ['point', 'point', 'point'], hints: ['Choose the first point', 'the second', 'the third'], build: ([a, b, c]) => [kind('plane', { a, b, c })] },
    { id: 'perp_plane', label: 'Perp plane', title: 'Plane through a point, perpendicular to a line direction', picks: ['point', 'point', 'point'], hints: ['Choose the point it passes through', 'choose the start of the direction', 'choose its end'], build: ([through, a, b]) => [kind('perp_plane', { through, a, b })] },
    { id: 'parallel_plane', label: 'Parallel plane', title: 'Plane through a point, parallel to a plane', picks: ['point', 'plane'], hints: ['Choose the point', 'choose the plane'], build: ([through, plane]) => [kind('parallel_plane', { through, plane })] },
    { id: 'perp_line', label: 'Perp line', title: 'Line through a point, perpendicular to a plane', picks: ['point', 'plane'], hints: ['Choose the point', 'choose the plane'], build: ([through, plane]) => [kind('perp_line', { through, plane })] },
    { id: 'parallel_line', label: 'Parallel line', title: 'Line through a point, parallel to a line', picks: ['point', 'straight'], hints: ['Choose the point', 'choose the line'], build: ([through, line]) => [kind('parallel_line', { through, line })] },
    { id: 'sphere', label: 'Sphere', title: 'Sphere from centre and a point on it', picks: ['point', 'point'], hints: ['Choose the centre', 'choose a point on the sphere'], build: ([center, through]) => [kind('sphere', { center, through })] },
    { id: 'circle', label: 'Circle', title: 'Circle through three points', picks: ['point', 'point', 'point'], hints: ['Choose the first point', 'the second', 'the third'], build: ([a, b, c]) => [kind('circle', { a, b, c })] },
    { id: 'polygon', label: 'Polygon', title: 'Polygon: click vertices, then Enter or the first vertex', picks: ['point'], variable: true, hints: ['Choose the vertices, then press Enter'], build: (ids) => [kind('polygon', { vertices: ids })] },
    { id: 'pyramid', label: 'Pyramid', title: 'Pyramid: base points, Enter, then the apex', picks: ['point'], variable: true, hints: ['Choose the base points, then press Enter (the next point is the apex)'], build: (ids) => [kind('pyramid', { base: ids.slice(0, -1), apex: ids[ids.length - 1] })] },
    { id: 'prism', label: 'Prism', title: 'Prism: base points, Enter, then the top of the first vertex', picks: ['point'], variable: true, hints: ['Choose the base points, then press Enter (the next point is the first vertex moved up)'], build: (ids) => [kind('prism', { base: ids.slice(0, -1), top: ids[ids.length - 1] })] },
    { id: 'cube', label: 'Cube', title: 'Cube on an edge, standing on the side of the third point', picks: ['point', 'point', 'point'], hints: ['Choose one end of an edge', 'choose the other end', 'choose a point on the side where the base lies'], build: ([a, b, c]) => [kind('cube', { a, b, c })] },
    { id: 'intersect', label: 'Intersect', title: 'Intersection of two objects', picks: [], hints: ['Choose the first object', 'choose the second object'], build: () => [] },
  ];

  const CATEGORY: Record<string, Cat | 'shape' | 'circle'> = {
    point: 'point', midpoint: 'point', line_plane: 'point', line_sphere: 'point',
    segment: 'straight', line: 'straight', ray: 'straight', parallel_line: 'straight', perp_line: 'straight', plane_plane: 'straight',
    plane: 'plane', perp_plane: 'plane', parallel_plane: 'plane',
    sphere: 'sphere', sphere_radius: 'sphere', circle: 'circle', plane_sphere: 'circle',
    polygon: 'shape', pyramid: 'shape', prism: 'shape', cube: 'shape',
  };

  let canvas: HTMLCanvasElement;
  let viewer: Viewer3D | null = null;
  let kinds = new Map<number, string>();
  let free = new Set<number>();
  let hiddenIds = new Set<number>();
  let tool = 'select';
  let picked: number[] = [];
  let selected: number | null = null;
  let perspective = true;
  let showHidden = false;
  let workZ = 0;
  let count = 0;
  let canUndo = false;
  let canRedo = false;
  let first = true;
  let message = '';

  $: current = TOOLS.find((t) => t.id === tool)!;
  $: selectedHidden = selected !== null && hiddenIds.has(selected);

  onMount(() => {
    viewer = new Viewer3D(canvas);
    viewer.handler = { down: onDown, move: onMove, up: onUp };
    const key = (e: KeyboardEvent) => { if (visible) onKey(e); };
    window.addEventListener('keydown', key);
    let start: { x: number; y: number; t: number } | null = null;
    const pdown = (e: PointerEvent) => { start = { x: e.clientX, y: e.clientY, t: performance.now() }; };
    const pup = (e: PointerEvent) => {
      if (!start || e.button !== 0) return;
      const moved = Math.hypot(e.clientX - start.x, e.clientY - start.y);
      start = null;
      if (moved < 5) { const r = canvas.getBoundingClientRect(); onClick(e.clientX - r.left, e.clientY - r.top); }
    };
    canvas.addEventListener('pointerdown', pdown);
    canvas.addEventListener('pointerup', pup);
    sync(false);
    return () => { window.removeEventListener('keydown', key); canvas.removeEventListener('pointerdown', pdown); canvas.removeEventListener('pointerup', pup); };
  });
  onDestroy(() => viewer?.dispose());

  /** Re-reads the objects from the engine. `animate` false shows a freshly opened document at once. */
  export function sync(animate = true): void {
    if (!engine || !viewer) return;
    const data = JSON.parse(engine.space_json()) as SpaceData;
    const solids = JSON.parse(engine.solids_json()) as { id: number; kind: { type: string }; hidden?: boolean }[];
    kinds = new Map(solids.map((s) => [s.id, s.kind.type]));
    free = new Set(solids.filter((s) => s.kind.type === 'point').map((s) => s.id));
    hiddenIds = new Set(solids.filter((s) => s.hidden).map((s) => s.id));
    if (selected !== null && !kinds.has(selected)) selected = null;
    count = data.items.length;
    viewer.setData(data, animate && !first);
    viewer.setSelected(selected);
    first = false;
    canUndo = engine.can_undo_solid();
    canRedo = engine.can_redo_solid();
    viewer.kick();
  }

  export function reloaded(): void { first = true; selected = null; picked = []; sync(false); }
  export function undo(): void { if (engine?.undo_solid()) { picked = []; changed('Undo completed'); } }
  export function redo(): void { if (engine?.redo_solid()) { picked = []; changed('Redo completed'); } }

  function say(text: string): void { message = text; onstatus(text); }
  function changed(text?: string): void { sync(); onchange(); if (text) say(text); }
  function fail(error: unknown): void { say(error instanceof Error ? error.message : String(error)); }

  /** The shared dock's tool ids and what they do in space. */
  const FROM_DOCK: Record<string, string> = {
    select: 'select', point: 'point', midpoint: 'midpoint', intersection: 'intersect', line: 'line', segment: 'segment', ray: 'ray',
    perpendicular: 'perp_line', parallel: 'parallel_line', circle: 'sphere', circle_three: 'circle', polygon: 'polygon',
    plane: 'plane', perp_plane: 'perp_plane', parallel_plane: 'parallel_plane', cube: 'cube', pyramid: 'pyramid', prism: 'prism',
  };

  /** Called by the dock; returns the prompt to show. */
  export function useTool(dockId: string): string {
    const mapped = FROM_DOCK[dockId];
    if (!mapped) { selectTool('select'); return dockId === 'function' ? 'Function graphs are 2D: switch back to 2D to plot one' : 'This tool is not available in 3D yet'; }
    selectTool(mapped);
    return message;
  }

  function selectTool(id: string): void {
    disarm();
    tool = id;
    picked = [];
    const t = TOOLS.find((x) => x.id === id)!;
    say(t.hints[0] ?? 'Drag points to move them · drag empty space to orbit · scroll to zoom');
  }

  function categoryOf(id: number): string | undefined { return CATEGORY[kinds.get(id) ?? '']; }

  function hit(x: number, y: number): number | null { return viewer?.pick(x, y) ?? null; }

  /** Takes the point under the cursor, or creates one on the work plane there. */
  function pointAt(x: number, y: number): number | null {
    const id = hit(x, y);
    if (id !== null && categoryOf(id) === 'point') return id;
    if (id !== null) return null;
    const world = viewer?.unproject(x, y, workZ);
    if (!world || !engine) return null;
    return engine.add_solid_point(round(world.x), round(world.y), workZ);
  }

  const round = (v: number) => Math.round(v * 100) / 100;

  function onClick(x: number, y: number): void {
    if (!engine || !viewer || tool === 'select') return;
    try {
      if (tool === 'point') {
        const id = pointAt(x, y);
        if (id !== null) { changed(`Created P${id}`); selected = id; viewer.setSelected(id); }
        return;
      }
      if (tool === 'intersect') { intersectClick(x, y); return; }
      const t = current;
      if (t.variable) { variableClick(t, x, y); return; }
      const want = t.picks[picked.length];
      let id: number | null;
      if (want === 'point') id = pointAt(x, y);
      else { id = hit(x, y); if (id !== null && categoryOf(id) !== want) id = null; }
      if (id === null) { say(`Choose ${want === 'straight' ? 'a line, segment or ray' : `a ${want}`}`); return; }
      picked = [...picked, id];
      viewer.setSelected(id);
      if (picked.length < t.picks.length) { sync(); say(t.hints[picked.length]); return; }
      const made = t.build(picked).map((k) => engine!.add_solid(JSON.stringify(k)));
      picked = [];
      selected = made[made.length - 1];
      changed(`Created ${t.label.toLowerCase()} #${selected}`);
    } catch (error) {
      picked = [];
      sync();
      fail(error);
    }
  }

  function variableClick(t: Tool, x: number, y: number): void {
    const id = pointAt(x, y);
    if (id === null) return;
    if (picked.length >= 3 && id === picked[0] && t.id === 'polygon') { finishVariable(); return; }
    picked = [...picked, id];
    viewer?.setSelected(id);
    sync();
    say(`${picked.length} chosen · press Enter to finish`);
    // The apex or top of a pyramid or prism is the point after Enter.
    if (waitingForTop) finishVariable();
  }

  let waitingForTop = false;

  function finishVariable(): void {
    if (!engine) return;
    const t = current;
    const needTop = t.id === 'pyramid' || t.id === 'prism';
    try {
      if (picked.length < 3 + (needTop && waitingForTop ? 1 : 0)) { say('A shape needs at least three points'); return; }
      if (needTop && !waitingForTop) {
        waitingForTop = true;
        say(t.id === 'pyramid' ? 'Now choose the apex' : 'Now choose where the first vertex moves to');
        return;
      }
      const made = t.build(picked).map((k) => engine!.add_solid(JSON.stringify(k)));
      selected = made[made.length - 1];
      changed(`Created ${t.label.toLowerCase()} #${selected}`);
    } catch (error) { fail(error); sync(); }
    picked = [];
    waitingForTop = false;
  }

  function intersectClick(x: number, y: number): void {
    if (!engine) return;
    const id = hit(x, y);
    if (id === null) { say('Choose an object to intersect'); return; }
    picked = [...picked, id];
    viewer?.setSelected(id);
    if (picked.length < 2) { say(TOOLS.find((t) => t.id === 'intersect')!.hints[1]); sync(); return; }
    const [a, b] = picked;
    picked = [];
    const ca = categoryOf(a), cb = categoryOf(b);
    const pair = (p: string, q: string) => (ca === p && cb === q) || (ca === q && cb === p);
    const [first, second] = ca === 'straight' || (ca === 'plane' && cb === 'sphere') ? [a, b] : [b, a];
    let made: object[] = [];
    if (pair('straight', 'plane')) made = [kind('line_plane', { line: first, plane: second })];
    else if (pair('plane', 'plane')) made = [kind('plane_plane', { a, b })];
    else if (pair('straight', 'sphere')) made = [kind('line_sphere', { line: first, sphere: second, index: 0 }), kind('line_sphere', { line: first, sphere: second, index: 1 })];
    else if (pair('plane', 'sphere')) made = [kind('plane_sphere', { plane: first, sphere: second })];
    else { say('These objects have no intersection tool yet (use line/plane/sphere pairs)'); sync(); return; }
    let created = 0;
    let lastError = 'These objects do not intersect';
    for (const k of made) {
      try { selected = engine.add_solid(JSON.stringify(k)); created++; } catch (error) { lastError = error instanceof Error ? error.message : String(error); }
    }
    if (created) changed(created > 1 ? `Created ${created} intersections` : `Created intersection #${selected}`);
    else { sync(); say(lastError); }
  }

  // --- dragging free points ---
  // One press drags a point in the plane parallel to Oxy (z kept). Clicking an already selected
  // point arms Oz mode: the next drag moves it up and down along the vertical axis.
  let drag: { id: number; mode: 'xy' | 'z'; z: number; moved: boolean; wasSelected: boolean; lastY: number } | null = null;
  let zArmed: number | null = null;

  function disarm(): void {
    if (zArmed !== null) { zArmed = null; viewer?.setGuide(null); }
  }

  function onDown(e: PointerEvent, x: number, y: number): boolean {
    if (!viewer || !engine || tool !== 'select') return false;
    const id = hit(x, y);
    const wasSelected = id !== null && id === selected;
    if (id !== zArmed) disarm();
    selected = id;
    viewer.setSelected(id);
    if (id === null) return false;
    if (free.has(id)) {
      const p = pointPosition(id);
      if (!p) return true;
      const mode = zArmed === id || e.shiftKey ? 'z' : 'xy';
      drag = { id, mode, z: p.z, moved: false, wasSelected, lastY: y };
      viewer.setGuide(mode === 'z' ? { kind: 'axis', at: p } : { kind: 'plane', at: p });
    }
    return true;
  }

  function pointPosition(id: number): { x: number; y: number; z: number } | null {
    const data = JSON.parse(engine!.space_json()) as SpaceData;
    const item = data.items.find((i) => i.id === id && i.kind.type === 'point');
    return item && item.kind.type === 'point' ? item.kind.data.position : null;
  }

  function onMove(e: PointerEvent, x: number, y: number): void {
    if (!viewer || !engine) return;
    if (!drag) { viewer.hoverLater(x, y); return; }
    try {
      const p = pointPosition(drag.id);
      if (!p) return;
      if (!drag.moved) { engine.solid_checkpoint(); drag.moved = true; }
      if (drag.mode === 'z' || e.shiftKey) {
        const z = viewer.solveZ(x, y, p.x, p.y, p.z);
        if (z !== null) engine.move_solid_point(drag.id, p.x, p.y, round(z));
        viewer.setGuide({ kind: 'axis', at: { x: p.x, y: p.y, z: z ?? p.z } });
      } else {
        const world = viewer.unproject(x, y, drag.z);
        if (world) engine.move_solid_point(drag.id, round(world.x), round(world.y), drag.z);
        viewer.setGuide({ kind: 'plane', at: { x: p.x, y: p.y, z: drag.z } });
      }
      drag.lastY = y;
      sync();
    } catch (error) { fail(error); }
  }

  function onUp(): void {
    if (!drag) return;
    const d = drag;
    drag = null;
    if (d.moved) { onchange(); }
    if (!d.moved && d.wasSelected && free.has(d.id) && d.mode === 'xy') {
      // A second click on the same point: switch to dragging along Oz.
      zArmed = d.id;
      const p = pointPosition(d.id);
      if (p) viewer?.setGuide({ kind: 'axis', at: p });
      say('Oz mode: drag the point up or down · Esc to leave');
      return;
    }
    if (zArmed === d.id) { const p = pointPosition(d.id); if (p) viewer?.setGuide({ kind: 'axis', at: p }); }
    else viewer?.setGuide(null);
  }

  function onKey(e: KeyboardEvent): void {
    const target = e.target as HTMLElement | null;
    if (target && /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return;
    if (e.key === 'Escape') { disarm(); drag = null; picked = []; waitingForTop = false; selected = null; viewer?.setSelected(null); sync(); say('Cancelled'); }
    else if (e.key === 'Enter' && current.variable) { e.preventDefault(); finishVariable(); }
    else if ((e.key === 'Delete' || e.key === 'Backspace') && selected !== null) { e.preventDefault(); removeSelected(); }
  }

  function removeSelected(): void {
    if (!engine || selected === null) return;
    try {
      const gone = engine.delete_solid(selected);
      selected = null;
      changed(gone.length > 1 ? `Deleted ${gone.length} objects` : 'Deleted');
    } catch (error) { fail(error); }
  }

  function toggleSelectedHidden(): void {
    if (!engine || selected === null) return;
    try { engine.set_solid_hidden(selected, !hiddenIds.has(selected)); changed(); } catch (error) { fail(error); }
  }

  function save(blob: Blob, name: string): void {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = name; a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  const base = () => filename.replace(/\.pnm\.json$/i, '').replace(/\.json$/i, '') || 'construction';
  function exportSvg(): void { if (viewer) { save(new Blob([viewer.toSvg()], { type: 'image/svg+xml' }), `${base()}-3d.svg`); say('3D view exported as SVG'); } }
  async function exportPng(): Promise<void> { if (viewer) { try { save(await viewer.toPng(), `${base()}-3d.png`); say('3D view exported as PNG'); } catch (error) { fail(error); } } }

  $: if (viewer && visible) { sync(false); viewer.kick(); }
</script>

<canvas bind:this={canvas} class="space3d" class:visible aria-label="3D view"></canvas>

{#if visible}
  <div class="zoom-pill pill3d glass" aria-label="3D view controls">
    <button class="icon" aria-label="Reset view" data-tip="Reset view" onclick={() => viewer?.reset()}><svg viewBox="0 0 24 24">{@html ICONS.fit}</svg></button>
    <button class="icon" class:on={perspective} aria-label="Perspective or orthographic" data-tip={perspective ? 'Perspective · click for orthographic' : 'Orthographic · click for perspective'} onclick={() => (perspective = viewer?.togglePerspective() ?? perspective)}>{perspective ? 'P' : 'O'}</button>
    <button class="icon" class:on={showHidden} aria-label="Show hidden objects" aria-pressed={showHidden} data-tip="Show hidden" onclick={() => { showHidden = !showHidden; viewer?.setShowHidden(showHidden); }}><svg viewBox="0 0 24 24">{@html ICONS.hide}</svg></button>
    <i></i>
    <label class="zfield" data-tip="Height of the plane new points are placed on">z<input type="number" step="0.5" bind:value={workZ} aria-label="Work plane height" /></label>
    {#if selected !== null}
      <i></i>
      <button class="icon" aria-label={selectedHidden ? 'Show selected' : 'Hide selected'} data-tip={selectedHidden ? 'Show selected' : 'Hide selected'} onclick={toggleSelectedHidden}><svg viewBox="0 0 24 24">{@html ICONS.hide}</svg></button>
      <button class="icon" aria-label="Delete selected" data-tip="Delete selected · Del" onclick={removeSelected}>×</button>
    {/if}
    <i></i>
    <button class="icon txt" aria-label="Export SVG" data-tip="Export SVG" onclick={exportSvg}>SVG</button>
    <button class="icon txt" aria-label="Export PNG" data-tip="Export PNG" onclick={exportPng}>PNG</button>
    <span class="count" data-tip="Objects">{count}</span>
  </div>
  {#if message}<p class="hint3d glass" aria-live="polite">{message}</p>{/if}
{/if}
