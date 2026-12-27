<script lang="ts" module>
  export interface Command { id: string; label: string; group: string; keys?: string; run: () => void; }
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { glide } from './lib/motion';
  import { scrolls } from './lib/scroll';

  let { commands, onclose }: { commands: Command[]; onclose: () => void } = $props();

  let query = $state('');
  let at = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let list: HTMLDivElement | undefined = $state();

  // Every word of the query must be somewhere in the command's name or group. Names that begin with the query come first.
  let found = $derived.by(() => {
    const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const begins = (c: Command) => Number(c.label.toLowerCase().startsWith(query.trim().toLowerCase()));
    return commands
      .filter((c) => { const text = `${c.label} ${c.group}`.toLowerCase(); return words.every((w) => text.includes(w)); })
      .sort((a, b) => begins(b) - begins(a));
  });

  function choose(command: Command | undefined): void {
    if (!command) return;
    onclose();
    command.run();
  }

  function move(step: number): void {
    if (!found.length) return;
    at = (at + step + found.length) % found.length;
    list?.querySelector(`[data-index="${at}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  function key(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key === 'Escape' || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k')) { event.preventDefault(); onclose(); }
    else if (event.key === 'ArrowDown') { event.preventDefault(); move(1); }
    else if (event.key === 'ArrowUp') { event.preventDefault(); move(-1); }
    else if (event.key === 'Enter') { event.preventDefault(); choose(found[at]); }
    else if (event.key === 'Tab') event.preventDefault();
  }

  onMount(() => input?.focus());
</script>

<!-- A click on the dimmed backdrop closes the palette; the keyboard closes it with Escape. -->
<div class="palette-backdrop" role="presentation" onpointerdown={(event) => { if (event.target === event.currentTarget) onclose(); }}>
  <div class="palette glass" role="dialog" aria-modal="true" aria-label="Command palette" tabindex="-1" onkeydown={key} in:glide={{ y: -8, duration: 180 }} out:glide={{ y: -4, duration: 130 }}>
    <input bind:this={input} bind:value={query} oninput={() => (at = 0)} type="search" placeholder="Type a command or a tool…" aria-label="Search commands" autocomplete="off" role="combobox" aria-expanded="true" aria-controls="palette-list" aria-activedescendant={found[at] ? `command-${found[at].id}` : undefined} />
    <div class="palette-list" id="palette-list" role="listbox" bind:this={list} use:scrolls>
      {#each found as command, index (command.id)}
        <button id="command-{command.id}" data-index={index} role="option" aria-selected={index === at} class:on={index === at} tabindex="-1" onpointermove={() => (at = index)} onclick={() => choose(command)}>
          <span>{command.label}</span><small>{command.group}</small>{#if command.keys}<kbd>{command.keys}</kbd>{/if}
        </button>
      {:else}
        <p class="empty-list">Nothing matches.</p>
      {/each}
    </div>
  </div>
</div>
