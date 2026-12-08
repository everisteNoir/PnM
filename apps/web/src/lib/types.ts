export interface Vec2 {
  x: number;
  y: number;
}

export interface PointObject {
  id: number;
  kind: { type: 'point'; data: { position: Vec2 } };
}

export interface LineObject {
  id: number;
  kind: { type: 'line'; data: { start: number; end: number } };
}

export interface CircleObject {
  id: number;
  kind: { type: 'circle'; data: { center: number; through: number } };
}

export interface SegmentObject {
  id: number;
  kind: { type: 'segment'; data: { start: number; end: number } };
}

export interface RayObject {
  id: number;
  kind: { type: 'ray'; data: { start: number; through: number } };
}

export interface PerpendicularObject {
  id: number;
  kind: { type: 'perpendicular'; data: { through: number; reference: number } };
}

export interface ParallelObject {
  id: number;
  kind: { type: 'parallel'; data: { through: number; reference: number } };
}

export interface MidpointObject {
  id: number;
  kind: { type: 'midpoint'; data: { a: number; b: number } };
}

export interface IntersectionObject {
  id: number;
  kind: { type: 'intersection'; data: { first: number; second: number; index: number } };
}

export type GeometryObject =
  | PointObject
  | LineObject
  | CircleObject
  | SegmentObject
  | RayObject
  | PerpendicularObject
  | ParallelObject
  | MidpointObject
  | IntersectionObject;

/** A straight object as `origin + t * direction` for `t` in `min..=max` (bounds may be infinite). */
export interface StraightGeometry {
  origin: Vec2;
  direction: Vec2;
  min: number;
  max: number;
}

export type StraightGeometries = Map<number, StraightGeometry>;

/** Current position of every defined point, free or derived. */
export type PointPositions = Map<number, Vec2>;

export function isPointObject(object: GeometryObject): boolean {
  return object.kind.type === 'point' || object.kind.type === 'midpoint' || object.kind.type === 'intersection';
}

export function isCurveObject(object: GeometryObject): boolean {
  return !isPointObject(object);
}

export interface Construction {
  schema_version: number;
  next_id: number;
  objects: GeometryObject[];
}

export type Tool = 'select' | 'point' | 'line' | 'circle' | 'segment' | 'ray' | 'midpoint' | 'intersection' | 'perpendicular' | 'parallel';

export interface PnmEngine {
  snapshot(): Construction;
  to_json(): string;
  load_json(source: string): void;
  reset(): void;
  snap_to_grid(x: number, y: number, step: number): number[];
  snap_to_object(x: number, y: number, tolerance: number, exclude?: number): number[];
  add_point(x: number, y: number): number;
  add_line(start: number, end: number): number;
  add_circle(center: number, through: number): number;
  add_segment(start: number, end: number): number;
  add_ray(start: number, through: number): number;
  add_midpoint(a: number, b: number): number;
  add_intersection(first: number, second: number, index: number): number;
  add_perpendicular(through: number, reference: number): number;
  add_parallel(through: number, reference: number): number;
  parents_of(id: number): Uint32Array;
  children_of(id: number): Uint32Array;
  descendants_of(id: number): Uint32Array;
  point_positions(): Float64Array;
  straight_geometries(): Float64Array;
  begin_action(): void;
  move_point(id: number, x: number, y: number): void;
  delete_objects(ids: number[]): void;
  delete_object(id: number): void;
  undo(): boolean;
  redo(): boolean;
  can_undo(): boolean;
  can_redo(): boolean;
  export_svg(): string;
}

export interface PnmWasmModule {
  default(): Promise<unknown>;
  PnmEngine: new () => PnmEngine;
}
