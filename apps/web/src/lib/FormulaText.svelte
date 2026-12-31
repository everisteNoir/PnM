<script lang="ts">
  import { pixelRatio } from './embed';
  import { BESIDE_SANS, laidText, onFormulas, paint, readPlainly } from './formula';

  /** A text with formulas outside the canvas of the figure, drawn as it is there. The canvas stays, so nothing blinks while its numbers change. */
  let { id, text }: { id: number; text: string } = $props();

  let canvas: HTMLCanvasElement;
  let told = $state(0);
  $effect(() => onFormulas(() => { told += 1; }));
  $effect(() => {
    void told;
    const style = getComputedStyle(canvas.parentElement!), px = parseFloat(style.fontSize), manim = style.fontFamily.includes('KaTeX_Main');
    const font = `${px}px ${style.fontFamily}`, laid = laidText(id, text, font, px, parseFloat(style.lineHeight), manim ? px : px * BESIDE_SANS);
    if (!laid) return;
    const dpr = pixelRatio(), w = Math.ceil(laid.w) + 2, h = Math.ceil(laid.h);
    canvas.style.opacity = laid.ready ? '1' : '0';
    canvas.style.width = `${w}px`; canvas.style.height = `${h}px`;
    canvas.width = w * dpr; canvas.height = h * dpr;
    const context = canvas.getContext('2d')!;
    context.scale(dpr, dpr);
    context.fillStyle = style.color;
    paint(context, laid, 0, 0, font);
  });
</script>

<canvas bind:this={canvas}>{readPlainly(text)}</canvas>

<style>
  canvas { display: block; transition: opacity .22s; }
</style>
