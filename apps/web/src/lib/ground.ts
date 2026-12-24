import { asked } from './embed';

/**
 * The colour the figure stands on when the page around an embedded one gives its own (`bg`). Every colour of PnM is made
 * for black: here each one gets as dark or as light as it takes to be read on the ground there is, and keeps its hue.
 * Without a colour given, nothing changes.
 */
type Rgb = [number, number, number];

/** The contrast that letters need to be read is 4.5 (WCAG 2, level AA); a little more, as words are drawn at .92 of their ink. */
const LEGIBLE = 5.3;
/** White becomes this on a light ground. */
const INK = 18;

const read = (hex: string): Rgb => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)) as Rgb;
const luminance = (rgb: Rgb): number => {
  const [r, g, b] = rgb.map((v) => (v / 255 <= .04045 ? v / 255 / 12.92 : ((v / 255 + .055) / 1.055) ** 2.4));
  return .2126 * r + .7152 * g + .0722 * b;
};
const contrast = (a: number, b: number): number => (Math.max(a, b) + .05) / (Math.min(a, b) + .05);

const ground = asked.ground ? read(asked.ground) : null;
const depth = ground ? luminance(ground) : 0;
/** Whether what is drawn has to be dark. */
export const onLight = ground !== null && contrast(depth, 0) > contrast(depth, 1);

const known = new Map<string, string>();
/** The colour `r,g,b` as it can be read on the ground. */
export function legible(rgb: string): string {
  if (!ground) return rgb;
  let found = known.get(rgb);
  if (found === undefined) {
    let colour = rgb.split(',').map(Number) as Rgb;
    const shift = (by: number) => { colour = colour.map((v) => Math.min(255, Math.max(0, v + by))) as Rgb; };
    if (contrast(luminance(colour), depth) < LEGIBLE) {
      // White, cream and pale grey have hardly a hue to keep: they turn over, as dark now as they were light.
      const most = Math.max(...colour);
      if (onLight && most - Math.min(...colour) < .2 * most) shift(Math.min(0, 255 + INK - 2 * most));
      for (let step = 0; step < 255 && contrast(luminance(colour), depth) < LEGIBLE; step++) shift(onLight ? -1 : 1);
    }
    found = colour.join();
    if (known.size > 500) known.clear(); // a stream of colours on their way from one to another
    known.set(rgb, found);
  }
  return found;
}
/** The same for `#rrggbb`. */
export function legibleHex(hex: string): string {
  if (!ground || !/^#[0-9a-f]{6}$/i.test(hex)) return hex;
  return `#${legible(read(hex).join()).split(',').map((v) => Number(v).toString(16).padStart(2, '0')).join('')}`;
}
/** What lies behind letters and in hollow points: the ground itself, or the dark `r,g,b` that is used without one. */
export const behind = (rgb: string): string => (ground ? ground.join() : rgb);
