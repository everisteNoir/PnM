<script lang="ts" module>
  import type { MapId } from './lib/kin';

  /** The pictures the engine has drawn (see `examples/map_pictures.rs`): strokes of the `g`round, the `c`ircle and the `t`riangle, with as
   * many points in every frame, or places alone: all there are (`d`) and those that count (`e`). What is `still` is told once. */
  interface Picture { still: string; rest: number[][]; kinds: string; frames: number[][][]; box?: [number, number] }
  let pictures = $state.raw<Partial<Record<MapId, Picture>> | null>(null);
  export const loadPictures = async (): Promise<void> => {
    pictures ??= (await import('./lib/mapPictures.json')).default as unknown as Partial<Record<MapId, Picture>>;
  };

  /** The places of the map, in half columns and rows, with the room `above` each row (`.` leaves a place empty, `-` half of one): wide, on a tablet and on a phone. The nine planes stand as in their table, in the middle. */
  type Spots = { columns: number; rows: string[]; above: number[] };
  const WIDE: Spots = { columns: 11.5, above: [44, 8, 40, 32], rows: [
    '1 torus mobius klein_bottle double_torus closed sphere_line hyperbolic_line nil sol - lp hexagonal',
    '1 strings polyhedral refraction hyperbolic euclidean spherical holes wormhole wheel - hilbert rotating',
    '1 car heisenberg . co_minkowski galilean co_euclidean - affine projective moulton inversive laguerre',
    '3 universe horizon de_sitter minkowski anti_de_sitter - finite tropical padic - origami',
  ] };
  const MIDDLE: Spots = { columns: 8, above: [44, 8, 8, 40, 32, 32], rows: [
    '1 torus mobius klein_bottle double_torus closed sphere_line lp hexagonal',
    '1 hyperbolic_line nil sol strings polyhedral refraction hilbert rotating',
    '1 holes wormhole hyperbolic euclidean spherical wheel',
    '1 car heisenberg co_minkowski galilean co_euclidean finite tropical padic',
    '1 universe horizon de_sitter minkowski anti_de_sitter . origami',
    '4 affine projective moulton inversive laguerre',
  ] };
  const NARROW: Spots = { columns: 4, above: [44, 8, 8, 8, 8, 14, 34, 32, 8, 32, 32, 8, 32], rows: [
    '2 hyperbolic euclidean spherical',
    '1 torus mobius klein_bottle double_torus',
    '1 closed strings polyhedral refraction',
    '2 holes wormhole wheel',
    '1 sphere_line hyperbolic_line nil sol',
    '1 lp hexagonal hilbert rotating',
    '2 co_minkowski galilean co_euclidean',
    '2 de_sitter minkowski anti_de_sitter',
    '3 universe horizon',
    '1 car heisenberg . origami',
    '2 affine projective moulton',
    '3 inversive laguerre',
    '2 finite tropical padic',
  ] };
  const placesOf = ({ rows }: Spots): Map<MapId, { column: number; row: number }> => new Map(rows.flatMap((row, r) => {
    const [start, ...ids] = row.split(' ');
    let column = Number(start);
    return ids.flatMap((id) => {
      const at = column;
      column += id === '-' ? 1 : 2;
      return id.length > 1 ? [[id as MapId, { column: at, row: r + 1 }] as const] : [];
    });
  }));
  const LAYOUTS = [WIDE, MIDDLE, NARROW].map((spots) => ({ ...spots, places: placesOf(spots) }));
</script>

<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { FOLDERS } from './lib/geometries';
  import { cellNamed, FRAMES, kinOf, NINE, PLANNED, type Frame, type NineId } from './lib/kin';
  import MathText from './lib/MathText.svelte';
  import { scrolls } from './lib/scroll';

  let { current, choose }: {
    /** The geometry the document is in. */
    current: MapId | null;
    choose: (id: MapId) => void;
  } = $props();

  interface Tile { id: MapId; name: string; says: string; icon: string; k: number; planned: boolean; later: boolean }
  const TILES: Tile[] = [
    ...NINE.map((id: NineId) => { const cell = cellNamed(id); return { id, name: cell.name.split(' · ')[0], says: cell.says[0].toUpperCase() + cell.says.slice(1), icon: '', k: cell.k1, planned: false, later: false }; }),
    ...FOLDERS.flatMap((folder) => folder.parts.flatMap((part) => part.rows)).filter((row) => row.id !== 'saddle').map((row) => ({ ...row, k: 0, planned: false, later: false })),
  ];
  TILES.push(...PLANNED.filter((p) => !TILES.some((t) => t.id === p.id)).map((p) => ({ id: p.id as MapId, name: p.name, says: p.says, icon: p.icon, k: 0, planned: true, later: !!p.later })));
  const tileOf = new Map(TILES.map((t) => [t.id, t]));

  let map = $state<HTMLDivElement>(), board = $state<HTMLDivElement>();
  let layout = $state.raw(LAYOUTS[0]);
  /** What is pointed at: a geometry or the name of a frame. */
  let over = $state<MapId | null>(null), frameOver = $state.raw<Frame | null>(null);
  const kin = $derived(over ? kinOf(over) : new Map<MapId, string>());
  const lit = $derived(new Set<MapId>(frameOver ? frameOver.of : over ? [over, ...kin.keys()] : []));
  const words = $derived.by(() => {
    if (frameOver) return { name: frameOver.name, says: frameOver.says[0].toUpperCase() + frameOver.says.slice(1), kin: '', planned: '' };
    const tile = tileOf.get(over ?? current ?? 'euclidean')!;
    const said = over ? [...new Set(kin.values())] : [];
    return { name: tile.name, says: tile.says, kin: said.length > 2 ? `Related to ${kin.size} others` : said.join('. '), planned: tile.planned ? (tile.later ? 'An idea for later' : 'In the making') : '' };
  });
  /** In which order they come: from Euclid outwards. */
  const away = (id: MapId): number => {
    const at = layout.places.get(id)!, from = layout.places.get('euclidean')!;
    return Math.hypot((at.column - from.column) / 2, at.row - from.row);
  };
  const spots = $derived(TILES.filter((t) => layout.places.has(t.id)).sort((a, b) => { const [p, q] = [layout.places.get(a.id)!, layout.places.get(b.id)!]; return p.row - q.row || p.column - q.column; }));

  // ---- The frames and the lights between relatives, laid round the tiles where they are. ----
  interface Box { left: number; top: number; right: number; bottom: number }
  let boxes = $state.raw(new Map<MapId, Box>());
  let size = $state({ width: 0, height: 0 });
  /** The light goes from the geometry in use to the one that is chosen, while the map closes. */
  let taken = $state<MapId | null>(null);
  const light = $derived.by(() => { const id = taken ?? current; return (id && boxes.get(id)) || null; });
  let frames = $state.raw<{ frame: Frame; path: string; near: number; x: number; y: number; says: boolean; delay: number }[]>([]);
  let links = $state.raw<{ id: MapId; path: string }[]>([]);
  const PAD = 6, ROUND = 14, LEGEND = 13;

  const names = new Map<string, HTMLElement>();
  const named = (node: HTMLElement, id: string) => { names.set(id, node); return { destroy: () => names.delete(id) }; };

  /** A rounded rectangle that begins and ends at the two ends of the gap its name stands in, and how far along it is nearest to a place. */
  function outline(b: Box, from: number, to: number, x: number, y: number): { path: string; near: number } {
    const r = Math.min(ROUND, (b.bottom - b.top) / 2), arc = `a${r} ${r} 0 0 1 `;
    const path = `M${to} ${b.top}H${b.right - r}${arc}${r} ${r}V${b.bottom - r}${arc}${-r} ${r}H${b.left + r}${arc}${-r} ${-r}V${b.top + r}${arc}${r} ${-r}H${from}`;
    const quarter = (Math.PI * r) / 2, width = b.right - b.left - 2 * r, height = b.bottom - b.top - 2 * r, first = b.right - r - to;
    const whole = first + 2 * height + width + 4 * quarter + Math.max(0, from - b.left - r);
    const along = y > (b.top + b.bottom) / 2 && Math.abs(y - b.bottom) < Math.abs(y - b.top)
      ? first + quarter + height + quarter + Math.max(0, Math.min(width, b.right - r - x))
      : Math.max(0, Math.min(first, x - to));
    return { path, near: along / whole };
  }

  function measure(): void {
    if (!board || !map) return;
    const origin = board.getBoundingClientRect();
    size = { width: origin.width, height: origin.height };
    boxes = new Map([...board.querySelectorAll<HTMLElement>('.map-tile')].map((node) => {
      const left = node.offsetLeft, top = node.offsetTop;
      return [node.dataset.geometry as MapId, { left, top, right: left + node.offsetWidth, bottom: top + node.offsetHeight }];
    }));
    const around = (ids: MapId[], pad: number, head: number): Box | null => {
      const all = ids.flatMap((id) => boxes.get(id) ?? []);
      return all.length ? { left: Math.min(...all.map((b) => b.left)) - pad, top: Math.min(...all.map((b) => b.top)) - head, right: Math.max(...all.map((b) => b.right)) + pad, bottom: Math.max(...all.map((b) => b.bottom)) + pad } : null;
    };
    const euclid = boxes.get('euclidean')!, x = (euclid.left + euclid.right) / 2, y = (euclid.top + euclid.bottom) / 2;
    frames = FRAMES.flatMap((frame, i) => {
      const outer = frame.id === 'finsler', b = around(frame.of, outer ? 2 * PAD + 1 : PAD, outer ? LEGEND + 19 : LEGEND);
      if (!b) return [];
      const says = frame.bare || ['riemann', 'finsler', 'lorentz', 'unmeasured'].includes(frame.id) && b.right - b.left > 300, name = names.get(frame.id);
      const wide = ((says ? name : name?.firstElementChild as HTMLElement | null)?.offsetWidth ?? 60) + 14;
      // A frame round one geometry may be narrower than its name.
      const more = Math.max(0, wide + 2 * ROUND + 8 - (b.right - b.left)) / 2;
      b.left -= more;
      b.right += more;
      const from = b.left + ROUND + 4, to = from + wide;
      return [{ frame, ...outline(b, from, to, x, y), x: from + 7, y: b.top, says, delay: [90, 260, 320, 380, 460, 500, 540, 580][i] }];
    });
    link();
  }

  /** The way of a light from one tile to another: beside the tiles and over them, never through a name. */
  function way(a: Box, b: Box): string {
    const art = 56, mid = (box: Box) => ({ x: (box.left + box.right) / 2, y: box.top + art / 2 });
    const [from, to] = [mid(a), mid(b)], right = to.x > from.x - 1, sign = right ? 1 : -1, half = art / 2;
    const gap = a.right - a.left;
    if (Math.abs(from.y - to.y) < 2 && Math.abs(to.x - from.x) < 1.2 * gap) return `M${from.x + sign * half} ${from.y}H${to.x - sign * half}`;
    const side = right ? a.right : a.left, over = b.top - 5, r = 6;
    const up = over < from.y ? -1 : 1, turn = to.x > side ? 1 : -1;
    if (Math.abs(to.x - side) < 2 * r) return `M${from.x + sign * half} ${from.y}H${side}V${over}H${to.x}V${b.top}`;
    return `M${from.x + sign * half} ${from.y}H${side - sign * r}q${sign * r} 0 ${sign * r} ${up * r}V${over - up * r}q0 ${up * r} ${turn * r} ${up * r}H${to.x - turn * r}q${turn * r} 0 ${turn * r} ${r}V${b.top + 2}`;
  }
  /** With more than a few relatives, or on a phone, where names stand in every way, it is enough that they light up. */
  function link(): void {
    const from = over && boxes.get(over);
    links = !from || kin.size > 5 || layout === LAYOUTS[2] ? [] : [...kin.keys()].flatMap((id) => { const to = boxes.get(id); return to ? [{ id, path: way(from, to) }] : []; });
  }
  $effect(() => { void kin; link(); });

  // ---- The pictures: the one that is pointed at moves. ----
  const line = (points: readonly number[]): string => { let d = `M${points[0]} ${-points[1]}`; for (let i = 2; i < points.length; i += 2) d += `L${points[i].toFixed(1)} ${(-points[i + 1]).toFixed(1)}`; return d; };
  const dots = (points: readonly number[], r: number): string => { let d = ''; for (let i = 0; i < points.length; i += 2) d += `M${points[i] - r} ${-points[i + 1]}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`; return d; };
  const draw = (kind: string, points: readonly number[]): string => (kind === 'd' ? dots(points, 4) : kind === 'e' ? dots(points, 9) : line(points));
  let turning = 0;
  const phases = new Map<MapId, number>();
  /** The figure of a tile goes round while the tile is pointed at, and on from where it stopped the next time. */
  function turn(id: MapId | null): void {
    cancelAnimationFrame(turning);
    const picture = id && pictures?.[id], node = id && board?.querySelector(`[data-geometry="${id}"]`);
    if (!picture || !node || picture.frames.length < 2) return;
    const strokes = [...node.querySelectorAll('path.moves')], steps = picture.kinds.includes('e'), count = picture.frames.length - (steps ? 0 : 1);
    let last = performance.now();
    const step = (now: number) => {
      const at = ((phases.get(id) ?? 0) + Math.max(0, Math.min(60, now - last)) / (steps ? 420 : 520)) % count, i = Math.floor(at), part = at - i;
      last = now;
      phases.set(id, at);
      const a = picture.frames[i], b = steps ? a : picture.frames[i + 1];
      strokes.forEach((stroke, s) => stroke.setAttribute('d', draw(picture.kinds[s], a[s].map((v, n) => v + (b[s][n] - v) * part))));
      turning = requestAnimationFrame(step);
    };
    turning = requestAnimationFrame(step);
  }
  $effect(() => turn(over));

  // ---- Pointing and choosing. On touch the first tap shows the relatives, the second opens. ----
  let touch = false;
  function press(id: MapId): void {
    const tile = tileOf.get(id)!;
    if (touch && over !== id || tile.planned) { frameOver = null; over = id; return; }
    taken = id;
    choose(id);
  }
  function keys(event: KeyboardEvent): void {
    const ways: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    const way = ways[event.key], id = (document.activeElement as HTMLElement | null)?.dataset.geometry as MapId | undefined, from = id && layout.places.get(id);
    if (!way || !from) return;
    event.preventDefault();
    // The nearest one that way, one in the same row or column before the others.
    let best: MapId | null = null, least = Infinity;
    for (const [other, at] of layout.places) {
      const along = way[0] ? way[0] * (at.column - from.column) / 2 : way[1] * (at.row - from.row), beside = way[0] ? Math.abs(at.row - from.row) : Math.abs(at.column - from.column) / 2;
      if (along > 0 && !(way[0] && beside) && along + 3 * beside < least) { best = other; least = along + 3 * beside; }
    }
    if (best) board?.querySelector<HTMLElement>(`[data-geometry="${best}"]`)?.focus();
  }

  function drawn(_: Element, { delay = 0, duration = 620, near = 0 }: { delay?: number; duration?: number; near?: number }) {
    // From the place nearest to Euclid both ways round, to the two sides of the name.
    return { delay, duration, easing: cubicOut, css: (t: number, u: number) => (t < 1 ? `stroke-dasharray:0 ${u * near} ${t} 2` : '') };
  }

  let ready = $state(false);
  onMount(() => {
    const fit = new ResizeObserver(() => {
      const width = map!.clientWidth, next = width >= 860 ? LAYOUTS[0] : width >= 560 ? LAYOUTS[1] : LAYOUTS[2];
      if (next !== layout) { layout = next; void tick().then(measure); } else measure();
    });
    fit.observe(map!);
    fit.observe(board!);
    void loadPictures();
    void tick().then(() => { measure(); ready = true; void document.fonts?.ready.then(measure); });
    return () => fit.disconnect();
  });
  onDestroy(() => cancelAnimationFrame(turning));
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="geo-map" bind:this={map}>
  <p class="map-words" aria-live="polite">{#key `${words.name}${words.kin}`}<span><b><MathText text={words.name} /></b><MathText text={words.says} />{#if words.kin}<em><MathText text={words.kin} /></em>{/if}{#if words.planned}<em class="when">{words.planned}</em>{/if}</span>{/key}<small>Faint ones are still to come</small></p>
  <div class="map-scroll" use:scrolls>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="map-board" class:pointed={lit.size > 0} bind:this={board} role="group" aria-label="Map of the geometries" style:--columns={2 * layout.columns} style:grid-template-rows={layout.above.map((room) => `${room}px auto`).join(' ')} onkeydown={keys}
      onpointerdown={(event) => (touch = event.pointerType === 'touch')} onpointerleave={(event) => { if (event.pointerType === 'mouse') { over = null; frameOver = null; } }}>
      {#if light}<span class="map-light" style:translate="{light.left}px {light.top}px" style:width="{light.right - light.left}px" style:height="{light.bottom - light.top}px"></span>{/if}
      <svg class="map-lines" aria-hidden="true" width={size.width} height={size.height}>
        {#if ready}
          {#each frames.filter((f) => !f.frame.bare) as { frame, path, near, delay } (frame.id + layout.columns)}<path class="map-frame" class:lit={frameOver === frame || (!!over && frame.of.includes(over))} d={path} pathLength="1" in:drawn={{ delay, near }} />{/each}
        {/if}
        {#each links as { id, path } (`${over} ${id}`)}<path class="map-link" d={path} pathLength="1" />{/each}
      </svg>
      {#each FRAMES as frame (frame.id)}
        {@const place = frames.find((f) => f.frame === frame)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span class="map-name" use:named={frame.id} style:left="{place?.x ?? 0}px" style:top="{place?.y ?? 0}px" style:--wait="{(place?.delay ?? 0) + 260}ms" class:placed={ready} class:lit={frameOver === frame}
          onpointerenter={() => { over = null; frameOver = frame; }} onpointerleave={() => (frameOver = null)}>{#if frame.name}<b>{frame.name}</b>{/if}<small class:shown={place?.says}>{frame.says}</small></span>
      {/each}
      {#each spots as tile (tile.id)}
        {@const at = layout.places.get(tile.id)!}
        {@const picture = pictures?.[tile.id]}
        <button class="map-tile" class:current={tile.id === current} class:planned={tile.planned} class:later={tile.later} class:lit={lit.has(tile.id)} class:cool={tile.k < 0} class:warm={tile.k > 0} class:home={tile.id === 'euclidean'}
          data-geometry={tile.id} aria-disabled={tile.planned || undefined} aria-current={tile.id === current || undefined} tabindex={tile.id === (current ?? 'euclidean') ? 0 : -1}
          style:grid-area="{2 * at.row} / {at.column} / auto / span 2" style:--wait="{Math.round(60 + 70 * away(tile.id))}ms" style:--near={(1 - .045 * away(tile.id)).toFixed(2)}
          onpointerenter={(event) => { if (event.pointerType === 'mouse') { frameOver = null; over = tile.id; } }} onfocus={(event) => { if (event.currentTarget.matches(':focus-visible')) { frameOver = null; over = tile.id; } }} onblur={() => { if (!touch && over === tile.id) over = null; }} onclick={() => press(tile.id)}>
          <span class="map-art">
            {#if picture}
              <svg viewBox={picture.box ? `${-picture.box[0]} ${-picture.box[1]} ${2 * picture.box[0]} ${2 * picture.box[1]}` : '-106 -106 212 212'} class:boxed={!!picture.box} aria-hidden="true">{#each picture.still as kind, i (i)}<path class={kind} d={draw(kind, picture.rest[i])} />{/each}{#each picture.kinds as kind, i (i)}<path class="{kind} moves" d={draw(kind, picture.frames[0][i])} />{/each}</svg>
            {:else if tile.icon}<svg class="plain" viewBox="0 0 24 24" aria-hidden="true">{@html tile.icon}</svg>{/if}
          </span>
          <b><MathText text={tile.name} /></b>
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .geo-map { --ink: 255, 255, 255; --cool: 124, 142, 255; --warm: 255, 148, 82; display: flex; flex-direction: column; min-height: 0; max-height: calc(var(--most) - 18px); }
  :global(html[data-theme='manim']) .geo-map { --cool: 88, 196, 221; --warm: 252, 98, 85; }
  .map-scroll { position: relative; isolation: isolate; flex: 0 1 auto; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  .map-board { position: relative; display: grid; grid-template-columns: repeat(var(--columns), minmax(0, 1fr)); padding: 0 16px 16px; }

  .map-lines { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; fill: none; stroke-linecap: round; }
  .map-frame { stroke: rgba(255, 255, 255, .17); stroke-width: 1; transition: stroke .3s; }
  .map-frame.lit { stroke: rgba(var(--accent-rgb), .75); }
  .map-link { stroke: var(--accent); stroke-width: 1.3; stroke-dasharray: 1 1; animation: link .42s var(--ease) both; }
  :global(html:not([data-theme='manim'])) .map-frame.lit, :global(html:not([data-theme='manim'])) .map-link { filter: drop-shadow(0 0 4px rgba(var(--accent-rgb), .8)); }
  :global(html[data-theme='manim']) .map-frame { stroke-width: 1.5; stroke: rgba(255, 255, 255, .3); }
  :global(html[data-theme='manim']) .map-frame.lit { stroke: var(--accent); }
  :global(html[data-theme='manim']) .map-link { stroke-width: 2; }
  @keyframes link { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }

  /* The name of a frame stands in the gap of its line. */
  .map-name { position: absolute; z-index: 1; translate: 0 -50%; display: flex; align-items: baseline; gap: 8px; white-space: nowrap; line-height: 20px; cursor: default; opacity: 0; }
  .map-name.placed { animation: name .5s var(--wait) var(--ease) both; }
  .map-name b { font-size: 11.5px; font-weight: 600; letter-spacing: .01em; color: var(--text); transition: color .25s; }
  .map-name small { margin: 0; font-size: 10.5px; opacity: 1; color: var(--subtle); }
  .map-name small:not(.shown) { visibility: hidden; }
  .map-name.lit b { color: var(--accent); }
  @keyframes name { from { opacity: 0; } to { opacity: 1; } }

  .map-board .map-tile, .map-board .map-tile:hover:not(:disabled) { background: none; transform: none; }
  .map-board .map-tile { position: relative; flex-direction: column; justify-content: flex-start; align-items: center; gap: 3px; min-height: 0; width: auto; min-width: 0; padding: 3px 0 5px; border-radius: 12px; text-align: center; color: var(--muted); opacity: var(--near); transition: opacity .28s, color .28s; animation: tile .5s var(--wait) var(--ease) backwards; }
  @keyframes tile { from { opacity: 0; scale: .7; } }
  .map-tile b { font-size: 10.5px; font-weight: 500; line-height: 13px; letter-spacing: -.005em; }
  .map-board .map-tile.home b { font-weight: 700; }
  .map-board .map-tile.home, .map-board .map-tile.current, .map-board .map-tile.lit { color: #fff; }
  .map-board .map-tile.lit { opacity: 1; }
  .map-board.pointed .map-tile:not(.lit) { opacity: .3; }
  .map-art { display: grid; place-items: center; width: 50px; height: 50px; }
  .map-board .map-art svg { width: 50px; height: auto; max-height: 50px; fill: none; stroke-linecap: round; stroke-linejoin: round; overflow: visible; transition: scale .5s var(--ease); }
  .map-board .map-art svg.boxed { overflow: hidden; border-radius: 3px; outline: 1px solid rgba(255, 255, 255, .3); }
  .map-board .map-art svg.plain { width: 34px; stroke: currentColor; stroke-width: 1; }
  .map-tile:hover .map-art svg { scale: 1.1; }
  .map-art path { stroke-width: 5.500; }
  .map-art .g { stroke: rgba(255, 255, 255, .26); stroke-width: 3.500; }
  .map-art .c { stroke: rgb(var(--ink)); }
  .map-art .t { stroke: rgba(255, 255, 255, .62); }
  .map-art .d { fill: rgba(255, 255, 255, .3); stroke: none; }
  .map-art .e { fill: rgb(var(--ink)); stroke: none; }
  [data-geometry='origami'] .t { stroke-dasharray: 13 11; }
  .cool { --ink: var(--cool); }
  .warm { --ink: var(--warm); }
  :global(html:not([data-theme='manim'])) .map-tile.lit .c { filter: drop-shadow(0 0 5px rgba(var(--ink), .9)); }
  .map-board .map-tile.planned { opacity: .42; cursor: default; }
  .map-board .map-tile.later { opacity: .28; }
  .map-board.pointed .map-tile.planned:not(.lit) { opacity: .14; }
  .map-board .map-tile.planned.lit { opacity: .8; }
  .map-board .map-tile.planned .map-art svg { stroke-dasharray: 2.200 1.600; }
  .map-light { position: absolute; left: 0; top: 0; border-radius: 12px; background: rgba(var(--accent-rgb), .11); box-shadow: inset 0 0 0 1px rgba(var(--accent-rgb), .45), 0 0 18px rgba(var(--accent-rgb), .12); transition: translate .24s cubic-bezier(.22, 1, .36, 1); animation: name .5s .3s both; }
  :global(html[data-theme='manim']) .map-light { background: rgba(var(--accent-rgb), .08); box-shadow: inset 0 0 0 1.500px rgba(var(--accent-rgb), .7); }

  .map-words { flex: none; display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 16px; margin: 0 112px 0 0; padding: 0 4px 0 14px; min-height: 28px; font-size: 11.5px; line-height: 1.35; color: var(--muted); }
  .map-words > span { grid-area: 1 / 1; display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 10px; animation: name .3s both; }
  .map-words b { font-weight: 600; color: #fff; }
  .map-words em { font-style: normal; color: var(--accent); }
  .map-words em.when { color: var(--subtle); }
  .map-words small { margin: 0; opacity: 1; font-size: 10.5px; color: var(--subtle); white-space: nowrap; }
  @media (max-width: 760px) { .map-words { min-height: 48px; align-items: start; padding-top: 4px; } .map-words small { display: none; } .map-board { padding: 0 14px 16px; } }
</style>
