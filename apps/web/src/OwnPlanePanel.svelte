<script lang="ts">
  import { onDestroy } from 'svelte';
  import { slide } from 'svelte/transition';
  import { OWN, type OwnId, type OwnSettings } from './lib/planes';
  import MathText from './lib/MathText.svelte';
  import Outline from './Outline.svelte';
  import Slider from './Slider.svelte';
  import type { Construction, PnmEngine, Vec2 } from './lib/types';

  /** The sliders of a geometry that has a module of its own, and what is so with its settings. */
  let { engine, snapshot, mode, id, settings, refresh, say }: {
    engine: PnmEngine;
    snapshot: Construction;
    mode: '2d' | '3d';
    id: OwnId;
    settings: OwnSettings;
    /** Shows what has changed; `true` while it goes on changing. */
    refresh: (moving?: boolean) => void;
    say: (words: string) => void;
  } = $props();

  const own = $derived(OWN[id]);
  let goals = $state<OwnSettings>({});
  let frame = 0;
  const put = (next: OwnSettings): void => engine.set_plane(JSON.stringify({ [id]: next }));

  /** The plane follows its sliders smoothly, however far one is moved at once. */
  function go(key: string, goal: number, ms = 80): void {
    goals[key] = goal;
    if (frame) return;
    const now = { ...settings };
    let last = performance.now();
    const step = (time: number): void => {
      const part = 1 - Math.exp(-Math.max(0, Math.min(48, time - last)) / ms);
      last = time;
      for (const [name, to] of Object.entries(goals)) {
        now[name] += (to - now[name]) * part;
        if (Math.abs(to - now[name]) < .002) now[name] = to;
      }
      const arrived = Object.entries(goals).every(([name, to]) => now[name] === to);
      try { put(now); } catch { stop(); return; } // the document has become another one meanwhile
      refresh(!arrived);
      say(own.says(now).replaceAll('$', ''));
      if (arrived) stop();
      else frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  }
  /** Where there is nothing between two values the plane goes from one to the other at once. */
  function set(key: string, to: number): void {
    if (settings[key] === to) return;
    put({ ...settings, [key]: to });
    refresh();
    say(own.says({ ...settings, [key]: to }).replaceAll('$', ''));
  }
  function stop(): void {
    cancelAnimationFrame(frame);
    frame = 0;
    led = false;
    turning = undefined;
    goals = {};
  }
  /** The universes to begin with, in the order of the engine. */
  const GROWTHS = [
    { name: 'Matter', says: 'Matter alone holds back the growth: a grows as the power ⅔ of the time' },
    { name: 'Radiation', says: 'Light alone holds it back even more: a grows as the square root of the time' },
    { name: 'Faster', says: 'At first matter holds it back, then it grows faster and faster: now some light never arrives' },
  ];
  let led = $state(false);
  const named = $derived(id === 'universe' && snapshot ? engine.ask_plane('name', new Float64Array())[0] : undefined);
  /** The curve goes over into another one, and the whole figure with it. */
  function become(which: number): void {
    if (named === which) return;
    begin();
    const from = (snapshot.geometry!.plane!.universe.nodes as Vec2[]).flatMap((p) => [p.x, p.y]), t0 = performance.now();
    led = true;
    const step = (now: number): void => {
      const t = Math.max(0, Math.min(1, (now - t0) / 1100)), nodes = engine.ask_plane('toward', new Float64Array([which, t * t * (3 - 2 * t), ...from]));
      try { engine.set_plane(JSON.stringify({ universe: { nodes: Array.from({ length: nodes.length / 2 }, (_, i) => ({ x: nodes[2 * i], y: nodes[2 * i + 1] })) } })); } catch { stop(); return; }
      refresh(t < 1);
      if (t < 1) frame = requestAnimationFrame(step);
      else stop();
    };
    frame = requestAnimationFrame(step);
    say(GROWTHS[which].says);
  }
  /** The two pictures of a black hole. */
  const VIEWS = [
    { name: 'Falling', says: 'As those who fall from rest far away see it: a moment is what their clocks show' },
    { name: 'Penrose', says: 'All of space and time at once, with light at 45° everywhere: what is inside can only go up, to where it ends' },
  ];
  /** Which one it is, or is becoming. */
  let turning = $state<number>();
  const view = $derived(turning ?? (id === 'horizon' && settings.penrose > .5 ? 1 : 0));
  function show(which: number): void {
    if (view === which) return;
    // A mass that is still on its way arrives with it.
    const { mass, penrose: from } = settings, goal = goals.mass ?? mass;
    begin();
    const t0 = performance.now();
    turning = which;
    const step = (now: number): void => {
      const t = Math.max(0, Math.min(1, (now - t0) / 1500));
      try { put({ mass: t < 1 ? mass + (goal - mass) * t : goal, penrose: from + (which - from) * t }); } catch { stop(); return; }
      refresh(t < 1);
      if (t < 1) frame = requestAnimationFrame(step);
      else stop();
    };
    frame = requestAnimationFrame(step);
    say(VIEWS[which].says);
  }
  /** Whether a car can go backwards too. */
  const GEARS = [
    { name: 'Forwards only', says: 'Forwards only, as Dubins found: back to where one came from is a long way' },
    { name: 'With reverse', says: 'Backwards too, as Reeds and Shepp found: it is never longer, and as far back as it was there' },
  ];
  const gear = $derived(id === 'car' && settings.reverse ? 1 : 0);
  function shift(which: number): void {
    if (gear === which) return;
    const circle = goals.circle ?? settings.circle;
    begin();
    engine.set_plane(JSON.stringify({ car: { circle, reverse: which === 1 } }));
    refresh();
    say(GEARS[which].says);
  }
  const begin = (): void => { stop(); engine.begin_action(); };
  onDestroy(stop);

  /** A mark catches the slider when it is this near, as a part of its length. */
  const CATCH = .012;
  const caught = (slider: (typeof own.sliders)[number], to: number): number => slider.marks.find((mark) => Math.abs(mark.at - to) < CATCH * (slider.max - slider.min))?.at ?? to;
</script>

{#if id === 'universe'}
  <div class="wheel-row">
    <Outline growth {led} {engine} {snapshot} {refresh} settle={stop} bind:status={() => '', say} />
    <div class="outlines" role="radiogroup" aria-label="Growth">
      {#each GROWTHS as { name }, which (name)}
        <button role="radio" aria-checked={named === which} class:current={named === which} onclick={() => become(which)}>{name}</button>
      {/each}
    </div>
  </div>
{/if}
{#if id === 'horizon' && mode === '2d'}
  <div transition:slide={{ duration: 240 }} class="views" role="radiogroup" aria-label="View">
    {#each VIEWS as { name }, which (name)}
      <button role="radio" aria-checked={view === which} class:current={view === which} disabled={turning !== undefined} onclick={() => show(which)}>{name}</button>
    {/each}
  </div>
{/if}
{#if id === 'car'}
  <div class="views" role="radiogroup" aria-label="Gears">
    {#each GEARS as { name }, which (name)}
      <button role="radio" aria-checked={gear === which} class:current={gear === which} onclick={() => shift(which)}>{name}</button>
    {/each}
  </div>
{/if}
<div style="display: contents" inert={turning !== undefined}>
{#each own.sliders as slider (slider.key)}
  {#if slider.only}
    {@const all = slider.only}
    <Slider min={0} max={all.length - 1} value={all.indexOf(settings[slider.key])} label={slider.label} said={String(settings[slider.key])} {begin} put={(at) => set(slider.key, all[at])}
      marks={all.map((to, at) => ({ at, text: String(to), pick: () => { begin(); set(slider.key, to); } }))} />
  {:else}
  <Slider min={slider.min} max={slider.max} step={slider.step} from={slider.from ?? slider.min} value={goals[slider.key] ?? settings[slider.key]} label={slider.label} {begin} caught={(to) => caught(slider, to)} put={(to) => go(slider.key, to)}
    marks={slider.marks.map(({ at, text, name }) => ({ at, text, name, pick: () => { begin(); go(slider.key, at, 420); } }))} />
  {/if}
{/each}
</div>
<p class="bend-note" transition:slide={{ duration: 240 }}><MathText text={own.says(settings)} /></p>
