<script lang="ts">
  import { onMount } from 'svelte';
  import { drawConstruction, hitTestCurve, hitTestPoint, type CanvasView } from './lib/renderer';
  import { isPointObject, type Construction, type GeometryObject, type PnmEngine, type PnmWasmModule, type PointPositions, type StraightGeometries, type Tool, type Vec2 } from './lib/types';

  const EMPTY_CONSTRUCTION: Construction = { schema_version: 1, next_id: 1, objects: [] };
  const WORLD_SCALE = 52;
  const MAX_IMPORT_BYTES = 16 * 1024 * 1024;

  let engine: PnmEngine | null = null;
  let canvas: HTMLCanvasElement;
  let fileInput: HTMLInputElement;
  let snapshot: Construction = EMPTY_CONSTRUCTION;
  let positions: PointPositions = new Map();
  let straights: StraightGeometries = new Map();
  let selectedId: number | null = null;
  /** Objects picked by a marquee drag; empty unless a marquee selection is active. */
  let marqueeIds: number[] = [];
  let marquee: { x0: number; y0: number; x1: number; y1: number } | null = null;
  let tool: Tool = 'select';
  const TOOL_META: { id: Tool; label: string; glyph: string; shortcut: string }[] = [
    { id: 'select', label: 'Select', glyph: '↖', shortcut: 'V' },
    { id: 'point', label: 'Point', glyph: '•', shortcut: 'P' },
    { id: 'line', label: 'Line', glyph: '／', shortcut: 'L' },
    { id: 'circle', label: 'Circle', glyph: '◯', shortcut: 'C' },
    { id: 'segment', label: 'Segment', glyph: '⎯', shortcut: 'S' },
    { id: 'ray', label: 'Ray', glyph: '↗', shortcut: 'R' },
    { id: 'midpoint', label: 'Midpoint', glyph: '◦', shortcut: 'M' },
    { id: 'intersection', label: 'Intersect', glyph: '×', shortcut: 'X' },
    { id: 'perpendicular', label: 'Perp.', glyph: '⊥', shortcut: 'N' },
    { id: 'parallel', label: 'Parallel', glyph: '∥', shortcut: 'A' },
  ];
  let visibleTools: Tool[] = ['select', 'point', 'line', 'circle', 'segment'];
  let showToolPicker = false;
  let draggedTool: Tool | null = null;
  let dropTarget: Tool | null = null;
  let anchorId: number | null = null;
  let draggingId: number | null = null;
  let canUndo = false;
  let canRedo = false;
  let dark = true;
  let reduceMotion = false;
  let toolAnimations = true;
  let gridSnap = false;
  let objectSnap = false;
  const GRID_STEP = 0.5;
  let showSettings = false;
  let panMode = false;
  let spacePressed = false;
  let panStart: { x: number; y: number; viewX: number; viewY: number } | null = null;
  let view: CanvasView = { x: 0, y: 0, zoom: 1 };
  let showInspector = false;
  let ready = false;
  let status = 'Loading geometry engine…';
  let filename = 'untitled.pnm.json';
  let engineError = '';
  let selectedObject: GeometryObject | null = null;
  $: selectedObject = snapshot.objects.find((object) => object.id === selectedId) ?? null;
  // Dependency relations of the selected object, recomputed whenever the construction changes.
  let selectedParents: number[] = [];
  let selectedChildren: number[] = [];
  let selectedDescendantCount = 0;
  $: {
    snapshot;
    if (engine && selectedObject) {
      selectedParents = Array.from(engine.parents_of(selectedObject.id));
      selectedChildren = Array.from(engine.children_of(selectedObject.id));
      selectedDescendantCount = engine.descendants_of(selectedObject.id).length;
    } else {
      selectedParents = [];
      selectedChildren = [];
      selectedDescendantCount = 0;
    }
  }

  onMount(() => {
    let observer: ResizeObserver | undefined;
    let active = true;

    const start = async () => {
      try {
        const wasmUrl = new URL(`${import.meta.env.BASE_URL}wasm/pnm_core.js`, window.location.href).href;
        const wasmModule = (await import(/* @vite-ignore */ wasmUrl)) as PnmWasmModule;
        await wasmModule.default();
        if (!active) return;
        engine = new wasmModule.PnmEngine();
        try {
          const savedTheme = window.localStorage.getItem('pnm-theme');
          const savedTools = window.localStorage.getItem('pnm-toolbar-tools');
          if (savedTools) {
            const parsed = JSON.parse(savedTools) as string[];
            visibleTools = TOOL_META.map((item) => item.id).filter((id) => parsed.includes(id));
            if (!visibleTools.length) visibleTools = ['select', 'point'];
          }
          reduceMotion = window.localStorage.getItem('pnm-reduce-motion') === 'true';
          toolAnimations = window.localStorage.getItem('pnm-tool-animations') !== 'false';
          gridSnap = window.localStorage.getItem('pnm-grid-snap') === 'true';
          objectSnap = window.localStorage.getItem('pnm-object-snap') === 'true';
          if (savedTheme === 'light' || savedTheme === 'dark') dark = savedTheme === 'dark';
          const draft = window.localStorage.getItem('pnm-autosave');
          if (draft) { engine.load_json(draft); status = 'Restored your latest local draft'; }
          else status = 'Ready · create a point to begin';
        } catch { status = 'Ready · create a point to begin'; }
        ready = true;
        refresh();
        if (canvas) {
          observer = new ResizeObserver(() => redraw());
          observer.observe(canvas);
        }
      } catch (error) {
        engineError = error instanceof Error ? error.message : String(error);
        status = 'Could not load the Rust geometry engine';
      }
    };

    const handleKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName)) return;
      const key = event.key.toLowerCase();
      if ((event.ctrlKey || event.metaKey) && key === 'z') {
        event.preventDefault();
        if (event.shiftKey) redo(); else undo();
      } else if ((event.ctrlKey || event.metaKey) && key === 'y') {
        event.preventDefault();
        redo();
      } else if (key === 'v') setTool('select');
      else if (key === 'p') setTool('point');
      else if (key === 'l') setTool('line');
      else if (key === 'c') setTool('circle');
      else if (key === 's') setTool('segment');
      else if (key === 'r') setTool('ray');
      else if (key === 'm') setTool('midpoint');
      else if (key === 'x') setTool('intersection');
      else if (key === 'n') setTool('perpendicular');
      else if (key === 'a') setTool('parallel');
      else if (key === 'g') toggleGridSnap();
      else if (key === 'o') toggleObjectSnap();
      else if (key === 'delete' || key === 'backspace') deleteSelected();
      else if (key === ' ') { event.preventDefault(); spacePressed = true; }
    };

    const handleKeyUp = (event: KeyboardEvent) => { if (event.key === ' ') spacePressed = false; };
    window.addEventListener('keydown', handleKey);
    window.addEventListener('keyup', handleKeyUp);
    void start();
    return () => {
      active = false;
      observer?.disconnect();
      window.removeEventListener('keydown', handleKey);
      window.removeEventListener('keyup', handleKeyUp);
    };
  });

  function refresh(): void {
    if (!engine) return;
    marqueeIds = [];
    try {
      snapshot = engine.snapshot();
      positions = readPositions(engine.point_positions());
      straights = readStraights(engine.straight_geometries());
      try { window.localStorage.setItem('pnm-autosave', engine.to_json()); } catch { /* Storage may be unavailable or full. */ }
      canUndo = engine.can_undo();
      canRedo = engine.can_redo();
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Lets a mouse drag scroll an overflowing element (the tool rail); a drag never triggers a click. */
  function dragScroll(node: HTMLElement) {
    let start: { x: number; y: number; left: number; top: number } | null = null;
    let dragged = false;
    const onDown = (event: PointerEvent) => {
      if (event.pointerType === 'touch' || event.button !== 0) return;
      start = { x: event.clientX, y: event.clientY, left: node.scrollLeft, top: node.scrollTop };
      dragged = false;
    };
    const onMove = (event: PointerEvent) => {
      if (!start) return;
      const dx = event.clientX - start.x;
      const dy = event.clientY - start.y;
      if (!dragged && Math.hypot(dx, dy) < 5) return;
      dragged = true;
      node.scrollLeft = start.left - dx;
      node.scrollTop = start.top - dy;
      node.classList.add('is-drag-scrolling');
    };
    const onUp = () => {
      start = null;
      node.classList.remove('is-drag-scrolling');
    };
    const onClick = (event: MouseEvent) => {
      if (dragged) {
        event.preventDefault();
        event.stopPropagation();
        dragged = false;
      }
    };
    // With the scrollbar hidden, let the mouse wheel scroll a horizontally overflowing rail.
    const onWheel = (event: WheelEvent) => {
      if (node.scrollWidth > node.clientWidth && node.scrollHeight <= node.clientHeight && event.deltaY !== 0) {
        node.scrollLeft += event.deltaY;
        event.preventDefault();
      }
    };
    node.addEventListener('wheel', onWheel, { passive: false });
    node.addEventListener('pointerdown', onDown);
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
    node.addEventListener('click', onClick, true);
    return {
      destroy() {
        node.removeEventListener('wheel', onWheel);
        node.removeEventListener('pointerdown', onDown);
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onUp);
        node.removeEventListener('click', onClick, true);
      },
    };
  }

  function readPositions(flat: ArrayLike<number>): PointPositions {
    const result: PointPositions = new Map();
    for (let i = 0; i + 2 < flat.length; i += 3) result.set(flat[i], { x: flat[i + 1], y: flat[i + 2] });
    return result;
  }

  function readStraights(flat: ArrayLike<number>): StraightGeometries {
    const result: StraightGeometries = new Map();
    for (let i = 0; i + 6 < flat.length; i += 7) {
      result.set(flat[i], {
        origin: { x: flat[i + 1], y: flat[i + 2] },
        direction: { x: flat[i + 3], y: flat[i + 4] },
        min: flat[i + 5],
        max: flat[i + 6],
      });
    }
    return result;
  }

  // Tools that take two clicks. `picks` says whether each click targets a point or a curve.
  type Pick = 'point' | 'curve';
  const TWO_STEP_TOOLS: Record<string, { picks: [Pick, Pick]; first: string; second: string; noun: string }> = {
    line: { picks: ['point', 'point'], first: 'Choose two points to create a line', second: 'choose the second point', noun: 'line' },
    circle: { picks: ['point', 'point'], first: 'Choose a centre and a point on the circle', second: 'choose a point on the circle', noun: 'circle' },
    segment: { picks: ['point', 'point'], first: 'Choose two end points for the segment', second: 'choose the second end point', noun: 'segment' },
    ray: { picks: ['point', 'point'], first: 'Choose the ray start, then a point it passes through', second: 'choose a point the ray passes through', noun: 'ray' },
    midpoint: { picks: ['point', 'point'], first: 'Choose two points to find their midpoint', second: 'choose the second point', noun: 'midpoint' },
    perpendicular: { picks: ['point', 'curve'], first: 'Choose a point, then a line, segment or ray to be perpendicular to', second: 'choose the line, segment or ray', noun: 'perpendicular line' },
    parallel: { picks: ['point', 'curve'], first: 'Choose a point, then a line, segment or ray to be parallel to', second: 'choose the line, segment or ray', noun: 'parallel line' },
    intersection: { picks: ['curve', 'curve'], first: 'Choose two lines, segments, rays or circles', second: 'choose the second curve', noun: 'intersection' },
  };

  function redraw(): void {
    if (canvas && engine) drawConstruction(canvas, snapshot, positions, straights, selectedId, dark, view, new Set(marqueeIds));
  }


  function persistTools(): void {
    try { window.localStorage.setItem('pnm-toolbar-tools', JSON.stringify(visibleTools)); } catch { /* Toolbar remains usable for this session. */ }
  }

  function addTool(id: Tool): void {
    if (visibleTools.includes(id)) return;
    visibleTools = [...visibleTools, id];
    persistTools();
    showToolPicker = false;
    status = `${TOOL_META.find((item) => item.id === id)?.label ?? 'Tool'} added to toolbar`;
  }

  function removeTool(id: Tool): void {
    if (visibleTools.length <= 1) return;
    visibleTools = visibleTools.filter((item) => item !== id);
    if (tool === id) setTool('select');
    persistTools();
  }

  function startToolDrag(event: DragEvent, id: Tool): void {
    draggedTool = id;
    event.dataTransfer?.setData('text/plain', id);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
  }

  function finishToolDrop(target: Tool): void {
    if (!draggedTool || draggedTool === target) { draggedTool = null; dropTarget = null; return; }
    const next = [...visibleTools];
    const from = next.indexOf(draggedTool);
    const to = next.indexOf(target);
    if (from >= 0 && to >= 0) {
      next.splice(from, 1);
      next.splice(to, 0, draggedTool);
      visibleTools = next;
      persistTools();
    }
    draggedTool = null;
    dropTarget = null;
  }

  function setTool(next: Tool): void {
    tool = next;
    panMode = false;
    anchorId = null;
    status = next === 'select'
      ? 'Select or drag a point'
      : next === 'point'
        ? 'Click the canvas to create a point'
        : TWO_STEP_TOOLS[next].first;
  }

  function pointerPosition(event: PointerEvent): { x: number; y: number; world: Vec2 } | null {
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;
    return {
      x,
      y,
      world: {
        x: (x - rect.width / 2 - view.x) / (WORLD_SCALE * view.zoom),
        y: (rect.height / 2 + view.y - y) / (WORLD_SCALE * view.zoom),
      },
    };
  }

  function handlePointerDown(event: PointerEvent): void {
    if (!engine || !ready) return;
    const position = pointerPosition(event);
    if (!position) return;
    if (panMode || spacePressed || event.button === 1) {
      panStart = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
      canvas.setPointerCapture(event.pointerId);
      canvas.classList.add('is-panning');
      event.preventDefault();
      return;
    }
    const pointId = hitTestPoint(snapshot, positions, position.x, position.y, canvas.clientWidth, canvas.clientHeight, 12, view);

    if (tool === 'select') {
      const hit = pointId ?? hitTestCurve(snapshot, positions, straights, position.x, position.y, canvas.clientWidth, canvas.clientHeight, 8, view);
      const hitObject = hit === null ? null : snapshot.objects.find((object) => object.id === hit) ?? null;
      if (hitObject && hitObject.kind.type === 'point') {
        selectedId = hit;
        engine.begin_action();
        draggingId = hit;
        canvas.setPointerCapture(event.pointerId);
        status = `Moving point #${hit}`;
      } else if (hitObject) {
        selectedId = hit;
        draggingId = null;
        status = isPointObject(hitObject) ? `Point #${hit} is derived and moves with its parents` : `Selected ${objectTitle(hitObject)}`;
      } else {
        selectedId = null;
        draggingId = null;
        marqueeIds = [];
        marquee = { x0: position.x, y0: position.y, x1: position.x, y1: position.y };
        canvas.setPointerCapture(event.pointerId);
        status = 'Drag to select several objects';
      }
      if (hitObject) marqueeIds = [];
      redraw();
      return;
    }

    try {
      if (tool === 'point') {
        const [x, y] = snapWorld(position.world.x, position.world.y, null);
        selectedId = engine.add_point(x, y);
        status = `Created point #${selectedId}`;
        refresh();
        return;
      }

      const step = TWO_STEP_TOOLS[tool];
      const expected = step.picks[anchorId === null ? 0 : 1];
      const targetId = expected === 'point'
        ? pointId
        : hitTestCurve(snapshot, positions, straights, position.x, position.y, canvas.clientWidth, canvas.clientHeight, 8, view);
      if (targetId === null) {
        status = expected === 'point' ? 'Click an existing point' : 'Click a line, segment, ray or circle';
        return;
      }

      if (anchorId === null) {
        anchorId = targetId;
        selectedId = targetId;
        status = `#${targetId} selected · ${step.second}`;
        redraw();
        return;
      }

      if (anchorId === targetId) {
        status = 'Choose a different second object';
        return;
      }

      if (tool === 'intersection') {
        selectedId = createIntersections(anchorId, targetId);
      } else {
        selectedId = tool === 'line'
          ? engine.add_line(anchorId, targetId)
          : tool === 'circle'
            ? engine.add_circle(anchorId, targetId)
            : tool === 'segment'
              ? engine.add_segment(anchorId, targetId)
              : tool === 'ray'
                ? engine.add_ray(anchorId, targetId)
                : tool === 'perpendicular'
                  ? engine.add_perpendicular(anchorId, targetId)
                  : tool === 'parallel'
                    ? engine.add_parallel(anchorId, targetId)
                    : engine.add_midpoint(anchorId, targetId);
        status = `Created ${step.noun} #${selectedId}`;
      }
      anchorId = null;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      anchorId = null;
    }
  }

  /** Creates every intersection point the two curves currently have (up to two). */
  function createIntersections(first: number, second: number): number {
    if (!engine) throw new Error('The geometry engine is not ready');
    const created: number[] = [];
    let lastError = 'These objects do not intersect';
    for (const index of [0, 1]) {
      try {
        created.push(engine.add_intersection(first, second, index));
      } catch (error) {
        if (index === 0) lastError = error instanceof Error ? error.message : String(error);
        else if (created.length === 0) lastError = error instanceof Error ? error.message : String(error);
      }
    }
    if (created.length === 0) throw new Error(lastError);
    status = created.length === 1 ? `Created intersection #${created[0]}` : `Created intersections #${created[0]} and #${created[1]}`;
    return created[created.length - 1];
  }

  function handlePointerMove(event: PointerEvent): void {
    if (panStart) {
      view = { ...view, x: panStart.viewX + event.clientX - panStart.x, y: panStart.viewY + event.clientY - panStart.y };
      redraw();
      return;
    }
    if (marquee) {
      const position = pointerPosition(event);
      if (position) marquee = { ...marquee, x1: position.x, y1: position.y };
      return;
    }
    if (!engine || draggingId === null) return;
    const position = pointerPosition(event);
    if (!position) return;
    try {
      const [x, y] = snapWorld(position.world.x, position.world.y, draggingId);
      engine.move_point(draggingId, x, y);
      status = `Point #${draggingId} · (${x.toFixed(2)}, ${y.toFixed(2)})`;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  /** Objects whose defining points all lie inside the dragged rectangle. */
  function objectsInMarquee(box: { x0: number; y0: number; x1: number; y1: number }): number[] {
    const rect = canvas.getBoundingClientRect();
    const scale = WORLD_SCALE * view.zoom;
    const toWorld = (x: number, y: number) => ({ x: (x - rect.width / 2 - view.x) / scale, y: (rect.height / 2 + view.y - y) / scale });
    const a = toWorld(Math.min(box.x0, box.x1), Math.max(box.y0, box.y1));
    const b = toWorld(Math.max(box.x0, box.x1), Math.min(box.y0, box.y1));
    const inside = (id: number): boolean => {
      const p = positions.get(id);
      return !!p && p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y;
    };
    const pointIds = new Set(snapshot.objects.filter(isPointObject).map((object) => object.id));
    const picked: number[] = [];
    for (const object of snapshot.objects) {
      if (isPointObject(object)) {
        if (inside(object.id)) picked.push(object.id);
        continue;
      }
      const parents = Object.entries(object.kind.data as Record<string, unknown>)
        .filter(([key, value]) => key !== 'index' && typeof value === 'number' && pointIds.has(value))
        .map(([, value]) => value as number);
      if (parents.length > 0 && parents.every(inside)) picked.push(object.id);
    }
    return picked;
  }

  function finishPointer(): void {
    if (marquee) {
      const box = marquee;
      marquee = null;
      if (Math.abs(box.x1 - box.x0) > 4 || Math.abs(box.y1 - box.y0) > 4) {
        marqueeIds = objectsInMarquee(box);
        status = marqueeIds.length === 0 ? 'No objects in the selection area' : `Selected ${marqueeIds.length} object${marqueeIds.length === 1 ? '' : 's'}`;
      } else {
        status = 'Nothing at this location';
      }
      redraw();
    }
    draggingId = null;
    panStart = null;
    canvas?.classList.remove('is-panning');
  }

  function handleWheel(event: WheelEvent): void {
    event.preventDefault();
    const rect = canvas.getBoundingClientRect();
    const px = event.clientX - rect.left;
    const py = event.clientY - rect.top;
    const nextZoom = Math.min(4, Math.max(0.25, view.zoom * Math.exp(-event.deltaY * 0.001)));
    const factor = nextZoom / view.zoom;
    view = { x: px - rect.width / 2 - (px - rect.width / 2 - view.x) * factor, y: py - rect.height / 2 - (py - rect.height / 2 - view.y) * factor, zoom: nextZoom };
    redraw();
  }

  function zoomBy(factor: number): void {
    const next = Math.min(4, Math.max(.25, view.zoom * factor));
    const ratio = next / view.zoom;
    view = { x: view.x * ratio, y: view.y * ratio, zoom: next };
    redraw();
  }

  function resetView(): void { view = { x: 0, y: 0, zoom: 1 }; redraw(); }

  function toggleReduceMotion(): void {
    reduceMotion = !reduceMotion;
    try { window.localStorage.setItem('pnm-reduce-motion', String(reduceMotion)); } catch {}
  }

  /** Applies grid snapping (when enabled) to a world position. */
  function snapWorld(x: number, y: number, excludeId: number | null): [number, number] {
    if (!engine) return [x, y];
    // Snapping to an object wins over the grid.
    if (objectSnap) {
      const hit = engine.snap_to_object(x, y, 8 / (WORLD_SCALE * view.zoom), excludeId ?? undefined);
      if (hit.length === 2) return [hit[0], hit[1]];
    }
    if (!gridSnap) return [x, y];
    const [sx, sy] = engine.snap_to_grid(x, y, GRID_STEP);
    return [sx, sy];
  }

  function toggleObjectSnap(): void {
    objectSnap = !objectSnap;
    status = objectSnap ? 'Object snap on' : 'Object snap off';
    try { window.localStorage.setItem('pnm-object-snap', String(objectSnap)); } catch {}
  }

  function toggleGridSnap(): void {
    gridSnap = !gridSnap;
    status = gridSnap ? `Grid snap on (step ${GRID_STEP})` : 'Grid snap off';
    try { window.localStorage.setItem('pnm-grid-snap', String(gridSnap)); } catch {}
  }

  function toggleToolAnimations(): void {
    toolAnimations = !toolAnimations;
    try { window.localStorage.setItem('pnm-tool-animations', String(toolAnimations)); } catch {}
  }

  function undo(): void {
    if (!engine || !engine.undo()) return;
    selectedId = null;
    anchorId = null;
    status = 'Undo completed';
    refresh();
  }

  function redo(): void {
    if (!engine || !engine.redo()) return;
    selectedId = null;
    anchorId = null;
    status = 'Redo completed';
    refresh();
  }

  function deleteSelected(): void {
    if (engine && selectedId === null && marqueeIds.length > 0) {
      const count = marqueeIds.length;
      try {
        engine.delete_objects(marqueeIds);
        status = `Deleted ${count} selected object${count === 1 ? '' : 's'} and their dependants`;
      } catch (error) {
        status = error instanceof Error ? error.message : String(error);
      }
      refresh();
      return;
    }
    if (!engine || selectedId === null) return;
    try {
      const id = selectedId;
      engine.delete_object(id);
      selectedId = null;
      status = `Deleted object #${id} and its dependants`;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function newProject(): void {
    if (!engine) return;
    engine.reset();
    selectedId = null;
    anchorId = null;
    draggingId = null;
    filename = 'untitled.pnm.json';
    status = 'New empty construction';
    refresh();
  }

  function downloadFile(content: string, mime: string, name: string): void {
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = name;
    link.click();
    URL.revokeObjectURL(url);
  }

  function saveProject(): void {
    if (!engine) return;
    try {
      downloadFile(engine.to_json(), 'application/json;charset=utf-8', filename);
      status = `Saved ${filename}`;
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function exportSvg(): void {
    if (!engine) return;
    try {
      const name = filename.replace(/\.pnm\.json$/i, '').replace(/\.json$/i, '') || 'construction';
      downloadFile(engine.export_svg(), 'image/svg+xml;charset=utf-8', `${name}.svg`);
      status = 'SVG exported';
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function openProject(): void {
    fileInput?.click();
  }

  async function handleFileOpen(event: Event): Promise<void> {
    if (!engine) return;
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (file.size > MAX_IMPORT_BYTES) {
      status = `File is too large (maximum ${MAX_IMPORT_BYTES / (1024 * 1024)} MiB)`;
      return;
    }
    try {
      const text = await file.text();
      engine.load_json(text);
      filename = file.name.endsWith('.pnm.json') ? file.name : `${file.name.replace(/\.json$/i, '')}.pnm.json`;
      selectedId = null;
      anchorId = null;
      status = `Opened ${file.name}`;
      refresh();
    } catch (error) {
      status = `Could not open project: ${error instanceof Error ? error.message : String(error)}`;
    }
  }

  function toggleTheme(): void {
    dark = !dark;
    try { window.localStorage.setItem('pnm-theme', dark ? 'dark' : 'light'); } catch { /* Theme still changes for this session. */ }
    redraw();
  }

  function toggleInspector(): void {
    showInspector = !showInspector;
  }

  function objectTitle(object: GeometryObject): string {
    switch (object.kind.type) {
      case 'point': return `Point P${object.id}`;
      case 'midpoint': return `Midpoint P${object.id}`;
      case 'intersection': return `Intersection P${object.id}`;
      case 'line': return `Line ${object.id}`;
      case 'segment': return `Segment ${object.id}`;
      case 'ray': return `Ray ${object.id}`;
      case 'perpendicular': return `Perpendicular ${object.id}`;
      case 'parallel': return `Parallel ${object.id}`;
      default: return `Circle ${object.id}`;
    }
  }

  function objectSymbol(object: GeometryObject): string {
    switch (object.kind.type) {
      case 'point': return '•';
      case 'midpoint': return '◦';
      case 'intersection': return '×';
      case 'line': return '／';
      case 'segment': return '⎯';
      case 'ray': return '↗';
      case 'perpendicular': return '⊥';
      case 'parallel': return '∥';
      default: return '◯';
    }
  }

  function objectDetails(object: GeometryObject): string {
    switch (object.kind.type) {
      case 'point': {
        const { x, y } = object.kind.data.position;
        return `x ${x.toFixed(3)} · y ${y.toFixed(3)}`;
      }
      case 'midpoint': return `Midpoint of P${object.kind.data.a} and P${object.kind.data.b}`;
      case 'intersection': return `Intersection of #${object.kind.data.first} and #${object.kind.data.second}`;
      case 'line': return `Through P${object.kind.data.start} and P${object.kind.data.end}`;
      case 'segment': return `From P${object.kind.data.start} to P${object.kind.data.end}`;
      case 'ray': return `From P${object.kind.data.start} through P${object.kind.data.through}`;
      case 'perpendicular': return `Through P${object.kind.data.through}, perpendicular to #${object.kind.data.reference}`;
      case 'parallel': return `Through P${object.kind.data.through}, parallel to #${object.kind.data.reference}`;
      default: return `Centre P${object.kind.data.center} · through P${object.kind.data.through}`;
    }
  }
</script>

<svelte:head>
  <title>PnM — Punctum et Motus</title>
  <meta name="description" content="A lightweight geometry workspace for points, lines and motion." />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <meta name="theme-color" content="#000000" />
</svelte:head>

<div class:dark class:reduce-motion={reduceMotion} class:tool-animations={toolAnimations} class="app-shell">
  <header class="topbar">
    <div class="brand-lockup">
      <div class="brand-mark">P</div>
      <div class="brand-copy">
        <strong>Punctum <span>et</span> Motus</strong>
        <small>POINT AND MOTION</small>
      </div>
    </div>

    <div class="document-title">
      <span class="document-dot"></span>
      <span>{filename}</span>
      <span class="version-label">0.2.0</span>
    </div>

    <div class="top-actions">
      <button class="action-button" onclick={newProject} disabled={!ready}>New</button>
      <button class="action-button" onclick={openProject} disabled={!ready}>Open</button>
      <button class="action-button" onclick={saveProject} disabled={!ready}>Save</button>
      <span class="action-divider"></span>
      <button class="icon-button" title="Undo (Ctrl+Z)" aria-label="Undo" onclick={undo} disabled={!canUndo}>↶</button>
      <button class="icon-button" title="Redo (Ctrl+Y)" aria-label="Redo" onclick={redo} disabled={!canRedo}>↷</button>
      <button class="action-button export-button" onclick={exportSvg} disabled={!ready}>Export SVG</button>
      <button class="icon-button theme-button" title="Toggle appearance" aria-label="Toggle appearance" onclick={toggleTheme}>{dark ? '☼' : '◐'}</button>
      <button class:active={showSettings} class="icon-button settings-button" title="Settings" aria-label="Settings" onclick={() => showSettings = !showSettings}>⚙</button>
      <input bind:this={fileInput} class="visually-hidden" type="file" accept=".json,.pnm.json,application/json" onchange={handleFileOpen} />
    </div>
  </header>

  {#if showSettings}
    <section class="settings-popover" aria-label="Motion settings">
      <div class="settings-heading"><strong>Motion & interaction</strong><button class="settings-close" onclick={() => showSettings = false} aria-label="Close settings">×</button></div>
      <label class="setting-row"><span><strong>Reduce motion</strong><small>Minimise interface movement and transitions</small></span><input type="checkbox" checked={reduceMotion} onchange={toggleReduceMotion} /></label>
      <label class="setting-row"><span><strong>Grid snap</strong><small>Snap new and dragged points to a 0.5 grid (G)</small></span><input type="checkbox" checked={gridSnap} onchange={toggleGridSnap} /></label>
      <label class="setting-row"><span><strong>Object snap</strong><small>Snap new and dragged points onto lines, segments, rays and circles (O)</small></span><input type="checkbox" checked={objectSnap} onchange={toggleObjectSnap} /></label>
      <label class="setting-row"><span><strong>Tool animations</strong><small>Animate tool selection and interaction feedback</small></span><input type="checkbox" checked={toolAnimations} onchange={toggleToolAnimations} /></label>
    </section>
  {/if}

    <nav class="tool-rail" aria-label="Construction tools">
      <div class="toolbar-tools">
        {#each visibleTools as id (id)}
          {@const item = TOOL_META.find((entry) => entry.id === id)!}
          <div class="toolbar-tool-wrap" class:drop-target={dropTarget === id} class:dragging={draggedTool === id} ondragover={(event) => { event.preventDefault(); dropTarget = id; }} ondragleave={() => dropTarget = null} ondrop={(event) => { event.preventDefault(); finishToolDrop(id); }}>
            <button draggable="true" class:active={tool === id} class="tool-button" title={`${item.label} (${item.shortcut}) · Drag to reorder`} ondragstart={(event) => startToolDrag(event, id)} ondragend={() => { draggedTool = null; dropTarget = null; }} onclick={() => setTool(id)}>
              <span class="tool-glyph">{item.glyph}</span><span>{item.label}</span>
            </button>
            {#if id !== 'select'}<button class="tool-remove" aria-label={`Remove ${item.label}`} title={`Remove ${item.label}`} onclick={() => removeTool(id)}>×</button>{/if}
          </div>
        {/each}
        <button class:active={showToolPicker} class="tool-add" title="Add tools" aria-label="Add tools" onclick={() => showToolPicker = !showToolPicker}>＋</button>
        <span class="toolbar-divider"></span>
        <button class:active={panMode} class="tool-button utility-tool" title="Pan canvas (Space + drag)" onclick={() => panMode = !panMode}><span class="tool-glyph">✥</span><span>Pan</span></button>
        <button class="tool-button utility-tool" title="Delete selected object" onclick={deleteSelected} disabled={selectedId === null && marqueeIds.length === 0}><span class="tool-glyph">⌫</span><span>Delete</span></button>
      </div>
      {#if showToolPicker}
        <div class="tool-picker" role="dialog" aria-label="Add a tool">
          <div class="tool-picker-heading"><strong>Add tool</strong><button onclick={() => showToolPicker = false} aria-label="Close tool picker">×</button></div>
          <div class="tool-picker-grid">
            {#each TOOL_META.filter((item) => !visibleTools.includes(item.id)) as item (item.id)}
              <button class="tool-picker-item" onclick={() => addTool(item.id)}><span>{item.glyph}</span>{item.label}<small>＋</small></button>
            {/each}
            {#if visibleTools.length === TOOL_META.length}<p class="tool-picker-empty">All tools are already in your toolbar.</p>{/if}
          </div>
          <p class="tool-picker-hint">Drag toolbar tools to rearrange them.</p>
        </div>
      {/if}
    </nav>

  <main class="workspace">
    <section class="canvas-column">
      <div class="canvas-toolbar">
        <div class="breadcrumbs"><span>Workspace</span><span class="crumb-separator">/</span><strong>Construction</strong></div>
        <div class="canvas-toolbar-actions">
          <div class="view-controls" aria-label="Canvas zoom controls">
            <button class="view-button" title="Zoom out" onclick={() => zoomBy(.85)}>−</button>
            <span>{Math.round(view.zoom * 100)}%</span>
            <button class="view-button" title="Zoom in" onclick={() => zoomBy(1.18)}>+</button>
            <button class="view-button fit-button" title="Reset canvas view" onclick={resetView}>Fit</button>
          </div>
          <div class="canvas-hint">{tool === 'select' ? 'Select or drag a point' : tool === 'point' ? 'Click to add a point' : TWO_STEP_TOOLS[tool].first}</div>
          <button class:active={showInspector} class="inspector-toggle" onclick={toggleInspector} aria-expanded={showInspector}>{showInspector ? 'Hide properties' : 'Properties'}</button>
        </div>
      </div>
      <div class="canvas-wrap">
        <canvas
          bind:this={canvas}
          class:tool-animated={toolAnimations && !reduceMotion}
          class:pan-active={panMode}
          class="geometry-canvas"
          aria-label="Geometry construction canvas"
          onpointerdown={handlePointerDown}
          onpointermove={handlePointerMove}
          onpointerup={finishPointer}
          onpointercancel={finishPointer}
          onwheel={handleWheel}
          onlostpointercapture={finishPointer}
        ></canvas>
        {#if marquee}
          <div class="marquee-box" style="left:{Math.min(marquee.x0, marquee.x1)}px;top:{Math.min(marquee.y0, marquee.y1)}px;width:{Math.abs(marquee.x1 - marquee.x0)}px;height:{Math.abs(marquee.y1 - marquee.y0)}px"></div>
        {/if}
        {#if !ready}
          <div class="canvas-overlay">
            {#if engineError}
              <strong>Geometry engine unavailable</strong>
              <span>{engineError}</span>
              <small>Run the WebAssembly build command, then restart the development server.</small>
            {:else}
              <span class="loading-mark">PnM</span>
              <span>Loading Rust geometry engine…</span>
            {/if}
          </div>
        {/if}
        <div class="canvas-watermark">PnM · 2D CONSTRUCTION</div>
        <div class="canvas-tip">{panMode ? 'Drag to move canvas' : 'Space + drag to pan · Scroll to zoom'}</div>
      </div>
      <footer class="statusbar">
        <span class="status-indicator"></span>
        <span class="status-text">{status}</span>
        <span class="status-spacer"></span>
        <span>{snapshot.objects.length} objects</span>
        <span class="status-divider">·</span>
        <span>{tool}</span>
      </footer>
    </section>

    <aside class:inspector-open={showInspector} class="inspector">
      <section class="inspector-section">
        <div class="panel-heading"><strong>Construction</strong><span class="count-pill">{snapshot.objects.length}</span></div>
        <div class="object-list">
          {#if snapshot.objects.length === 0}
            <div class="empty-list">No objects yet. Select the Point tool to begin.</div>
          {:else}
            {#each snapshot.objects as object (object.id)}
              <button class:selected={selectedId === object.id} class="object-row" onclick={() => { selectedId = object.id; redraw(); }}>
                <span class="object-dot">{objectSymbol(object)}</span>
                <span class="object-label">{objectTitle(object)}</span>
                <span class="object-id">#{object.id}</span>
              </button>
            {/each}
          {/if}
        </div>
      </section>

      <section class="inspector-section properties-section">
        <div class="panel-heading"><strong>Properties</strong></div>
        {#if selectedObject}
          <div class="property-card">
            <div class="property-type">{objectTitle(selectedObject)}</div>
            <div class="property-row"><span>Object ID</span><strong>#{selectedObject.id}</strong></div>
            {#if selectedObject.kind.type === 'point'}
              <div class="property-row"><span>x coordinate</span><strong>{selectedObject.kind.data.position.x.toFixed(3)}</strong></div>
              <div class="property-row"><span>y coordinate</span><strong>{selectedObject.kind.data.position.y.toFixed(3)}</strong></div>
            {:else if isPointObject(selectedObject)}
              {@const derivedPosition = positions.get(selectedObject.id)}
              {#if derivedPosition}
                <div class="property-row"><span>x coordinate</span><strong>{derivedPosition.x.toFixed(3)}</strong></div>
                <div class="property-row"><span>y coordinate</span><strong>{derivedPosition.y.toFixed(3)}</strong></div>
              {:else}
                <div class="property-row"><span>Position</span><strong>undefined</strong></div>
              {/if}
              <div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>
            {:else}
              <div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>
            {/if}
            <div class="property-row detail-row dependency-row">
              <span>Built from</span>
              <span class="dependency-chips">
                {#each selectedParents as parentId (parentId)}
                  <button class="dependency-chip" onclick={() => { selectedId = parentId; redraw(); }}>#{parentId}</button>
                {:else}
                  <em>nothing (free object)</em>
                {/each}
              </span>
            </div>
            <div class="property-row detail-row dependency-row">
              <span>Used by</span>
              <span class="dependency-chips">
                {#each selectedChildren as childId (childId)}
                  <button class="dependency-chip" onclick={() => { selectedId = childId; redraw(); }}>#{childId}</button>
                {:else}
                  <em>nothing</em>
                {/each}
              </span>
            </div>
            <button class="delete-property" onclick={deleteSelected}>{selectedDescendantCount === 0 ? 'Delete object' : `Delete object and ${selectedDescendantCount} dependant${selectedDescendantCount === 1 ? '' : 's'}`}</button>
          </div>
        {:else}
          <div class="inspector-empty"><div class="empty-icon">⌁</div><strong>Nothing selected</strong><span>Select an object on the canvas or in the construction list to inspect its properties.</span></div>
        {/if}
      </section>

      <section class="inspector-section help-section">
        <strong>Quick controls</strong>
        <p><kbd>V</kbd> Select <kbd>P</kbd> Point</p>
        <p><kbd>L</kbd> Line <kbd>C</kbd> Circle</p>
        <p><kbd>S</kbd> Segment <kbd>R</kbd> Ray</p>
        <p><kbd>M</kbd> Midpoint <kbd>X</kbd> Intersection</p>
        <p><kbd>N</kbd> Perpendicular <kbd>A</kbd> Parallel</p>
        <p><kbd>Ctrl Z</kbd> Undo <kbd>Ctrl Y</kbd> Redo</p>
        <p>Canvas coordinates use mathematical x/y axes.</p>
      </section>
    </aside>
  </main>
</div>
