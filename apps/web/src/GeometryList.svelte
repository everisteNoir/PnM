<script lang="ts" module>
  /** The folders that are kept open on this device; the others are closed. */
  const KEY = 'pnm-open-folders';
  function readOpen(): string[] {
    try { return JSON.parse(window.localStorage.getItem(KEY) ?? '[]'); } catch { return []; }
  }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { slide } from 'svelte/transition';
  import { FOLDERS, type EntryId } from './lib/geometries';
  import MathText from './lib/MathText.svelte';
  import { scrolls } from './lib/scroll';

  /** The one the document is in, if it is not in one of the nine planes. */
  export let current: EntryId | null;
  export let choose: (next: EntryId) => void;
  /** Tells which folder is pointed at. */
  export let over: (folder: string | null) => void;

  let list: HTMLDivElement;
  let open = new Set(readOpen());
  $: folders = FOLDERS.map((folder) => ({
    ...folder,
    // Its lines and triangles are much like the hyperbolic ones, so the saddle is offered only to a drawing that is on it already.
    parts: folder.parts.map((part) => ({ ...part, rows: part.rows.filter((row) => row.id !== 'saddle' || current === 'saddle') })),
  }));
  // The folder of the geometry in use is open whenever the list is opened.
  const home = FOLDERS.find((folder) => folder.parts.some((part) => part.rows.some((row) => row.id === current)));
  if (home) open.add(home.id);

  function toggle(id: string): void {
    if (!open.delete(id)) open.add(id);
    open = open;
    // One that is open for the geometry in use alone is not kept so.
    const kept = readOpen().filter((other) => other !== id);
    try { window.localStorage.setItem(KEY, JSON.stringify(open.has(id) ? [...kept, id] : kept)); } catch { /* Storage may be unavailable. */ }
  }

  /** Brings the rows of a folder into sight as it opens: all of them, or as many as fit below its head. */
  function follow(event: Event): void {
    const rows = event.currentTarget as HTMLElement, top = rows.offsetTop - (rows.previousElementSibling as HTMLElement).offsetHeight;
    let opening = true;
    rows.addEventListener('introend', () => (opening = false), { once: true });
    const step = () => {
      if (!rows.isConnected || !open.has(rows.id.slice(4))) return;
      list.scrollTop = Math.max(list.scrollTop, Math.min(top, rows.offsetTop + rows.offsetHeight - list.clientHeight));
      if (opening) requestAnimationFrame(step);
    };
    step();
  }

  /** The light on the row in use goes to the one that is chosen, while the list closes. */
  function take(event: MouseEvent, next: EntryId): void {
    const to = event.currentTarget as HTMLElement, light = list.querySelector<HTMLElement>('.geo-light');
    if (light && light.parentElement !== to) light.animate({ translate: ['0 0', `0 ${to.getBoundingClientRect().top - light.getBoundingClientRect().top}px`] }, { duration: 200, easing: 'cubic-bezier(.22, 1, .36, 1)', fill: 'forwards' });
    to.classList.add('taken');
    choose(next);
  }

  function keys(event: KeyboardEvent): void {
    const stops = [...list.querySelectorAll<HTMLButtonElement>('.geo-head, .geo-row')], at = stops.indexOf(document.activeElement as HTMLButtonElement);
    const on = stops[at], next = event.key === 'ArrowDown' ? stops[at + 1] : event.key === 'ArrowUp' ? stops[at - 1] : event.key === 'Home' ? stops[0] : event.key === 'End' ? stops[stops.length - 1] : null;
    if ((event.key === 'ArrowLeft' || event.key === 'ArrowRight') && on?.matches('.geo-head')) {
      event.preventDefault();
      if ((event.key === 'ArrowRight') !== (on.ariaExpanded === 'true')) on.click();
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
    event.preventDefault();
    next?.focus();
  }

  onMount(async () => {
    // The picker is as high as it will be only once it stands in its panel.
    await tick();
    const row = list.querySelector<HTMLElement>('.geo-row.current');
    if (row) list.scrollTop = row.offsetTop - (list.clientHeight - row.offsetHeight) / 2;
  });
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div bind:this={list} use:scrolls class="geo-list" role="radiogroup" aria-label="Other geometries" onkeydown={keys}>
  {#each folders as folder, f (folder.id)}
    <button class="geo-head" aria-expanded={open.has(folder.id)} aria-controls="geo-{folder.id}" onclick={() => toggle(folder.id)} onpointerenter={() => over(folder.id)} onpointerleave={() => over(null)} onfocus={() => over(folder.id)} onblur={() => over(null)}><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.500 7.500 6 4 9.500" /></svg><b>{folder.name}</b><small>{folder.says}</small></button>
    {#if open.has(folder.id)}
      <div id="geo-{folder.id}" class="geo-rows" transition:slide={{ duration: 280 }} onintrostart={follow}>
        {#each folder.parts as part, p (part.name)}
          {#if folder.parts.length > 1}<p class="geo-part">{part.name}</p>{/if}
          {#each part.rows as row, i (row.id)}
            <button role="radio" aria-checked={row.id === current} class="geo-row" class:current={row.id === current} style:--i={2 * f + 2 * p + i} data-geometry={row.id} onclick={(event) => take(event, row.id)}>
              {#if row.id === current}<span class="geo-light"></span>{/if}
              <svg viewBox="0 0 24 24" aria-hidden="true">{@html row.icon}</svg>
              <span><b><MathText text={row.name} /></b><em><MathText text={row.says} /></em></span>
            </button>
          {/each}
        {/each}
      </div>
    {/if}
  {/each}
</div>
