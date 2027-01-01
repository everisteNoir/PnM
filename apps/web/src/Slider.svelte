<script lang="ts" module>
  /** A place a slider can be sent to: its number, what it is there, and what takes the slider to it. */
  export interface Mark { at: number; text: string; name?: string; pick: () => void }
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { glide } from './lib/motion';

  /**
   * Every slider of the app. What is touched is the browser's own `range` input, unseen, so keys, fingers and screen readers
   * have what they know; what is seen is drawn here, the same in every browser, and its marks stand where the thumb stops.
   */
  export let min: number;
  export let max: number;
  export let step: number | 'any' = 1;
  export let value: number;
  /** Where the lit part of the rail starts. */
  export let from: number | undefined = undefined;
  export let label: string | undefined = undefined;
  /** What a screen reader says instead of the number. */
  export let said: string | undefined = undefined;
  export let marks: Mark[] = [];
  /** One drag, or one run of key presses, is one undo step: called before it. */
  export let begin: (() => void) | undefined = undefined;
  export let put: (to: number) => void;
  /** Where a slider that is dragged stops instead, for the places that catch it; keys go on from them. */
  export let caught: ((to: number) => number) | undefined = undefined;

  let input: HTMLInputElement;
  let held = false;
  $: share = (to: number): number => (max > min ? Math.max(0, Math.min(1, (to - min) / (max - min))) : 0);
  $: at = share(value);
  /** From stop to stop, or sent far at once, the thumb travels; what moves it bit by bit it follows as it is. */
  let was = NaN, travels = false;
  $: {
    travels = (step !== 'any' && (max - min) / step <= 40) || (!held && Math.abs(at - was) > .12);
    was = at;
  }

  function changed(): void {
    const to = Number(input.value);
    put(held && caught ? caught(to) : to);
    // What was asked for may not be what there is now.
    void tick().then(() => { if (input && Number(input.value) !== value) input.value = String(value); });
  }
  function pressed(event: KeyboardEvent): void {
    if (!event.repeat && (event.key.startsWith('Arrow') || event.key.startsWith('Page') || event.key === 'Home' || event.key === 'End')) begin?.();
  }
</script>

<span class="range" class:travels class:held style:--at={at} style:--from={share(from ?? min)}>
  <input bind:this={input} type="range" {min} {max} {step} {value} aria-label={label} aria-valuetext={said} onpointerdown={() => { held = true; begin?.(); }} onpointerup={(e) => { held = false; e.currentTarget.blur(); }} onpointercancel={() => (held = false)} onkeydown={pressed} oninput={changed} />
  <span class="range-lit"></span><span class="range-thumb"></span>
</span>
{#if marks.length}
  <div class="bend-marks stops" class:named={marks.some((mark) => mark.name)}>
    {#each marks as mark, index (index)}
      {@const stop = share(mark.at)}
      <button class:first={stop < .04} class:last={stop > .96} class:current={Math.abs(mark.at - value) <= (step === 'any' ? 0 : step / 2)} style:--stop={stop} onclick={mark.pick}><b>{mark.text}</b>{#if mark.name}{' '}{#key mark.name}<span in:glide={{ y: 0, duration: 220 }}>{mark.name}</span>{/key}{/if}</button>
    {/each}
  </div>
{/if}
