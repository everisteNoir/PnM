<script lang="ts" module>
  export interface MenuItem { label: string; run: () => void; keys?: string; danger?: boolean; disabled?: boolean; separated?: boolean; }
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { glide } from './lib/motion';

  let { x, y, title = '', items, onclose }: { x: number; y: number; title?: string; items: MenuItem[]; onclose: () => void } = $props();

  let menu: HTMLDivElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);

  // Kept inside the window, wherever the pointer was.
  $effect(() => {
    const at = { x, y };
    void tick().then(() => {
      if (!menu) return;
      left = Math.max(8, Math.min(at.x, window.innerWidth - menu.offsetWidth - 8));
      top = Math.max(8, Math.min(at.y, window.innerHeight - menu.offsetHeight - 8));
      buttons()[0]?.focus({ preventScroll: true });
    });
  });

  const buttons = () => [...(menu?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];

  function key(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key === 'Escape' || event.key === 'Tab') { event.preventDefault(); onclose(); return; }
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const all = buttons();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(at + (event.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length]?.focus({ preventScroll: true });
  }

  onMount(() => {
    const outside = (event: PointerEvent) => { if (menu && !menu.contains(event.target as Node)) onclose(); };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('blur', onclose);
    return () => { window.removeEventListener('pointerdown', outside, true); window.removeEventListener('blur', onclose); };
  });
</script>

<div bind:this={menu} class="context-menu glass" role="menu" tabindex="-1" aria-label={title || 'Actions'} style:left="{left}px" style:top="{top}px" onkeydown={key} oncontextmenu={(event) => event.preventDefault()} in:glide={{ y: -4, duration: 140 }} out:glide={{ y: 0, duration: 110 }}>
  {#if title}<p class="menu-label">{title}</p>{/if}
  {#each items as item (item.label)}
    {#if item.separated}<hr />{/if}
    <button role="menuitem" class:danger={item.danger} disabled={item.disabled} onclick={() => { onclose(); item.run(); }}>
      <span>{item.label}</span>{#if item.keys}<kbd>{item.keys}</kbd>{/if}
    </button>
  {/each}
</div>
