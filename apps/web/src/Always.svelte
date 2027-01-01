<script lang="ts">
  /** What always holds in the figure, as far as trying it out in many positions can tell. */
  import { glide } from './lib/motion';
  import { objectTitle } from './lib/objects';
  import { isPointObject, isStraight, type Construction, type PnmEngine } from './lib/types';

  export let engine: PnmEngine | null;
  export let snapshot: Construction;
  export let selectedId: number | null;
  export let marqueeIds: number[];
  export let redraw: () => void;

  interface Always { relation: 'line' | 'point' | 'circle'; objects: number[] }
  let found: Always[] | null = null;

  $: shown = snapshot.objects.filter((o) => !o.hidden);
  /** What was found is of these objects, wherever they are. */
  $: figure = shown.map((o) => o.id).join();
  $: forget(figure);
  $: enough = shown.filter(isPointObject).length >= 3 && canTry(snapshot);

  function forget(_: string): void { found = null; }
  function canTry(_: Construction): boolean { return !!engine?.can_try(); }
  function tryOut(): void { found = JSON.parse(engine?.always_true() ?? '[]') as Always[]; }
  function name(id: number): string {
    const object = snapshot.objects.find((o) => o.id === id);
    return !object ? '' : object.label ?? (isPointObject(object) ? `P${id}` : objectTitle(object));
  }
  function said({ relation, objects }: Always): string {
    if (relation !== 'point') return `${objects.map(name).join(', ')} on one ${relation}`;
    const lines = objects.filter((id) => snapshot.objects.some((o) => o.id === id && isStraight(o))), met = objects.find((id) => !lines.includes(id));
    return `${lines.map(name).join(', ')} through ${met === undefined ? 'one point' : name(met)}`;
  }
  function show({ objects }: Always): void { selectedId = null; marqueeIds = objects; redraw(); }
</script>

{#if enough}
  <section class="inspector-section" transition:glide={{ y: 6, duration: 200 }}>
    <div class="panel-heading"><strong>Always true</strong>{#if found}<span class="count-pill">{found.length}</span>{/if}</div>
    {#if found}
      <div class="object-list" in:glide={{ y: 6, duration: 200 }}>
        {#each found as one}
          <button class="object-row always-row" onclick={() => show(one)}>{said(one)}</button>
        {/each}
      </div>
      <p class="solve-note" in:glide={{ y: 6, duration: 200 }}>{found.length ? 'This held in 24 positions of the figure. It is a trial, not a proof.' : 'In 24 positions of the figure nothing held but what is so by how it is made.'}</p>
    {/if}
    <button class="mini-toggle wide" data-tip="Moves the free points about and looks for points on one line or circle and lines through one point" onclick={tryOut}>{found ? 'Try again' : 'Try the figure in other positions'}</button>
  </section>
{/if}

<style>
  .always-row { display: block; width: 100%; height: auto; min-height: 34px; padding: 7px 10px; text-align: left; line-height: 1.4; white-space: normal; color: inherit; }
</style>
