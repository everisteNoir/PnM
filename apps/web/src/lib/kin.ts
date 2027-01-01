/**
 * How the geometries are related, for the list and for the map of them: which are cases of which larger one (the frames), what
 * each has in common with others (`KIN`), and those that are still to come (`PLANNED`).
 */
import { CK_CELLS, FOLDERS, type CkCell, type EntryId } from './geometries';

/** The nine planes of the table by a name of their own, in its order. */
export const NINE = ['hyperbolic', 'euclidean', 'spherical', 'co_minkowski', 'galilean', 'co_euclidean', 'de_sitter', 'minkowski', 'anti_de_sitter'] as const;
export type NineId = (typeof NINE)[number];
export type PlannedId =
  | 'affine' | 'moulton' | 'tropical' | 'double_torus' | 'closed' | 'refraction' | 'universe' | 'horizon' | 'rotating' | 'car' | 'heisenberg' | 'laguerre' | 'padic'
  | 'sphere_line' | 'hyperbolic_line' | 'nil' | 'sol';
export type MapId = NineId | EntryId | PlannedId;

export const cellNamed = (id: NineId): CkCell => CK_CELLS[NINE.indexOf(id)];
export const nineOf = (cell: CkCell | null): NineId | null => (cell ? NINE[CK_CELLS.indexOf(cell)] : null);

/** What is not open yet. `later` are those that nobody works on so far. */
export interface Planned { id: PlannedId; name: string; says: string; icon: string; later?: true }
export const PLANNED: Planned[] = [
  { id: 'double_torus', name: 'Two-holed torus', says: 'An octagon with opposite sides glued', icon: '<path d="M8.400 3.500h7.200l5 5v7l-5 5H8.400l-5-5v-7Z" /><path d="M7 12c1.200 1.200 2.800 1.200 4 0M13 12c1.200 1.200 2.800 1.200 4 0" />' },
  { id: 'closed', name: 'Closed spaces', says: 'See yourself from behind, in space', icon: '<path d="M4 8.500 12 4l8 4.500v7L12 20l-8-4.500Z" /><path d="M8.500 11 12 9l3.500 2v3L12 16l-3.500-2Z" /><path d="M4 8.500 8.500 11M20 8.500 15.500 11M12 20v-4" />' },
  { id: 'refraction', name: 'Refraction', says: 'Light bends at water and glass', icon: '<path d="M3 12h18" opacity=".6" /><path d="M5 3.500 12 12l3.500 8.500" /><path d="M12 5v14" stroke-dasharray="1.500 2.200" opacity=".6" />' },
  { id: 'universe', name: 'Expanding universe', says: 'Galaxies at rest drift apart', icon: '<path d="M9.500 20.500c0-6-1-11-6-17M14.500 20.500c0-6 1-11 6-17M12 20.500v-17" /><ellipse cx="12" cy="20.500" rx="2.500" ry=".8" /><path d="M3.500 3.500c0 1.600 17 1.600 17 0" />' },
  { id: 'horizon', name: 'Event horizon', says: 'Light cones tip over as you fall in', icon: '<path d="M9 3.500v17" stroke-dasharray="2 2" /><path d="M14 16l3-6.500 3 6.500M9 16l1-6.500 4 5M3.500 15l2-6 2 2" />' },
  { id: 'rotating', name: 'Rotating black hole', says: 'Quicker with the spin than against it', icon: '<circle cx="12" cy="12" r="3" fill="currentColor" stroke="none" /><path d="M12 4.500a7.500 7.500 0 1 1-6.500 3.700M12 4.500 9.500 3M12 4.500 9.800 6.500" />' },
  { id: 'car', name: 'Car', says: 'You cannot park sideways', icon: '<rect x="6" y="9" width="12" height="6" rx="2" transform="rotate(-20 12 12)" /><path d="M4 20.500c4 0 4-4 8-4.500" stroke-dasharray="2 2" />' },
  { id: 'heisenberg', name: 'Heisenberg', says: 'A loop lifts you by the area in it', icon: '<path d="M12 20.500c-10-2-7-7 0-6.500s8 5 1 5.500" /><path d="M13 19.500c7-3 8-8 3-11.500S10 4 12 3.500" />' },
  { id: 'affine', name: 'Affine', says: 'Euclid without a ruler', icon: '<path d="M7 5h14l-4 14H3Z" /><ellipse cx="12" cy="12" rx="6" ry="4" transform="rotate(-32 12 12)" />' },
  { id: 'moulton', name: 'Moulton', says: 'Lines that bend at an axis', icon: '<path d="M12 3v18" stroke-dasharray="2 2.200" /><path d="M3 8l9 3 7 9M3 16l18-9" />' },
  { id: 'tropical', name: 'Tropical', says: 'Adding is taking the larger', icon: '<path d="M3 13h8M11 13v8M11 13l8.500-8.500" /><path d="M3 8.500h3.500M6.500 8.500v12.500M6.500 8.500 11 4" opacity=".5" />' },
  { id: 'laguerre', name: 'Laguerre', says: 'Circles and lines with a direction', icon: '<circle cx="8.500" cy="13" r="5" /><circle cx="17.500" cy="9" r="3" /><path d="M8.500 8 6.800 6.600M8.500 8 6.900 9.400" /><path d="M3 19.500 21 15" opacity=".6" />' },
  { id: 'padic', name: 'p-adic', says: 'Near means: the same last digits', icon: '<circle cx="12" cy="12" r="8.800" /><circle cx="12" cy="7.300" r="3" /><circle cx="7.900" cy="14.500" r="3" /><circle cx="16.100" cy="14.500" r="3" />' },
  { id: 'sphere_line', name: '$S^2 \\times \\mathbb R$', says: 'A sphere at every height', icon: '<ellipse cx="12" cy="6" rx="5" ry="2.500" /><ellipse cx="12" cy="18" rx="5" ry="2.500" /><path d="M7 6v12M17 6v12" />', later: true },
  { id: 'hyperbolic_line', name: '$H^2 \\times \\mathbb R$', says: 'A hyperbolic plane at every height', icon: '<path d="M4 6c5 3 11 3 16 0M4 18c5-3 11-3 16 0M4 6v12M20 6v12M12 8.300v7.400" />', later: true },
  { id: 'nil', name: 'Nil', says: 'A space that twists as you go', icon: '<path d="M6 20V6M12 20V6M18 20V6" opacity=".5" /><path d="M3.500 17.500 20.500 13M3.500 12 20.500 7.500" />', later: true },
  { id: 'sol', name: 'Sol', says: 'One way it widens, the other it narrows', icon: '<path d="M4 5h16M7 9.700h10M9.500 14.300h5M11 19h2" /><path d="M4 5c5 5 6.500 9 7 14M20 5c-5 5-6.500 9-7 14" opacity=".5" />', later: true },
];

/** The larger geometries as the map frames them: who is in each. Riemann lies inside Finsler. */
export interface Frame { id: string; name: string; says: string; of: MapId[]; /** Only words over them, and no line round. */ bare?: true }
const folder = (id: string): { name: string; says: string } => FOLDERS.find((f) => f.id === id)!;
const RIEMANN: MapId[] = ['torus', 'mobius', 'klein_bottle', 'double_torus', 'closed', 'sphere_line', 'hyperbolic_line', 'nil', 'sol', 'strings', 'polyhedral', 'refraction', 'hyperbolic', 'euclidean', 'spherical', 'holes', 'wormhole', 'wheel'];
export const FRAMES: Frame[] = [
  { id: 'riemann', ...folder('riemann'), of: RIEMANN },
  { id: 'finsler', ...folder('finsler'), of: [...RIEMANN, 'lp', 'hexagonal', 'hilbert', 'rotating'] },
  { id: 'galilei', name: '', says: 'one time for everybody', of: ['co_minkowski', 'galilean', 'co_euclidean'], bare: true },
  { id: 'lorentz', name: 'Lorentz', says: 'space and time, for each place', of: ['universe', 'horizon', 'de_sitter', 'minkowski', 'anti_de_sitter'] },
  { id: 'subriemann', name: 'Sub-Riemannian', says: 'only some ways to go', of: ['car', 'heisenberg'] },
  { id: 'unmeasured', ...folder('unmeasured'), of: ['affine', 'projective', 'moulton', 'inversive', 'laguerre'] },
  { id: 'numbers', ...folder('numbers'), of: ['finite', 'tropical', 'padic'] },
  { id: 'constructions', ...folder('constructions'), of: ['origami'] },
];

/** What two geometries have in common, in one sentence that is true of both. The engine has a test for each. */
export const KIN: { of: [MapId, MapId]; says: string }[] = [
  { of: ['hyperbolic', 'euclidean'], says: 'The slider K bends one into the other' },
  { of: ['euclidean', 'spherical'], says: 'The slider K bends one into the other' },
  { of: ['euclidean', 'galilean'], says: 'The slider Time turns one into the other' },
  { of: ['galilean', 'minkowski'], says: 'The slider Time turns one into the other' },
  { of: ['galilean', 'co_minkowski'], says: 'The slider K bends one into the other' },
  { of: ['galilean', 'co_euclidean'], says: 'The slider K bends one into the other' },
  { of: ['hyperbolic', 'co_minkowski'], says: 'The slider Time turns one into the other' },
  { of: ['co_minkowski', 'de_sitter'], says: 'The slider Time turns one into the other' },
  { of: ['spherical', 'co_euclidean'], says: 'The slider Time turns one into the other' },
  { of: ['co_euclidean', 'anti_de_sitter'], says: 'The slider Time turns one into the other' },
  { of: ['minkowski', 'de_sitter'], says: 'The slider K bends one into the other' },
  { of: ['minkowski', 'anti_de_sitter'], says: 'The slider K bends one into the other' },
  { of: ['lp', 'euclidean'], says: 'With $p = 2$ it is Euclid' },
  { of: ['hexagonal', 'euclidean'], says: 'The rounder its unit circle, the nearer to Euclid' },
  { of: ['hilbert', 'hyperbolic'], says: 'Inside a circle it is the hyperbolic plane' },
  { of: ['holes', 'euclidean'], says: 'Without mass it is Euclid' },
  { of: ['wormhole', 'euclidean'], says: 'Without a neck it is the flat plane' },
  { of: ['wheel', 'euclidean'], says: 'Rolled out it is the flat plane' },
  { of: ['strings', 'euclidean'], says: 'Flat everywhere but at the tips' },
  { of: ['polyhedral', 'strings'], says: 'Its corners are tips, like cosmic strings' },
  { of: ['torus', 'euclidean'], says: 'A rectangle of Euclid, its sides glued' },
  { of: ['mobius', 'euclidean'], says: 'A rectangle of Euclid, two sides glued with a turn' },
  { of: ['klein_bottle', 'torus'], says: 'Glued like the torus, one pair of sides turned over' },
  { of: ['klein_bottle', 'mobius'], says: 'Two Möbius strips joined along their edges' },
  { of: ['inversive', 'hyperbolic'], says: 'Every motion there turns circles into circles' },
  { of: ['inversive', 'euclidean'], says: 'Every motion there turns circles into circles' },
  { of: ['inversive', 'spherical'], says: 'Every motion there turns circles into circles' },
  { of: ['finite', 'euclidean'], says: 'The same equations, counted mod a prime' },
  { of: ['origami', 'euclidean'], says: 'Euclid’s plane, with folds in place of ruler and compass' },
  ...NINE.map((id): { of: [MapId, MapId]; says: string } => ({ of: ['projective', id], says: 'All nine are projective, with one conic kept in place' })),
  { of: ['affine', 'euclidean'], says: 'Euclid without lengths and angles' },
  { of: ['affine', 'galilean'], says: 'Galilean without lengths and angles' },
  { of: ['affine', 'minkowski'], says: 'Minkowski without lengths and angles' },
  { of: ['affine', 'projective'], says: 'Projective with one line kept at infinity' },
  { of: ['moulton', 'affine'], says: 'With no bend it is the affine plane' },
  { of: ['tropical', 'projective'], says: 'Two points, one line; two lines, one point' },
  { of: ['padic', 'finite'], says: 'The first digit alone is the finite plane' },
  { of: ['laguerre', 'inversive'], says: 'Both are about circles that touch' },
  { of: ['double_torus', 'hyperbolic'], says: 'A hyperbolic octagon, its sides glued' },
  { of: ['closed', 'euclidean'], says: 'A cube of space, its faces glued' },
  { of: ['closed', 'hyperbolic'], says: 'A hyperbolic dodecahedron, its faces glued' },
  { of: ['closed', 'spherical'], says: 'A spherical dodecahedron, its faces glued' },
  { of: ['refraction', 'euclidean'], says: 'With index 1 it is Euclid' },
  { of: ['rotating', 'holes'], says: 'Without spin it is one of the black holes' },
  { of: ['universe', 'minkowski'], says: 'Without expansion it is Minkowski' },
  { of: ['universe', 'de_sitter'], says: 'Growing at a steady rate it is half of de Sitter' },
  { of: ['horizon', 'minkowski'], says: 'Without mass it is Minkowski' },
  { of: ['horizon', 'holes'], says: 'The same hole, with time and with its inside' },
  { of: ['car', 'euclidean'], says: 'With no turning circle it is Euclid' },
  { of: ['heisenberg', 'euclidean'], says: 'Seen from above, its ways are those of Euclid' },
  { of: ['nil', 'heisenberg'], says: 'The same space, with a way straight up' },
  { of: ['sol', 'hyperbolic'], says: 'Upright planes in it are hyperbolic' },
  { of: ['sphere_line', 'spherical'], says: 'Level planes in it are spheres' },
  { of: ['hyperbolic_line', 'hyperbolic'], says: 'Level planes in it are hyperbolic' },
];

/** The relatives of a geometry, each with what they have in common. */
export function kinOf(id: MapId): Map<MapId, string> {
  const out = new Map<MapId, string>();
  for (const { of: [a, b], says } of KIN) {
    if (a === id) out.set(b, says);
    else if (b === id) out.set(a, says);
  }
  return out;
}
