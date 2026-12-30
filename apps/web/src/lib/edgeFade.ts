/** How far from the border of a canvas things begin to dissolve, in CSS pixels; on a small one an eighth of it. */
export const EDGE = 96;

/** The strips along the four borders of a canvas of the size last asked for, in device pixels. */
let strips: { of: string; pictures: { picture: HTMLCanvasElement; x: number; y: number }[] } = { of: '', pictures: [] };

function stripsOf(width: number, height: number, depth: number): { picture: HTMLCanvasElement; x: number; y: number }[] {
  const of = `${width} ${height} ${depth}`;
  if (strips.of === of) return strips.pictures;
  const strip = (x: number, y: number, w: number, h: number, x0: number, y0: number, x1: number, y1: number) => {
    const picture = document.createElement('canvas'), context = picture.getContext('2d')!;
    picture.width = w;
    picture.height = h;
    const g = context.createLinearGradient(x0, y0, x1, y1);
    g.addColorStop(0, 'rgba(0,0,0,1)');
    g.addColorStop(.35, 'rgba(0,0,0,.6)');
    g.addColorStop(1, 'rgba(0,0,0,0)');
    context.fillStyle = g;
    context.fillRect(0, 0, w, h);
    return { picture, x, y };
  };
  strips = { of, pictures: [
    strip(0, 0, depth, height, 0, 0, depth, 0),
    strip(width - depth, 0, depth, height, depth, 0, 0, 0),
    strip(0, 0, width, depth, 0, 0, 0, depth),
    strip(0, height - depth, width, depth, 0, depth, 0, 0),
  ] };
  return strips.pictures;
}

/**
 * Dissolves whatever reaches the borders of a canvas, so lines and curves that run off screen fade into the distance
 * instead of ending on a hard edge. Call last; `dpr` is how many pixels of the canvas make one of the page.
 *
 * The strips are pictures as large as they are drawn, not gradients: Firefox cannot fill a gradient, or stretch a picture,
 * on the graphics card, and a canvas with a few of those in every frame is moved to the processor, where all is slow.
 */
export function fadeEdges(context: CanvasRenderingContext2D, dpr: number, distance = EDGE): void {
  const { width, height } = context.canvas, depth = Math.round(Math.min(distance * dpr, width / 8, height / 8));
  if (depth < 8 * dpr) return;
  context.save();
  context.setTransform(1, 0, 0, 1, 0, 0);
  context.globalCompositeOperation = 'destination-out';
  for (const { picture, x, y } of stripsOf(width, height, depth)) context.drawImage(picture, x, y);
  context.restore();
}
