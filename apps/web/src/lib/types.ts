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

export type GeometryObject = PointObject | LineObject | CircleObject;

export interface Construction {
  schema_version: number;
  next_id: number;
  objects: GeometryObject[];
}

export type Tool = 'select' | 'point' | 'line' | 'circle';

export interface PnmEngine {
  snapshot(): Construction;
  to_json(): string;
  load_json(source: string): void;
  reset(): void;
  add_point(x: number, y: number): number;
  add_line(start: number, end: number): number;
  add_circle(center: number, through: number): number;
  begin_action(): void;
  move_point(id: number, x: number, y: number): void;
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
