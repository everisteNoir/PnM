/**
 * Measurements are computed by the engine; this file only decodes them and decides how a value reads.
 * Nothing here knows any geometry: a distance is a distance in whatever space the document lives in.
 */
import type { CornerCheck } from './paper';

export type Quantity = 'distance' | 'length' | 'perimeter' | 'area' | 'radius' | 'slope' | 'cross_ratio' | 'parallel_angle' | 'dot' | 'quadrance' | 'ratio' | 'corner' | 'turn' | 'redshift';

/** A dimension line as in technical drawing: world-space polylines `[x0, y0, x1, y1, ...]`, curved when the space is. */
export interface Dimension { line: Float64Array; feet: [Float64Array, Float64Array]; }

export interface MeasureValue { value: number; x: number; y: number; dimension: Dimension | null; /** The rest of a complex cross-ratio, whose real part is the value. */ imaginary?: number; /** What the engine writes before the number, when that is more than a symbol. */ name?: string; }

/** The short name written before the number on the canvas. */
export const QUANTITY_SYMBOL: Record<Quantity, string> = {
  distance: 'd', length: 'ℓ', perimeter: 'P', area: 'A', radius: 'r', slope: 'm', cross_ratio: 'λ', parallel_angle: 'Π', dot: '·', quadrance: 'Q', ratio: 'ratio', corner: 'α₁ + α₃', turn: 'turn', redshift: '1 + z',
};

/** Decodes the engine's flat list: `id, value, x, y, n, [x, y] * n, m0, [x, y] * m0, m1, [x, y] * m1` per measurement. */
export function readMeasurements(flat: ArrayLike<number>): Map<number, MeasureValue> {
  const map = new Map<number, MeasureValue>();
  let i = 0;
  const path = (): Float64Array => {
    const count = flat[i++];
    const points = new Float64Array(count * 2);
    for (let k = 0; k < count * 2; k++) points[k] = flat[i++];
    return points;
  };
  while (i + 4 < flat.length) {
    const id = flat[i], value = flat[i + 1], x = flat[i + 2], y = flat[i + 3];
    i += 4;
    if (flat[i] === 0) { i++; map.set(id, { value, x, y, dimension: null }); continue; }
    const line = path();
    const feet: [Float64Array, Float64Array] = [path(), path()];
    map.set(id, { value, x, y, dimension: { line, feet } });
  }
  return map;
}

/** A diagram of nearest places: each point with the outline of its region, and the lines between regions or neighbours. */
export interface Nearest { cells: { id: number; x: number; y: number; ring: Float64Array }[]; runs: Float64Array[] }
/** The diagrams, by their object: see `nearest_regions` in `types.ts`. */
export function readNearest(flat: Float64Array): Map<number, Nearest> {
  const map = new Map<number, Nearest>();
  let i = 0;
  const points = () => { const n = flat[i++]; i += 2 * n; return flat.subarray(i - 2 * n, i); };
  while (i < flat.length) {
    const id = flat[i++];
    const cells = Array.from({ length: flat[i++] }, () => { i += 3; return { id: flat[i - 3], x: flat[i - 2], y: flat[i - 1], ring: points() }; });
    map.set(id, { cells, runs: Array.from({ length: flat[i++] }, points) });
  }
  return map;
}

/** The arrows carried round polygons, by their measurement: `id, n, [x, y, dx, dy] * n` each. */
export function readCarried(flat: Float64Array): Map<number, Float64Array> {
  const map = new Map<number, Float64Array>();
  for (let i = 0; i + 1 < flat.length; i += 2 + 4 * flat[i + 1]) map.set(flat[i], flat.subarray(i + 2, i + 2 + 4 * flat[i + 1]));
  return map;
}

/** The prime of a p-adic plane, where every distance is one over a power of it; 0 elsewhere. */
let prime = 0;
export function setMeasurePrime(p: number): void { prime = p; }
/** The number alone, four significant digits at most and no trailing zeros: `5`, `12.57`, `undefined`. */
export function measureNumber(value: number): string {
  if (value === Infinity) return '∞';
  if (!Number.isFinite(value)) return 'undefined';
  if (prime && value > 0 && value < 1) return `1/${Math.round(1 / value)}`;
  const rounded = Math.abs(value) >= 1e5 || (value !== 0 && Math.abs(value) < 1e-3) ? value.toExponential(3) : String(Number(value.toPrecision(4)));
  return rounded.replace('-', '−');
}

/** `d = 5`, `A = 12.57`, `m = undefined`. In spacetime a length is written by its kind: the engine gives the
 * proper distance of a space-like interval as it is and the proper time of a time-like one negated. */
export function measureText(quantity: Quantity, value: number, spacetime = false, imaginary = 0, name = QUANTITY_SYMBOL[quantity]): string {
  if (imaginary) return `${QUANTITY_SYMBOL[quantity]} = ${measureNumber(value)} ${imaginary < 0 ? '−' : '+'} ${measureNumber(Math.abs(imaginary))}i`;
  if (spacetime && quantity !== 'area' && quantity !== 'redshift') {
    if (value > 0) return `σ = ${measureNumber(value)}`;
    if (value < 0) return `τ = ${measureNumber(-value)}`;
    return value === 0 ? 's = 0' : 'undefined';
  }
  return `${name} = ${measureNumber(value)}${(quantity === 'parallel_angle' || quantity === 'corner' || quantity === 'turn') && Number.isFinite(value) ? '°' : ''}`;
}

/** What is written at a corner of creases that is checked: the sum of every other angle, and the mountains less the valleys. */
export function cornerText({ rays, sums, mountains, valleys, verdict }: CornerCheck): string[] {
  const creases = `${rays.length} ${rays.length === 1 ? 'crease' : 'creases'}`;
  if (verdict === 'nothing') return ['no crease'];
  const difference = mountains + valleys > 0 ? [`M − V = ${measureNumber(mountains - valleys)}`] : [];
  if (verdict === 'border' || verdict === 'odd') return [creases, ...difference];
  return [`${QUANTITY_SYMBOL.corner}${rays.length > 4 ? ' + …' : ''} = ${measureNumber(sums[0])}°`, ...difference];
}
