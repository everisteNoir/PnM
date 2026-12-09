/** A small orbit viewer for the 3D items of a document (Canvas 2D, no extra dependencies). */

export interface Vec3 { x: number; y: number; z: number; }
export type SpaceItem = {
  label?: string;
  hidden?: boolean;
  color?: string;
  opacity: number;
  kind:
    | { type: 'point'; data: { position: Vec3 } }
    | { type: 'polyline'; data: { runs: Vec3[][] } }
    | { type: 'polygon'; data: { ring: Vec3[] } };
};
export interface SpaceData { items: SpaceItem[]; }

interface Camera { yaw: number; pitch: number; zoom: number; perspective: boolean; }

export class Viewer3D {
  private ctx: CanvasRenderingContext2D;
  private camera: Camera = { yaw: 0.9, pitch: 0.45, zoom: 1, perspective: true };
  private data: SpaceData = { items: [] };
  private extent = 5;
  private dragging: { x: number; y: number } | null = null;
  private frame = 0;
  private showHidden = false;
  private spin = true;
  private last = 0;
  private readonly disposers: Array<() => void> = [];

  constructor(private canvas: HTMLCanvasElement) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D is not available');
    this.ctx = ctx;
    const down = (e: PointerEvent) => { this.dragging = { x: e.clientX, y: e.clientY }; this.spin = false; canvas.setPointerCapture(e.pointerId); };
    const move = (e: PointerEvent) => {
      if (!this.dragging) return;
      this.camera.yaw -= (e.clientX - this.dragging.x) * 0.008;
      this.camera.pitch = Math.max(-1.5, Math.min(1.5, this.camera.pitch + (e.clientY - this.dragging.y) * 0.008));
      this.dragging = { x: e.clientX, y: e.clientY };
      this.kick();
    };
    const up = () => { this.dragging = null; };
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      this.camera.zoom = Math.max(0.2, Math.min(8, this.camera.zoom * Math.exp(-e.deltaY * 0.0012)));
      this.kick();
    };
    canvas.addEventListener('pointerdown', down);
    canvas.addEventListener('pointermove', move);
    canvas.addEventListener('pointerup', up);
    canvas.addEventListener('wheel', wheel, { passive: false });
    this.disposers.push(
      () => canvas.removeEventListener('pointerdown', down),
      () => canvas.removeEventListener('pointermove', move),
      () => canvas.removeEventListener('pointerup', up),
      () => canvas.removeEventListener('wheel', wheel),
    );
  }

  setData(data: SpaceData): void {
    this.data = data;
    let far = 1;
    const see = (p: Vec3) => { far = Math.max(far, Math.hypot(p.x, p.y, p.z)); };
    for (const item of data.items) {
      if (item.hidden) continue;
      if (item.kind.type === 'point') see(item.kind.data.position);
      else if (item.kind.type === 'polyline') item.kind.data.runs.forEach((run) => run.forEach(see));
      else item.kind.data.ring.forEach(see);
    }
    // Lines and planes reach far beyond the points; fit to the points only.
    this.extent = far;
    this.kick();
  }

  setShowHidden(on: boolean): void { this.showHidden = on; this.kick(); }
  get hiddenShown(): boolean { return this.showHidden; }
  togglePerspective(): boolean { this.camera.perspective = !this.camera.perspective; this.kick(); return this.camera.perspective; }
  reset(): void { this.camera = { yaw: 0.9, pitch: 0.45, zoom: 1, perspective: this.camera.perspective }; this.spin = false; this.kick(); }

  /** Flat PNG-free export: the current view as SVG text with a white background (no glow). */
  toSvg(): string {
    const { width, height } = this.size();
    const body: string[] = [];
    this.forEachDrawable((d) => {
      const color = d.color ?? '#111111';
      if (d.kind === 'polygon') body.push(`<polygon points="${d.pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ')}" fill="${color}" fill-opacity="${Math.min(.35, d.opacity)}" stroke="${color}"/>`);
      else if (d.kind === 'line') body.push(`<polyline points="${d.pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ')}" fill="none" stroke="${color}" stroke-width="1.4" stroke-opacity="${Math.max(.3, d.opacity)}"/>`);
      else body.push(`<circle cx="${d.pts[0].x.toFixed(1)}" cy="${d.pts[0].y.toFixed(1)}" r="3.5" fill="${color}"/>${d.label ? `<text x="${(d.pts[0].x + 7).toFixed(1)}" y="${(d.pts[0].y - 7).toFixed(1)}" font-size="12" font-family="sans-serif">${d.label.replace(/[<>&]/g, '')}</text>` : ''}`);
    }, true);
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}"><rect width="${width}" height="${height}" fill="#fff"/>${body.join('')}</svg>`;
  }

  dispose(): void { cancelAnimationFrame(this.frame); this.disposers.forEach((d) => d()); }

  kick(): void { if (!this.frame) this.frame = requestAnimationFrame((t) => this.draw(t)); }

  private size(): { width: number; height: number } {
    return { width: this.canvas.clientWidth || 800, height: this.canvas.clientHeight || 600 };
  }

  private project(p: Vec3): { x: number; y: number; depth: number } | null {
    const { width, height } = this.size();
    const { yaw, pitch, zoom, perspective } = this.camera;
    const [sy, cy, sp, cp] = [Math.sin(yaw), Math.cos(yaw), Math.sin(pitch), Math.cos(pitch)];
    const x1 = p.x * cy + p.y * sy;
    const y1 = -p.x * sy + p.y * cy;
    const depth = y1 * cp - p.z * sp;
    const up = y1 * sp + p.z * cp;
    const unit = (Math.min(width, height) * 0.42 / this.extent) * zoom;
    let k = 1;
    if (perspective) {
      const distance = this.extent * 3.2;
      const toward = distance + depth;
      if (toward < distance * 0.08) return null;
      k = distance / toward;
    }
    return { x: width / 2 + x1 * unit * k, y: height / 2 - up * unit * k, depth };
  }

  private forEachDrawable(
    visit: (d: { kind: 'point' | 'line' | 'polygon'; pts: { x: number; y: number }[]; depth: number; color?: string; opacity: number; label?: string }) => void,
    flat = false,
  ): void {
    const list: Parameters<typeof visit>[0][] = [];
    for (const item of this.data.items) {
      if (item.hidden && !this.showHidden) continue;
      const k = item.kind;
      if (k.type === 'point') {
        const p = this.project(k.data.position);
        if (p) list.push({ kind: 'point', pts: [p], depth: p.depth, color: item.color, opacity: item.opacity, label: item.label });
      } else if (k.type === 'polyline') {
        for (const run of k.data.runs) {
          const pts = run.map((v) => this.project(v));
          if (pts.some((p) => !p)) continue;
          const ok = pts as { x: number; y: number; depth: number }[];
          list.push({ kind: 'line', pts: ok, depth: ok.reduce((a, p) => a + p.depth, 0) / ok.length, color: item.color, opacity: item.opacity });
        }
      } else {
        const pts = k.data.ring.map((v) => this.project(v));
        if (pts.some((p) => !p)) continue;
        const ok = pts as { x: number; y: number; depth: number }[];
        list.push({ kind: 'polygon', pts: ok, depth: ok.reduce((a, p) => a + p.depth, 0) / ok.length, color: item.color, opacity: item.opacity });
      }
    }
    // Painter's order: far first, so near surfaces cover far ones and points stay on top.
    const rank = (d: Parameters<typeof visit>[0]) => (d.kind === 'polygon' ? 0 : d.kind === 'line' ? 1 : 2);
    list.sort((a, b) => rank(a) - rank(b) || b.depth - a.depth);
    void flat;
    list.forEach(visit);
  }

  private draw(now: number): void {
    this.frame = 0;
    const { width, height } = this.size();
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    if (this.canvas.width !== Math.round(width * dpr) || this.canvas.height !== Math.round(height * dpr)) {
      this.canvas.width = Math.round(width * dpr);
      this.canvas.height = Math.round(height * dpr);
    }
    const ctx = this.ctx;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    if (this.spin) {
      this.camera.yaw += Math.min(48, this.last ? now - this.last : 16) * 0.00035;
    }
    this.last = now;
    this.drawAxes(ctx);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    this.forEachDrawable((d) => {
      const rgb = hexToRgb(d.color) ?? '255,255,255';
      if (d.kind === 'polygon') {
        ctx.beginPath();
        d.pts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
        ctx.closePath();
        ctx.fillStyle = `rgba(${rgb},${Math.min(0.28, d.opacity * 0.5)})`;
        ctx.fill();
        ctx.strokeStyle = `rgba(${rgb},.35)`;
        ctx.lineWidth = 1;
        ctx.stroke();
      } else if (d.kind === 'line') {
        ctx.beginPath();
        d.pts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
        ctx.strokeStyle = `rgba(${rgb},${.12 * Math.max(.4, d.opacity)})`;
        ctx.lineWidth = 6;
        ctx.stroke();
        ctx.strokeStyle = `rgba(${rgb},${Math.max(.35, d.opacity)})`;
        ctx.lineWidth = 1.4;
        ctx.stroke();
      } else {
        const p = d.pts[0];
        const halo = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, 16);
        halo.addColorStop(0, `rgba(${rgb},.55)`);
        halo.addColorStop(1, `rgba(${rgb},0)`);
        ctx.fillStyle = halo;
        ctx.fillRect(p.x - 16, p.y - 16, 32, 32);
        ctx.beginPath();
        ctx.arc(p.x, p.y, 3.8, 0, Math.PI * 2);
        ctx.fillStyle = `rgb(${rgb})`;
        ctx.fill();
        if (d.label) {
          ctx.fillStyle = 'rgba(255,255,255,.7)';
          ctx.font = '11px system-ui, sans-serif';
          ctx.fillText(d.label, p.x + 9, p.y - 9);
        }
      }
    });
    if (this.spin) this.kick();
  }

  private drawAxes(ctx: CanvasRenderingContext2D): void {
    const length = this.extent * 1.1;
    const origin = this.project({ x: 0, y: 0, z: 0 });
    if (!origin) return;
    const axes: [Vec3, string][] = [[{ x: length, y: 0, z: 0 }, 'x'], [{ x: 0, y: length, z: 0 }, 'y'], [{ x: 0, y: 0, z: length }, 'z']];
    ctx.save();
    ctx.lineWidth = 1;
    ctx.font = '11px system-ui, sans-serif';
    for (const [end, name] of axes) {
      const p = this.project(end);
      if (!p) continue;
      ctx.beginPath();
      ctx.moveTo(origin.x, origin.y);
      ctx.lineTo(p.x, p.y);
      ctx.strokeStyle = 'rgba(255,255,255,.22)';
      ctx.stroke();
      ctx.fillStyle = 'rgba(255,255,255,.4)';
      ctx.fillText(name, p.x + 4, p.y - 4);
    }
    ctx.restore();
  }
}

function hexToRgb(hex?: string): string | null {
  return hex && /^#[0-9a-f]{6}$/i.test(hex) ? `${parseInt(hex.slice(1, 3), 16)},${parseInt(hex.slice(3, 5), 16)},${parseInt(hex.slice(5, 7), 16)}` : null;
}
