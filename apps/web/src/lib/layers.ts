import { fadeEdges } from './edgeFade';

/**
 * A picture made of canvases that lie over each other: a Canvas 2D at the back, WebGL layers, and in front the canvas
 * of the page, with the words. The browser lays them over each other itself. Copying a layer onto the canvas instead
 * brings its pixels back from the graphics card where the browser draws Canvas 2D on the processor, as Firefox does at
 * times: 20 ms a frame. The canvas at the back is there only while something is drawn on it.
 */
export class Stack {
  private readonly behind = document.createElement('canvas');
  private readonly context = this.behind.getContext('2d')!;
  private readonly words: CanvasRenderingContext2D;
  private layers: readonly HTMLCanvasElement[] = [];
  private size = [0, 0, 1];
  /** Whether something is on the canvas at the back in this frame. */
  private used = false;

  private static readonly all = new WeakMap<HTMLCanvasElement, Stack>();
  /** The stack that a canvas of the page is the front of. */
  static of(front: HTMLCanvasElement): Stack {
    let stack = Stack.all.get(front);
    if (!stack) Stack.all.set(front, stack = new Stack(front));
    return stack;
  }

  private constructor(private readonly front: HTMLCanvasElement) {
    this.words = front.getContext('2d')!;
    this.put([this.behind], this.front);
    this.behind.style.display = 'none';
  }

  private put(canvases: readonly HTMLCanvasElement[], before: HTMLCanvasElement): void {
    for (const canvas of canvases) { canvas.className = 'layer'; canvas.setAttribute('aria-hidden', 'true'); }
    before.before(...canvases);
  }

  /** Starts a frame. */
  begin(width: number, height: number, dpr: number): void {
    this.size = [width, height, dpr];
    this.used = false;
  }

  /** The canvas at the back, empty when it is first asked for in a frame. */
  back(): CanvasRenderingContext2D {
    const { behind, context, size: [width, height, dpr] } = this;
    if (this.used) return context;
    this.used = true;
    const w = Math.round(width * dpr), h = Math.round(height * dpr);
    if (behind.width !== w || behind.height !== h) { behind.width = w; behind.height = h; }
    context.setTransform(dpr, 0, 0, dpr, 0, 0);
    context.clearRect(0, 0, width, height);
    return context;
  }

  /** Ends the frame, with the layers that something was drawn on, from back to front. What reaches the borders dissolves;
   *  the layers have seen to that themselves. */
  end(layers: readonly HTMLCanvasElement[]): void {
    if (layers.length !== this.layers.length || layers.some((layer, i) => layer !== this.layers[i])) {
      for (const layer of this.layers) if (!layers.includes(layer)) layer.remove();
      this.put(layers, this.front);
      this.layers = layers;
    }
    const dpr = this.size[2], display = this.used ? '' : 'none';
    if (this.used) fadeEdges(this.context, dpr);
    fadeEdges(this.words, dpr);
    if (this.behind.style.display !== display) this.behind.style.display = display;
  }

  /** The canvases that the picture is made of, from back to front. */
  picture(): HTMLCanvasElement[] {
    return [...(this.used ? [this.behind] : []), ...this.layers, this.front];
  }
}
