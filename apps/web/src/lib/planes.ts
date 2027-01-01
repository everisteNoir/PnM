/**
 * The geometries that have a module of their own in the engine (`pnm_core::planes`), as the app shows them: what their sliders
 * set, and what is said about it. Their settings are kept in `geometry.plane`, as in a file: `{ moulton: { bend: 2 } }`.
 */
import { formatK, type GeometryId } from './geometries';
import type { BuiltKind, Vec2 } from './types';

export type OwnId = Extract<GeometryId, 'affine' | 'moulton'>;
export type OwnSettings = Record<string, number>;

export interface OwnSlider {
  key: string;
  name: string;
  /** For those who cannot see it: what it sets. */
  label: string;
  min: number;
  max: number;
  step: number;
  /** Where the lit part of the slider begins, if not at its left end. */
  from?: number;
  /** Values with a name; the slider catches there. */
  marks: { at: number; text: string; name: string }[];
}

export interface OwnPlane {
  sliders: OwnSlider[];
  /** What is so with these settings, in one line. */
  says: (settings: OwnSettings) => string;
}

export const OWN: Record<OwnId, OwnPlane> = {
  // It is set by its two arrows on the canvas.
  affine: {
    sliders: [],
    says: () => 'Drag an arrow: lengths and angles change, but what is parallel, a middle or a ratio on a line stays',
  },
  moulton: {
    sliders: [{
      key: 'bend', name: 'Bend', label: 'Bend: how much a falling line changes its slope at the axis', min: 1, max: 3, step: .01,
      marks: [{ at: 1, text: '1', name: 'straight' }, { at: 2, text: '2', name: 'usual' }, { at: 3, text: '3', name: 'most' }],
    }],
    says: ({ bend }) => (bend === 1 ? 'Every line is straight: the affine plane' : `Falling lines are ${formatK(Number(bend.toFixed(2)))} times as steep on the right of the axis`),
  },
};

/** The tools with a picture of what is being drawn, by the number that the engine knows them by. */
export const OWN_TOOLS = ['segment', 'line', 'ray', 'circle'];
export const isOwn = (id: string): id is OwnId => id in OWN;
/** The settings of a document in such a geometry. */
export const ownSettings = (geometry: { family: string; plane?: Record<string, Record<string, number | Vec2>> } | undefined): OwnSettings | null =>
  (geometry && isOwn(geometry.family) ? (geometry.plane?.[geometry.family] as OwnSettings | undefined) ?? null : null);

/** What only these geometries build, in words. `says` is given what it is made of. */
export const BUILT: Record<BuiltKind, { name: string; /** The sign in front of it in the list. */ sign: string; says: (of: string[], numbers: number[]) => string }> = {
  affine_image: { name: 'Image', sign: '◦', says: ([point, a, b, c, d, e, f]) => `Image of ${point} under ${a} ${b} ${c} → ${d} ${e} ${f}` },
};
