import { isPointObject, type Construction, type GeometryObject, type PointPositions, type StraightGeometries, type Vec2 } from './types';

const WORLD_SCALE = 52;
export interface CanvasView { x: number; y: number; zoom: number; }

function screenPoint(point: Vec2, width: number, height: number, view: CanvasView): Vec2 {
  const scale = WORLD_SCALE * view.zoom;
  return { x: width / 2 + view.x + point.x * scale, y: height / 2 + view.y - point.y * scale };
}

export function hitTestPoint(
  construction: Construction,
  positions: PointPositions,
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
    if (!isPointObject(object)) continue;
    const position = positions.get(object.id);
    if (!position) continue;
    const p = screenPoint(position, width, height, view);
    const distance = Math.hypot(x - p.x, y - p.y);
    if (distance < nearestDistance) {
      nearestDistance = distance;
      nearest = object.id;
    }
  }
  return nearest;
}

/** Nearest line, segment, ray or circle within `tolerance` screen pixels of (x, y). */
export function hitTestCurve(
  construction: Construction,
  positions: PointPositions,
  straights: StraightGeometries,
  x: number,
  y: number,
  width: number,
  height: number,
  tolerance = 8,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
): number | null {
  let nearest: number | null = null;
  let nearestDistance = tolerance;
  for (const object of construction.objects) {
    let distance = Infinity;
    const straight = straights.get(object.id);
    if (straight) {
      const pa = screenPoint(straight.origin, width, height, view);
      const pb = screenPoint(
        { x: straight.origin.x + straight.direction.x, y: straight.origin.y + straight.direction.y },
        width, height, view,
      );
      const dx = pb.x - pa.x;
      const dy = pb.y - pa.y;
      const lengthSquared = dx * dx + dy * dy;
      if (lengthSquared === 0) continue;
      const t = Math.min(straight.max, Math.max(straight.min, ((x - pa.x) * dx + (y - pa.y) * dy) / lengthSquared));
      distance = Math.hypot(x - (pa.x + dx * t), y - (pa.y + dy * t));
    } else if (object.kind.type === 'circle') {
      const c = positions.get(object.kind.data.center);
      const t = positions.get(object.kind.data.through);
      if (!c || !t) continue;
      const pc = screenPoint(c, width, height, view);
      const pt = screenPoint(t, width, height, view);
      distance = Math.abs(Math.hypot(x - pc.x, y - pc.y) - Math.hypot(pt.x - pc.x, pt.y - pc.y));
    } else {
      continue;
    }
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
  pointPositions: PointPositions,
  straights: StraightGeometries,
  selectedId: number | null,
  dark: boolean,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
  highlightIds: ReadonlySet<number> = new Set(),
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
  const background = dark ? '#080e1d' : '#f7f8fc';
  const grid = dark ? 'rgba(117,139,190,.17)' : '#e8eaf1';
  const axis = dark ? '#53658d' : '#c4c9d6';
  const pointFill = dark ? '#c3aaff' : '#7664c8';
  const lineColor = dark ? '#83def5' : '#5b91b8';
  const label = dark ? '#d5e2ff' : '#667085';

  context.clearRect(0, 0, width, height);
  context.fillStyle = background;
  context.fillRect(0, 0, width, height);

  if (dark) {
    const nebula = context.createRadialGradient(width * .52, height * .46, 0, width * .52, height * .46, Math.max(width, height) * .72);
    nebula.addColorStop(0, 'rgba(82,76,158,.13)');
    nebula.addColorStop(.55, 'rgba(32,103,145,.045)');
    nebula.addColorStop(1, 'rgba(8,14,29,0)');
    context.fillStyle = nebula;
    context.fillRect(0, 0, width, height);
    // Deterministic star points: stable between redraws and independent of geometry.
    for (let i = 0; i < 82; i++) {
      const x = ((i * 127.1 + 31) % 997) / 997 * width;
      const y = ((i * 311.7 + 17) % 991) / 991 * height;
      const radius = i % 11 === 0 ? 1.15 : (i % 3 === 0 ? .72 : .42);
      context.beginPath();
      context.arc(x, y, radius, 0, Math.PI * 2);
      context.fillStyle = i % 7 === 0 ? 'rgba(145,224,255,.72)' : 'rgba(205,211,255,.48)';
      context.fill();
    }
  }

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

  for (const object of construction.objects) {
    drawObject(context, pointPositions, straights, object, width, height, selectedId === object.id || highlightIds.has(object.id) ? object.id : null, view, {
      pointFill,
      lineColor,
      label,
      dark,
    });
  }

  drawSelectionHandles(context, construction, pointPositions, selectedId, width, height, view, dark);
}

/** Rings the defining points of a selected line, circle or derived object. */
function drawSelectionHandles(
  context: CanvasRenderingContext2D,
  construction: Construction,
  pointPositions: PointPositions,
  selectedId: number | null,
  width: number,
  height: number,
  view: CanvasView,
  dark: boolean,
): void {
  const selected = construction.objects.find((object) => object.id === selectedId);
  if (!selected || isPointObject(selected)) return;
  const pointIds = new Set(construction.objects.filter(isPointObject).map((object) => object.id));
  context.save();
  context.strokeStyle = dark ? 'rgba(185,168,255,.85)' : 'rgba(118,100,200,.75)';
  context.lineWidth = 1.4;
  context.setLineDash([3, 3]);
  for (const [key, value] of Object.entries(selected.kind.data as Record<string, unknown>)) {
    if (key === 'index' || typeof value !== 'number' || !pointIds.has(value)) continue;
    const position = pointPositions.get(value);
    if (!position) continue;
    const p = screenPoint(position, width, height, view);
    context.beginPath();
    context.arc(p.x, p.y, 9, 0, Math.PI * 2);
    context.stroke();
  }
  context.restore();
}

function drawObject(
  context: CanvasRenderingContext2D,
  pointPositions: PointPositions,
  straights: StraightGeometries,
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

  if (isPointObject(object)) {
    const position = pointPositions.get(object.id);
    if (!position) {
      context.restore();
      return; // A derived point with no current solution is not drawn.
    }
    const derived = object.kind.type !== 'point';
    const p = screenPoint(position, width, height, view);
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
    context.fillStyle = derived ? colors.lineColor : colors.pointFill;
    context.fill();
    context.strokeStyle = colors.dark ? '#101a31' : '#ffffff';
    context.lineWidth = 1.8;
    context.stroke();
    context.fillStyle = colors.label;
    context.font = '11px system-ui, sans-serif';
    context.fillText(`P${object.id}`, p.x + 9, p.y - 9);
    context.restore();
    return;
  }

  const straight = straights.get(object.id);
  if (straight) {
    const dx = straight.direction.x * scale;
    const dy = -straight.direction.y * scale;
    const length = Math.hypot(dx, dy);
    if (length > Number.EPSILON) {
      const ax = cx + straight.origin.x * scale;
      const ay = cy - straight.origin.y * scale;
      // Unbounded ends are clipped well outside the canvas.
      const extent = (Math.hypot(width, height) * 1.5) / length;
      const t0 = Math.max(straight.min, -extent);
      const t1 = Math.min(straight.max, extent);
      context.beginPath();
      context.moveTo(ax + dx * t0, ay + dy * t0);
      context.lineTo(ax + dx * t1, ay + dy * t1);
      context.strokeStyle = colors.lineColor;
      context.lineWidth = object.id === selectedId ? 2.6 : 1.9;
      context.shadowColor = colors.dark ? 'rgba(143,199,232,.18)' : 'rgba(91,145,184,.14)';
      context.shadowBlur = 5;
      context.stroke();
    }
  } else if (object.kind.type === 'circle') {
    const center = pointPositions.get(object.kind.data.center) ?? null;
    const through = pointPositions.get(object.kind.data.through) ?? null;
    if (center && through) {
      const c = screenPoint(center, width, height, view);
      const radius = Math.hypot(center.x - through.x, center.y - through.y) * scale;
      context.beginPath();
      context.arc(c.x, c.y, radius, 0, Math.PI * 2);
      context.strokeStyle = colors.pointFill;
      context.lineWidth = object.id === selectedId ? 2.6 : 1.9;
      context.shadowColor = colors.dark ? 'rgba(185,168,255,.2)' : 'rgba(118,100,200,.14)';
      context.shadowBlur = 5;
      context.stroke();
    }
  }
  context.restore();
}
