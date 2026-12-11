/** Dissolves whatever reaches the borders of a canvas, so lines and curves that run off screen fade into the distance
 *  instead of ending on a hard edge. Call last, with the context in CSS pixels. */
export function fadeEdges(context: CanvasRenderingContext2D, width: number, height: number, distance = 96): void {
  const d = Math.min(distance, width / 3, height / 3);
  if (d < 8) return;
  context.save();
  context.globalCompositeOperation = 'destination-out';
  const strip = (x0: number, y0: number, x1: number, y1: number, rx: number, ry: number, rw: number, rh: number) => {
    const g = context.createLinearGradient(x0, y0, x1, y1);
    g.addColorStop(0, 'rgba(0,0,0,1)');
    g.addColorStop(.35, 'rgba(0,0,0,.6)');
    g.addColorStop(1, 'rgba(0,0,0,0)');
    context.fillStyle = g;
    context.fillRect(rx, ry, rw, rh);
  };
  strip(0, 0, d, 0, 0, 0, d, height);
  strip(width, 0, width - d, 0, width - d, 0, d, height);
  strip(0, 0, 0, d, 0, 0, width, d);
  strip(0, height, 0, height - d, 0, height - d, width, d);
  context.restore();
}

/**
 * The same dissolve as `fadeEdges`, done once by the compositor instead of every frame: two gradient masks (left-right and
 * top-bottom) intersected on the canvas element. Drawing it as four destination-out strips cost about half of an empty
 * frame; as a mask it costs the drawing code nothing, and it stays on while the machine is too slow for other effects.
 */
export function fadeEdgesWithMask(canvas: HTMLCanvasElement, distance = 96): void {
  const d = `min(${distance}px, 33.3%)`;
  const ramp = (to: string) => `linear-gradient(${to}, transparent 0, rgba(0,0,0,.4) calc(${d} * .35), #000 ${d}, #000 calc(100% - ${d}), rgba(0,0,0,.4) calc(100% - ${d} * .35), transparent 100%)`;
  const style = canvas.style as CSSStyleDeclaration & { webkitMaskComposite?: string };
  style.maskImage = `${ramp('to right')}, ${ramp('to bottom')}`;
  style.maskComposite = 'intersect';
  style.webkitMaskComposite = 'source-in';
  (style as CSSStyleDeclaration & { webkitMaskImage?: string }).webkitMaskImage = style.maskImage;
}
