import type { Construction, GeometryObject, Vec2 } from './types';

const WORLD_SCALE = 52;
export interface CanvasView { x: number; y: number; zoom: number; }

function screenPoint(point: Vec2, width: number, height: number, view: CanvasView): Vec2 {
  const scale = WORLD_SCALE * view.zoom;
  return { x: width / 2 + view.x + point.x * scale, y: height / 2 + view.y - point.y * scale };
}

export function hitTestPoint(
  construction: Construction,
  x: number,
  y: number,
  width: number,
  height: number,
  tolerance = 12,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
): number | null {
  let nearest: number | null = null;
  let nearestDistance = tolerance;
  for (const object of construction.objects) {
    if (object.kind.type !== 'point') continue;
    const p = screenPoint(object.kind.data.position, width, height, view);
    const distance = Math.hypot(x - p.x, y - p.y);
    if (distance < nearestDistance) {
      nearestDistance = distance;
      nearest = object.id;
    }
  }
  return nearest;
}

export function drawConstruction(
  canvas: HTMLCanvasElement,
  construction: Construction,
  selectedId: number | null,
  dark: boolean,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
): void {
  const rect = canvas.getBoundingClientRect();
  if (rect.width < 1 || rect.height < 1) return;

  const dpr = Math.max(1, Math.min(window.devicePixelRatio || 1, 2));
  const pixelWidth = Math.round(rect.width * dpr);
  const pixelHeight = Math.round(rect.height * dpr);
  if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
    canvas.width = pixelWidth;
    canvas.height = pixelHeight;
  }

  const context = canvas.getContext('2d', { alpha: false });
  if (!context) return;
  context.setTransform(dpr, 0, 0, dpr, 0, 0);

  const width = rect.width;
  const height = rect.height;
  const cx = width / 2 + view.x;
  const cy = height / 2 + view.y;
  const scale = WORLD_SCALE * view.zoom;
  const background = dark ? '#141720' : '#f7f8fc';
  const grid = dark ? '#252b38' : '#e8eaf1';
  const axis = dark ? '#59647a' : '#c4c9d6';
  const pointFill = dark ? '#b9a8ff' : '#7664c8';
  const lineColor = dark ? '#8fc7e8' : '#5b91b8';
  const label = dark ? '#cbd3e4' : '#667085';

  context.clearRect(0, 0, width, height);
  context.fillStyle = background;
  context.fillRect(0, 0, width, height);

  context.beginPath();
  context.strokeStyle = grid;
  context.lineWidth = 1;
  const firstX = ((cx % scale) + scale) % scale;
  const firstY = ((cy % scale) + scale) % scale;
  for (let x = firstX; x <= width; x += scale) {
    context.moveTo(x, 0);
    context.lineTo(x, height);
  }
  for (let y = firstY; y <= height; y += scale) {
    context.moveTo(0, y);
    context.lineTo(width, y);
  }
  context.stroke();

  context.beginPath();
  context.strokeStyle = axis;
  context.lineWidth = 1.2;
  context.moveTo(0, cy);
  context.lineTo(width, cy);
  context.moveTo(cx, 0);
  context.lineTo(cx, height);
  context.stroke();

  const pointPositions = new Map<number, Vec2>();
  for (const object of construction.objects) {
    if (object.kind.type === 'point') pointPositions.set(object.id, object.kind.data.position);
  }

  for (const object of construction.objects) {
    drawObject(context, pointPositions, object, width, height, selectedId, view, {
      pointFill,
      lineColor,
      label,
      dark,
    });
  }
}

function drawObject(
  context: CanvasRenderingContext2D,
  pointPositions: Map<number, Vec2>,
  object: GeometryObject,
  width: number,
  height: number,
  selectedId: number | null,
  view: CanvasView,
  colors: { pointFill: string; lineColor: string; label: string; dark: boolean },
): void {
  const cx = width / 2 + view.x;
  const cy = height / 2 + view.y;
  const scale = WORLD_SCALE * view.zoom;
  context.save();

  if (object.kind.type === 'point') {
    const p = screenPoint(object.kind.data.position, width, height, view);
    if (object.id === selectedId) {
      context.beginPath();
      context.arc(p.x, p.y, 11, 0, Math.PI * 2);
      context.fillStyle = colors.dark ? 'rgba(185,168,255,.18)' : 'rgba(118,100,200,.13)';
      context.fill();
      context.strokeStyle = colors.dark ? 'rgba(185,168,255,.72)' : 'rgba(118,100,200,.55)';
      context.lineWidth = 1;
      context.stroke();
    }
    context.beginPath();
    context.arc(p.x, p.y, 4.5, 0, Math.PI * 2);
    context.fillStyle = colors.pointFill;
    context.fill();
    context.strokeStyle = colors.dark ? '#22271f' : '#ffffff';
    context.lineWidth = 1.8;
    context.stroke();
    context.fillStyle = colors.label;
    context.font = '11px system-ui, sans-serif';
    context.fillText(`P${object.id}`, p.x + 9, p.y - 9);
  } else if (object.kind.type === 'line') {
    const a = pointPositions.get(object.kind.data.start) ?? null;
    const b = pointPositions.get(object.kind.data.end) ?? null;
    if (a && b) {
      const dx = (b.x - a.x) * scale;
      const dy = -(b.y - a.y) * scale;
      const length = Math.hypot(dx, dy);
      if (length > Number.EPSILON) {
        const ux = dx / length;
        const uy = dy / length;
        const ax = cx + a.x * scale;
        const ay = cy - a.y * scale;
        const extent = Math.hypot(width, height) * 1.5;
        context.beginPath();
        context.moveTo(ax - ux * extent, ay - uy * extent);
        context.lineTo(ax + ux * extent, ay + uy * extent);
        context.strokeStyle = colors.lineColor;
        context.lineWidth = 1.9;
        context.shadowColor = colors.dark ? 'rgba(143,199,232,.18)' : 'rgba(91,145,184,.14)';
        context.shadowBlur = 5;
        context.stroke();
      }
    }
  } else {
    const center = pointPositions.get(object.kind.data.center) ?? null;
    const through = pointPositions.get(object.kind.data.through) ?? null;
    if (center && through) {
      const c = screenPoint(center, width, height, view);
      const radius = Math.hypot(center.x - through.x, center.y - through.y) * scale;
      context.beginPath();
      context.arc(c.x, c.y, radius, 0, Math.PI * 2);
      context.strokeStyle = colors.pointFill;
      context.lineWidth = 1.9;
      context.shadowColor = colors.dark ? 'rgba(185,168,255,.2)' : 'rgba(118,100,200,.14)';
      context.shadowBlur = 5;
      context.stroke();
    }
  }
  context.restore();
}
