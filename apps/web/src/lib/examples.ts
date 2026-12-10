import type { PnmEngine } from './types';

/** A ready-made construction, built with the same engine calls the tools make, so it is always a valid document. */
export interface Example {
  id: string;
  title: string;
  blurb: string;
  /** Which view it opens in, shown on its card. */
  kind: '2D' | '3D';
  build: (engine: PnmEngine) => void;
}

const steps = (engine: PnmEngine, list: object[]): void => engine.set_timeline(JSON.stringify(list));

export const EXAMPLES: readonly Example[] = [
  {
    id: 'waves',
    title: 'Waves',
    blurb: 'Two graphs driven by one slider. Press the presentation button and play.',
    kind: '2D',
    build: (engine) => {
      engine.set_parameter('a', 1.5, 0.2, 4);
      engine.add_function('sin(a*x)');
      engine.add_function('0.5*sin(a*x + 1.2)');
      steps(engine, [
        { action: 'param', param: 'a', from: 0.5, to: 3.5, easing: 'smooth', duration_ms: 5000, caption: 'One slider, two waves' },
        { action: 'param', param: 'a', from: 3.5, to: 1, easing: 'smooth', duration_ms: 3000 },
      ]);
    },
  },
  {
    id: 'circumcircle',
    title: 'Triangle and its circle',
    blurb: 'The circle through all three corners follows them when you drag.',
    kind: '2D',
    build: (engine) => {
      const a = engine.add_point(-3, -1.5);
      const b = engine.add_point(3, -1.5);
      const c = engine.add_point(0.6, 3);
      const triangle = engine.add_polygon([a, b, c]);
      const circle = engine.add_circle_three(a, b, c);
      steps(engine, [
        { action: 'show', targets: [triangle], duration_ms: 1200, caption: 'A triangle' },
        { action: 'show', targets: [circle], duration_ms: 1600, caption: 'The circle through its three corners' },
        { action: 'highlight', targets: [circle], duration_ms: 1400 },
      ]);
    },
  },
  {
    id: 'ellipse',
    title: 'Stretching an ellipse',
    blurb: 'An equation in x and y with two sliders, animated.',
    kind: '2D',
    build: (engine) => {
      engine.set_parameter('a', 3, 0.5, 5);
      engine.set_parameter('b', 2, 0.5, 5);
      engine.add_formula('x^2/a^2 + y^2/b^2 = 1');
      steps(engine, [
        { action: 'param', param: 'a', from: 1, to: 4.5, easing: 'smooth', duration_ms: 3500, caption: 'Wider' },
        { action: 'param', param: 'b', from: 3, to: 1, easing: 'smooth', duration_ms: 2500, caption: 'And flatter' },
      ]);
    },
  },
  {
    id: 'orbit',
    title: 'A point around a sphere',
    blurb: 'A 3D point on a formula circles a sphere, then the camera turns around it.',
    kind: '3D',
    build: (engine) => {
      engine.set_parameter('t', 0, 0, 6.2832);
      const o = engine.add_solid_point(0, 0, 0);
      engine.add_solid(JSON.stringify({ type: 'sphere_radius', data: { center: o, radius: 2 } }));
      const p = engine.add_solid(JSON.stringify({ type: 'expr_point', data: { expr: '(3.2*cos(t), 3.2*sin(t), 1.4*sin(2*t))', refs: [] } }));
      engine.add_solid(JSON.stringify({ type: 'segment', data: { a: o, b: p } }));
      steps(engine, [
        { action: 'param', param: 't', from: 0, to: 6.2832, easing: 'linear', duration_ms: 6000, caption: 'A point on a formula' },
        { action: 'orbit', orbit: { yaw: 0.9 + Math.PI * 2, pitch: 0.45, zoom: 1 }, easing: 'linear', duration_ms: 7000 },
      ]);
    },
  },
];
