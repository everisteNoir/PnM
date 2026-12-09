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
