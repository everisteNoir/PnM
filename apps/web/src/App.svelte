<script lang="ts">
  import { onMount } from 'svelte';
  import { drawConstruction, hitTestPoint, type CanvasView } from './lib/renderer';
  import type { Construction, GeometryObject, PnmEngine, PnmWasmModule, Tool, Vec2 } from './lib/types';

  const EMPTY_CONSTRUCTION: Construction = { schema_version: 1, next_id: 1, objects: [] };
  const WORLD_SCALE = 52;
  const MAX_IMPORT_BYTES = 16 * 1024 * 1024;

  let engine: PnmEngine | null = null;
  let canvas: HTMLCanvasElement;
  let fileInput: HTMLInputElement;
  let snapshot: Construction = EMPTY_CONSTRUCTION;
  let selectedId: number | null = null;
  let tool: Tool = 'select';
  let anchorId: number | null = null;
  let draggingId: number | null = null;
  let canUndo = false;
  let canRedo = false;
  let dark = true;
  let reduceMotion = false;
  let toolAnimations = true;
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
          reduceMotion = window.localStorage.getItem('pnm-reduce-motion') === 'true';
          toolAnimations = window.localStorage.getItem('pnm-tool-animations') !== 'false';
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
    try {
      snapshot = engine.snapshot();
      try { window.localStorage.setItem('pnm-autosave', engine.to_json()); } catch { /* Storage may be unavailable or full. */ }
      canUndo = engine.can_undo();
      canRedo = engine.can_redo();
      redraw();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function redraw(): void {
    if (canvas && engine) drawConstruction(canvas, snapshot, selectedId, dark, view);
  }

  function setTool(next: Tool): void {
    tool = next;
    panMode = false;
    anchorId = null;
    status = next === 'select'
      ? 'Select or drag a point'
      : next === 'point'
        ? 'Click the canvas to create a point'
        : next === 'line'
          ? 'Choose two points to create a line'
          : 'Choose a centre and a point on the circle';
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
    const pointId = hitTestPoint(snapshot, position.x, position.y, canvas.clientWidth, canvas.clientHeight, 12, view);

    if (tool === 'select') {
      if (pointId !== null) {
        selectedId = pointId;
        engine.begin_action();
        draggingId = pointId;
        canvas.setPointerCapture(event.pointerId);
        status = `Moving point #${pointId}`;
      } else {
        selectedId = null;
        draggingId = null;
        status = 'No point at this location';
      }
      redraw();
      return;
    }

    try {
      if (tool === 'point') {
        selectedId = engine.add_point(position.world.x, position.world.y);
        status = `Created point #${selectedId}`;
        refresh();
        return;
      }

      if (pointId === null) {
        status = tool === 'line' ? 'A line needs two existing points' : 'A circle needs two existing points';
        return;
      }

      if (anchorId === null) {
        anchorId = pointId;
        selectedId = pointId;
        status = tool === 'line'
          ? `Point #${pointId} selected · choose the second point`
          : `Centre #${pointId} selected · choose a point on the circle`;
        redraw();
        return;
      }

      if (anchorId === pointId) {
        status = 'Choose a different second point';
        return;
      }

      selectedId = tool === 'line'
        ? engine.add_line(anchorId, pointId)
        : engine.add_circle(anchorId, pointId);
      status = `Created ${tool} #${selectedId}`;
      anchorId = null;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      anchorId = null;
    }
  }

  function handlePointerMove(event: PointerEvent): void {
    if (panStart) {
      view = { ...view, x: panStart.viewX + event.clientX - panStart.x, y: panStart.viewY + event.clientY - panStart.y };
      redraw();
      return;
    }
    if (!engine || draggingId === null) return;
    const position = pointerPosition(event);
    if (!position) return;
    try {
      engine.move_point(draggingId, position.world.x, position.world.y);
      status = `Point #${draggingId} · (${position.world.x.toFixed(2)}, ${position.world.y.toFixed(2)})`;
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  function finishPointer(): void {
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
    if (object.kind.type === 'point') return `Point P${object.id}`;
    if (object.kind.type === 'line') return `Line ${object.id}`;
    return `Circle ${object.id}`;
  }

  function objectSymbol(object: GeometryObject): string {
    if (object.kind.type === 'point') return '•';
    if (object.kind.type === 'line') return '／';
    return '◯';
  }

  function objectDetails(object: GeometryObject): string {
    if (object.kind.type === 'point') {
      const { x, y } = object.kind.data.position;
      return `x ${x.toFixed(3)} · y ${y.toFixed(3)}`;
    }
    if (object.kind.type === 'line') return `Through P${object.kind.data.start} and P${object.kind.data.end}`;
    return `Centre P${object.kind.data.center} · through P${object.kind.data.through}`;
  }
</script>

<svelte:head>
  <title>PnM — Punctum et Motus</title>
  <meta name="description" content="A lightweight geometry workspace for points, lines and motion." />
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
  <meta name="theme-color" content="#101116" />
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
      <label class="setting-row"><span><strong>Tool animations</strong><small>Animate tool selection and interaction feedback</small></span><input type="checkbox" checked={toolAnimations} onchange={toggleToolAnimations} /></label>
    </section>
  {/if}

    <nav class="tool-rail" aria-label="Construction tools">
      <p class="rail-caption">TOOLS</p>
      <button class:active={panMode} class="tool-button pan-tool" title="Pan canvas (Space + drag)" onclick={() => panMode = !panMode}><span class="tool-glyph">✥</span><span>Pan</span></button>
      <button class:active={tool === 'select'} class="tool-button" title="Select / Move (V)" onclick={() => setTool('select')}>
        <span class="tool-glyph">↖</span><span>Select</span>
      </button>
      <button class:active={tool === 'point'} class="tool-button" title="Point (P)" onclick={() => setTool('point')}>
        <span class="tool-glyph">•</span><span>Point</span>
      </button>
      <button class:active={tool === 'line'} class="tool-button" title="Line (L)" onclick={() => setTool('line')}>
        <span class="tool-glyph">／</span><span>Line</span>
      </button>
      <button class:active={tool === 'circle'} class="tool-button" title="Circle (C)" onclick={() => setTool('circle')}>
        <span class="tool-glyph">◯</span><span>Circle</span>
      </button>
      <div class="rail-spacer"></div>
      <button class="tool-button quiet" title="Delete selected object" onclick={deleteSelected} disabled={selectedId === null}>
        <span class="tool-glyph">⌫</span><span>Delete</span>
      </button>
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
          <div class="canvas-hint">{tool === 'select' ? 'Select or drag a point' : tool === 'point' ? 'Click to add a point' : tool === 'line' ? 'Choose two points' : 'Choose centre and radius point'}</div>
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
            {:else}
              <div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>
            {/if}
            <button class="delete-property" onclick={deleteSelected}>Delete object and dependants</button>
          </div>
        {:else}
          <div class="inspector-empty"><div class="empty-icon">⌁</div><strong>Nothing selected</strong><span>Select an object on the canvas or in the construction list to inspect its properties.</span></div>
        {/if}
      </section>

      <section class="inspector-section help-section">
        <strong>Quick controls</strong>
        <p><kbd>V</kbd> Select <kbd>P</kbd> Point</p>
        <p><kbd>L</kbd> Line <kbd>C</kbd> Circle</p>
        <p><kbd>Ctrl Z</kbd> Undo <kbd>Ctrl Y</kbd> Redo</p>
        <p>Canvas coordinates use mathematical x/y axes.</p>
      </section>
    </aside>
  </main>
</div>
