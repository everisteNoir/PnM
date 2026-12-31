<script lang="ts">
  import { glide, unfold } from './lib/motion';
  import { scrolls } from './lib/scroll';
  import Slider from './Slider.svelte';
  import { Stack } from './lib/layers';
  import { startRecording, type Recording } from './lib/record';
  import { invalidateImplicit, type CanvasView } from './lib/renderer';
  import type Space3D from './Space3D.svelte';
  import { objectTitle } from './lib/objects';
  import { isPointObject, type Construction, type GeometryObject, type ParameterInfo, type PnmEngine, type PointPositions, type Vec2 } from './lib/types';

  // --- What App holds ---
  export let engine: PnmEngine | null;
  export let canvas: HTMLCanvasElement;
  export let cosmosCanvas: HTMLCanvasElement;
  export let snapshot: Construction;
  export let positions: PointPositions;
  export let selectedId: number | null;
  export let mode: '2d' | '3d';
  export let space3d: Space3D | undefined;
  export let parameters: ParameterInfo[];
  export let filename: string;
  export let view: CanvasView;
  export let viewTarget: CanvasView | null;
  export let status: string;
  export let kick: () => void;
  export let scheduleSave: () => void;
  export let readParameters: () => void;
  export let readGeometry: () => void;
  export let downloadFile: (data: string | Uint8Array | Blob, type: string, name: string) => void;
  // --- What the canvas draws of the present frame ---
  export let presentHeight = 0;
  export let presenting: boolean;
  export let presentTime: number;
  export let timelineAlpha: Map<number, number> | null;
  export let timelineHighlight: number[];
  export let timelineDraw: Map<number, number> | null;
  export let timelineIndicate: Map<number, number> | null;
  export let baseParameters: ParameterInfo[];
  /** Whether anything on the paper is folded for good, and what folds it so far: along one crease, or along all that are marked. */
  export let marked: boolean;
  export let presentFold: (share: number, along: number | null) => void;
  export let openPaper: () => void;
  /** The creases that the paper can be folded along one at a time. */
  export let creases: GeometryObject[];
  /** The panel stands somewhere else now. */
  export let onmoved: () => void;

  // --- Presentation timeline (deterministic: the frame is a pure function of the time) ---
  type Easing = 'smooth' | 'linear' | 'in' | 'out';
  interface TimelineStep { action: 'show' | 'hide' | 'highlight' | 'draw' | 'indicate' | 'camera' | 'orbit' | 'wait' | 'param' | 'fold'; targets?: number[]; duration_ms: number; camera?: { x: number; y: number; zoom: number }; orbit?: { yaw: number; pitch: number; zoom: number }; caption?: string; param?: string; from?: number; to?: number; easing?: Easing; back?: boolean }
  let playing = false;
  let timelineSteps: TimelineStep[] = [];
  let presentTotal = 0;
  let presentCaption = '';
  let baseView: CanvasView = { x: 0, y: 0, zoom: 1 };
  let baseOrbit = { yaw: 0.9, pitch: 0.45, zoom: 1 };
  let playHandle = 0;
  /** Where what is playing stops. */
  let playEnd = 0;
  function syncTimeline(): void {
    if (!engine) return;
    try { engine.set_timeline(JSON.stringify(timelineSteps)); timelineSteps = JSON.parse(engine.timeline_json()); scheduleSave(); }
    catch (error) {
      status = error instanceof Error ? error.message : String(error);
      // Show what the engine kept, not the rejected edit.
      try { timelineSteps = JSON.parse(engine.timeline_json()); } catch { /* keep what is shown */ }
    }
    presentTotal = timelineSteps.reduce((sum, step) => sum + step.duration_ms, 0);
    if (presenting) showFrame(Math.min(presentTime, presentTotal));
  }

  function addStep(action: TimelineStep['action']): void {
    const step: TimelineStep = { action, duration_ms: action === 'camera' ? 1200 : action === 'wait' ? 800 : action === 'draw' ? 1500 : action === 'indicate' ? 900 : 700 };
    if (action === 'camera') step.camera = { x: view.x, y: view.y, zoom: view.zoom };
    if (action === 'show' || action === 'hide' || action === 'highlight' || action === 'draw' || action === 'indicate') {
      if (selectedId === null) { status = 'Select an object first'; return; }
      step.targets = [selectedId];
    }
    timelineSteps = [...timelineSteps, step];
    syncTimeline();
  }

  /** A 3D step: turn the view to where it is now, or spin once around from where the last orbit step (or the view) left it. */
  function addOrbitStep(spin: boolean): void {
    const last = [...timelineSteps].reverse().find((step) => step.action === 'orbit' && step.orbit)?.orbit;
    const now = last ?? space3d?.getOrbit() ?? baseOrbit;
    const orbit = spin ? { ...now, yaw: now.yaw + Math.PI * 2 } : space3d?.getOrbit() ?? now;
    timelineSteps = [...timelineSteps, { action: 'orbit', orbit, easing: spin ? 'linear' : 'smooth', duration_ms: spin ? 6000 : 1500 }];
    syncTimeline();
  }

  /** A camera step that centres the selected object (all its defining points) at the current zoom. */
  function addFocusStep(): void {
    const object = snapshot.objects.find((o) => o.id === selectedId);
    if (!object) { status = 'Select an object first'; return; }
    const ids = isPointObject(object) ? [object.id] : Object.values(object.kind.data as Record<string, unknown>).flat().filter((v): v is number => typeof v === 'number');
    const spots = ids.map((id) => positions.get(id)).filter((p): p is Vec2 => !!p);
    if (!spots.length) { status = 'Nothing to focus on'; return; }
    const cx = spots.reduce((a, p) => a + p.x, 0) / spots.length;
    const cy = spots.reduce((a, p) => a + p.y, 0) / spots.length;
    timelineSteps = [...timelineSteps, { action: 'camera', duration_ms: 1200, camera: { x: -cx * 52 * view.zoom, y: cy * 52 * view.zoom, zoom: view.zoom }, caption: undefined }];
    syncTimeline();
  }

  // A slider run from one value to another over time (the "animate a value" step).
  let animName = '';
  let animFrom = 0;
  let animTo = 1;
  let animSeconds = 2;
  let animEasing: Easing = 'smooth';
  $: if (parameters.length && !parameters.some((p) => p.name === animName)) { animName = parameters[0].name; animFrom = parameters[0].min; animTo = parameters[0].max; }
  /** A new canvas: the next slider starts over with its own range. */
  export function forgetSlider(): void { animName = ''; }

  function addParamStep(): void {
    if (!animName || !Number.isFinite(animFrom) || !Number.isFinite(animTo)) { status = 'Choose a slider and two numbers'; return; }
    const step: TimelineStep = { action: 'param', param: animName, from: animFrom, to: animTo, easing: animEasing, duration_ms: Math.round(Math.min(60, Math.max(.05, animSeconds || 2)) * 1000) };
    timelineSteps = [...timelineSteps, step];
    syncTimeline();
  }

  /** Folds everything that is marked on the paper, or opens it again: the other of what the last such step did. */
  function addFoldStep(): void {
    const last = [...timelineSteps].reverse().find((step) => step.action === 'fold' && !step.targets?.length)?.to ?? 0, to = last > .5 ? 0 : 1;
    timelineSteps = [...timelineSteps, { action: 'fold', from: last, to, easing: 'smooth', duration_ms: 3000 }];
    syncTimeline();
  }

  /** The creases that a click folds, one after the other: the one that is selected, or all that no step folds yet. */
  $: folded = new Set(timelineSteps.flatMap((step) => (step.action === 'fold' ? step.targets ?? [] : [])));
  $: chosen = creases.find((o) => o.id === selectedId);
  $: toFold = chosen ? [chosen] : creases.filter((o) => !folded.has(o.id));
  function addCreaseSteps(): void {
    timelineSteps = [...timelineSteps, ...toFold.map(({ id }) => ({ action: 'fold' as const, targets: [id], from: 0, to: 1, easing: 'smooth' as const, back: true, duration_ms: 3200 }))];
    syncTimeline();
  }

  function describeStep(step: TimelineStep, objects: GeometryObject[]): string {
    if (step.action === 'fold') {
      const crease = objects.find((o) => o.id === step.targets?.[0]);
      return crease ? `fold ${objectTitle(crease)}` : `fold: ${step.from} → ${step.to}`;
    }
    if (step.action === 'param') return `${step.param}: ${step.from} → ${step.to} (${step.easing ?? 'smooth'})`;
    if (step.action === 'orbit' && step.orbit) return `orbit: yaw ${Math.round(step.orbit.yaw * 180 / Math.PI)}°, pitch ${Math.round(step.orbit.pitch * 180 / Math.PI)}°, ×${step.orbit.zoom.toFixed(2)}`;
    return `${step.action}${step.targets ? ` #${step.targets.join(', #')}` : ''}`;
  }

  function removeStep(index: number): void { timelineSteps = timelineSteps.filter((_, i) => i !== index); syncTimeline(); }
  function showFrame(time: number): void {
    if (!engine) return;
    const frameData = JSON.parse(engine.timeline_frame(Math.round(time), baseView.x, baseView.y, baseView.zoom, baseOrbit.yaw, baseOrbit.pitch, baseOrbit.zoom));
    presentTime = frameData.time_ms;
    timelineAlpha = new Map(Object.entries(frameData.alpha as Record<string, number>).map(([id, a]) => [Number(id), a]));
    timelineDraw = new Map(Object.entries((frameData.draw ?? {}) as Record<string, number>).map(([id, k]) => [Number(id), k]));
    timelineIndicate = new Map(Object.entries((frameData.indicate ?? {}) as Record<string, number>).map(([id, k]) => [Number(id), k]));
    // An indicated object is also lit, so it takes the accent colour while it flashes.
    timelineHighlight = [...frameData.highlight, ...timelineIndicate.keys()];
    presentCaption = frameData.caption ?? '';
    const driven = Object.entries((frameData.params ?? {}) as Record<string, number>).filter(([name]) => parameters.some((p) => p.name === name));
    if (driven.length) {
      for (const [name, value] of driven) { try { engine.slide(name, value); } catch { /* a slider that no longer exists */ } }
      readParameters();
      invalidateImplicit();
      readGeometry();
      if (mode === '3d') space3d?.sync(false);
    }
    if (typeof frameData.fold === 'number') presentFold(frameData.fold, frameData.fold_along ?? null);
    if (frameData.orbit && mode === '3d') space3d?.setOrbit(frameData.orbit.yaw, frameData.orbit.pitch, frameData.orbit.zoom);
    if (frameData.camera) { view = { ...frameData.camera }; viewTarget = null; }
    kick();
  }

  /** Plays the whole timeline from the start while the canvases are recorded, then saves the video. */
  let recording: Recording | null = null;
  async function recordVideo(): Promise<void> {
    if (recording) { await endRecording(false); return; }
    if (!presentTotal) { status = 'Add a step to the timeline first'; return; }
    try {
      recording = startRecording({
        layers: () => [cosmosCanvas, ...Stack.of(mode === '3d' ? document.querySelector<HTMLCanvasElement>('canvas.space3d')! : canvas).picture()],
        over: (context) => { if (mode === '3d') space3d?.paintWords(context); },
        caption: () => presentCaption,
        background: getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() || '#000000',
      });
    } catch (error) { status = error instanceof Error ? error.message : String(error); return; }
    cancelAnimationFrame(playHandle);
    playing = false;
    showFrame(0);
    togglePlay();
    status = 'Recording the presentation…';
  }

  /** Stops recording; the video is saved unless it was cancelled. */
  async function endRecording(save: boolean): Promise<void> {
    const active = recording;
    if (!active) return;
    recording = null;
    const { blob, extension } = await active.stop();
    if (save && !blob.size) { status = 'The browser produced no video: try a longer presentation'; return; }
    if (save) downloadFile(blob, blob.type, `${filename.replace(/\.(pnm\.json|json|ggb)$/i, '') || 'presentation'}.${extension}`);
    status = save ? `Video saved · ${(blob.size / 1_048_576).toFixed(1)} MB` : 'Recording cancelled';
  }

  export function startPresenting(): void {
    presenting = true;
    baseView = { ...view };
    baseParameters = parameters.map((p) => ({ ...p }));
    baseOrbit = space3d?.getOrbit() ?? baseOrbit;
    if (engine) timelineSteps = JSON.parse(engine.timeline_json());
    syncTimeline();
    showFrame(0);
  }

  /** The frame that the camera steps begin from and that is come back to, once the sheet has moved out of the way of the panel. */
  export function rebase(to: CanvasView): void { baseView = { ...to }; }

  export function stopPresenting(): void {
    if (timelineSteps.some((step) => step.action === 'fold')) openPaper();
    void endRecording(false);
    cancelAnimationFrame(playHandle);
    playing = false;
    presenting = false;
    timelineAlpha = null;
    timelineHighlight = [];
    timelineDraw = null;
    timelineIndicate = null;
    presentCaption = '';
    view = { ...baseView };
    viewTarget = null;
    if (mode === '3d') space3d?.setOrbit(baseOrbit.yaw, baseOrbit.pitch, baseOrbit.zoom);
    if (engine && baseParameters.length) {
      for (const p of baseParameters) { try { engine.set_parameter(p.name, p.value, p.min, p.max, p.step); } catch { /* removed meanwhile */ } }
      readParameters();
      invalidateImplicit();
      readGeometry();
      if (mode === '3d') space3d?.sync(false);
    }
    kick();
  }

  function togglePlay(): void {
    if (playing) { cancelAnimationFrame(playHandle); playing = false; void endRecording(false); return; }
    const from = presentTime >= presentTotal ? 0 : presentTime;
    run(from, presentTotal, presentTotal - from);
  }

  function run(from: number, to: number, ms: number): void {
    cancelAnimationFrame(playHandle);
    playing = true;
    playEnd = to;
    const start = performance.now();
    const tick = (now: number) => {
      const part = Math.min(1, Math.max(0, now - start) / Math.max(1, ms));
      showFrame(from + (to - from) * part);
      if (part >= 1) {
        playing = false;
        // A moment on the last frame, so its animations finish in the video.
        if (recording) { const active = recording; setTimeout(() => { if (recording === active) void endRecording(true); }, 600); }
        return;
      }
      playHandle = requestAnimationFrame(tick);
    };
    playHandle = requestAnimationFrame(tick);
  }

  /** Plays the next step and stops, or goes back to where the last one began: for the arrow keys and a clicker. */
  export function goStep(by: 1 | -1): void {
    if (!timelineSteps.length || recording) return;
    // A step that is still playing is over at once.
    const now = playing && by > 0 && playEnd < presentTotal ? playEnd : presentTime;
    const ends = timelineSteps.reduce((at, step) => [...at, at[at.length - 1] + step.duration_ms], [0]);
    const to = by > 0 ? ends.find((at) => at > now + 1) : ends.filter((at) => at < now - 1).pop();
    if (to !== undefined) run(now, to, by > 0 ? to - now : Math.min(280, now - to));
  }

  function scrub(value: number): void { void endRecording(false); cancelAnimationFrame(playHandle); playing = false; showFrame(value); }</script>

{#if presenting}
  <aside use:scrolls class="present glass" bind:offsetHeight={presentHeight} aria-label="Presentation timeline" ontransitionend={(event) => { if (event.target === event.currentTarget && event.propertyName === 'right') onmoved(); }} transition:glide>
    <header>
      <strong>Presentation</strong>
      <button class="pbtn" aria-label="Previous step" data-tip="Back · ←" disabled={presentTime <= 0} onclick={() => goStep(-1)}>‹</button>
      <button class="pbtn" onclick={togglePlay}>{playing ? 'Pause' : 'Play'}</button>
      <button class="pbtn" aria-label="Next step" data-tip="One step · →" disabled={presentTime >= presentTotal} onclick={() => goStep(1)}>›</button>
      <Slider min={0} max={Math.max(1, presentTotal)} value={presentTime} label="Timeline position" put={scrub} />
      <button class="pbtn" class:on={recording !== null} onclick={() => void recordVideo()}>{recording ? 'Stop recording' : 'Record video'}</button>
      <button class="pbtn" onclick={stopPresenting}>Exit</button>
    </header>
    <div class="steps">
      {#if mode === '2d'}
        <button class="pbtn" onclick={() => addStep('show')}>+ Show selected</button>
        <button class="pbtn" onclick={() => addStep('draw')}>+ Draw selected</button>
        <button class="pbtn" onclick={() => addStep('indicate')}>+ Indicate selected</button>
        <button class="pbtn" onclick={() => addStep('hide')}>+ Hide selected</button>
        <button class="pbtn" onclick={() => addStep('highlight')}>+ Highlight selected</button>
        <button class="pbtn" onclick={() => addStep('camera')}>+ Camera here</button>
        <button class="pbtn" onclick={addFocusStep}>+ Focus selected</button>
      {/if}
      {#if mode === '3d'}
        <button class="pbtn" onclick={() => addOrbitStep(false)}>+ Camera here</button>
        <button class="pbtn" onclick={() => addOrbitStep(true)}>+ Spin 360°</button>
      {/if}
      {#if toFold.length}<button class="pbtn" transition:unfold={{ gap: 6 }} data-tip="The paper folds over and opens again" onclick={addCreaseSteps}>{chosen ? '+ Fold selected' : toFold.length === 1 ? '+ Fold the crease' : `+ Fold ${toFold.length} creases, one by one`}</button>{/if}
      {#if marked}<button class="pbtn" transition:unfold={{ gap: 6 }} onclick={addFoldStep}>+ Fold the paper</button>{/if}
      <button class="pbtn" onclick={() => addStep('wait')}>+ Pause</button>
    </div>
    {#if parameters.length}
      <div class="param-step" aria-label="Animate a slider">
        <select bind:value={animName} onchange={() => { const p = parameters.find((q) => q.name === animName); if (p) { animFrom = p.min; animTo = p.max; } }} aria-label="Slider">
          {#each parameters as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
        </select>
        <input type="number" step="any" bind:value={animFrom} aria-label="From" />
        <span>→</span>
        <input type="number" step="any" bind:value={animTo} aria-label="To" />
        <input type="number" min="0.05" max="60" step="0.5" bind:value={animSeconds} aria-label="Seconds" /><span>s</span>
        <select bind:value={animEasing} aria-label="Easing">
          <option value="smooth">smooth</option><option value="linear">linear</option><option value="in">ease in</option><option value="out">ease out</option>
        </select>
        <button class="pbtn" onclick={addParamStep}>+ Animate slider</button>
      </div>
    {/if}
    <ol>
      {#each timelineSteps as step, index}
        <li>
          <span>{describeStep(step, snapshot.objects)} · {step.duration_ms} ms</span>
          <input type="text" maxlength="200" placeholder="caption" bind:value={step.caption} onchange={syncTimeline} aria-label="Step caption" />
          <button class="pbtn" aria-label="Remove step" onclick={() => removeStep(index)}>✕</button>
          <div class="step-edit">
            <label>seconds <input type="number" min="0.05" max="60" step="0.1" value={step.duration_ms / 1000} onchange={(e) => { step.duration_ms = Math.round(Math.min(60, Math.max(.05, Number(e.currentTarget.value) || 1)) * 1000); syncTimeline(); }} aria-label="Step duration in seconds" /></label>
            {#if step.action === 'param' || step.action === 'fold'}
              <label>from <input type="number" step="any" bind:value={step.from} onchange={syncTimeline} aria-label="Start value" /></label>
              <label>to <input type="number" step="any" bind:value={step.to} onchange={syncTimeline} aria-label="End value" /></label>
              {#if step.action === 'fold'}<button class="mini-toggle" aria-pressed={!!step.back} onclick={() => { step.back = !step.back; syncTimeline(); }}>{step.back ? 'opens again' : 'stays folded'}</button>{/if}
            {/if}
          </div>
        </li>
      {/each}
    </ol>
  </aside>
  {#if presentCaption}
    <p class="caption" transition:glide={{ y: 0, duration: 220 }}>
      <!-- The words write themselves in one after another; a new caption starts over. -->
      {#key presentCaption}{#each presentCaption.split(' ') as word, index}<span class="word" style:--i={Math.min(index, 24)}>{word}</span>{' '}{/each}{/key}
    </p>
  {/if}
{/if}
