<script lang="ts">
  import { onDestroy } from 'svelte';
  import { slide } from 'svelte/transition';
  import { OWN, type OwnId, type OwnSettings } from './lib/planes';
  import MathText from './lib/MathText.svelte';
  import Slider from './Slider.svelte';
  import type { PnmEngine } from './lib/types';

  /** The sliders of a geometry that has a module of its own, and what is so with its settings. */
  let { engine, id, settings, refresh, say }: {
    engine: PnmEngine;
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
    goals = {};
  }
  const begin = (): void => { stop(); engine.begin_action(); };
  onDestroy(stop);

  /** A mark catches the slider when it is this near, as a part of its length. */
  const CATCH = .012;
  const caught = (slider: (typeof own.sliders)[number], to: number): number => slider.marks.find((mark) => Math.abs(mark.at - to) < CATCH * (slider.max - slider.min))?.at ?? to;
</script>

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
<p class="bend-note" transition:slide={{ duration: 240 }}><MathText text={own.says(settings)} /></p>
