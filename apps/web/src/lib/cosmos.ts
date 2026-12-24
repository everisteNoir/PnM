/** The living black sky behind the construction: parallax stars that twinkle, plus the odd shooting star.
 *  Built to be cheap: few steady stars (one pulses now and then), quarter resolution (the browser smooths it up), 24 fps, no shadows, stars batched into a few alpha levels. */
export interface SkyView { x: number; y: number; zoom: number; }
/** A black hole in front of the sky: where it stands on the canvas and its mass, in pixels. */
export interface Lens { x: number; y: number; mass: number; }

const STAR_COUNT = 30;
/** The sky is drawn at a fraction of screen resolution and scaled up by CSS: soft stars need no more. */
const RESOLUTION = .25;
const LEVELS = 6;
const FRAME_MS = 1000 / 24;
const IDLE_FRAME_MS = 1000 / 10;

export function startCosmos(canvas: HTMLCanvasElement, getView: () => SkyView, getLenses: () => readonly Lens[] = () => []): () => void {
  const context = canvas.getContext('2d', { alpha: true });
  if (!context) return () => {};
  const ctx = context;

  // Deterministic generator so the sky is the same on every launch.
  let seed = 1337;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const stars = Array.from({ length: STAR_COUNT }, () => ({
    x: random(), y: random(), depth: .12 + random() * .88, size: .5 + random(), twinkleAt: 4000 + random() * 20000,
  }));
  // One soft sprite shared by the brightest stars.
  const sprite = document.createElement('canvas');
  sprite.width = sprite.height = 32;
  const sg = sprite.getContext('2d')!;
  const gradient = sg.createRadialGradient(16, 16, 0, 16, 16, 16);
  gradient.addColorStop(0, 'rgba(255,255,255,1)');
  gradient.addColorStop(.3, 'rgba(255,255,255,.3)');
  gradient.addColorStop(1, 'rgba(255,255,255,0)');
  sg.fillStyle = gradient;
  sg.fillRect(0, 0, 32, 32);

  let shot: { x: number; y: number; vx: number; vy: number; t0: number } | null = null;
  let nextShot = performance.now() + 3500;
  let width = 0;
  let height = 0;
  let raf = 0;
  let last = 0;
  let calm = false;
  const lag = { x: 0, y: 0, zoom: 1 };

  // A faint nebula behind the stars: two soft clouds painted once (and again on resize) into a canvas a little larger than
  // the sky, so a frame only has to slide it with drawImage. Cold light-blue and white, never above a few percent.
  let nebula: HTMLCanvasElement | null = null;
  let spare = { x: 0, y: 0 };
  const paintNebula = () => {
    const w = Math.round(width * 1.4), h = Math.round(height * 1.4);
    nebula = document.createElement('canvas');
    nebula.width = w;
    nebula.height = h;
    spare = { x: (w - width) / 2, y: (h - height) / 2 };
    const g = nebula.getContext('2d')!;
    const cloud = (cx: number, cy: number, radius: number, rgb: string, alpha: number) => {
      const gradient = g.createRadialGradient(cx * w, cy * h, 0, cx * w, cy * h, radius * w);
      gradient.addColorStop(0, `rgba(${rgb},${alpha})`);
      gradient.addColorStop(.5, `rgba(${rgb},${alpha * .35})`);
      gradient.addColorStop(1, `rgba(${rgb},0)`);
      g.fillStyle = gradient;
      g.fillRect(0, 0, w, h);
    };
    cloud(.3, .38, .5, '127,212,255', .06);
    cloud(.74, .62, .42, '255,255,255', .035);
    cloud(.55, .2, .3, '127,212,255', .035);
  };

  const resize = () => {
    const rect = canvas.getBoundingClientRect();
    width = Math.max(1, Math.round(rect.width * RESOLUTION));
    height = Math.max(1, Math.round(rect.height * RESOLUTION));
    canvas.width = width;
    canvas.height = height;
    paintNebula();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(canvas);
  resize();

  const buckets: number[][] = Array.from({ length: LEVELS }, () => []);

  const frame = (now: number) => {
    raf = requestAnimationFrame(frame);
    if (canvas.dataset.paused === 'true') return;
    if (now - last < (calm && !shot ? IDLE_FRAME_MS : FRAME_MS) || width < 1 || height < 1) return;
    last = now;
    const view = getView();
    const camera = { x: view.x * RESOLUTION, y: view.y * RESOLUTION, zoom: view.zoom };
    // Once the sky has caught up with the camera only the slow twinkle and nebula remain: a lower rate shows no difference.
    calm = Math.abs(camera.x - lag.x) + Math.abs(camera.y - lag.y) + Math.abs(view.zoom - lag.zoom) < .05;
    // The sky trails the camera a little, which reads as depth.
    lag.x += (camera.x - lag.x) * .12;
    lag.y += (camera.y - lag.y) * .12;
    lag.zoom += (view.zoom - lag.zoom) * .12;
    ctx.clearRect(0, 0, width, height);
    if (nebula) {
      // It trails the camera even more than the stars, and swells and fades very slowly.
      const dx = Math.max(-spare.x, Math.min(spare.x, lag.x * .06)), dy = Math.max(-spare.y, Math.min(spare.y, lag.y * .06));
      ctx.globalAlpha = .85 + .15 * Math.sin(now / 7000);
      ctx.drawImage(nebula, -spare.x + dx, -spare.y + dy);
      ctx.globalAlpha = 1;
    }
    for (const bucket of buckets) bucket.length = 0;
    // Light from a star is bent round a hole, so it is seen farther from the hole than it stands: the lens equation.
    const lenses = getLenses();
    for (const star of stars) {
      const parallax = star.depth * .22;
      let x = (((star.x * width + lag.x * parallax) % width) + width) % width;
      let y = (((star.y * height + lag.y * parallax) % height) + height) % height;
      for (const lens of lenses) {
        const dx = x - lens.x * RESOLUTION, dy = y - lens.y * RESOLUTION, away = Math.hypot(dx, dy) || 1e-3, edge = 2 * lens.mass * RESOLUTION;
        const seen = (away + Math.sqrt(away * away + 4 * edge * edge)) / 2 / away;
        x = lens.x * RESOLUTION + dx * seen;
        y = lens.y * RESOLUTION + dy * seen;
      }
      // Stars shine steadily; now and then one of them gives a single soft pulse.
      const pulse = now - star.twinkleAt;
      if (pulse > 1800) star.twinkleAt = now + 9000 + random() * 24000;
      const glow = pulse > 0 ? Math.sin((pulse / 1800) * Math.PI) : 0;
      const alpha = (.18 + .5 * star.depth) * (.85 + .6 * glow);
      const size = Math.max(.8, star.size * (.7 + star.depth * .8) * .6);
      if (star.size > 1.2 && star.depth > .6) {
        ctx.globalAlpha = Math.min(1, alpha * 1.1);
        ctx.drawImage(sprite, x - 2.5, y - 2.5, 5, 5);
        ctx.globalAlpha = 1;
      } else {
        buckets[Math.min(LEVELS - 1, Math.floor(alpha * LEVELS))].push(x, y, size);
      }
    }
    for (let level = 0; level < LEVELS; level++) {
      const bucket = buckets[level];
      if (!bucket.length) continue;
      ctx.fillStyle = `rgba(255,255,255,${(level + .5) / LEVELS})`;
      ctx.beginPath();
      for (let i = 0; i < bucket.length; i += 3) ctx.rect(bucket[i], bucket[i + 1], bucket[i + 2], bucket[i + 2]);
      ctx.fill();
    }

    if (!shot && now > nextShot) {
      const angle = .45 + random() * .35;
      const speed = .9 + random() * .5;
      shot = { x: random() * width * .8, y: random() * height * .35, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed, t0: now };
    }
    if (shot) {
      const age = now - shot.t0;
      if (age > 1100) { shot = null; nextShot = now + 6000 + random() * 8000; return; }
      const hx = shot.x + shot.vx * age * .3;
      const hy = shot.y + shot.vy * age * .3;
      const fade = Math.sin((age / 1100) * Math.PI);
      const trail = ctx.createLinearGradient(hx - shot.vx * 40, hy - shot.vy * 40, hx, hy);
      trail.addColorStop(0, 'rgba(255,255,255,0)');
      trail.addColorStop(1, `rgba(255,255,255,${.85 * fade})`);
      ctx.strokeStyle = trail;
      ctx.lineWidth = .8;
      ctx.beginPath();
      ctx.moveTo(hx - shot.vx * 40, hy - shot.vy * 40);
      ctx.lineTo(hx, hy);
      ctx.stroke();
    }
  };
  raf = requestAnimationFrame(frame);
  return () => { cancelAnimationFrame(raf); observer.disconnect(); };
}
