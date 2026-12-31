<script lang="ts">
  import { KNOWLEDGE } from './lib/knowledge';
  import { spaceOf } from './lib/geometries';
  import MathText from './lib/MathText.svelte';
  import { scrolls } from './lib/scroll';

  /** The geometry family of the open document: the guide opens on its page. */
  export let family = 'euclidean';
  export let hidden = false;

  let open = false;
  let chosen: string | null = null;
  // The page is set when the guide is first opened, and stays while it closes: laying out all its formulas behind
  // a closed guide held up the frame in which the plane changed for a quarter of a second.
  let set = '';
  $: if (open || set !== family) set = open ? family : '';
  // The glued surfaces are on Riemann's page.
  $: current = KNOWLEDGE.find((entry) => entry.id === (chosen ?? (spaceOf(family) ? 'riemannian' : family))) ?? KNOWLEDGE[0];

  function toggle(): void {
    open = !open;
    if (open) chosen = null;
  }
  function onKey(event: KeyboardEvent): void {
    if (open && event.key === 'Escape') open = false;
  }
</script>

<svelte:window onkeydown={onKey} />

{#if !hidden}
  <button class="glass-button guide-button" class:active={open} aria-label="Geometry guide" aria-expanded={open} aria-controls="geometry-guide" data-tip="What these geometries are built from" onclick={toggle}>
    <svg viewBox="0 0 24 24"><path d="M5 4.5h9.5a3 3 0 0 1 3 3V20H8a3 3 0 0 1-3-3z"/><path d="M5 17a3 3 0 0 1 3-3h9.5"/><path d="M9.5 8h4.5M9.5 10.8h3"/></svg>
  </button>
  <aside id="geometry-guide" class="guide glass" class:guide-open={open} aria-hidden={!open} aria-label="Geometry guide">
    <header>
      <strong>How these geometries are built</strong>
      <div class="guide-tabs" role="tablist" aria-label="Geometry">
        {#each KNOWLEDGE as entry (entry.id)}
          <button role="tab" class:on={current.id === entry.id} aria-selected={current.id === entry.id} tabindex={open ? 0 : -1} onclick={() => (chosen = entry.id)}>{entry.name.split(':')[0]}</button>
        {/each}
      </div>
    </header>
    {#if open || set}
    <div class="guide-body" use:scrolls>
      <p class="guide-model"><MathText text={current.model} /></p>
      {#if current.tools}<p class="guide-tools"><MathText text={current.tools} /></p>{/if}
      <p><MathText text={current.summary} /></p>
      {#each current.ideas as idea (idea.title)}
        <section>
          <h4><MathText text={idea.title} /></h4>
          <p><MathText text={idea.body} /></p>
        </section>
      {/each}
      {#if current.table}
        {@const [head, ...rows] = current.table}
        <table>
          <thead><tr>{#each head as cell, i (i)}<th scope="col">{cell}</th>{/each}</tr></thead>
          <tbody>{#each rows as [name, ...cells] (name)}<tr><th scope="row"><MathText text={name} /></th>{#each cells as cell, i (i)}<td class:yes={cell !== 'no'}>{cell}</td>{/each}</tr>{/each}</tbody>
        </table>
      {/if}
      <section class="guide-missing">
        <h4>What is not there</h4>
        <p><MathText text={current.missing} /></p>
      </section>
      <p class="guide-code">{current.code}</p>
    </div>
    {/if}
  </aside>
{/if}

<style>
  .guide-button { position: absolute; right: 16px; bottom: 20px; z-index: 9; width: 44px; height: 44px; border-radius: 16px; display: grid; place-items: center; }
  .guide-button svg { width: 19px; height: 19px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .guide {
    position: absolute; right: 16px; --foot: max(74px, min(var(--bend-room, 0px), 100dvh - 395px)); bottom: var(--foot); z-index: 9; width: min(380px, calc(100vw - 32px)); max-height: min(560px, calc(100% - 155px - var(--foot)));
    display: flex; flex-direction: column; border-radius: 20px; overflow: hidden;
    opacity: 0; transform: translateY(14px) scale(.97); pointer-events: none; visibility: hidden;
    transition: opacity .4s var(--ease), transform .6s var(--ease), visibility 0s .6s;
  }
  .guide.guide-open { opacity: 1; transform: none; pointer-events: auto; visibility: visible; transition-delay: 0s; }
  header { padding: 16px 16px 12px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 10px; }
  header strong { font-size: 11px; font-weight: 650; letter-spacing: .06em; text-transform: uppercase; color: var(--muted); }
  .guide-tabs { display: flex; flex-wrap: wrap; gap: 4px; }
  .guide-tabs button { flex: 1 0 auto; height: 26px; padding: 0 8px; white-space: nowrap; border: 1px solid var(--line); border-radius: 9px; color: var(--muted); font-size: 11.5px; transition: background .2s, color .2s, border-color .2s; }
  .guide-tabs button:hover { color: #fff; background: rgba(255, 255, 255, .06); }
  .guide-tabs button.on { color: #fff; background: rgba(255, 255, 255, .1); border-color: rgba(var(--accent-rgb), .45); }
  .guide-body { padding: 14px 16px 18px; overflow-y: auto; color: var(--muted); font-size: 12px; line-height: 1.6; }
  .guide-body p { margin: 0 0 10px; }
  .guide-model { color: #fff; font-size: 12.5px; font-weight: 600; }
  section { margin-top: 12px; }
  h4 { margin: 0 0 3px; color: var(--text); font-size: 12px; font-weight: 600; }
  section p { margin: 0; }
  table { width: 100%; margin-top: 14px; border-collapse: collapse; font-size: 11.5px; line-height: 1.4; }
  th, td { padding: 5px 8px 5px 0; border-top: 1px solid var(--line); text-align: left; vertical-align: top; font-weight: 400; }
  thead th { border: 0; color: var(--subtle); font-size: 10.5px; }
  tbody th { width: 34%; color: var(--text); }
  td.yes { color: var(--text); }
  .guide-missing { padding-top: 12px; border-top: 1px solid var(--line); }
  .guide-code { margin: 14px 0 0; color: var(--subtle); font: 10.5px ui-monospace, SFMono-Regular, Consolas, monospace; }
  /* A high panel leaves it too little there: it then reaches over that. */
  @media (max-height: 700px) { .guide { background: var(--glass-solid); } }
  @media (max-width: 640px) {
    .guide-button { right: 10px; bottom: 76px; width: 40px; height: 40px; }
    .guide { right: 10px; left: 10px; width: auto; bottom: 130px; max-height: calc(100% - 310px); background: var(--glass-solid); }
  }
</style>
