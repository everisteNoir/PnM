import type { Construction, GeometryObject, Vec2 } from './types';

const WORLD_SCALE = 52;

function screenPoint(point: Vec2, width: number, height: number): Vec2 {
  return {
    x: width / 2 + point.x * WORLD_SCALE,
    y: height / 2 - point.y * WORLD_SCALE,
  };
}

export function hitTestPoint(
  construction: Construction,
  x: number,
  y: number,
  width: number,
  height: number,
  tolerance = 12,
): number | null {
  let nearest: number | null = null;
  let nearestDistance = tolerance;
  for (const object of construction.objects) {
    if (object.kind.type !== 'point') continue;
    const p = screenPoint(object.kind.data.position, width, height);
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
  const cx = width / 2;
  const cy = height / 2;
  const background = dark ? '#1c201c' : '#fbfaf7';
  const grid = dark ? '#2a302a' : '#eeece6';
  const axis = dark ? '#51584e' : '#d4d0c7';
  const pointFill = dark ? '#d28a68' : '#bd704d';
  const lineColor = dark ? '#8eafc0' : '#55788b';
  const label = dark ? '#c3c3b8' : '#77756c';

  context.clearRect(0, 0, width, height);
  context.fillStyle = background;
  context.fillRect(0, 0, width, height);

  context.beginPath();
  context.strokeStyle = grid;
  context.lineWidth = 1;
  const firstX = ((cx % WORLD_SCALE) + WORLD_SCALE) % WORLD_SCALE;
  const firstY = ((cy % WORLD_SCALE) + WORLD_SCALE) % WORLD_SCALE;
  for (let x = firstX; x <= width; x += WORLD_SCALE) {
    context.moveTo(x, 0);
    context.lineTo(x, height);
  }
  for (let y = firstY; y <= height; y += WORLD_SCALE) {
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
    drawObject(context, pointPositions, object, width, height, selectedId, {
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
  colors: { pointFill: string; lineColor: string; label: string; dark: boolean },
): void {
  const cx = width / 2;
  const cy = height / 2;
  context.save();

  if (object.kind.type === 'point') {
    const p = screenPoint(object.kind.data.position, width, height);
    if (object.id === selectedId) {
      context.beginPath();
      context.arc(p.x, p.y, 10, 0, Math.PI * 2);
      context.fillStyle = colors.dark ? 'rgba(210,138,104,.15)' : 'rgba(189,112,77,.12)';
      context.fill();
      context.strokeStyle = colors.dark ? 'rgba(210,138,104,.65)' : 'rgba(189,112,77,.45)';
      context.lineWidth = 1;
      context.stroke();
    }
    context.beginPath();
    context.arc(p.x, p.y, 4.8, 0, Math.PI * 2);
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
      const dx = (b.x - a.x) * WORLD_SCALE;
      const dy = -(b.y - a.y) * WORLD_SCALE;
      const length = Math.hypot(dx, dy);
      if (length > Number.EPSILON) {
        const ux = dx / length;
        const uy = dy / length;
        const ax = cx + a.x * WORLD_SCALE;
        const ay = cy - a.y * WORLD_SCALE;
        const extent = Math.hypot(width, height) * 1.5;
        context.beginPath();
        context.moveTo(ax - ux * extent, ay - uy * extent);
        context.lineTo(ax + ux * extent, ay + uy * extent);
        context.strokeStyle = colors.lineColor;
        context.lineWidth = 1.8;
        context.stroke();
      }
    }
  } else {
    const center = pointPositions.get(object.kind.data.center) ?? null;
    const through = pointPositions.get(object.kind.data.through) ?? null;
    if (center && through) {
      const c = screenPoint(center, width, height);
      const radius = Math.hypot(center.x - through.x, center.y - through.y) * WORLD_SCALE;
      context.beginPath();
      context.arc(c.x, c.y, radius, 0, Math.PI * 2);
      context.strokeStyle = colors.pointFill;
      context.lineWidth = 1.8;
      context.stroke();
    }
  }
  context.restore();
}
