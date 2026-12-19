<script lang="ts">
  import { hasMath, loadMath, mathParts, mathReady, plainMath, renderMath } from './math';

  /** Text whose formulas are marked with `$…$`. Text without one never loads KaTeX. */
  let { text }: { text: string } = $props();

  let ready = $state(mathReady());
  const math = $derived(hasMath(text));
  $effect(() => {
    if (math && !ready) void loadMath().then(() => (ready = true));
  });
</script>

{#if !math}{text}{:else}{#each mathParts(text) as part, i (i)}{#if !part.math}{part.text}{:else}{@const html = ready ? renderMath(part.text) : null}{#if html}{@html html}{:else}<span class="math-plain">{plainMath(part.text)}</span>{/if}{/if}{/each}{/if}

<style>
  .math-plain { font-style: italic; }
  /* KaTeX sets formulas a little large beside small interface text. */
  :global(.katex) { font-size: 1.06em; }
</style>
