<script lang="ts">
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import Always from './Always.svelte';
  import MathText from './lib/MathText.svelte';
  import { creaseAngle, foldsFlat, VERDICTS, type CornerCheck } from './lib/paper';
  import { glide } from './lib/motion';
  import { scrolls } from './lib/scroll';
  import Slider from './Slider.svelte';
  import { fixedPoints, toneOf } from './lib/palette';
  import { groupObjects, parentMap, GROUP_MODES, type GroupMode } from './lib/objectGroups';
  import { isTransform, layerBit, objectDetails as detailsOf, objectLine as lineOf, objectSymbol, objectTitle, sidePlace } from './lib/objects';
  import { movesPoints } from './lib/geometries';
  import { ICONS } from './lib/icons';
  import { isAngle, isNamedCurve, isPointObject, isStraight, type Construction, type DashKind, type GeometryObject, type GraphAreaObject, type ObjectStyle, type PnmEngine, type PointPositions, type SolveReport, type SumRule, type Tool } from './lib/types';

  // --- What App holds ---
  export let engine: PnmEngine | null;
  export let snapshot: Construction;
  export let positions: PointPositions;
  export let model: Parameters<typeof movesPoints>[0];
  export let bendable: boolean;
  export let tool: Tool;
  export let pinnedPoints: ReturnType<typeof fixedPoints>;
  export let open: boolean;
  /** Whether an angle can be more than half a turn: not in spacetime or in a Cayley–Klein plane. */
  export let turnsRound: boolean;
  /** Why the selected text shows a `?` in the place of a value. */
  export let textProblem: string | undefined;
  /** What is said of the corner of creases whose check is selected. */
  export let corner: CornerCheck | undefined;
  export let flattenCorner: (point: number) => void;
  export let repeatCell: (id: number, columns: number, rows: number) => void;
  export let turnCut: (id: number) => void;
  export let selectedId: number | null;
  export let marqueeIds: number[];
  export let status: string;
  export let solveReport: SolveReport | null;
  export let refresh: () => void;
  export let redraw: () => void;
  export let setVisible: (ids: number[], visible: boolean) => void;
  export let deleteById: (id: number) => void;
  export let deleteSelected: () => void;
  export let setLayerState: (layer: number, hidden: boolean, locked: boolean) => void;
  export let openObjectMenu: (ids: number[], x: number, y: number) => void;
  export let placePoint: (id: number, x: number, y: number) => void;
  export let startMorph: (id: number | null) => void;

  let selectedObject: GeometryObject | null = null;
  $: selectedObject = snapshot.objects.find((object) => object.id === selectedId) ?? null;
  // Dependency relations of the selected object, recomputed whenever the construction changes.
  let selectedParents: number[] = [];
  let selectedChildren: number[] = [];
  let selectedDescendantCount = 0;
  $: {
    snapshot;
    if (engine && selectedObject) {
      // The mirrors of a limit set can be its figure as well.
      selectedParents = [...new Set(engine.parents_of(selectedObject.id))];
      selectedChildren = Array.from(engine.children_of(selectedObject.id));
      selectedDescendantCount = engine.descendants_of(selectedObject.id).length;
    } else {
      selectedParents = [];
      selectedChildren = [];
      selectedDescendantCount = 0;
    }
  }

  /** Moves the selected point to the coordinate typed; what is no number is put back. */
  function typeCoordinate(input: HTMLInputElement, axis: 'x' | 'y'): void {
    const at = selectedObject && positions.get(selectedObject.id);
    if (!selectedObject || !at) return;
    const typed = input.value.trim().replace(',', '.'), value = Number(typed);
    if (typed && Number.isFinite(value)) placePoint(selectedObject.id, axis === 'x' ? value : at.x, axis === 'y' ? value : at.y);
    else status = 'A coordinate is a number, such as 1.5';
    // Shows where the point is, whatever was typed; on its way it is followed.
    input.value = at[axis].toFixed(3);
  }

  /** Folds a crease by another angle; what is no such angle is put back. */
  function typeAngle(input: HTMLInputElement): void {
    if (!selectedObject) return;
    const typed = input.value.trim().replace(',', '.').replace(/\s*°$/, ''), angle = Number(typed);
    if (typed && angle > 0 && angle <= 180) { engine!.fold_to(selectedObject.id, angle); refresh(); status = angle < 180 ? `The crease is folded by ${angle}°` : 'The crease is folded until the paper lies on itself'; }
    else status = 'A crease is folded by more than 0° and up to 180°';
    const now = creaseAngle(selectedObject);
    input.value = now === null ? '' : `${now}°`;
  }

  /** Gives a point another formula for one of its coordinates; one that means nothing is put back. */
  function typeFormula(input: HTMLInputElement, axis: 'x' | 'y'): void {
    if (selectedObject?.kind.type !== 'point_at') return;
    const { x, y } = selectedObject.kind.data, typed = input.value.trim();
    input.value = axis === 'x' ? x : y;
    if (!typed || typed === input.value) return;
    try {
      startMorph(selectedObject.id);
      engine!.set_point_at(selectedObject.id, axis === 'x' ? typed : x, axis === 'y' ? typed : y);
      refresh();
    } catch (error) { status = error instanceof Error ? error.message : String(error); }
  }

  const DASH_LABELS: [DashKind, string][] = [['solid', 'Solid'], ['dashed', 'Dashed'], ['dotted', 'Dotted'], ['dash_dot', 'Dash-dot']];
  const SWATCHES = ['#ffffff', '#ff6b6b', '#ffa94d', '#ffe066', '#69db7c', '#4dd4e0', '#74a7ff', '#c792ff', '#ff8ad8'];
  $: styleTargets = marqueeIds.length ? marqueeIds : selectedId !== null ? [selectedId] : [];
  $: currentStyle = (snapshot.objects.find((object) => object.id === styleTargets[0])?.style ?? {}) as ObjectStyle;

  /** Applies a partial style to what of the selection it suits (one undo step per object). Each object keeps the rest of its own. */
  function applyStyle(patch: Partial<ObjectStyle> | null, suits: (object: GeometryObject) => boolean = () => true): void {
    if (!engine) return;
    try {
      const chosen = new Set(styleTargets);
      for (const object of snapshot.objects) if (chosen.has(object.id) && suits(object)) engine.set_style([object.id], patch === null ? 'null' : JSON.stringify({ ...object.style, ...patch }));
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
    }
  }

  interface MarkRow { label: string; field: 'ticks' | 'parallel' | 'arcs'; first: number; count: number; path: (n: number) => string; suits: (object: GeometryObject) => boolean; }
  const isSegment = (object: GeometryObject) => object.kind.type === 'segment';
  /** The marks an object can have, with the little picture of each: only to look at, as `marks` of the engine draws them. */
  function marksFor(object: GeometryObject): MarkRow[] {
    const spread = (n: number, gap: number, one: (x: number) => string) => Array.from({ length: n }, (_, i) => one(12 + (i - (n - 1) / 2) * gap)).join('');
    if (isAngle(object)) return [{ label: 'Equal', field: 'arcs', first: 1, count: 3, suits: isAngle, path: (n) => `M22 13H3L18 1${Array.from({ length: n }, (_, i) => `M${10 + 3.4 * i} 13A${7 + 3.4 * i} ${7 + 3.4 * i} 0 0 0 ${3 + (7 + 3.4 * i) * .78} ${13 - (7 + 3.4 * i) * .625}`).join('')}` }];
    return [
      ...(isSegment(object) ? [{ label: 'Equal', field: 'ticks', first: 0, count: 3, suits: isSegment, path: (n) => `M1 7H23${spread(n, 4, (x) => `M${x} 2V12`)}` } satisfies MarkRow] : []),
      ...(isStraight(object) ? [{ label: 'Parallel', field: 'parallel', first: 0, count: 2, suits: isStraight, path: (n) => `M1 7H23${spread(n, 5, (x) => `M${x - 2} 3L${x + 2} 7L${x - 2} 11`)}` } satisfies MarkRow] : []),
    ];
  }

  // --- Objects list: grouping modes ---
  function savedGroupMode(): GroupMode {
    try {
      const saved = window.localStorage.getItem('pnm-object-group');
      return GROUP_MODES.some((m) => m.id === saved) ? (saved as GroupMode) : 'type';
    } catch { return 'type'; }
  }
  let groupMode: GroupMode = savedGroupMode();
  let collapsedGroups = new Set<string>();
  function setGroupMode(mode: GroupMode): void {
    groupMode = mode;
    try { window.localStorage.setItem('pnm-object-group', mode); } catch { /* Storage may be unavailable. */ }
  }
  function toggleGroup(key: string): void {
    const next = new Set(collapsedGroups);
    if (next.has(key)) next.delete(key); else next.add(key);
    collapsedGroups = next;
  }
  function parentsFor(_snapshot: unknown, mode: GroupMode): Map<number, number[]> {
    return mode === 'dependency' && engine ? parentMap(engine.dependency_pairs()) : new Map<number, number[]>();
  }
  const objectDetails = (object: GeometryObject) => detailsOf(object, movesPoints(model) || bendable ? positions : null);
  const objectLine = (object: GeometryObject) => lineOf(object, movesPoints(model) || bendable ? positions : null);
  $: objectParents = parentsFor(snapshot, groupMode);
  /** Where the selected point is on a side of the paper. It is read again as the points move. */
  $: onSide = selectedObject && positions ? sidePlace(selectedObject.id) : null;
  /** The Objects tab's search box: matches a row's name, description, kind and number. */
  let objectFilter = '';
  $: needle = objectFilter.trim().toLowerCase();
  $: shownObjects = needle ? snapshot.objects.filter((o) => `${objectTitle(o)} ${objectLine(o)} ${o.kind.type.replaceAll('_', ' ')} #${o.id}`.toLowerCase().includes(needle)) : snapshot.objects;
  /** The rows of the list. They wait while the panel is closed: every change would measure each row for a move nobody sees. */
  let objectGroups: ReturnType<typeof groupObjects> = [];
  $: if (open) objectGroups = groupObjects(shownObjects, groupMode, objectParents);
  /** A long group puts its rows on the page a step at a time, as the list is scrolled to its end: ten thousand rows,
   *  each gliding in, held up the opening of a large drawing for seconds. */
  const ROW_STEP = 200;
  let rowLimits: Record<string, number> = {};
  function moreRows(key: string): void { rowLimits = { ...rowLimits, [key]: (rowLimits[key] ?? ROW_STEP) + ROW_STEP }; }
  /** Calls `more` when the element comes near the visible part of the inspector. It is watched afresh after every
   *  step, so a marker still in sight brings the next one. */
  function whenSeen(node: HTMLElement, options: { shown: number; more: () => void }) {
    let more = options.more;
    const observer = new IntersectionObserver((entries) => { if (entries.some((entry) => entry.isIntersecting)) more(); }, { root: node.closest('.inspector'), rootMargin: '300px' });
    observer.observe(node);
    return {
      update(next: { shown: number; more: () => void }) { more = next.more; observer.unobserve(node); observer.observe(node); },
      destroy() { observer.disconnect(); },
    };
  }

  const SUMS: readonly (readonly [SumRule | '', string])[] = [['', 'none'], ['left', 'left'], ['right', 'right'], ['middle', 'middle'], ['lower', 'lower'], ['upper', 'upper'], ['trapezoid', 'trapezoid'], ['point', 'any point ξ']];
  /** Why the region that is selected has no number. */
  $: areaProblem = positions && selectedObject?.kind.type === 'graph_area' ? engine?.graph_area_problem(selectedObject.id) : undefined;
  /** Changes the region that is selected; what cannot be read is put back in its box. */
  function changeArea(change: Partial<GraphAreaObject['kind']['data']>, box?: HTMLInputElement, before = ''): void {
    if (selectedObject?.kind.type !== 'graph_area') return;
    const { refs: _, ...data } = selectedObject.kind.data;
    try {
      engine?.set_graph_area(selectedObject.id, JSON.stringify({ type: 'graph_area', data: { ...data, ...change } }));
      refresh();
    } catch (error) {
      status = error instanceof Error ? error.message : String(error);
      if (box) box.value = before;
    }
  }

  $: hiddenLayers = snapshot.hidden_layers ?? 0;
  $: lockedLayers = snapshot.locked_layers ?? 0;
</script>

<aside use:scrolls class:inspector-open={open} class="inspector glass" aria-hidden={!open}>
  {#if tool !== 'function'}
  <section class="inspector-section" transition:glide={{ y: 6, duration: 200 }}>
    <div class="panel-heading"><strong>Objects</strong><span class="count-pill">{needle ? `${shownObjects.length} / ` : ''}{snapshot.objects.length}</span></div>
    {#if snapshot.objects.length > 8 || objectFilter}
      <input type="search" class="object-search" placeholder="Search objects" bind:value={objectFilter} onkeydown={(e) => { if (e.key === 'Escape') objectFilter = ''; }} aria-label="Search objects" transition:glide={{ y: -4, duration: 160 }} />
    {/if}
    <div class="group-switch" role="tablist" aria-label="Group objects by">
      {#each GROUP_MODES as mode (mode.id)}
        <button role="tab" class:on={groupMode === mode.id} aria-selected={groupMode === mode.id} data-tip={mode.hint} onclick={() => setGroupMode(mode.id)}>{mode.label}</button>
      {/each}
    </div>
    <div class="object-list" use:scrolls>
      {#if snapshot.objects.length === 0}
        <div class="empty-list">Nothing yet — press <kbd>P</kbd> and click the canvas.</div>
      {:else if shownObjects.length === 0}
        <div class="empty-list">Nothing matches.</div>
      {:else}
        {#each objectGroups as group (group.key)}
          {@const limit = rowLimits[group.key] ?? ROW_STEP}
          <div class="object-group">
            {#if group.title}
              <button class="group-head" class:closed={!needle && collapsedGroups.has(group.key)} aria-expanded={!!needle || !collapsedGroups.has(group.key)} onclick={() => toggleGroup(group.key)}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
                <span>{group.title}</span><em>{group.rows.length}</em>
              </button>
              {#if groupMode === 'layer'}
                {@const layer = Number(group.key.slice('layer-'.length))}
                {@const concealed = layerBit(hiddenLayers, layer)}
                {@const locked = layerBit(lockedLayers, layer)}
                <div class="layer-tools">
                  <button class="mini-toggle" aria-pressed={concealed} onclick={() => setLayerState(layer, !concealed, locked)}><svg viewBox="0 0 24 24">{@html concealed ? ICONS.eyeOff : ICONS.eye}</svg>{concealed ? 'Hidden' : 'Shown'}</button>
                  <button class="mini-toggle" aria-pressed={locked} onclick={() => setLayerState(layer, concealed, !locked)}><svg viewBox="0 0 24 24">{@html locked ? ICONS.lock : ICONS.unlock}</svg>{locked ? 'Locked' : 'Unlocked'}</button>
                </div>
              {/if}
            {/if}
            <div class="group-body" class:closed={!needle && collapsedGroups.has(group.key)}>
              <div class="group-inner">
                {#each group.rows.slice(0, limit) as row (row.object.id)}
                  <div class="object-row" class:selected={selectedId === row.object.id} class:dim={row.object.hidden} role="button" tabindex="0" style:padding-left="{9 + row.depth * 14}px" animate:flip={{ duration: 220 }} in:glide={{ y: 4, duration: 180 }} out:glide={{ y: 0, duration: 140 }}
                    onclick={() => { selectedId = row.object.id; redraw(); }} oncontextmenu={(e) => { e.preventDefault(); selectedId = row.object.id; marqueeIds = []; redraw(); openObjectMenu([row.object.id], e.clientX, e.clientY); }} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); selectedId = row.object.id; redraw(); } }}>
                    <span class="object-dot" style:color={row.object.style?.color ?? toneOf(row.object, pinnedPoints, !!snapshot.geometry?.finite)}>{objectSymbol(row.object)}</span>
                    <span class="object-text"><span class="object-label">{objectTitle(row.object)}</span><small>{objectLine(row.object)}</small></span>
                    <button class="row-action" aria-label={row.object.hidden ? 'Show object' : 'Hide object'} aria-pressed={!row.object.hidden} data-tip={row.object.hidden ? 'Show' : 'Hide'} onclick={(e) => { e.stopPropagation(); setVisible([row.object.id], !!row.object.hidden); }}><svg viewBox="0 0 24 24">{@html row.object.hidden ? ICONS.eyeOff : ICONS.eye}</svg></button>
                    <button class="row-action danger" aria-label="Delete object" data-tip="Delete" onclick={(e) => { e.stopPropagation(); deleteById(row.object.id); }}><svg viewBox="0 0 24 24">{@html ICONS.trash}</svg></button>
                  </div>
                {/each}
                {#if group.rows.length > limit}
                  <div class="more-rows" out:glide={{ y: 0, duration: 140 }} use:whenSeen={{ shown: limit, more: () => moreRows(group.key) }}>{group.rows.length - limit} more…</div>
                {/if}
              </div>
            </div>
          </div>
        {/each}
      {/if}
    </div>
  </section>
  {/if}

  {#if snapshot.constraints?.length || solveReport}
    <section class="inspector-section" transition:glide={{ y: 6, duration: 200 }}>
      <div class="panel-heading"><strong>Constraints</strong><span class="count-pill">{snapshot.constraints?.length ?? 0}</span></div>
      {#if solveReport}
        <p class="solve-note {solveReport.status}">{solveReport.message}</p>
      {/if}
      <div class="object-list" use:scrolls>
        {#each snapshot.constraints ?? [] as constraint, index}
          <div class="object-row constraint-row">
            <span class="object-label">{constraint.type.replace('_', ' ')} · {Object.values(constraint.data).map((v) => (Number.isInteger(v) ? `P${v}` : v.toFixed(2))).join(' ')}</span>
            <button class="mini-toggle" aria-label="Remove constraint" onclick={() => { try { engine?.remove_constraint(index); solveReport = null; refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>×</button>
          </div>
        {/each}
      </div>
      {#if snapshot.constraints?.length}
        <button class="mini-toggle wide" onclick={() => { try { solveReport = JSON.parse(engine!.solve_constraints()); status = solveReport!.message; refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>Solve again</button>
      {/if}
    </section>
  {/if}

  <Always {engine} {snapshot} bind:selectedId bind:marqueeIds {redraw} />

  <section class="inspector-section properties-section">
    <div class="panel-heading"><strong>Properties</strong></div>
    {#if selectedObject}
      <div class="property-card" transition:glide={{ y: 6, duration: 180 }}>
        <div class="property-type">{objectTitle(selectedObject)}</div>
        <div class="property-row"><span>Object ID</span><strong>#{selectedObject.id}</strong></div>
        <div class="property-row"><span>Layer</span><select class="name-input" aria-label="Drawing layer" value={String(selectedObject.layer ?? 0)} onchange={(event) => { try { engine?.set_layer(selectedObject!.id, Number(event.currentTarget.value)); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>{#each [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] as n}<option value={String(n)}>{n}</option>{/each}</select></div>
        <div class="property-row"><span>Name</span><input class="name-input" type="text" maxlength="64" placeholder="P{selectedObject.id}" value={selectedObject.label ?? ''} aria-label="Object name" onchange={(event) => { try { engine?.set_label(selectedObject!.id, event.currentTarget.value); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }} /></div>
        {#if isPointObject(selectedObject)}
          <div class="property-row"><span>Name on canvas</span><span class="name-tools">
            {#if currentStyle.name_offset}<button class="mini-toggle" transition:glide={{ y: 0, duration: 160 }} onclick={() => applyStyle({ name_offset: undefined })}>Put back</button>{/if}
            <button class="mini-toggle" aria-label="Name on canvas" aria-pressed={!currentStyle.name_hidden} onclick={() => applyStyle({ name_hidden: !currentStyle.name_hidden })}>{currentStyle.name_hidden ? 'hidden' : 'shown'}</button>
          </span></div>
        {:else if isNamedCurve(selectedObject)}
          <div class="property-row"><span>Name on canvas</span><span class="name-tools">
            {#if currentStyle.name_offset}<button class="mini-toggle" transition:glide={{ y: 0, duration: 160 }} onclick={() => applyStyle({ name_offset: undefined })}>Put back</button>{/if}
            <button class="mini-toggle" aria-label="Name on canvas" aria-pressed={!!currentStyle.name_shown} onclick={() => { engine?.show_names(new Uint32Array([selectedObject!.id]), !currentStyle.name_shown); refresh(); }}>{currentStyle.name_shown ? 'shown' : 'hidden'}</button>
          </span></div>
        {/if}
        {#if selectedObject.kind.type === 'text'}
          <textarea class="name-input text-content" rows="3" maxlength="2000" aria-label="Words of the text" value={selectedObject.kind.data.content} onchange={(event) => { try { engine?.set_text(selectedObject!.id, event.currentTarget.value); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}></textarea>
          <p class="text-note">{#if textProblem}<span class="text-problem" role="status">{textProblem}</span>{:else}Values go in braces: <code>{'{BC}'}</code> <code>{'{angle(BAC)}'}</code> <code>{'{area(ABC)}'}</code> <code>{'{BC^2:2}'}</code><br>Formulas go between dollar signs: <code>{'$a^2 = \\val{BC^2:2}$'}</code>{/if}</p>
        {/if}
        {#if selectedObject.kind.type === 'angle' && turnsRound}
          {@const inner = !!selectedObject.kind.data.inner}
          <div class="property-row"><span>Measured</span><button class="mini-toggle" aria-label="Inner angle" aria-pressed={inner} data-tip={inner ? 'The smaller angle, up to 180°' : 'Anticlockwise from the first side, up to 360°'} onclick={() => { try { engine?.set_angle_inner(selectedObject!.id, !inner); refresh(); } catch (error) { status = error instanceof Error ? error.message : String(error); } }}>{inner ? 'inside' : 'anticlockwise'}</button></div>
        {/if}
        {#if selectedObject.kind.type === 'graph_area'}
          {@const { area, sum, from, to } = selectedObject.kind.data}
          <div class="property-row"><span>Number</span><button class="mini-toggle" aria-label="Number of the region" data-tip={area ? 'Every part counts as positive' : 'What lies below counts as negative'} onclick={() => changeArea({ area: !area || undefined })}>{area ? 'area' : 'integral'}</button></div>
          {#each [['From', 'from', from], ['To', 'to', to]] as const as [title, key, written] (key)}
            <div class="property-row"><span>{title}</span><input class="name-input" type="text" maxlength="512" spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="{title}: a number, a slider or x(A)" value={written} onchange={(event) => changeArea({ [key]: event.currentTarget.value }, event.currentTarget, written)} /></div>
          {/each}
          <div class="property-row"><span>Sum</span><select class="name-input" aria-label="Sum of strips" value={sum?.rule ?? ''} onchange={(event) => changeArea({ sum: event.currentTarget.value ? { rule: event.currentTarget.value as SumRule, parts: sum?.parts ?? '6', ...(event.currentTarget.value === 'point' ? { at: '0.3' } : {}) } : undefined })}>{#each SUMS as [rule, title] (rule)}<option value={rule}>{title}</option>{/each}</select></div>
          {#if sum}
            <div class="property-row" transition:glide={{ y: -4, duration: 180 }}><span>Strips</span><input class="name-input" type="text" maxlength="512" spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="Number of strips: a number or a slider" value={sum.parts} onchange={(event) => changeArea({ sum: { ...sum, parts: event.currentTarget.value } }, event.currentTarget, sum.parts)} /></div>
          {/if}
          {#if sum?.at !== undefined}
            <div transition:glide={{ y: -4, duration: 180 }}>
              <div class="property-row"><span>ξ in its strip</span><input class="name-input" type="text" maxlength="512" spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="Where ξ is in its strip, from 0 to 1" value={sum.at} onchange={(event) => changeArea({ sum: { ...sum, at: event.currentTarget.value } }, event.currentTarget, sum.at)} /></div>
              <div class="property-row"><span class="text-note">From 0, the left end, to 1, the right one: a number, a slider, or a formula with <code>i</code>, the number of the strip.</span><button class="mini-toggle" aria-label="Choose every ξ at random" data-tip="Another place on every strip" onclick={() => changeArea({ sum: { ...sum, at: `abs(fractionalPart(1000sin(i + ${Math.floor(Math.random() * 1000)})))` } })}>random</button></div>
            </div>
          {/if}
          <div class="property-row"><span>Number on canvas</span><button class="mini-toggle" aria-label="Number on canvas" aria-pressed={!currentStyle.size_hidden} onclick={() => applyStyle({ size_hidden: !currentStyle.size_hidden || undefined })}>{currentStyle.size_hidden ? 'hidden' : 'shown'}</button></div>
          {#if areaProblem}<p class="text-note" transition:glide={{ y: -4, duration: 180 }}><span class="text-problem" role="status">{areaProblem}</span></p>{/if}
        {/if}
        {#if isAngle(selectedObject)}
          <div class="property-row"><span>Size on canvas</span><button class="mini-toggle" aria-label="Size on canvas" aria-pressed={!currentStyle.size_hidden} onclick={() => applyStyle({ size_hidden: !currentStyle.size_hidden || undefined }, isAngle)}>{currentStyle.size_hidden ? 'hidden' : 'shown'}</button></div>
          <div class="property-row"><span>At 90°</span><button class="mini-toggle" aria-label="Square at 90°" aria-pressed={!!currentStyle.square} onclick={() => applyStyle({ square: !currentStyle.square || undefined }, isAngle)}>{currentStyle.square ? 'square' : 'arc'}</button></div>
        {/if}
        {#if selectedObject.folds?.length}
          {@const angle = creaseAngle(selectedObject)}
          <div class="property-row" transition:slide={{ duration: 220 }}><span>Folded by</span><input class="name-input" type="text" inputmode="decimal" autocomplete="off" aria-label="How far the crease is folded, in degrees" data-tip="180° when all is folded; less, and the crease stops there" value={angle === null ? '' : `${angle}°`} placeholder="several" onchange={(event) => typeAngle(event.currentTarget)} /></div>
        {/if}
        <div class="property-row"><span>Visible</span><button class="mini-toggle" aria-pressed={!selectedObject.hidden} onclick={() => setVisible([selectedObject!.id], !!selectedObject!.hidden)}>{selectedObject.hidden ? 'hidden' : 'shown'}</button></div>
        {#if onSide}<div class="property-row" transition:slide={{ duration: 220 }}><span>Part of {onSide.side}</span><strong>{onSide.part}</strong></div>{/if}
        {#if selectedObject.kind.type === 'point'}
          {@const shownPosition = movesPoints(model) || bendable ? positions.get(selectedObject.id) : selectedObject.kind.data.position}
          {@const still = pinnedPoints.has(selectedObject.id) || layerBit(lockedLayers, selectedObject.layer)}
          {#each ['x', 'y'] as const as axis (axis)}
            <div class="property-row"><span>{axis} coordinate</span>{#if shownPosition && !still}<input class="name-input" type="text" inputmode="decimal" aria-label="{axis} coordinate" value={shownPosition[axis].toFixed(3)} onchange={(event) => typeCoordinate(event.currentTarget, axis)} />{:else}<strong>{shownPosition ? shownPosition[axis].toFixed(3) : '—'}</strong>{/if}</div>
          {/each}
        {:else if selectedObject.kind.type === 'point_at'}
          {@const formulas = selectedObject.kind.data}
          {@const now = positions.get(selectedObject.id)}
          {#each ['x', 'y'] as const as axis (axis)}
            <div class="property-row"><span>{axis} = {now ? now[axis].toFixed(3) : '?'}</span><input class="name-input" type="text" maxlength="512" autocomplete="off" spellcheck="false" autocapitalize="off" aria-label="{axis} coordinate" value={formulas[axis]} onchange={(event) => typeFormula(event.currentTarget, axis)} /></div>
          {/each}
        {:else if isPointObject(selectedObject)}
          {@const derivedPosition = positions.get(selectedObject.id)}
          {#if derivedPosition && !onSide}
            <div class="property-row"><span>x coordinate</span><strong>{derivedPosition.x.toFixed(3)}</strong></div>
            <div class="property-row"><span>y coordinate</span><strong>{derivedPosition.y.toFixed(3)}</strong></div>
          {:else if !onSide}
            <div class="property-row"><span>Position</span><strong>undefined</strong></div>
          {/if}
          {#if !onSide || selectedObject.kind.type !== 'point_on'}<div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>{/if}
        {:else}
          <div class="property-row detail-row"><span>{objectDetails(selectedObject)}</span></div>
        {/if}
        {#if corner}
          {@const point = selectedObject.kind.type === 'measure' ? selectedObject.kind.data.targets[0] : 0}
          <div class="corner-card" class:wrong={!foldsFlat(corner.verdict) && corner.verdict !== 'border'} transition:slide={{ duration: 220 }}>
            <strong>{VERDICTS[corner.verdict]}</strong>
            {#if corner.rays.length > 1 && corner.verdict !== 'border'}
              <dl>
                <dt><MathText text="$\alpha_1 + \alpha_3 + \dots$" /></dt><dd>{corner.sums[0].toFixed(1)}°</dd>
                <dt><MathText text="$\alpha_2 + \alpha_4 + \dots$" /></dt><dd>{corner.sums[1].toFixed(1)}°</dd>
                <dt><MathText text="$M - V$" /></dt><dd>{corner.mountains} − {corner.valleys} = {String(corner.mountains - corner.valleys).replace('-', '−')}</dd>
              </dl>
            {/if}
            {#if !foldsFlat(corner.verdict) && corner.verdict !== 'border' && corner.verdict !== 'nothing'}<button class="mini-toggle wide" onclick={() => flattenCorner(point)}>Make it fold flat</button>{/if}
          </div>
        {/if}
        {#if selectedObject.kind.type === 'repeat'}
          {@const { id, kind: { data: { columns, rows } } } = selectedObject}
          <div class="corner-card" transition:slide={{ duration: 220 }}>
            <strong>Repeats the creases inside its cell</strong>
            <label class="slider-row"><span>Columns · {columns || 'fill'}</span><Slider min={0} max={16} value={columns} label="How many columns of the cell there are, 0 to fill the paper" said={columns ? String(columns) : 'fill the paper'} begin={() => engine?.begin_action()} put={(to) => repeatCell(id, to, rows)} /></label>
            <label class="slider-row"><span>Rows · {rows || 'fill'}</span><Slider min={0} max={16} value={rows} label="How many rows of the cell there are, 0 to fill the paper" said={rows ? String(rows) : 'fill the paper'} begin={() => engine?.begin_action()} put={(to) => repeatCell(id, columns, to)} /></label>
          </div>
        {:else if selectedObject.kind.type === 'cut'}
          {@const { id } = selectedObject}
          <div class="corner-card" transition:slide={{ duration: 220 }}>
            <strong>One side of this line is cut off</strong>
            <button class="mini-toggle wide" onclick={() => turnCut(id)}>Keep the other part</button>
          </div>
        {/if}
        <div class="style-box">
          <div class="style-title">Style{#if styleTargets.length > 1} · {styleTargets.length} objects{/if}</div>
          <div class="dash-row" role="group" aria-label="Line style">
            {#each DASH_LABELS as [kind, label]}
              <button class="dash-chip" class:on={(currentStyle.dash ?? 'solid') === kind} aria-label={label} data-tip={label} onclick={() => applyStyle({ dash: kind })}>
                <svg viewBox="0 0 36 8"><line x1="2" y1="4" x2="34" y2="4" stroke-dasharray={kind === 'solid' ? '' : kind === 'dashed' ? '6 4' : kind === 'dotted' ? '0.1 4.5' : '6 3 0.1 3'} /></svg>
              </button>
            {/each}
          </div>
          {#each marksFor(selectedObject) as { label, field, count, first, path, suits } (field)}
            <div class="mark-row" role="group" aria-label={label}><span>{label}</span>
              {#each Array.from({ length: count - first + 1 }, (_, i) => first + i) as n (n)}
                <button class="dash-chip" class:on={Math.max(first, currentStyle[field] ?? 0) === n} aria-label="{label}: {n || 'none'}" onclick={() => applyStyle({ [field]: n > first ? n : undefined }, suits)}>
                  <svg viewBox="0 0 24 14"><path d={path(n)} /></svg>
                </button>
              {/each}
            </div>
          {/each}
          <label class="slider-row"><span>Thickness</span><Slider min={0.5} max={8} step={0.1} value={currentStyle.width ?? 1.7} put={(to) => applyStyle({ width: to })} /></label>
          <label class="slider-row"><span>Opacity</span><Slider min={0.1} max={1} step={0.05} value={currentStyle.opacity ?? 1} put={(to) => applyStyle({ opacity: to })} /></label>
          {#if isTransform(selectedObject)}
            <button class="mini-toggle" onclick={() => startMorph(selectedObject!.id)}>Replay the transformation</button>
          {/if}
          {#if selectedObject.kind.type === 'measure' || selectedObject.kind.type === 'graph_area'}
            <label class="slider-row"><span>Text size</span><Slider min={8} max={40} step={1} value={currentStyle.text_size ?? 12} put={(to) => applyStyle({ text_size: to })} /></label>
          {/if}
          {#if isPointObject(selectedObject)}
            <label class="slider-row"><span>Point size</span><Slider min={2} max={12} step={0.5} value={currentStyle.point_size ?? 4.4} put={(to) => applyStyle({ point_size: to })} /></label>
          {/if}
          <div class="swatch-row" role="group" aria-label="Colour">
            {#each SWATCHES as swatch}
              <button class="swatch" class:on={currentStyle.color === swatch} style="--c: {swatch}" aria-label="Colour {swatch}" onclick={() => applyStyle({ color: swatch })}></button>
            {/each}
            <input class="swatch-custom" type="color" value={currentStyle.color ?? '#ffffff'} aria-label="Custom colour" oninput={(event) => applyStyle({ color: event.currentTarget.value })} />
          </div>
          <button class="mini-toggle wide" onclick={() => applyStyle(null)}>Reset style</button>
        </div>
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
      <div class="inspector-empty"><strong>Nothing selected</strong><span>Pick an object on the canvas or in the list.</span></div>
    {/if}
  </section>
</aside>
