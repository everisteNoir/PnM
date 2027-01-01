// Interaction tests and timings for the built web app, driving a headless Chrome or Edge over the
// DevTools protocol. No dependencies: Node's own HTTP server and WebSocket.
//
//   node scripts/ui-test.mjs                 the interaction tests (needs apps/web/dist: npm run build)
//   node scripts/ui-test.mjs --bench 1000    the built-in benchmark with roughly that many objects
//   node scripts/ui-test.mjs --bench-interact 1000
//                                            frame times of real interactions in several geometries
//   node scripts/ui-test.mjs --bench-open 10000
//                                            time to open the app with a draft of that many objects
//
// Set BROWSER_PATH if the browser is somewhere unusual.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { extname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const dist = resolve(fileURLToPath(new URL('../apps/web/dist', import.meta.url)));
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.json': 'application/json', '.svg': 'image/svg+xml', '.ttf': 'font/ttf', '.woff2': 'font/woff2', '.png': 'image/png' };

/** Figures that links open, by the name they are served under in /figures/. */
const spot = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
const file = (objects, more) => JSON.stringify({ schema_version: 2, next_id: objects.length + 1, metadata: {}, objects, ...more });
const TRIANGLE = [spot(1, -2, -1), spot(2, 2, -1), spot(3, 0, 1), { id: 4, kind: { type: 'segment', data: { start: 1, end: 2 } } }];
/** A GeoGebra file: a ZIP archive with one entry, stored as it is. */
const ggb = (xml) => {
  const name = Buffer.from('geogebra.xml'), data = Buffer.from(xml), local = Buffer.alloc(30), entry = Buffer.alloc(46), end = Buffer.alloc(22);
  local.writeUInt32LE(0x04034b50, 0); local.writeUInt32LE(data.length, 18); local.writeUInt32LE(data.length, 22); local.writeUInt16LE(name.length, 26);
  entry.writeUInt32LE(0x02014b50, 0); entry.writeUInt32LE(data.length, 20); entry.writeUInt32LE(data.length, 24); entry.writeUInt16LE(name.length, 28);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(1, 8); end.writeUInt16LE(1, 10); end.writeUInt32LE(entry.length + name.length, 12); end.writeUInt32LE(local.length + name.length + data.length, 16);
  return Buffer.concat([local, name, data, entry, name, end]);
};
const FIGURES = {
  'hai điểm.ggb': () => ggb('<geogebra format="5.0"><construction><element type="point" label="A"><coords x="0" y="0" z="1"/></element><element type="point" label="B"><coords x="4" y="0" z="1"/></element><command name="Segment"><input a0="A" a1="B"/><output a0="f"/></command><element type="segment" label="f"/></construction></geogebra>'),
  'triangle.pnm.json': () => file(TRIANGLE, { parameters: [{ name: 'a', value: 1, min: 0, max: 5 }] }),
  'cube.json': () => {
    const corners = [['A', 0, 0, 0], ['B', 2, 0, 0], ['C', 2, 2, 0], ['D', 0, 2, 0], ["C'", 2, 2, 2]].map(([label, x, y, z], i) => ({ id: i + 1, label, kind: { type: 'point', data: { position: { x, y, z } } } }));
    const solids = [...corners, { id: 6, label: 'd', kind: { type: 'line', data: { a: 1, b: 5 } } }, { id: 7, label: 'P', kind: { type: 'plane', data: { a: 1, b: 2, c: 3 } } }, { id: 8, label: 'T', kind: { type: 'cube', data: { a: 1, b: 2, c: 3 } } }];
    const content = "AC' = {AC':3}, ∠(d, P) = {angle(d, P):3}\nV = {volume(T)}, d(C', P) = {distance(C', P)}";
    return file([{ id: 1, kind: { type: 'text', data: { content, position: { x: -3, y: 3 }, live: true, space: true } } }], { solids, next_solid_id: 9 });
  },
  'round.json': () => file([], { solids: [
    { id: 1, label: 'O', kind: { type: 'point', data: { position: { x: -3, y: -2, z: 0 } } } }, { id: 2, label: 'S', kind: { type: 'point', data: { position: { x: -3, y: -2, z: 4 } } } },
    { id: 3, kind: { type: 'frustum', data: { base: 1, top: 2, radius: 1.5, top_radius: 0 } } },
    { id: 4, kind: { type: 'revolution', data: { expression: '1.2 + cos(x)', from: 0, to: 6, degrees: 360, by: 't' } } },
  ], next_solid_id: 5, parameters: [{ name: 't', value: 360, min: 0, max: 360 }] }),
  'mixed.json': () => file(TRIANGLE, { solids: [{ id: 1, kind: { type: 'point', data: { position: { x: 1, y: 1, z: 2 } } } }], next_solid_id: 2 }),
  'broken.json': () => '{ "schema_version": 2, "objects": [',
  'huge.json': () => Buffer.alloc(16 * 1024 * 1024 + 1, ' '),
  'closed.json': () => file(TRIANGLE),
  'lesson.json': () => file(LESSON, { parameters: [{ name: 'k', value: 1, min: 0, max: 3 }] }),
  'ground.json': () => file([...TRIANGLE.map((o) => ({ ...o, label: { 1: 'A', 2: 'B', 3: 'C' }[o.id] })), { id: 5, kind: { type: 'measure', data: { quantity: 'distance', targets: [1, 2] } } },
    { id: 6, kind: { type: 'angle', data: { a: 2, vertex: 1, b: 3 } } }, { id: 7, style: { color: '#fff2a8' }, kind: { type: 'text', data: { content: 'pale', position: { x: 1, y: 1 } } } }], { parameters: [{ name: 'a', value: 1, min: 0, max: 5 }] }),
  'space.json': () => file([{ ...spot(1, -1, -1), label: 'F' }], { next_solid_id: 6, solids: [
    ...[[1, 'P', 1, 0, 1], [2, 'Q', 0, 1.5, 0], [3, 'S', 2, 1, 1]].map(([id, label, x, y, z]) => ({ id, label, hidden: label === 'S', kind: { type: 'point', data: { position: { x, y, z } } } })),
    { id: 4, kind: { type: 'sphere_radius', data: { center: 3, radius: 1 } } },
    { id: 5, label: 'R', kind: { type: 'point_on', data: { object: 4, at: { x: 0, y: -1, z: 0 } } } },
  ] }),
  'named.json': () => file([...TRIANGLE.slice(0, 2).map((o, i) => ({ ...o, label: 'AB'[i] })), { id: 3, label: 'M', kind: { type: 'midpoint', data: { a: 1, b: 2 } } }, { ...spot(4, 0, 1), label: 'C' }]),
  'conic.json': () => file([...FOCUS, { id: 9, kind: { type: 'implicit', data: { expression: CONIC, refs: [['F', 1], ['M', 5], ['H', 7]] } } }, { id: 10, label: 'N', kind: { type: 'point_on', data: { curve: 9, parameter: 0, near: { x: 0, y: -1.4 } } } }]),
  'area.json': () => file([{ id: 1, label: 'f', kind: { type: 'function', data: { expression: 'f(x) = x^2' } } }, { ...spot(2, 3, -1), label: 'B' },
    { id: 3, label: 'S', kind: { type: 'graph_area', data: { function: 1, from: '0', to: 'x(B)', sum: { rule: 'upper', parts: 'n' }, refs: [['B', 2]] } } },
    { id: 4, kind: { type: 'text', data: { content: 'S is {S:3}', live: true, position: { x: -4, y: 2 } } } }, { id: 5, label: 'g', kind: { type: 'function', data: { expression: 'g(x) = x - 1' } } },
    { id: 6, label: 'T', kind: { type: 'graph_area', data: { function: 5, from: '-1', to: '2', area: true } } }], { parameters: [{ name: 'n', value: 6, min: 1, max: 12, step: 1 }] }),
  'veiled.json': () => file([spot(1, -2, -1), spot(2, 2, -1), spot(3, -2, -.97), spot(4, 2, -.97), { id: 5, hidden: true, kind: { type: 'segment', data: { start: 1, end: 2 } } }, { id: 6, kind: { type: 'segment', data: { start: 3, end: 4 } } }, spot(7, 0, 1)]),
  'octant.json': () => globe([0, 0], [1, 0], [0, 1]),
  'octant-formula.json': () => globe([0, 0], [1, 0], [0, 1]).replace(/"content":"[^"]*"/, () => `"math":true,"content":${JSON.stringify('$\\frac{A + B + C}{2} = \\val{(∠CAB + ∠ABC + ∠BCA)/2}$')}`),
  'slid.json': () => globe([0, 0], [1, 0], [0, 1], { parameters: [{ name: 'a', value: 1, min: 0, max: 5 }] }),
  'south.json': () => globe([0, 0], [2.6, -.4], [-.3, -.7]),
  'pole.json': () => globe([0, 0], [40, 0], [0, 1]),
  'dandelin.json': () => readFileSync(new URL('../examples/dandelin.pnm.json', import.meta.url)),
};
/** A triangle on the sphere with its angles, and a text that adds them up. */
const globe = (a, b, c, more) => file([...[a, b, c].map(([x, y], i) => ({ ...spot(i + 1, x, y), label: 'ABC'[i] })), { id: 4, kind: { type: 'polygon', data: { vertices: [1, 2, 3] } } },
  ...[[2, 1, 3], [3, 2, 1], [1, 3, 2]].map(([a, vertex, b], i) => ({ id: 5 + i, kind: { type: 'angle', data: { a, vertex, b } } })),
  { id: 8, kind: { type: 'text', data: { content: 'A + B + C = {∠BAC + ∠ABC + ∠ACB}', live: true, position: { x: -1.6, y: 1.2 } } } }], { geometry: { family: 'spherical', model: 'sphere' }, ...more });
/** All that hangs on one slider: a graph with a point and a tangent, a multiple of a vector, a region and a text. */
const arrow = (id, start, end) => ({ id, style: { arrow: true }, kind: { type: 'segment', data: { start, end } } });
/** The focus F, the directrix x = -2 and a point M with its foot H, for the conic with the eccentricity MF : MH. */
const FOCUS = [{ ...spot(1, 0, 0), label: 'F' }, { ...spot(2, -2, -1.5), hidden: true }, { ...spot(3, -2, 1.5), hidden: true }, { id: 4, kind: { type: 'line', data: { start: 2, end: 3 } } }, { ...spot(5, 1, 1.5), label: 'M' },
  { id: 6, hidden: true, kind: { type: 'perpendicular', data: { through: 5, reference: 4 } } }, { id: 7, label: 'H', kind: { type: 'intersection', data: { first: 4, second: 6, index: 0 } } },
  // With this corner the middle of the points is the origin.
  { ...spot(8, 2, -1.5), hidden: true }];
const CONIC = 'x^2 + y^2 = (MF/MH)^2*(x + 2)^2';
const inequality = (id, expression) => ({ id, kind: { type: 'implicit', data: { expression } } });
const LESSON = [
  { id: 1, kind: { type: 'function', data: { expression: 'k*x^2/2' } } }, { id: 2, label: 'P', kind: { type: 'point_on', data: { curve: 1, parameter: 1 } } },
  { id: 3, kind: { type: 'tangent_at', data: { point: 2 } } },
  spot(4, -3, -1), spot(5, -3, 0), arrow(6, 4, 5), { id: 7, label: 'Q', kind: { type: 'dilate', data: { point: 5, center: 4, factor: 1, by: 'k' } } }, arrow(8, 4, 7),
  inequality(9, 'y <= k - 3'), { id: 10, kind: { type: 'text', data: { content: 'k = {k}, y = {y(P)}', position: { x: -1, y: -3 }, live: true } } },
];

/** What the pages asked for, and what the second half of the engine's code waits for (when that fails, the line is cut). */
const traffic = { asked: [], hold: null };

function serve() {
  const server = createServer((request, response) => {
    traffic.asked.push(request.url);
    const { pathname, searchParams } = new URL(request.url, 'http://x');
    const path = decodeURIComponent(pathname);
    // A long page of another site around a frame.
    if (path === '/around') {
      const [width, height] = (searchParams.get('size') ?? '800x600').split('x');
      response.writeHead(200, { 'content-type': 'text/html' }).end(`<!doctype html><title>around</title><style>body { margin: 0; height: 4000px }</style><iframe src="${searchParams.get('frame').replaceAll('&', '&amp;')}" style="border: 0; width: ${width}px; height: ${height}px${searchParams.has('hidden') ? '; display: none' : ''}"></iframe>`);
      return;
    }
    if (path.startsWith('/figures/')) {
      const figure = FIGURES[path.slice(9)];
      response.writeHead(figure ? 200 : 404, { 'content-type': 'application/json', ...(path.endsWith('closed.json') ? {} : { 'access-control-allow-origin': '*' }) }).end(figure?.());
      return;
    }
    if (path === '/empty') { response.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>empty</title>'); return; }
    let file = resolve(dist, `.${path}`);
    if (file !== dist && !file.startsWith(dist + sep)) { response.writeHead(403).end(); return; }
    if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
    if (!existsSync(file)) { response.writeHead(404).end(); return; }
    response.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' });
    const body = readFileSync(file), half = traffic.hold && file.endsWith('.wasm') ? body.length >> 1 : 0;
    if (!half) { response.end(body); return; }
    response.write(body.subarray(0, half));
    traffic.hold.then(() => response.end(body.subarray(half)), () => response.destroy());
  });
  return new Promise((done) => server.listen(0, '127.0.0.1', () => done(server)));
}

function findBrowser() {
  const candidates = [
    process.env.BROWSER_PATH,
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ];
  const found = candidates.find((path) => path && existsSync(path));
  if (!found) throw new Error('No Chrome or Edge found; set BROWSER_PATH');
  return found;
}

async function launch() {
  const profile = mkdtempSync(join(tmpdir(), 'pnm-ui-'));
  const child = spawn(findBrowser(), [
    '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
    '--no-first-run', '--no-default-browser-check', '--window-size=1280,860',
    // The browser's own extensions write errors into the page, which the tests would take for the app's.
    '--disable-extensions', '--disable-component-extensions-with-background-pages', '--disable-sync',
    // A runner without a graphics card still has WebGL then, for the test that asks for it.
    '--enable-unsafe-swiftshader',
    // A tab the browser takes to be out of sight gets no animation frames, and the app lives on them.
    '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows',
    ...(process.env.CI ? ['--no-sandbox'] : []), 'about:blank',
  ], { stdio: 'ignore' });
  const portFile = join(profile, 'DevToolsActivePort');
  for (let i = 0; i < 150 && !(existsSync(portFile) && readFileSync(portFile, 'utf8').includes('\n')); i++) await sleep(100);
  const port = readFileSync(portFile, 'utf8').split('\n')[0];
  let page;
  for (let i = 0; i < 100 && !page; i++) {
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    page = targets.find((target) => target.type === 'page');
    if (!page) await sleep(100);
  }
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((done, fail) => { socket.onopen = done; socket.onerror = () => fail(new Error('DevTools connection failed')); });
  let next = 0;
  const waiting = new Map();
  const listeners = [];
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id === undefined) { for (const listener of listeners) listener(message.method, message.params); return; }
    if (!waiting.has(message.id)) return;
    const { done, fail } = waiting.get(message.id);
    waiting.delete(message.id);
    if (message.error) fail(new Error(message.error.message)); else done(message.result);
  };
  // Nothing may hang the run: a command with no answer within a minute is a failure.
  const send = (method, params = {}) => new Promise((done, fail) => {
    const id = ++next;
    const timer = setTimeout(() => { waiting.delete(id); fail(new Error(`no answer to ${method}`)); }, 60000);
    waiting.set(id, { done: (value) => { clearTimeout(timer); done(value); }, fail: (error) => { clearTimeout(timer); fail(error); } });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const close = async () => {
    const exited = new Promise((done) => child.once('exit', done));
    try { await send('Browser.close'); } catch { child.kill(); }
    await Promise.race([exited, sleep(5000)]);
    child.kill();
    try { rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { /* the OS cleans its temp folder */ }
  };
  return { send, on: (listener) => listeners.push(listener), close };
}

/** What a person does to the page. */
function driver(browser, origin) {
  const { send } = browser;
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  const until = async (expression, what, timeout = 15000) => {
    const end = Date.now() + timeout;
    for (;;) {
      const value = await evaluate(expression);
      if (value) return value;
      if (Date.now() > end) throw new Error(`Timed out waiting for ${what}`);
      await sleep(80);
    }
  };
  const mouse = (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, ...extra });
  /** While the plane turns into space or back the app takes nothing. */
  const turned = () => until(`!document.querySelector('.app-shell.passing')`, 'the view to have changed');
  const click = async (x, y, button = 'left') => {
    await turned();
    await mouse('mouseMoved', x, y);
    await mouse('mousePressed', x, y, { button, clickCount: 1 });
    await mouse('mouseReleased', x, y, { button, clickCount: 1 });
    await sleep(120);
  };
  const drag = async (from, to) => {
    await turned();
    await mouse('mouseMoved', ...from);
    await mouse('mousePressed', ...from, { button: 'left', clickCount: 1 });
    for (let i = 1; i <= 8; i++) await mouse('mouseMoved', from[0] + ((to[0] - from[0]) * i) / 8, from[1] + ((to[1] - from[1]) * i) / 8, { button: 'left', buttons: 1 });
    await mouse('mouseReleased', ...to, { button: 'left', clickCount: 1 });
    await sleep(150);
  };
  const CODES = { Escape: 27, Delete: 46, Enter: 13, Tab: 9, End: 35, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 };
  /** `key('p')`, `key('z', 'ctrl')`, `key('Delete')`. */
  const key = async (name, ...held) => {
    await turned();
    const modifiers = (held.includes('ctrl') ? 2 : 0) | (held.includes('shift') ? 8 : 0);
    const printable = name.length === 1;
    const code = printable ? name.toUpperCase().charCodeAt(0) : CODES[name];
    const event = { modifiers, key: name, code: printable ? `Key${name.toUpperCase()}` : name, windowsVirtualKeyCode: code };
    await send('Input.dispatchKeyEvent', { type: printable && !modifiers ? 'keyDown' : 'rawKeyDown', ...(printable && !modifiers ? { text: name } : {}), ...event });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
    await sleep(120);
  };
  /** Holds a key until it has come `times` times, as a key that is held repeats itself. */
  const hold = async (name, times, ...held) => {
    const event = { key: name, code: name, windowsVirtualKeyCode: CODES[name], modifiers: held.includes('shift') ? 8 : 0 };
    for (let k = 0; k < times; k++) { await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', autoRepeat: k > 0, ...event }); await sleep(30); }
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
  };
  const type = (text) => send('Input.insertText', { text });
  /** Clicks the middle of the first visible element matching `selector` (and containing `text`), once it stands still. */
  const press = async (selector, text = '') => {
    await turned();
    const at = await until(`(async () => {
      for (const node of document.querySelectorAll(${JSON.stringify(selector)})) {
        const box = node.getBoundingClientRect();
        if (!box.width || node.disabled || !node.textContent.includes(${JSON.stringify(text)})) continue;
        // On a slow machine a panel that slides in would have carried it away before the click arrives.
        await new Promise((done) => requestAnimationFrame(() => setTimeout(() => requestAnimationFrame(done), 50)));
        const now = node.getBoundingClientRect();
        if (Math.abs(now.x - box.x) > 1 || Math.abs(now.y - box.y) > 1) return null;
        return [now.x + now.width / 2, now.y + now.height / 2];
      }
      return null;
    })()`, `${selector} ${text}`);
    await click(...at);
  };
  /** The app comes without its loading circle, which has a test of its own. */
  const load = async (path = '/') => {
    await send('Page.navigate', { url: origin + (path === '/' ? '/?skip' : path) });
    await send('Page.bringToFront'); // the browser may have opened a tab of its own over ours
    await sleep(200);
    await until(`document.readyState === 'complete'`, 'the page to load');
  };
  /** The draft the app saved, i.e. the document as it really is. */
  const draft = () => evaluate(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')`);
  const objects = async () => (await draft())?.objects ?? [];
  const untilDraft = async (test, what) => {
    const end = Date.now() + 8000;
    for (;;) {
      const list = await objects();
      if (test(list)) return list;
      if (Date.now() > end) throw new Error(`Timed out waiting for ${what}: ${JSON.stringify(list).slice(0, 600)}`);
      await sleep(100);
    }
  };
  return { origin, send, evaluate, until, click, drag, key, hold, type, press, load, draft, objects, untilDraft };
}

const kinds = (list) => list.map((object) => object.kind.type).join(',');
/** Waits for the plane to finish bending and the camera to come to rest. */
const bent = async (page) => {
  await page.until(`!document.querySelector('.bend-panel.moving')`, 'the plane to finish bending');
  await page.until(`(async () => { const zoom = () => document.body.innerText.match(/\\d+%/)?.[0]; const before = zoom(); await new Promise((done) => setTimeout(done, 600)); return before === zoom(); })()`, 'the view to settle');
};
/** What the flat canvas or the 3D view shows, as one canvas in its place: it is made of canvases that lie over each other. */
const drawn = (view = '.geometry-canvas', frame = 'window') => `(() => {
  const front = ${frame}.document.querySelector('${view}'), whole = document.createElement('canvas');
  whole.width = front.width; whole.height = front.height;
  const context = whole.getContext('2d');
  for (const layer of front.parentElement.querySelectorAll('canvas')) if (layer.style.display !== 'none') context.drawImage(layer, 0, 0, whole.width, whole.height);
  Object.defineProperties(whole, { clientWidth: { value: front.clientWidth }, clientHeight: { value: front.clientHeight } });
  whole.getBoundingClientRect = () => front.getBoundingClientRect();
  return whole;
})()`;
/** Waits until nothing in the 3D view moves any more: what is new there cannot be picked before. */
const still3d = async (page) => {
  await page.until(`!document.querySelector('.app-shell.passing') && document.getAnimations().every((a) => a.playState !== 'running')`, 'the page to come to rest');
  await page.until(`(async () => { const before = ${drawn('.space3d')}.toDataURL(); await new Promise((done) => setTimeout(done, 400)); return before === ${drawn('.space3d')}.toDataURL(); })()`, 'the 3D view to come to rest');
};
/** Waits until nothing on the canvas moves any more. */
const still = (page) => page.until(`(async () => { const before = ${drawn()}.toDataURL(); await new Promise((done) => setTimeout(done, 700)); return before === ${drawn()}.toDataURL(); })()`, 'the drawing to come to rest', 20000);
/** Where a place of the flat plane is on the screen. */
const onScreen = (page, x, y) => page.evaluate(`(() => {
  const box = document.querySelector('canvas[aria-label="Geometry construction canvas"]').getBoundingClientRect(), scale = 52 * parseInt(document.body.innerText.match(/(\\d+)%/)[1]) / 100;
  return [box.x + box.width / 2 + ${x} * scale, box.y + box.height / 2 - ${y} * scale];
})()`);
/** Where a place is on the screen when the picture stands in the middle between the tools and the panel; a flat one has its zoom, one in space
 * is counted in pixels with `size` 1. */
const amid = (page, x, y, size = null) => page.evaluate(`(() => {
  const dock = document.querySelector('.dock'), scale = ${size} ?? .52 * parseInt(document.querySelector('.zoom-pill > span').textContent);
  return [innerWidth / 2 + ${x} * scale, (dock.offsetTop + dock.offsetHeight + document.getElementById('bend-panel').offsetTop) / 2 - ${y} * scale];
})()`);
/** The creases that are folds. */
const creases = (page) => page.evaluate(`eng.snapshot().objects.filter((o) => o.kind.type === 'fold').map((o) => ({ id: o.id, how: o.kind.data.conditions.map((c) => c.type).join(' '), crease: [...eng.crease(o.id)] }))`);
/** Unfolds the examples in the menu, which is open, and the folder that this one is in, and brings it into view. */
const findExample = async (page, title) => {
  const row = `[...document.querySelectorAll('#menu-examples [role="menuitem"]')].find((item) => item.textContent.includes(${JSON.stringify(title)}))`;
  const still = () => page.until(`(() => { const list = document.querySelector('#menu-examples'); return list && !list.getAnimations({ subtree: true }).length; })()`, 'the examples to unfold');
  await page.evaluate(`[...document.querySelectorAll('[role="menuitem"]')].find((item) => item.textContent.includes('Examples')).scrollIntoView({ block: 'center' })`);
  await page.press('[role="menuitem"]', 'Examples');
  await still();
  for (const folder of await page.evaluate(`[...document.querySelectorAll('#menu-examples .geo-head b')].map((name) => name.textContent)`)) {
    if (await page.evaluate(`!!${row}`)) break;
    await page.evaluate(`[...document.querySelectorAll('#menu-examples .geo-head')].find((head) => head.textContent.includes(${JSON.stringify(folder)})).scrollIntoView({ block: 'center' })`);
    await page.press('#menu-examples .geo-head', folder);
    await still();
  }
  await page.evaluate(`${row}.scrollIntoView({ block: 'center' })`);
};
/** Opens an example from the menu, one of folding unless told otherwise. */
const example = async (page, title, view, paper = true) => {
  await start(page);
  await page.press('button[aria-label="Menu"]');
  await findExample(page, title);
  await page.press('[role="menuitem"]', title);
  await page.until(`!!document.querySelector('.paper-pick') === ${paper} && !!document.querySelector('button[aria-label="Switch to ${view === '2D' ? '3D' : '2D'}"]')`, `${title} in ${view}`);
};
/** A square sheet of paper with corners at ±4, and what the hand does on it with the tool of one of the seven axioms. `at` is where a
 * place of it is on the screen. */
const sheet = async (page, nth = 2) => {
  await start(page);
  await choose(page, 'Origami');
  await page.until(`!!document.querySelector('.paper-pick') && !document.querySelector('.geo-list') && !!window.eng`, 'the sheet of paper');
  /** Takes the tool of an axiom. */
  const by = async (n) => { await page.key(n === 1 ? 'f' : String(n)); await page.until(`document.querySelector('.fold-said:last-of-type')?.textContent === 'O${n}'`, `the tool O${n}`); };
  await by(nth);
  await still(page);
  // It stands a little higher than in the middle, for what is said of a fold to have room under it.
  const at = async (x, y) => { const [u, v] = await amid(page, x, y); return [u, v - 8]; };
  const folds = () => creases(page);
  /** The points by their names, in the order they were made in. */
  const points = () => page.evaluate(`(() => { const all = eng.point_positions(), rows = []; for (let i = 0; i < all.length; i += 3) rows.push([all[i], all[i + 1], all[i + 2]]); return Object.fromEntries(rows.sort((a, b) => a[0] - b[0]).map(([id, x, y]) => [eng.snapshot().objects.find((o) => o.id === id).label ?? 'P' + id, [x, y]])); })()`);
  return {
    at, by, folds, points,
    tap: async (x, y) => page.click(...await at(x, y)),
    drag: async (from, to) => page.drag(await at(...from), await at(...to)),
    said: () => page.evaluate(`document.querySelector('.fold-said:last-of-type')?.textContent ?? ''`),
    /** The creases a gesture leaves, `count` of them. The first brings the slider, and the sheet makes room for it. */
    fold: async (count, act, rest = true) => {
      const before = (await folds()).length;
      await act();
      const now = await folds();
      expect(now.length === before + count, `${now.length - before} creases came of a fold, not ${count}: ${JSON.stringify(now.slice(before))}, ${await page.evaluate(`document.querySelector('.hint').textContent`)}`);
      if (!before && count && rest) await still(page);
      return now.slice(before);
    },
  };
};
/** Takes another sheet from the panel, which has them folded away. */
const takeSheet = async (page, name) => {
  if (await page.evaluate(`document.querySelector('.paper-pick').getAttribute('aria-expanded') !== 'true'`)) {
    await page.press('.paper-pick');
    await still(page);
  }
  await page.press('.papers button', name);
};
/** The parts of the paper as they are seen from above: how large each is, and whether its back is up. */
const faces = (page) => page.evaluate(`(() => { const all = eng.folded_view(), out = []; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0) { const ring = [...all.slice(i + 6, i + 4 + all[i + 3])]; let area = 0; for (let k = 0; k < ring.length; k += 2) { const n = (k + 2) % ring.length; area += (ring[k] * ring[n + 1] - ring[n] * ring[k + 1]) / 2; } out.push({ area: Math.abs(area), back: all[i + 2] === 1 }); } return out; })()`);
/** Folds a sheet to a quarter, the corner C staying where it is, and leaves it so. */
const quarter = async (page, paper) => {
  await page.press('.fold-bar button', 'Keep folded');
  for (const [from, to, count] of [[[-4, -4], [-4, 4], 1], [[-4, 4], [4, 4], 2]]) {
    await paper.fold(1, () => paper.drag(from, to));
    await page.until(`JSON.parse(eng.kept_paper())?.folds.length === ${count} && document.querySelector('.paper-fold b')?.textContent === '1.00'`, `the paper to stay folded ${count} times`);
    await still(page);
  }
};
/** Types a formula and enters it. */
const plotted = async (page, text) => {
  if (!await page.evaluate(`!!document.querySelector('input[aria-label="Function formula"]')`)) await pick(page, 'Point, line or slider');
  await page.until(`!!document.querySelector('input[aria-label="Function formula"]')`, 'the formula bar');
  await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Function formula"]'); box.focus(); box.select(); })()`);
  await page.type(text);
  await page.key('Enter');
};
/** The mirror image of a place across a crease. */
const across = ([a, b, d], [x, y]) => { const k = 2 * (a * x + b * y - d); return [x - k * a, y - k * b]; };
const near = (a, b, by = 1e-9) => Math.hypot(a[0] - b[0], a[1] - b[1]) < by;
const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
/** Opens a document as the draft from last time. */
const openDraft = async (page, geometry, objects, next = objects.length + 1) => {
  await page.load('/empty');
  await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(JSON.stringify({ schema_version: 2, next_id: next, metadata: {}, objects, geometry }))})`);
  await page.load('/');
  await page.press('button.origin');
  await page.until(`!document.querySelector('.landing')`, 'the canvas');
};
const expect = (condition, message) => { if (!condition) throw new Error(message); };

/** The address of the app opening a figure of this server; the figure comes from another site (localhost, not 127.0.0.1). */
const link = (page, figure, more = '') => `/?src=${encodeURIComponent(/^[a-z]+:/.test(figure) ? figure : `${page.origin.replace('127.0.0.1', 'localhost')}/figures/${encodeURIComponent(figure)}`)}${more}`;
/** The engine as the page names it: under another address it would be another module. */
const engineFile = () => readFileSync(join(dist, 'index.html'), 'utf8').match(/wasm\/pnm_core\.js\?v=\w+/)[0];
/** Runs `act` with the engine of every page within reach as `eng`, and every use of localStorage by the app written down in `stored`. */
const watched = async (page, act) => {
  const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `if (!['/empty', '/around'].includes(location.pathname)) {
    window.stored = [];
    for (const name of ['getItem', 'setItem', 'removeItem']) {
      const real = Storage.prototype[name];
      Storage.prototype[name] = function (...a) { window.stored.push(name + ' ' + a[0]); return real.apply(this, a); };
    }
    window.told = 0;
    import(location.origin + '/${engineFile()}').then(({ PnmEngine }) => {
      const { snapshot, to_json } = PnmEngine.prototype;
      PnmEngine.prototype.snapshot = function () { window.eng = this; return snapshot.call(this); };
      PnmEngine.prototype.to_json = function () { window.told++; return to_json.call(this); };
    });
  }` });
  try { await act(); } finally { await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier }); }
};
/** Waits for the figure of a link to be open and at rest; `frame` is where the app runs. */
const opened = async (page, frame = 'window') => {
  await page.until(`!!${frame}.eng && !${frame}.document.querySelector('.canvas-overlay') && ${frame}.eng.snapshot().objects.length > 0`, 'the figure of the link');
  await page.until(`(async () => { const before = ${drawn('.geometry-canvas', frame)}.toDataURL(); await new Promise((done) => setTimeout(done, 500)); return before === ${drawn('.geometry-canvas', frame)}.toDataURL(); })()`, 'the figure to come to rest', 20000);
};
/** Picks a tool in the command palette. */
const pick = async (page, name) => {
  await page.evaluate('document.activeElement?.blur()');
  await page.key('k', 'ctrl');
  await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
  await page.type(name);
  await page.key('Enter');
  await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
};
/** Opens a document of `list` with the sliders `parameters` as the draft from last time. */
const lesson = async (page, list, parameters = []) => {
  await page.load('/empty');
  await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file(list, { parameters }))})`);
  await page.load('/');
  await page.press('button.origin');
  await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
  await still(page);
};
/** Where the point `id` is, `null` when it is not defined. */
const at = (page, id) => page.evaluate(`(() => { const p = eng.point_positions(); for (let i = 0; i < p.length; i += 3) if (p[i] === ${id}) return [p[i + 1], p[i + 2]]; return null; })()`);
/** Whether the point `id` is on the conic of `CONIC`. */
const follows = async (page, id) => {
  const [m, h, p] = await Promise.all([5, 7, id].map((of) => at(page, of)));
  return !!p && Math.abs(Math.hypot(...p) - Math.hypot(...m) / Math.abs(m[0] - h[0]) * Math.abs(p[0] + 2)) < 1e-9;
};
/** The slope of the line `id`, as JavaScript in the page; NaN when it is not defined. */
const SLOPE = (id) => `(() => { const s = eng.straight_geometries(); for (let i = 0; i < s.length; i += 7) if (s[i] === ${id}) return s[i + 4] / s[i + 3]; return NaN; })()`;
/** How many pixels round each place of the page are lit by strokes, and how many are the red of a cross. */
const textured = async (page, places) => {
  const { data } = await page.send('Page.captureScreenshot', { format: 'png' });
  return page.evaluate(`(async () => {
    const image = await createImageBitmap(await (await fetch('data:image/png;base64,${data}')).blob()), canvas = new OffscreenCanvas(image.width, image.height), context = canvas.getContext('2d');
    context.drawImage(image, 0, 0);
    return ${JSON.stringify(places)}.map(([x, y]) => {
      const p = context.getImageData(Math.round(x) - 18, Math.round(y) - 18, 36, 36).data, found = { strokes: 0, red: 0 };
      for (let i = 0; i < p.length; i += 4) if (p[i] > 70) { if (p[i] > 1.7 * p[i + 1] && p[i] > 1.7 * p[i + 2]) found.red++; else found.strokes++; }
      return found;
    });
  })()`);
};
/** Has the page write down in `written` what its canvas says, from the next frame on. */
const WRITTEN = `(() => { window.written = new Set(); const plain = CanvasRenderingContext2D.prototype.fillText; CanvasRenderingContext2D.prototype.fillText = function (text, ...more) { window.written.add(text); return plain.call(this, text, ...more); }; })()`;
/** Runs `act` with what every page draws written down: in `words`, where each word was last drawn, how wide it is and in which ink,
 *  and in `equator` the middle and the radius of the dashed circle of the flat sphere. */
const inked = async (page, act) => {
  const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `if (!['/empty', '/around'].includes(location.pathname)) {
    window.words = {};
    const { fillText, arc, setLineDash, beginPath, moveTo, lineTo, stroke } = CanvasRenderingContext2D.prototype;
    // All of it goes through Canvas 2D, as on a machine without a graphics card: nothing is drawn unseen.
    const { getContext } = HTMLCanvasElement.prototype;
    HTMLCanvasElement.prototype.getContext = function (kind, ...more) { return kind === 'webgl2' ? null : getContext.call(this, kind, ...more); };
    let last = null;
    // What the last frame stroked on the figure: its lines as [[x, y], ...] and the radii of its arcs.
    window.strokes = [];
    let frame = null, path = { lines: [], arcs: [] };
    Object.assign(CanvasRenderingContext2D.prototype, {
      beginPath() { path = { lines: [], arcs: [] }; return beginPath.call(this); },
      moveTo(x, y) { path.lines.push([[x, y]]); return moveTo.call(this, x, y); },
      lineTo(x, y) { if (!path.lines.length) path.lines.push([]); path.lines.at(-1).push([x, y]); return lineTo.call(this, x, y); },
      stroke(...a) {
        if (!a.length && this.canvas.classList?.contains('geometry-canvas')) {
          if (frame !== document.timeline.currentTime) { frame = document.timeline.currentTime; window.strokes = []; }
          window.strokes.push(path);
        }
        return stroke.apply(this, a);
      },
      fillText(text, x, y, ...more) { window.words[text] = { x, y, width: this.measureText(text).width, ink: this.fillStyle }; return fillText.call(this, text, x, y, ...more); },
      arc(...a) { last = a; path.arcs.push(a[2]); return arc.apply(this, a); },
      setLineDash(dash) { if (dash.join() === '5,6' && last) window.equator = { x: last[0], y: last[1], r: last[2] }; return setLineDash.call(this, dash); },
    });
  }` });
  try { await watched(page, act); } finally { await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier }); }
};
/** What the keyboard is at: the name of the point with the ring, or `out` when it has left the canvas; and what a reader was told. */
const KEYBOARD = `
  window.onCanvas = () => document.activeElement?.tagName === 'CANVAS';
  window.spoken = () => document.querySelector('p[role="status"]')?.textContent ?? '';
  window.chosen = () => !onCanvas() ? 'out' : ((document.querySelector('p[role="status"]') ?? document.querySelector('.hint')).textContent.match(/^(?:Point (?:on )?)?([A-Z]) ·/) ?? [])[1];
`;
/** The contrast of an ink (as CSS writes it) on a ground `[r, g, b]`, as WCAG has it. */
const contrast = (ink, ground) => {
  const [r, g, b, a = 1] = ink.startsWith('#') ? [1, 3, 5].map((at) => parseInt(ink.slice(at, at + 2), 16)) : ink.match(/[\d.]+/g).map(Number);
  const light = (rgb) => rgb.map((v) => (v / 255 <= .04045 ? v / 255 / 12.92 : ((v / 255 + .055) / 1.055) ** 2.4)).reduce((sum, v, i) => sum + v * [.2126, .7152, .0722][i], 0);
  const [one, other] = [light([r, g, b].map((v, i) => v * a + ground[i] * (1 - a))), light(ground)];
  return (Math.max(one, other) + .05) / (Math.min(one, other) + .05);
};
/** Moves the slider `name` to a part of its way. In a frame it is only there once the mouse has been at the foot. */
const slide = async (page, name, part) => {
  if (await page.evaluate(`document.documentElement.hasAttribute('data-embed')`)) await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 20, y: await page.evaluate('innerHeight - 12') });
  await page.click(...await page.evaluate(`(() => { const b = document.querySelector('input[type="range"][aria-label="Parameter ${name}"]').getBoundingClientRect(), r = 8; return [b.x + r + (b.width - 2 * r) * ${part}, b.y + b.height / 2]; })()`));
};
/** Where a place of the triangle is on the screen, framed as the app frames it on opening (its middle is the origin). */
const framed = (page, x, y, frame = 'window') => page.evaluate(`(() => {
  const { width, height: whole } = ${frame}.document.querySelector('canvas[aria-label="Geometry construction canvas"]').getBoundingClientRect();
  // Embedded, the sliders and the buttons take the bottom.
  const height = Math.min(whole, ...[...${frame}.document.querySelectorAll('html[data-embed] :is(.params, .zoom-pill)')].map((e) => e.offsetTop));
  const scale = 52 * Math.min(2.5, Math.max(.25, Math.min(width / (4 * 52 * 1.5), height / (2 * 52 * 1.5))));
  return [width / 2 + ${x} * scale, height / 2 - ${y} * scale];
})()`);
const place = (page, id, frame = 'window') => page.evaluate(`(() => { const { x, y } = ${frame}.eng.snapshot().objects.find((o) => o.id === ${id}).kind.data.position; return x.toFixed(3) + ',' + y.toFixed(3); })()`);
/** A draft from last time: one point far off, which no link has. */
const LAST = file([spot(1, 7, 7)]);
const withDraft = async (page) => {
  await page.load('/empty');
  await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(LAST)})`);
};
/** The draft as it is once no page of the app is open any more. */
const draftLeft = async (page) => { await page.load('/empty'); return page.evaluate(`localStorage.getItem('pnm-autosave')`); };

/** A document of about `count` objects (half points, the rest segments and circles) in the given geometry. */
function scene(count, geometry) {
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  // A Cayley–Klein chart with K < 0 ends at its absolute, so its points stay well inside it.
  const spread = geometry ? 0.7 : 9;
  const objects = [];
  const points = Math.max(2, Math.floor(count / 2));
  for (let i = 1; i <= points; i++) objects.push({ id: i, kind: { type: 'point', data: { position: { x: (random() - .5) * 2 * spread * 1.6, y: (random() - .5) * 2 * spread } } } });
  // One is in the middle of the canvas in every model, where it can be taken hold of.
  objects[0].kind.data.position = { x: 0, y: 0 };
  for (let i = 1; i < points && objects.length < count; i++) {
    const id = objects.length + 1;
    objects.push({ id, kind: i % 3 === 2 ? { type: 'circle', data: { center: i, through: i + 1 } } : { type: 'segment', data: { start: i, end: i + 1 } } });
  }
  return JSON.stringify({ schema_version: 2, next_id: objects.length + 1, metadata: {}, objects, ...(geometry ? { geometry } : {}) });
}

/** Frame times of real interactions: the same scene in the flat plane and in Cayley–Klein planes, three as charts and two with true angles. */
async function benchInteract(page, count) {
  const ck = (k1, k2, model = 'chart') => ({ family: 'cayley_klein', model: `cayley_klein_${model}`, signature: { k1, k2 } });
  const planes = [['Euclidean', null], ['Galilean', ck(0, 0)], ['de Sitter', ck(-1, -1)], ['Co-Euclidean', ck(1, 0)], ['de Sitter, true angles', ck(-1, -1, 'conformal')], ['Co-Euclidean, true angles', ck(1, 0, 'conformal')]];
  const show = (t) => `${t.p50.toFixed(1)} / ${t.p90.toFixed(1)} / ${t.worst.toFixed(1)}`;
  console.log(`bench-interact · ${count} objects · frame ms as median / p90 / worst (16.7 is one frame at 60 Hz)`);
  for (const [name, geometry] of planes) {
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(scene(count, geometry))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    await sleep(2500);
    const row = { };
    row.hover = await frames(page, () => glide(page, 60, (i) => [300 + i * 11, 200 + (i % 7) * 40]));
    row.pan = await frames(page, async () => { await press(page, 'mousePressed', 1150, 120); await glide(page, 60, (i) => [1150 - i * 6, 120 + i * 2], { button: 'left', buttons: 1 }); await press(page, 'mouseReleased', 790, 240); });
    await sleep(400);
    await page.key('c');
    await page.click(640, 300);
    row.preview = await frames(page, () => glide(page, 60, (i) => [640 + Math.cos(i / 5) * (60 + i * 3), 300 + Math.sin(i / 5) * (40 + i)]));
    await page.key('Escape'); await page.key('Escape'); await page.key('v');
    await sleep(400);
    const middle = await page.evaluate('[innerWidth / 2, innerHeight / 2]');
    row.drag = await frames(page, async () => { await press(page, 'mousePressed', ...middle); await glide(page, 60, (i) => [middle[0] + 60 * Math.sin(i / 9), middle[1] + 40 * Math.sin(i / 6)], { button: 'left', buttons: 1 }); await press(page, 'mouseReleased', ...middle); });
    await sleep(400);
    const slider = await page.evaluate(`(() => { const e = document.querySelector('${geometry ? '.time-row input' : 'input[aria-label="Curvature K"]'}'); if (!e) return null; const b = e.getBoundingClientRect(); return [b.left, b.right, b.top + b.height / 2]; })()`);
    if (slider) {
      const [left, right, y] = slider, x0 = left + (right - left) * .45;
      row.slider = await frames(page, async () => { await press(page, 'mousePressed', x0, y); await glide(page, 60, (i) => [x0 + (right - left) * .1 * Math.sin(i / 8), y], { button: 'left', buttons: 1 }); await press(page, 'mouseReleased', x0, y); });
      await sleep(600);
    }
    console.log(`bench-interact · ${name.padEnd(13)} ${Object.entries(row).map(([k, t]) => `${k} ${show(t)}`).join(' · ')}`);
  }
}

/** How long the app takes to open with a draft of `count` objects: from navigating to it until the landing page has
 * gone, the origin clicked as soon as it can be. The first visit has nothing cached; the JS heap is read after it,
 * since later visits leave the earlier pages in the browser's back/forward cache. */
async function benchOpen(page, count) {
  const times = [];
  let heap = 0;
  for (let run = 0; run < 3; run++) {
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); ${count ? `localStorage.setItem('pnm-autosave', ${JSON.stringify(scene(count, null))})` : ''}`);
    const t0 = Date.now();
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas', 60000);
    times.push(((Date.now() - t0) / 1000).toFixed(1));
    if (run) continue;
    await sleep(2000);
    await page.send('HeapProfiler.collectGarbage');
    heap = (await page.send('Runtime.getHeapUsage')).usedSize / 1048576;
  }
  console.log(`bench-open · ${count} objects · to the canvas: first visit ${times[0]} s, then ${times.slice(1).join(' s and ')} s · JS heap after the first ${heap.toFixed(1)} MB`);
}

async function start(page) {
  // Cleared from a page of the same origin that does not run the app, so nothing saves the draft back.
  await page.load('/empty');
  await page.evaluate('localStorage.clear()');
  await page.load('/');
  await page.press('button.origin');
  await page.until(`!document.querySelector('.landing')`, 'the canvas');
  await sleep(600);
}

/** Records how long each frame of the app takes while `act` runs, from one animation frame to the next. The canvas is not read
 * back in between: that slows the browser's drawing in a way the app never does. Gives the median, 90th percentile
 * and worst frame in milliseconds. */
async function frames(page, act) {
  await page.evaluate(`(() => { window.__dts = []; let last = 0, on = true; const f = (t) => { if (last) window.__dts.push(t - last); last = t; if (on) requestAnimationFrame(f); }; window.__stop = () => { on = false; }; requestAnimationFrame(f); })()`);
  await act();
  return page.evaluate(`(() => { window.__stop(); const d = window.__dts.slice(3).sort((a, b) => a - b); return { p50: d[d.length >> 1], p90: d[Math.floor(d.length * .9)], worst: d[d.length - 1] }; })()`);
}
/** Follows squares of 120 pixels about some places of a view, frame by frame, from `act` until they have come to rest: how bright each is,
 * and what it looks like. */
const trail = async (page, view, places, act) => {
  await page.evaluate(`(() => {
    const front = document.querySelector('${view}'), box = front.getBoundingClientRect(), small = document.createElement('canvas'), at = small.getContext('2d', { willReadFrequently: true });
    small.width = small.height = 120;
    // Each loop writes into its own list and ends with it: on a slow machine the next one can begin before this one has seen the end.
    const trail = window.trail = [];
    const look = ([x, y]) => {
      at.clearRect(0, 0, 120, 120);
      for (const layer of front.parentElement.querySelectorAll('canvas')) if (layer.style.display !== 'none') {
        const s = layer.width / box.width;
        at.drawImage(layer, (x - 60 - box.x) * s, (y - 60 - box.y) * s, 120 * s, 120 * s, 0, 0, 120, 120);
      }
      const d = at.getImageData(0, 0, 120, 120).data;
      let light = 0, print = 0;
      for (let i = 0; i < d.length; i += 4) { const v = (d[i] + d[i + 1] + d[i + 2]) * d[i + 3] / 255; light += v; print = (print * 31 + v) % 1000003; }
      return { light, print };
    };
    window.moved = 0;
    const step = () => { if (window.trail !== trail) return; trail.push(${JSON.stringify(places)}.map(look)); const [was, now] = trail.slice(-2).map((f) => f.map((p) => p.print).join()); if (now !== was) { window.moved = performance.now(); window.movedAt = trail.length; } requestAnimationFrame(step); };
    requestAnimationFrame(step);
  })()`);
  const quiet = 'performance.now() - window.moved > 900 && window.trail.length - window.movedAt > 8';
  await page.until(quiet, 'the picture before to come to rest', 45000);
  await page.evaluate('(() => { window.movedAt -= window.trail.splice(0, window.trail.length - 2).length; window.acted = performance.now(); })()');
  await act();
  // At rest: something has changed, and nothing for a while since, over enough pictures to tell on a slow machine too.
  await page.until(`window.moved > window.acted && ${quiet}`, 'the grid to come to rest', 45000);
  return page.evaluate('(() => { const done = window.trail; window.trail = null; return done; })()');
};
/** When each place has come half of its way, and the largest part of the way that one frame does. */
const ways = (frames) => frames[0].map((_, k) => {
  const v = frames.map((f) => f[k].light), [from, to] = [v[0], v.at(-1)], part = v.map((x) => (x - from) / (to - from));
  return { change: Math.abs(to - from), half: part.findIndex((x) => x > .5), jump: Math.max(...part.map((x, i) => (i ? Math.abs(x - part[i - 1]) : 0))) };
});
const glide = async (page, steps, at, extra = {}) => {
  for (let i = 0; i < steps; i++) { const [x, y] = at(i); await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, ...extra }); await sleep(16); }
};
/** Opens every folder of the list of geometries. */
const openFolders = async (page) => {
  await page.until(`!!document.querySelector('.geo-list')`, 'the list of geometries');
  await page.evaluate(`document.querySelectorAll('.geo-head[aria-expanded="false"]').forEach((head) => head.click())`);
  // They begin to slide open a frame after the click.
  await page.evaluate('new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))');
  await page.until(`!document.querySelector('.geo-head[aria-expanded="false"]') && !document.getAnimations().some((a) => a.playState === 'running' && a.effect?.target?.matches?.('.geo-rows'))`, 'the folders to open');
};
/** Chooses a geometry of the list beside the table of the nine. */
const choose = async (page, name) => {
  if (!(await page.evaluate(`!!document.querySelector('.geo-list')`))) await page.press('button[aria-label="Geometry"]');
  await openFolders(page);
  await page.until(`(() => { const row = [...document.querySelectorAll('.geo-row')].find((n) => n.textContent.includes(${JSON.stringify(name)})); row?.scrollIntoView({ block: 'center' }); return !!row; })()`, `${name} in the list of geometries`);
  await page.press('.geo-row', name);
};
/** Where the unit circle of a normed plane with two points is marked, and what its marks are found with. */
const unitCircle = async (page) => {
  // Two points put on the screen tell where the origin is.
  await page.key('p');
  await page.click(400, 300);
  await page.click(500, 200);
  const [p, q] = (await page.untilDraft((list) => list.length === 4, 'two points')).slice(2).map((o) => o.kind.data.position);
  const unit = 100 / (q.x - p.x), middle = [400 - p.x * unit, 300 + p.y * unit];
  await page.key('z', 'ctrl');
  await page.key('z', 'ctrl');
  await page.key('v');
  /** A press on an empty place: nothing is selected then. */
  const empty = async () => { await page.click(middle[0] - 330, middle[1] - 60); await sleep(900); };
  /** The nearest place from `from` along a direction where something can be taken hold of. */
  const find = async (from, [dx, dy]) => {
    for (let off = 40; off < 330; off += 6) {
      const spot = [from[0] + dx * off, from[1] + dy * off];
      await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: spot[0], y: spot[1] });
      if (await page.evaluate(`new Promise((done) => requestAnimationFrame(() => done(document.querySelector('.geometry-canvas').classList.contains('hovering'))))`)) return [spot[0] + dx * 9, spot[1] + dy * 9];
    }
    throw new Error(`nothing to take hold of from ${from} along ${dx}, ${dy}`);
  };
  return { middle, empty, find };
};
const isFamily = (family) => `JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === '${family}'`;
const press = (page, type, x, y) => page.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });

const A = [420, 430];
const B = [760, 430];

/** Each test starts where the one before it left the document. */
const TESTS = [
  ['places points and joins them', async (page) => {
    await start(page);
    await page.key('p');
    await page.click(...A);
    await page.click(...B);
    await page.key('s');
    await page.click(...A);
    await page.click(...B);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'two points and a segment');
  }],
  ['drags a point, then undoes and redoes it', async (page) => {
    const before = JSON.stringify((await page.objects())[0].kind.data.position);
    await page.key('v');
    await page.drag(A, [420, 600]);
    // A draft may be kept while the point is still on its way.
    const moved = await page.untilDraft((list) => list[0].kind.data.position.y < -3.8, 'the point to move');
    const after = JSON.stringify(moved[0].kind.data.position);
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => JSON.stringify(list[0].kind.data.position) === before, 'undo');
    await page.key('y', 'ctrl');
    await page.untilDraft((list) => JSON.stringify(list[0].kind.data.position) === after, 'redo');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => JSON.stringify(list[0].kind.data.position) === before, 'undo again');
  }],
  ['duplicates from the context menu and deletes with the keyboard', async (page) => {
    await page.click(...B, 'right');
    await page.press('[role="menuitem"]', 'Duplicate');
    await page.untilDraft((list) => list.length === 4, 'the copy');
    await page.key('Delete');
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'the copy to be deleted');
  }],
  ['moves a selection as one, in one undo step, and leaves a fixed point where it is', async (page) => {
    await start(page);
    const spots = [[420, 430], [620, 430], [520, 300], [900, 560]];
    await page.key('p');
    for (const at of spots) await page.click(...at);
    await page.key('s');
    await page.click(...spots[0]);
    await page.click(...spots[1]);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,point,segment', 'four points and a segment');
    const places = (list) => list.slice(0, 4).map((o) => [o.kind.data.position.x, o.kind.data.position.y].map((v) => v.toFixed(4)).join());
    const before = places(await page.objects());
    await page.key('Escape');
    await page.key('v');
    const status = (words) => page.until(`document.body.innerText.includes(${JSON.stringify(words)})`, words);
    const box = async () => { await page.press('button[aria-label="Select area"]'); await page.drag([380, 260], [680, 470]); await status('Selected 4 objects'); };
    await box();
    // Held by the segment, away from its points.
    await page.drag([480, 430], [584, 482]);
    const after = places(await page.untilDraft((list) => places(list)[0] !== before[0], 'the selection to move'));
    const by = after.map((p, i) => { const [x, y] = p.split(','), [u, v] = before[i].split(','); return `${(x - u).toFixed(2)},${(y - v).toFixed(2)}`; });
    expect(by.join(' ') === '2.00,-1.00 2.00,-1.00 2.00,-1.00 0.00,0.00', `the points moved by ${by.join(' ')}`);
    // Still selected: dragged again by a point, then two undos bring it back in two steps.
    await page.drag([724, 482], [724, 378]);
    const again = places(await page.untilDraft((list) => places(list)[0] !== after[0], 'the selection to move again'));
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => places(list).join() === after.join(), 'one undo to take the second drag back');
    await page.key('y', 'ctrl');
    await page.untilDraft((list) => places(list).join() === again.join(), 'redo');
    await page.key('z', 'ctrl');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => places(list).join() === before.join(), 'undo of both drags');
    // A fixed point stays, and the app says so.
    await page.key('1');
    await page.click(...spots[2]);
    await page.until(`(JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.constraints ?? []).length === 1`, 'the fixed point');
    await page.key('Escape');
    await page.key('v');
    await box();
    await page.drag([480, 430], [532, 430]);
    const held = places(await page.untilDraft((list) => places(list)[0] !== before[0], 'the rest to move'));
    expect(held[2] === before[2] && held[3] === before[3] && held[1] !== before[1], `the fixed point did not stay: ${held}`);
    // A click on the selection picks one object.
    await box();
    await page.click(...spots[2]);
    await page.until(`/Selected (?!\\d+ objects)/.test(document.body.innerText)`, 'one object to be picked');
  }],
  ['types the coordinates of a point, and hides and places its name', async (page) => {
    await start(page);
    await page.key('p');
    await page.click(640, 400);
    await page.click(744, 400);
    await page.key('s');
    await page.click(640, 400);
    await page.click(744, 400);
    await page.untilDraft((list) => list.length === 3, 'a segment');
    await page.key('Escape');
    await page.key('v');
    await page.click(744, 400);
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    const x = 'input[aria-label="x coordinate"]', at = (list) => list[1].kind.data.position;
    const type = async (words) => { await page.evaluate(`{ const e = document.querySelector('${x}'); e.focus(); e.select(); }`); await page.type(words); await page.key('Tab'); };
    await page.until(`document.querySelector('${x}')?.value === '2.000'`, 'the coordinate');
    await type('3,25');
    const placed = await page.untilDraft((list) => at(list).x === 3.25, 'the point at the place typed');
    expect(at(placed).y === 0, 'the other coordinate changed');
    await page.until(`document.querySelector('${x}').value === '3.250'`, 'the coordinate to follow');
    await type('far');
    await page.until(`document.querySelector('${x}').value === '3.250' && document.body.innerText.includes('A coordinate is a number')`, 'the refusal');
    await page.evaluate('document.activeElement.blur()');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => at(list).x === 2, 'one undo step');
    // The name is dragged from beside its point (at 744, 400) to its left.
    const style = (list) => list[1].style ?? {};
    await page.drag([757, 387], [717, 417]);
    const named = await page.untilDraft((list) => style(list).name_offset, 'the name in its place');
    expect(style(named).name_offset.join() === '-40,30' && at(named).x === 2, `the name is at ${style(named).name_offset}, the point at ${at(named).x}`);
    // It is taken hold of again where it is now, and hidden from the menu there.
    await page.click(717, 417, 'right');
    await page.press('[role="menuitem"]', 'Hide the name');
    await page.untilDraft((list) => style(list).name_hidden === true && style(list).name_offset, 'the name hidden');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => !style(list).name_hidden, 'undo');
    await page.click(744, 400);
    await page.press('.name-tools button', 'Put back');
    await page.untilDraft((list) => !style(list).name_offset, 'the name back in its usual place');
  }],
  ['writes a text from the command palette', async (page) => {
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Text');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await page.click(600, 250);
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Words of the text'`, 'the text box');
    await page.type('Hello');
    await page.key('Tab');
    await page.untilDraft((list) => list.at(-1)?.kind.data.content === 'Hello', 'the words to be saved');
  }],
  ['restores the draft after a reload', async (page) => {
    await sleep(600);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && document.body.textContent.includes('Restored your latest local draft')`, 'the draft');
    expect((await page.objects()).length === 4, 'the draft lost objects');
  }],
  ['records the presentation as a video', async (page) => {
    await page.evaluate(`window.__videos = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { if (blob.type.startsWith('video/')) window.__videos.push(blob.size); return make(blob); };`);
    await page.send('Browser.setDownloadBehavior', { behavior: 'deny' });
    await page.press('button[aria-label="Presentation mode"]');
    await page.press('.present button', '+ Pause');
    await page.press('.present button', 'Record video');
    const size = await page.until('window.__videos[0]', 'the video', 20000);
    expect(size > 1000, `the video is only ${size} bytes`);
    await page.press('.present button', 'Exit');
  }],
  ['shows the drawing in 3D and comes back', async (page) => {
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`document.querySelector('canvas.space3d.visible')`, 'the 3D view');
    await sleep(800);
    await page.press('button[aria-label="Switch to 2D"]');
  }],
  ['builds in the other geometries', async (page) => {
    // The curved planes are reached with the marks of the K slider; projective geometry beside the table.
    for (const [name, mark] of [['Hyperbolic', 'hyperbolic'], ['Spherical', 'positive'], ['Projective', null]]) {
      await start(page);
      if (mark) await page.press('.bend-marks button', mark);
      else {
        await choose(page, 'Projective');
      }
      // The view glides to its new frame; clicks before it arrives would not meet the same points twice.
      await bent(page);
      await page.until(`(async () => { const zoom = () => document.body.innerText.match(/\\d+%/)?.[0]; const before = zoom(); await new Promise((done) => setTimeout(done, 600)); return before === zoom(); })()`, 'the view to settle');
      await page.key('p');
      await page.click(560, 400);
      await page.click(700, 470);
      await page.key('l');
      await page.click(560, 400);
      await page.click(700, 470);
      await page.untilDraft((list) => kinds(list) === 'point,point,line', `two points and a line in ${name} geometry`);
      const geometry = JSON.stringify((await page.draft()).geometry ?? null).toLowerCase();
      expect(geometry.includes(name.toLowerCase()), `the document is not ${name}: ${geometry}`);
      if (name === 'Hyperbolic') {
        await page.press('button[aria-label="Switch to 3D"]');
        await page.until(`document.querySelector('canvas.space3d.visible')`, 'the hemisphere');
        await sleep(600);
        await page.press('button[aria-label="Switch to 2D"]');
      }
      if (name === 'Projective') {
        // The panel stays, to come back to a plane from the same table; that starts a new construction, agreed to here.
        await page.evaluate(`window.confirm = () => true`);
        await page.key('Escape');
        await page.press('button[aria-label="Geometry"]');
        await page.press('.ck-cell[aria-label^="Euclidean"]');
        await page.until(`document.querySelector('button.curv-toggle')?.textContent.includes('Euclidean')`, 'the Euclidean plane again');
      }
    }
  }],
  ['puts a point and its tangent on a hyperbolic ellipse', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'hyperbolic');
    await page.until(`(async () => { const zoom = () => document.body.innerText.match(/\\d+%/)?.[0]; const before = zoom(); await new Promise((done) => setTimeout(done, 600)); return before === zoom(); })()`, 'the view to settle');
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Ellipse (2');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    for (const [x, y] of [[580, 400], [700, 400], [640, 340]]) await page.click(x, y);
    await page.untilDraft((list) => kinds(list).endsWith('ellipse'), 'the ellipse');
    await page.key('Escape');
    // The reflection in the horizontal diameter keeps the foci, so the mirror of the third point is on it too.
    await page.key('z');
    await page.click(640, 460);
    await page.untilDraft((list) => kinds(list).endsWith('ellipse,point_on,tangent_at'), 'a point on it and the tangent there');
  }],
  ['shows the hyperbolic plane in the Klein model and back', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'hyperbolic');
    await page.until(`(async () => { const zoom = () => document.body.innerText.match(/\\d+%/)?.[0]; const before = zoom(); await new Promise((done) => setTimeout(done, 600)); return before === zoom(); })()`, 'the view to settle');
    await page.key('p');
    await page.click(560, 400);
    await page.click(700, 470);
    const points = async () => JSON.stringify((await page.objects()).map((o) => o.kind.data.position));
    await page.untilDraft((list) => kinds(list) === 'point,point', 'two points');
    const before = await points();
    await page.press('button.view-toggle', 'Poincar');
    await sleep(1200);
    expect((await page.draft()).geometry.model === 'klein_disk', 'the model was not saved');
    expect(await page.evaluate(`document.querySelector('button.view-toggle').textContent`) === 'Klein', 'the button does not name the model on screen');
    expect(await points() === before, 'changing the model moved the points');
    await page.key('p');
    await page.click(640, 300);
    await page.untilDraft((list) => list.length === 3, 'a point made in the Klein model');
    await page.press('button.view-toggle', 'Klein');
    await sleep(1500);
    expect((await page.draft()).geometry.model === 'upper_half_plane', 'the half plane was not saved');
    await page.key('p');
    await page.click(760, 300);
    await page.untilDraft((list) => list.length === 4, 'a point made in the half plane');
    await page.press('button.view-toggle', 'Half');
    await sleep(1500);
    expect((await page.draft()).geometry.model === 'poincare_disk', 'the Poincaré model was not saved');
  }],
  ['shows the sphere in the gnomonic view and back', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'positive');
    await page.until(`(async () => { const zoom = () => document.body.innerText.match(/\\d+%/)?.[0]; const before = zoom(); await new Promise((done) => setTimeout(done, 600)); return before === zoom(); })()`, 'the view to settle');
    await page.key('p');
    await page.click(560, 400);
    await page.untilDraft((list) => kinds(list) === 'point', 'a point');
    await page.press('button.view-toggle', 'Stereographic');
    await sleep(1200);
    expect((await page.draft()).geometry.model === 'gnomonic', 'the model was not saved');
    expect(await page.evaluate(`document.querySelector('button.view-toggle').textContent`) === 'Gnomonic', 'the button does not name the model on screen');
    await page.key('p');
    await page.click(720, 460);
    await page.untilDraft((list) => list.length === 2, 'a point made in the gnomonic view');
    await page.press('button.view-toggle', 'Gnomonic');
    await sleep(1200);
    expect((await page.draft()).geometry.model === 'sphere', 'the stereographic model was not saved');
  }],
  ['builds and drags points on the hyperboloid, the hemisphere and the pseudosphere', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'hyperbolic');
    await page.press('button[aria-label="Switch to 3D"]');
    await sleep(1500);
    const label = () => page.evaluate(`document.querySelector('button.view-toggle').textContent`);
    const points = async () => (await page.draft()).objects.filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position);
    const choose = async (from, to) => {
      await page.press('button.view-toggle', from);
      await page.press('[role="menuitemradio"]', to);
      await sleep(2200);
      expect(await label() === to, `the button does not name the ${to} on screen`);
    };
    expect(await label() === 'Hemisphere', 'the 3D view does not open on the hemisphere');
    await choose('Hemisphere', 'Hyperboloid');
    await page.key('p');
    await page.click(640, 400);
    await page.untilDraft((list) => list.length === 1, 'a point on the hyperboloid');
    await choose('Hyperboloid', 'Hemisphere');
    await page.key('p');
    await page.click(640, 330);
    await page.untilDraft((list) => list.length === 2, 'a point on the hemisphere');
    expect((await points()).every((p) => Math.hypot(p.x, p.y) < 1), 'a point left the disk');
    await page.key('v');
    const before = JSON.stringify(await points());
    await page.drag([640, 330], [700, 320]);
    await sleep(500);
    expect(JSON.stringify(await points()) !== before, 'the point was not dragged');
    await page.key('z', 'ctrl');
    await sleep(500);
    expect(JSON.stringify(await points()) === before, 'the drag was not one undo step');
    await choose('Hemisphere', 'Pseudosphere');
    await page.key('p');
    await page.click(720, 450);
    await page.untilDraft((list) => list.length === 3, 'a point on the pseudosphere');
    await page.key('v');
    const onHorn = JSON.stringify(await points());
    // Kept on the horn: beside it there is nothing to drag to.
    await page.drag([720, 450], [640, 500]);
    await sleep(500);
    expect(JSON.stringify(await points()) !== onHorn, 'the point was not dragged on the pseudosphere');
    expect((await points()).every((p) => Math.hypot(p.x, p.y) < 1), 'a point left the disk on the pseudosphere');
    expect((await page.evaluate(`[...document.querySelectorAll('[role="menuitemradio"]')].length`)) === 0, 'the model menu stayed open');
    await choose('Pseudosphere', 'Hemisphere');
  }],
  ['builds in elliptic geometry, over the rim and on the hemisphere', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'positive');
    await bent(page);
    await page.press('button[role="switch"]');
    await sleep(600);
    await page.until(`(async () => { const zoom = () => document.body.innerText.match(/\\d+%/)?.[0]; const before = zoom(); await new Promise((done) => setTimeout(done, 600)); return before === zoom(); })()`, 'the view to settle');
    const points = async () => (await page.draft()).objects.filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position);
    await page.key('p');
    await page.click(500, 400);
    await page.click(780, 400);
    await page.key('s');
    await page.click(500, 400);
    await page.click(780, 400);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment');
    // Past the rim a point comes in from the other side.
    await page.key('v');
    const before = JSON.stringify(await points());
    await page.drag([780, 400], [1060, 400]);
    await sleep(400);
    const [, dragged] = await points();
    expect(dragged.x < 0 && Math.hypot(dragged.x, dragged.y) <= 1, `the point did not come round: ${JSON.stringify(dragged)}`);
    await page.key('z', 'ctrl');
    await sleep(400);
    expect(JSON.stringify(await points()) === before, 'the drag was not one undo step');
    await page.press('button.view-toggle', 'Disk');
    await sleep(1400);
    expect((await page.draft()).geometry.model === 'gnomonic', 'the gnomonic view was not saved');
    await page.press('button.view-toggle', 'Gnomonic');
    await sleep(1400);
    await page.press('button[aria-label="Switch to 3D"]');
    await sleep(1500);
    await page.key('p');
    await page.click(640, 380);
    await page.untilDraft((list) => list.length === 4, 'a point on the hemisphere');
    expect((await points()).every((p) => Math.hypot(p.x, p.y) <= 1), 'a point left the disk');
  }],
  ['measures, centres, fixes and writes on the sphere, and keeps it all when bent', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'positive');
    await bent(page);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'spherical'`, 'the sphere');
    await sleep(800);
    const palette = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    const corners = [[560, 460], [720, 460], [640, 340]];
    await page.key('p');
    for (const at of corners) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point', 'three points');
    await palette('Centroid of a triangle');
    for (const at of corners) await page.click(...at);
    await page.untilDraft((list) => kinds(list).endsWith(',triangle_centre'), 'the centroid');
    await palette('Distance between two points');
    await page.click(...corners[0]);
    await page.click(...corners[1]);
    await page.untilDraft((list) => kinds(list).endsWith(',measure'), 'the distance');
    await page.key('Escape');
    await page.key('1');
    await page.click(...corners[2]);
    await page.until(`(JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.constraints ?? []).length === 1`, 'the fixed point');
    await page.key('Escape');
    await palette('Text');
    await page.click(400, 250);
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Words of the text'`, 'the text box');
    await page.type('On the sphere');
    await page.key('Tab');
    await page.untilDraft((list) => kinds(list).endsWith(',text'), 'the text');
    await page.key('Escape');
    // Bending to the hyperbolic plane keeps every object and the measured distance.
    const before = kinds(await page.objects());
    await page.press('.bend-marks button', 'hyperbolic');
    await bent(page);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'hyperbolic'`, 'the hyperbolic plane');
    const after = kinds(await page.objects());
    expect(after === before, `bending lost objects: ${before} became ${after}`);
  }],
  ['draws an arc, a sector and a tangent in the elliptic plane', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'positive');
    await bent(page);
    await page.press('button[role="switch"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'elliptic'`, 'the elliptic plane');
    await sleep(800);
    const palette = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await palette('Arc (centre');
    for (const at of [[640, 400], [700, 400], [640, 340]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,arc', 'an arc');
    await palette('Sector (centre');
    for (const at of [[640, 400], [640, 340], [580, 400]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list).endsWith(',sector'), 'a sector');
    await page.key('Escape');
    // A point put on the arc, halfway along its quarter, slides along it.
    await page.key('p');
    await page.click(682, 358);
    await page.untilDraft((list) => kinds(list).endsWith(',sector,point_on'), 'a point on the arc');
    await page.key('Escape');
    await page.key('c');
    await page.click(640, 400);
    await page.click(670, 400);
    await page.untilDraft((list) => kinds(list).endsWith(',circle'), 'a circle');
    await page.key('Escape');
    // Two tangents from a point outside the circle: click the point, then the circle's edge.
    await page.key('p');
    await page.click(640, 520);
    await page.key('Escape');
    await page.key('j');
    await page.click(640, 520);
    await page.click(670, 400);
    await page.untilDraft((list) => kinds(list).endsWith(',tangent,tangent'), 'two tangents');
  }],
  ['puts a point on an arc of the sphere, meets the arc, and opens the drawing again', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'positive');
    await bent(page);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'spherical'`, 'the sphere');
    await sleep(800);
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Arc (centre');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    for (const at of [[640, 400], [700, 400], [640, 340]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,arc', 'an arc');
    await page.key('Escape');
    await page.key('p');
    await page.click(682, 358);
    await page.untilDraft((list) => kinds(list).endsWith(',arc,point_on'), 'a point on the arc');
    await page.key('Escape');
    // A line from the centre crosses the arc once.
    await page.key('l');
    await page.click(640, 400);
    await page.click(720, 370);
    await page.untilDraft((list) => kinds(list).endsWith(',point,line'), 'a line');
    await page.key('Escape');
    await page.key('x');
    await page.click(661, 392);
    await page.click(656, 342);
    await page.untilDraft((list) => kinds(list).endsWith(',line,intersection'), 'the point where they meet');
    const before = kinds(await page.objects());
    await page.load('/');
    await page.until(`document.querySelector('button.origin')?.getAttribute('aria-label') === 'Continue your canvas'`, 'the drawing to open again');
    expect(kinds(await page.objects()) === before, 'the drawing did not come back whole');
  }],
  ['shows the dual of a projective figure beside it, in the chart and on the half sphere', async (page) => {
    await start(page);
    await choose(page, 'Projective');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'projective'`, 'the projective plane');
    if (await page.evaluate(`!!document.querySelector('button[aria-label^="Disk view"]')`)) await page.press('button[aria-label^="Disk view"]');
    await page.until(`document.querySelector('button[aria-label^="Chart view"]')`, 'the chart');
    await page.key('Escape');
    await page.until(`document.querySelector('.zoom-pill > span').textContent === '100%'`, 'the view at its own size');
    // Rose pixels: all of them, or those of the columns from `left` to `right` of the page.
    const rose = (of = '.geometry-canvas', left = 0, right = 1e9) => `(() => { const c = ${drawn('OF')}, box = c.getBoundingClientRect(), s = c.width / c.clientWidth, d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) { const x = (i / 4) % c.width / s + box.left; if (x >= ${left} && x <= ${right} && d[i + 3] > 60 && d[i] - d[i + 1] > 70 && d[i] - d[i + 2] > 50 && d[i + 2] > d[i + 1]) n++; } return n; })()`.replace('OF', of);
    await page.key('p');
    await page.click(744, 400);
    await page.untilDraft((list) => list.length === 1, 'a point');
    await page.key('v');
    const dual = 'button[aria-label="Dual figure"]';
    expect(await page.evaluate(rose()) === 0, 'something is drawn in the colour of the dual');
    await page.press(dual);
    // The point (2, 0) has the line 2x + 1 = 0, half a unit to the left of the origin.
    await page.until(`${rose('.geometry-canvas', 611, 617)} > 400 && ${rose()} === ${rose('.geometry-canvas', 611, 617)}`, 'the line of the point');
    // Dragged to twice the distance, its line comes twice as near.
    await page.drag([744, 400], [848, 400]);
    await page.until(`${rose('.geometry-canvas', 624, 630)} > 400 && ${rose()} === ${rose('.geometry-canvas', 624, 630)}`, 'the line to follow');
    expect((await page.objects()).length === 1, 'the dual went into the document');
    await page.press('button.mode-toggle[aria-label="Switch to 3D"]');
    await page.until(`${rose('.space3d')} > 200`, 'the dual on the half sphere');
    await page.press(dual);
    await page.until(`${rose('.space3d')} === 0`, 'it to fade there');
    await page.press('button.mode-toggle[aria-label="Switch to 2D"]');
    await page.until(`document.querySelector('${dual}').getAttribute('aria-checked') === 'false' && ${rose()} === 0`, 'the figure alone');
  }],
  ['draws the line at infinity of the projective chart, and a parabola that touches it', async (page) => {
    await start(page);
    await choose(page, 'Projective');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'projective'`, 'the projective plane');
    if (await page.evaluate(`!!document.querySelector('button[aria-label^="Disk view"]')`)) await page.press('button[aria-label^="Disk view"]');
    await page.until(`document.querySelector('button[aria-label^="Chart view"]')`, 'the chart');
    await page.key('Escape');
    await sleep(800);
    const palette = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    // Four lines, no three through one point and no two parallel.
    await page.key('l');
    const lines = [[[440, 430], [840, 450]], [[500, 300], [600, 520]], [[780, 300], [690, 520]], [[560, 260], [860, 380]]];
    for (const line of lines) for (const at of line) await page.click(...at);
    await page.untilDraft((list) => list.filter((o) => o.kind.type === 'line').length === 4, 'four lines');
    await page.key('Escape');
    const middle = ([[ax, ay], [bx, by]]) => [ax + (bx - ax) * .3, ay + (by - ay) * .3];
    await palette('Point at infinity');
    await page.click(...middle(lines[0]));
    await page.click(...middle(lines[1]));
    await page.untilDraft((list) => kinds(list).endsWith('point_at_infinity,point_at_infinity'), 'two points at infinity');
    await page.key('Escape');
    // Their join is the line at infinity. Each is drawn on the rim of the view, on the right-hand one of its two sides.
    const size = await page.evaluate(`(() => { const r = document.querySelector('canvas[aria-label="Geometry construction canvas"]').getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; })()`);
    const inset = Math.min(110, Math.min(size.w, size.h) * .3);
    const rim = (dx, dy) => {
      const reach = Math.min((size.w / 2 - inset) / Math.abs(dx), (size.h / 2 - inset) / Math.abs(dy));
      return [size.x + size.w / 2 + dx * reach, size.y + size.h / 2 + dy * reach];
    };
    await page.key('l');
    await page.click(...rim(400, 20));
    await page.click(...rim(100, 220));
    await page.untilDraft((list) => list.filter((o) => o.kind.type === 'line').length === 5, 'the line at infinity');
    expect(kinds(await page.objects()).endsWith('point_at_infinity,line'), 'the ends of the line at infinity were not picked');
    await page.key('Escape');
    await palette('Conic touching');
    for (const line of lines) await page.click(...middle(line));
    // The rim of the view, away from every line and point.
    await page.click(size.x + inset, size.y + size.h * .62);
    await page.untilDraft((list) => kinds(list).endsWith(',conic_tangents'), 'the parabola');
  }],
  ['draws a conic through five points in the elliptic plane and crosses it with a segment', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'positive');
    await bent(page);
    await page.press('button[role="switch"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'elliptic'`, 'the elliptic plane');
    await sleep(800);
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Conic through 5');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    for (const [x, y] of [[700, 400], [640, 350], [580, 400], [640, 450], [682, 365]]) await page.click(x, y);
    await page.untilDraft((list) => kinds(list).endsWith('conic_five'), 'the conic');
    await page.key('Escape');
    await page.key('s');
    await page.click(560, 330);
    await page.click(720, 470);
    await page.untilDraft((list) => kinds(list).endsWith('conic_five,point,point,segment'), 'a segment across it');
    await page.key('x');
    await page.click(576, 344);
    await page.click(682, 435);
    await page.untilDraft((list) => kinds(list).endsWith('segment,intersection,intersection'), 'the two crossings');
  }],
  ['switches between the Space and Manim themes and keeps the choice', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(500, 300);
    await page.click(780, 300);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment');
    await page.key('Escape');
    await page.key('v');
    await page.click(220, 640);
    await sleep(2200);
    // The colour of the drawing in the middle of the segment, as [r, g, b].
    const ink = `(() => { const c = ${drawn()}; const s = c.width / c.clientWidth; let best = [0, 0, 0]; for (let dy = -3; dy <= 3; dy++) { const [r, g, b] = c.getContext('2d').getImageData(Math.round(590 * s), Math.round((300 + dy) * s), 1, 1).data; if (r + g + b > best[0] + best[1] + best[2]) best = [r, g, b]; } return best; })()`;
    // How many pixels of a row far from the figure are drawn on: the grid and the y axis cross it.
    const guides = `(() => { const c = ${drawn()}; const s = c.width / c.clientWidth; const row = c.getContext('2d').getImageData(Math.round(300 * s), Math.round(700 * s), Math.round(700 * s), 1).data; let n = 0; for (let i = 3; i < row.length; i += 4) if (row[i] > 8) n++; return n; })()`;
    expect(await page.evaluate(guides) > 0, 'Space shows no grid or axes');
    const [r0, g0, b0] = await page.evaluate(ink);
    expect(Math.abs(r0 - g0) < 30 && Math.abs(g0 - b0) < 30 && r0 > 150, `a line in Space is not white: ${[r0, g0, b0]}`);
    await page.press('button[aria-label="Menu"]');
    const items = await page.evaluate(`[...document.querySelectorAll('.menu button')].map((b) => b.textContent.trim())`);
    expect(!items.some((text) => /light theme/i.test(text)), 'the light theme is still offered');
    expect(items.some((text) => text === 'Space') && items.some((text) => text === 'Manim'), `no theme choice: ${items}`);
    await page.evaluate(`[...document.querySelectorAll('button[role="menuitemradio"]')].find((b) => b.textContent.includes('Manim'))?.scrollIntoView({ block: 'center' })`);
    await sleep(300);
    await page.press('button[role="menuitemradio"]', 'Manim');
    await page.until(`document.documentElement.dataset.theme === 'manim'`, 'the Manim theme');
    await page.key('Escape');
    await sleep(900);
    const [r1, g1, b1] = await page.evaluate(ink);
    expect(g1 > r1 + 60 && b1 > r1 + 60, `a line in Manim is not jade: ${[r1, g1, b1]}`);
    // A plain charcoal stage with no grid or axes, as in the Manim videos it follows.
    expect(await page.evaluate(`getComputedStyle(document.querySelector('.stage')).backgroundColor`) === 'rgb(17, 17, 17)', 'the Manim stage is not charcoal');
    expect(await page.evaluate(guides) === 0, 'the Manim stage still shows a grid or axes');
    // Picking it turns it yellow, and letting it go turns it back over a moment, not at once.
    await page.click(640, 300);
    await sleep(700);
    const [r2, g2, b2] = await page.evaluate(ink);
    expect(r2 > b2 + 60, `a picked line in Manim is not yellow: ${[r2, g2, b2]}`);
    // The colour is read on every frame of the turn back (about half a second), so a slow machine cannot miss it.
    const watch = page.evaluate(`new Promise((done) => { const seen = []; const t0 = performance.now(); const step = () => { seen.push(${ink}[0]); if (performance.now() - t0 < 900) requestAnimationFrame(step); else done(seen); }; requestAnimationFrame(step); })`);
    await page.click(220, 640);
    const reds = await watch;
    const settled = reds[reds.length - 1];
    expect(reds.some((r) => r > settled + 20 && r < r2 - 20), `a line let go did not turn back gradually: ${reds.join(',')}`);
    await sleep(900);
    const [r4, g4, b4] = await page.evaluate(ink);
    expect(g4 > r4 + 60 && b4 > r4 + 60, `a line let go did not turn back to BLUE: ${[r4, g4, b4]}`);
    expect(await page.evaluate(`localStorage.getItem('pnm-theme')`) === 'manim', 'the choice was not kept');
    // Back in Space the grid and axes come back.
    await page.press('button[aria-label="Menu"]');
    await page.evaluate(`[...document.querySelectorAll('button[role="menuitemradio"]')].find((b) => b.textContent.includes('Space'))?.scrollIntoView({ block: 'center' })`);
    await sleep(300);
    await page.press('button[role="menuitemradio"]', 'Space');
    await page.until(`!document.documentElement.dataset.theme`, 'the Space theme');
    await page.key('Escape');
    await sleep(1800);
    expect(await page.evaluate(guides) > 0, 'the grid and axes did not come back in Space');
    await page.press('button[aria-label="Menu"]');
    await page.evaluate(`[...document.querySelectorAll('button[role="menuitemradio"]')].find((b) => b.textContent.includes('Manim'))?.scrollIntoView({ block: 'center' })`);
    await sleep(300);
    await page.press('button[role="menuitemradio"]', 'Manim');
    await page.until(`document.documentElement.dataset.theme === 'manim'`, 'the Manim theme again');
    await page.key('Escape');
    // It survives a reload, and the old light theme comes back as Space.
    await page.load('/');
    await page.until(`document.documentElement.dataset.theme === 'manim'`, 'the Manim theme after a reload');
    await page.load('/empty');
    await page.evaluate(`localStorage.setItem('pnm-theme', 'light')`);
    await page.load('/');
    await sleep(300);
    expect((await page.evaluate(`document.documentElement.dataset.theme ?? ''`)) === '', 'a saved light theme was not read as Space');
  }],
  ['customizes the toolbar and keeps the arrangement', async (page) => {
    await start(page);
    const dock = `[...document.querySelectorAll('.dock-button')].map((b) => b.getAttribute('aria-label'))`;
    const open = async () => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type('Customize the toolbar');
      await page.key('Enter');
      await page.until(`!!document.querySelector('[aria-label="Customize toolbar"]')`, 'the toolbar editor');
    };
    await open();
    const box = (label) => `[...document.querySelectorAll('.toolbar-editor-list li')].find((li) => li.querySelector('span')?.textContent === ${JSON.stringify(label)})`;
    await page.evaluate(`${box('Line')}.querySelector('input').click()`);
    await page.until(`${dock}.includes('Segment') && !${dock}.includes('Line')`, 'the Line tool to leave the toolbar');
    // Off the toolbar it still answers to its shortcut.
    await page.key('Escape');
    await page.key('l');
    await page.click(500, 300);
    await page.click(760, 330);
    await page.untilDraft((list) => kinds(list) === 'point,point,line', 'a line by its shortcut');
    // Moved down, Segment gives the family's place to the next tool.
    await open();
    await page.evaluate(`${box('Segment')}.querySelector('button[aria-label^="Move Segment down"]').click()`);
    await page.until(`JSON.parse(localStorage.getItem('pnm-toolbar') ?? '{}').order?.lines?.indexOf('segment') > 1`, 'the new order saved');
    expect(!(await page.evaluate(dock)).includes('Segment'), 'Segment still leads its family');
    // Kept after a reload, and undone by Reset.
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    await page.until(`${dock}.length > 0 && !${dock}.includes('Line')`, 'the arrangement after a reload');
    await open();
    await sleep(400); // the editor slides in; a press while it moves can miss
    await page.press('.toolbar-editor button', 'Reset');
    await page.until(`${dock}.includes('Line') && localStorage.getItem('pnm-toolbar') === null`, 'the toolbar to be reset');
  }],
  ['duplicates, hides and deletes from the right-click menu in 3D', async (page) => {
    await start(page);
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`document.querySelector('canvas.space3d.visible')`, 'the 3D view');
    await sleep(1500);
    const solids = `(JSON.parse(localStorage.getItem('pnm-autosave') ?? '{}').solids ?? [])`;
    await page.key('p');
    await page.click(640, 380);
    await page.until(`${solids}.length === 1`, 'a point in space');
    await page.key('Escape');
    await page.key('v');
    await page.click(640, 380, 'right');
    await page.until(`document.querySelector('.context-menu, [role="menu"]')?.textContent.includes('Point #')`, 'the menu of the point');
    await page.press('[role="menuitem"]', 'Duplicate');
    await page.until(`${solids}.length === 2`, 'the copy');
    const [a, b] = await page.evaluate(`${solids}.map((s) => s.kind.data.position)`);
    expect(Math.hypot(a.x - b.x, a.y - b.y) > 0 && a.z === b.z, `the copy is not beside the point: ${JSON.stringify([a, b])}`);
    // Ctrl D copies the selection (the new copy) again, and it is one undo step.
    await page.key('d', 'ctrl');
    await page.until(`${solids}.length === 3`, 'a copy by Ctrl D');
    await page.key('z', 'ctrl');
    await page.until(`${solids}.length === 2`, 'the copy to be undone');
    // Hide and delete from the menu of the original point.
    await page.click(640, 380, 'right');
    await page.press('[role="menuitem"]', 'Hide');
    await page.until(`${solids}.find((s) => s.kind.type === 'point')?.hidden === true`, 'the point to be hidden');
    await page.click(640, 380, 'right');
    expect(!(await page.evaluate(`!!document.querySelector('[role="menuitem"]') && [...document.querySelectorAll('[role="menuitem"]')].some((b) => b.textContent.includes('Duplicate'))`)), 'a hidden point still has its menu');
    await page.key('Escape');
    await page.key('z', 'ctrl');
    await page.until(`${solids}.every((s) => !s.hidden)`, 'the point to come back');
    await page.click(640, 380, 'right');
    await page.press('[role="menuitem"]', 'Delete');
    await page.until(`${solids}.length === 1`, 'the point to be deleted');
    // Empty space offers what the view offers.
    await page.click(200, 600, 'right');
    await page.until(`[...document.querySelectorAll('[role="menuitem"]')].some((b) => b.textContent.includes('Fit to view'))`, 'the menu of the view');
    await page.key('Escape');
  }],
  ['selects a measurement by its number and sets its text size', async (page) => {
    await start(page);
    await page.key('y');
    for (const at of [[560, 330], [720, 300], [660, 440], [560, 330]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list).endsWith('polygon'), 'a triangle');
    await page.key('Escape');
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Area of a polygon');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await sleep(300);
    await page.click(640, 315);
    await page.untilDraft((list) => kinds(list).endsWith('polygon,measure'), 'the area');
    await page.key('Escape');
    await page.key('v');
    await page.click(220, 640);
    await sleep(400);
    // The number of the area stands at the middle of the triangle: a click there picks the measurement.
    await page.click(647, 357);
    await page.until(`[...document.querySelectorAll('.slider-row span')].some((s) => s.textContent === 'Text size')`, 'the measurement to be selected');
    await page.evaluate(`(() => { const box = [...document.querySelectorAll('.slider-row')].find((r) => r.textContent.includes('Text size')).querySelector('input'); box.value = '24'; box.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await page.untilDraft((list) => list.at(-1).style?.text_size === 24, 'the text size to be saved');
    // A larger number is picked further from its middle, and the right-click menu reaches it too.
    await page.click(220, 640);
    await sleep(300);
    await page.click(675, 357, 'right');
    await page.until(`document.querySelector('[role="menu"]')?.textContent.includes('Measurement')`, 'the menu of the measurement');
    await page.key('Escape');
  }],
  ['bends the plane with the curvature slider', async (page) => {
    await start(page);
    await page.key('y');
    for (const at of [[480, 500], [800, 500], [600, 270], [480, 500]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,polygon', 'a triangle');
    const geometry = async () => (await page.draft()).geometry ?? { family: 'euclidean' };
    const before = JSON.stringify(await page.objects());
    await page.press('.bend-marks button', 'hyperbolic');
    await bent(page);
    expect((await geometry()).family === 'hyperbolic', `the plane did not bend: ${JSON.stringify(await geometry())}`);
    await page.key('z', 'ctrl');
    await sleep(1200);
    expect((await geometry()).family === 'euclidean', 'bending was not one undo step');
    expect(JSON.stringify(await page.objects()) === before, 'bending and undoing moved a point');
    await page.press('.bend-marks button', 'positive');
    await bent(page);
    expect((await geometry()).family === 'spherical', 'the plane did not become a sphere');
    await page.press('button[role="switch"]');
    await sleep(600);
    expect((await geometry()).family === 'elliptic', 'the switch did not make the plane elliptic');
    await page.press('.bend-marks button', 'flat');
    await bent(page);
    expect((await geometry()).family === 'euclidean', 'the plane did not become flat again');
    // Dragging the slider far at once is followed, not jumped to, and ends where it was left.
    const track = await page.evaluate(`(() => { const box = document.querySelector('.bend-panel input').getBoundingClientRect(); return [box.x, box.y + box.height / 2, box.width]; })()`);
    await page.click(track[0] + track[2] * .1, track[1]);
    await bent(page);
    expect((await geometry()).family === 'hyperbolic' && (await geometry()).curvature < -.6, `the slider was not followed: ${JSON.stringify(await geometry())}`);
  }],
  ['stops at what has no meaning on the other side, and deletes it when asked', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(480, 430);
    await page.click(760, 430);
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Parallel');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await page.click(640, 300);
    await page.click(620, 430);
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'parallel'), 'a parallel');
    await page.press('.bend-marks button', 'hyperbolic');
    await page.until(`document.querySelector('.bend-blocked')`, 'what stands in the way to be named');
    await sleep(600);
    expect(((await page.draft()).geometry ?? null) === null, 'the plane bent past a parallel');
    await page.press('.bend-blocked button', 'Delete and switch');
    await bent(page);
    await sleep(500);
    expect((await page.draft()).geometry.family === 'hyperbolic', 'the plane did not bend after deleting');
    expect(!(await page.objects()).some((o) => o.kind.type === 'parallel'), 'the parallel is still there');
    await page.key('z', 'ctrl');
    await sleep(1400);
    expect((await page.objects()).some((o) => o.kind.type === 'parallel'), 'undo did not bring the parallel back');
  }],
  ['builds a circle, a light cone and a boost in spacetime', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    // The nine Cayley–Klein planes can be chosen; the other geometries are beside them.
    expect(await page.evaluate(`document.querySelectorAll('.ck-grid [role="radio"]').length`) === 9, 'the table does not have nine planes');
    // Picture and name stand in the middle of their cell, and the table is there without scrolling.
    const off = await page.evaluate(`Math.max(...[...document.querySelectorAll('.ck-cell')].map((cell) => {
      const box = cell.getBoundingClientRect(), top = cell.querySelector('svg').getBoundingClientRect(), name = cell.querySelector('b').getBoundingClientRect();
      return Math.max(Math.abs((top.top + name.bottom) / 2 - (box.top + box.bottom) / 2), Math.abs((name.left + name.right) / 2 - (box.left + box.right) / 2), Math.abs((top.left + top.right) / 2 - (box.left + box.right) / 2));
    }))`);
    expect(off <= 1, `a cell of the table is ${off} px off its middle`);
    expect(await page.evaluate(`(() => { const menu = document.querySelector('#ck-table').getBoundingClientRect(); return [...document.querySelectorAll('.ck-cell')].every((c) => c.getBoundingClientRect().bottom <= menu.bottom); })()`), 'a row of the table is cut off');
    await page.press('.ck-cell[aria-label^="Minkowski"]');
    // Through the Galilean plane: Time slides to −1 and the document becomes Minkowski spacetime again.
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'minkowski'`, 'the plane to reach Minkowski');
    await bent(page);
    const palette = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await page.key('c');
    await page.click(640, 400);
    await page.click(800, 340);
    await page.untilDraft((list) => kinds(list) === 'point,point,circle', 'a circle of spacetime');
    expect((await page.draft()).geometry.family === 'minkowski', 'the document is not one of spacetime');
    await palette('Light cone');
    await page.click(800, 340);
    await page.untilDraft((list) => kinds(list).endsWith('null_line,null_line'), 'the two light lines');
    await palette('Boost');
    await page.click(800, 340);
    await page.click(640, 400);
    await page.untilDraft((list) => kinds(list).endsWith('boost'), 'the boosted event');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => kinds(list).endsWith('null_line,null_line'), 'the boost to be undone');
  }],
  ['goes to the Galilean plane from the table, folds the panel and comes back with undo', async (page) => {
    await start(page);
    await page.key('y');
    await page.click(560, 330);
    await page.click(720, 300);
    await page.click(660, 440);
    await page.click(560, 330);
    await page.untilDraft((list) => kinds(list).endsWith('polygon'), 'a triangle');
    const before = kinds(await page.objects());
    await page.key('Escape');
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Galilean"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === 0`, 'the Galilean plane');
    // Its points move so that its sides keep their lengths, but it is the same triangle.
    expect(kinds(await page.objects()) === before, 'the triangle did not come along');
    await page.until(`!!document.querySelector('.time-row')`, 'the Time slider');
    if (!(await page.evaluate(`!!document.querySelector('#ck-table')`))) await page.press('button[aria-label="Geometry"]');
    await page.until(`!!document.querySelector('#ck-table')`, 'the table');
    const sliders = await page.evaluate(`document.querySelectorAll('input[aria-label^="Time"]').length`);
    expect(sliders === 1, `${sliders} Time sliders with the table open`);
    await page.key('Escape');
    await page.press('.bend-fold');
    await page.until(`!document.querySelector('.bend-panel')`, 'the panel to fold');
    expect(await page.evaluate(`!document.querySelector('.bend-pill')`), 'a second control stands in for the folded panel');
    expect(await page.evaluate(`document.querySelector('button.curv-toggle').textContent.includes('Galilean')`), 'the geometry button does not name the plane');
    await page.press('button.curv-toggle');
    await page.until(`!!document.querySelector('.bend-panel')`, 'the geometry button to open the panel');
    await page.key('K', 'shift');
    await page.until(`!document.querySelector('.bend-panel')`, '⇧ K to fold the panel');
    await page.key('K', 'shift');
    await page.until(`!!document.querySelector('.bend-panel')`, 'the panel to open');
    await page.key('z', 'ctrl');
    // The whole way there was one step.
    await page.until(`document.querySelector('button.curv-toggle').textContent.includes('Euclidean') && !(JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null') ?? { geometry: { signature: 1 } }).geometry?.signature`, 'undo to bring the Euclidean plane back');
    expect(kinds(await page.objects()) === before, 'the triangle did not come back');
  }],
  ['draws an ellipse of de Sitter space from its foci, and says where there is none', async (page) => {
    await start(page);
    await page.key('Escape');
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="de Sitter"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === -1`, 'de Sitter space');
    await bent(page);
    await page.key('Escape');
    const choose = async () => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type('Ellipse (2');
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    // One focus above the other, and the point beside them: time-like from neither.
    await choose();
    for (const [x, y] of [[640, 420], [650, 370], [730, 395]]) await page.click(x, y);
    await page.untilDraft((list) => kinds(list).endsWith('ellipse'), 'the ellipse');
    // Beside one focus and above the other: no sum to keep, and no points left behind.
    const before = kinds(await page.objects());
    await choose();
    for (const [x, y] of [[560, 460], [700, 330], [560, 330]]) await page.click(x, y);
    await page.until(`document.body.textContent.includes('No ellipse there')`, 'the reason');
    await sleep(300);
    expect(kinds(await page.objects()) === before, 'points of the failed ellipse stayed');
  }],
  ['draws a sector of de Sitter space where a boost reaches, and a hyperbolic conic through five points', async (page) => {
    await start(page);
    await page.key('Escape');
    const palette = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="de Sitter"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === -1`, 'de Sitter space');
    await bent(page);
    await page.key('Escape');
    // Both ends above the centre: a sector. Then one above it and one beside it: no boost goes there.
    await palette('Sector (centre');
    for (const at of [[640, 420], [625, 370], [660, 365]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,sector', 'the sector');
    await palette('Arc (centre');
    for (const at of [[640, 420], [625, 370], [700, 425]]) await page.click(...at);
    await page.until(`document.body.textContent.includes('no turn about the centre')`, 'the reason');
    expect(!kinds(await page.objects()).includes('arc'), 'an arc was made where there is none');
    // The hyperbolic plane: a conic through five points, and a segment that crosses it twice.
    await start(page);
    await page.press('.bend-marks button', 'hyperbolic');
    await bent(page);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'hyperbolic'`, 'the hyperbolic plane');
    await sleep(800);
    await palette('Conic through 5');
    for (const at of [[720, 400], [650, 340], [560, 390], [600, 460], [690, 450]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,point,point,conic_five', 'the conic');
    await page.key('Escape');
    await page.key('s');
    await page.click(500, 420);
    await page.click(790, 420);
    await page.untilDraft((list) => kinds(list).endsWith(',segment'), 'a segment across it');
    await page.key('Escape');
    await page.key('x');
    await page.click(530, 420);
    await page.click(702, 435);
    await page.untilDraft((list) => kinds(list).endsWith(',segment,intersection,intersection'), 'the two points where they meet');
  }],
  ['shows de Sitter space with true angles, and builds and drags in that picture', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="de Sitter"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k1 === -1`, 'de Sitter space');
    await bent(page);
    await page.key('Escape');
    await page.key('s');
    await page.click(600, 420);
    await page.click(690, 340);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment');
    await page.key('Escape');
    const places = async () => JSON.stringify((await page.objects()).filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position));
    const before = await places();
    const name = () => page.evaluate(`document.querySelector('button.view-toggle').textContent`);
    expect((await name()) === 'Chart', `the picture is called ${await name()}`);
    await page.press('button.view-toggle');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.model === 'cayley_klein_conformal'`, 'the picture with true angles to be saved');
    await page.until(`document.querySelector('button.view-toggle').textContent === 'Conformal'`, 'its name on the button');
    expect((await places()) === before, 'another picture moved the points');
    await sleep(900);
    // A point made there lies where the picture has it: x = 2x' / (w + √Q) on the screen, for x' in the chart.
    await page.key('p');
    await page.click(740, 420);
    const made = (await page.untilDraft((list) => kinds(list) === 'point,point,segment,point', 'a point in that picture'))[3].kind.data.position;
    await page.click(540, 380);
    const other = (await page.untilDraft((list) => kinds(list).endsWith(',point,point'), 'a second point'))[4].kind.data.position;
    const seen = ({ x, y }) => { const q = Math.sqrt(1 - (-1 * x * x + y * y)); return [2 * x / (1 + q), 2 * y / (1 + q)]; };
    const [a, b] = [seen(made), seen(other)];
    const unit = (a[0] - b[0]) / 200;
    expect(unit > 0 && Math.abs((a[1] - b[1]) / -40 / unit - 1) < 0.02, `two clicks are ${a} and ${b} in the picture`);
    await page.key('Escape');
    await page.key('v');
    await page.drag([740, 420], [770, 380]);
    await page.untilDraft((list) => list[3].kind.data.position.y > made.y, 'the point to follow the pointer there');
    // At K = 0 both pictures are one, and there is nothing to choose.
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Galilean"]');
    await page.until(`!document.querySelector('button.view-toggle')`, 'the button to go at K = 0');
  }],
  ['puts points on an arc of de Sitter space and on a Galilean circle, and one at infinity', async (page) => {
    await start(page);
    const cell = async (name, k1, k2) => {
      if (!(await page.evaluate(`!!document.querySelector('#ck-table')`))) await page.press('button[aria-label="Geometry"]');
      await page.press(`.ck-cell[aria-label^="${name}"]`);
      await page.until(`(() => { const s = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature; return s?.k1 === ${k1} && s?.k2 === ${k2}; })()`, name);
      await bent(page);
      await page.key('Escape');
    };
    const palette = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await cell('de Sitter', -1, -1);
    await palette('Arc (centre');
    for (const at of [[640, 440], [600, 340], [680, 340]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,arc', 'an arc');
    await page.key('Escape');
    await page.key('p');
    await page.click(640, 354);
    const on = await page.untilDraft((list) => kinds(list).endsWith(',arc,point_on'), 'a point on the arc');
    // It is on the arc again when the drawing is opened again.
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    await sleep(600);
    expect(kinds(await page.objects()) === kinds(on), 'the point on the arc was lost on the way');
    await start(page);
    await cell('Galilean', 0, 0);
    await page.key('c');
    await page.click(640, 420);
    await page.click(700, 340);
    await page.untilDraft((list) => kinds(list) === 'point,point,circle', 'a circle');
    await page.key('Escape');
    // Such a circle is two level lines; the point goes on the lower one, as far under the centre as the other is above it.
    await page.key('p');
    await page.click(560, 500);
    await page.untilDraft((list) => kinds(list).endsWith(',circle,point_on'), 'a point on the lower line');
    await page.key('Escape');
    // Two parallels meet at infinity, and a line through a point goes there.
    await page.key('l');
    await page.click(420, 300);
    await page.click(520, 260);
    await page.untilDraft((list) => kinds(list).endsWith(',point,point,line'), 'a line');
    await page.key('Escape');
    await page.key('a');
    await page.click(420, 380);
    await page.click(470, 280);
    await page.untilDraft((list) => kinds(list).endsWith('parallel'), 'its parallel');
    await page.key('Escape');
    await page.key('x');
    await page.click(500, 268);
    await page.click(500, 348);
    await page.untilDraft((list) => kinds(list).endsWith('intersection'), 'the point where they meet, at infinity');
  }],
  ['keeps the length of a segment while the Time slider is dragged', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(560, 420);
    await page.click(700, 300);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment');
    await page.key('Escape');
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Galilean"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === 0`, 'the Galilean plane');
    await page.until(`!!document.querySelector('.time-row input[type=range]')`, 'the Time slider');
    // At K = 0 the interval is √(Δy² + Time·Δx²): in the Galilean plane only the time between the ends.
    const interval = (d) => {
      const [a, b] = d.objects.filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position);
      const t = d.geometry.signature.k2;
      return Math.sqrt((b.y - a.y) ** 2 + t * (b.x - a.x) ** 2);
    };
    const before = interval(await page.draft());
    await page.evaluate(`(async () => {
      const input = document.querySelector('.time-row input[type=range]');
      input.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      for (let i = 1; i <= 30; i++) {
        input.value = String(-0.5 * i / 30);
        input.dispatchEvent(new Event('input', { bubbles: true }));
        await new Promise((r) => setTimeout(r, 16));
      }
      input.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }));
    })()`);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === -0.5`, 'Time to reach -0.5');
    const after = await page.draft();
    expect(Math.abs(interval(after) - before) < 1e-6, `the segment measured ${interval(after)}, not ${before}`);
    await page.key('z', 'ctrl');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === 0`, 'one undo to bring Time back');
  }],
  ['goes from every row of the table to the first and back while the Time slider is dragged', async (page) => {
    const geometry = () => page.evaluate(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry ?? null`);
    const family = (name) => page.until(`(JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family ?? 'euclidean') === '${name}'`, `the ${name} plane`);
    const input = `document.querySelector('.time-row input[type=range]')`;
    /** Drags Time from where it is, a step in every frame. */
    const drag = (to) => page.evaluate(`(async () => {
      const slider = ${input}, from = Number(slider.value);
      slider.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      for (let i = 1; i <= 24; i++) {
        slider.value = String(from + (${to} - from) * i / 24);
        slider.dispatchEvent(new Event('input', { bubbles: true }));
        await new Promise(requestAnimationFrame);
      }
      slider.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }));
    })()`);
    for (const [lower, first, model] of [['de Sitter', 'hyperbolic', 'klein_disk'], ['Minkowski', 'euclidean'], ['Anti-de Sitter', 'spherical', 'gnomonic']]) {
      await start(page);
      await page.key('c');
      await page.click(600, 420);
      await page.click(660, 330);
      await page.untilDraft((list) => kinds(list) === 'point,point,circle', 'a circle');
      await page.key('Escape');
      await page.press('button[aria-label="Geometry"]');
      await page.press(`.ck-cell[aria-label^="${lower}"]`);
      await family(lower === 'Minkowski' ? 'minkowski' : 'cayley_klein');
      await bent(page);
      const there = await geometry();
      await drag(1);
      await family(first);
      await page.until(`document.querySelector('.curv-toggle').textContent.toLowerCase().includes('${first}')`, `the button to say ${first}`);
      expect((await geometry())?.model === model, `Time took ${lower} to ${JSON.stringify(await geometry())}`);
      // Nothing was lost on the way: the points are inside the plane, and the circle is drawn.
      const shown = await page.draft();
      expect(shown.objects.length === 3 && shown.objects.slice(0, 2).every((o) => { const { x, y } = o.kind.data.position; return Number.isFinite(x + y) && (first !== 'hyperbolic' || Math.hypot(x, y) < 1); }), `the figure is ${JSON.stringify(shown.objects.map((o) => o.kind))}`);
      await still(page);
      expect(await page.evaluate(`Number(${input}.value)`) === 1, 'the slider does not stand at +1');
      // One drag is one step, and the other way it goes back where it came from.
      await page.key('z', 'ctrl');
      await family(there.family);
      expect(JSON.stringify(await geometry()) === JSON.stringify(there), `undone, the plane is ${JSON.stringify(await geometry())}, not ${JSON.stringify(there)}`);
      await page.key('y', 'ctrl');
      await family(first);
      await bent(page);
      await drag(-1);
      await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === -1`, `the way back to ${lower}`);
      await page.until(`document.querySelector('.curv-toggle').textContent.includes('${lower}')`, `the button to say ${lower}`);
    }
  }],
  ['keeps the frames short while a circle of the Galilean plane is being placed', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Galilean"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === 0`, 'the Galilean plane');
    await page.key('Escape');
    await page.key('c');
    await page.click(640, 300);
    // Its guide is two lines of simultaneous events, far longer than the screen: they must be cut before they are dashed.
    const time = await frames(page, () => glide(page, 60, (i) => [640 + Math.cos(i / 5) * (60 + i * 3), 300 + Math.sin(i / 5) * (40 + i)]));
    expect(time.p50 < 50, `frames of ${time.p50.toFixed(1)} ms while the guide follows the pointer`);
    await page.key('Escape');
  }],
  ['fades a circle of the Galilean plane out when it is undone', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Galilean"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === 0`, 'the Galilean plane');
    await page.key('Escape');
    await page.key('c');
    await page.click(560, 470);
    await page.click(700, 330);
    await page.untilDraft((list) => kinds(list) === 'point,point,circle', 'a circle');
    await page.key('Escape');
    await sleep(1200);
    // The canvas's light, read twice: just after the undo, while the circle fades, and once it is gone.
    // A pixel counts as much as it covers: a faint grid line would otherwise count like a bright curve.
    const light = `(() => { const c = ${drawn()}; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let s = 0; for (let i = 0; i < d.length; i += 16) s += d[i] * d[i + 3] / 255; return s; })()`;
    const [fading, gone] = await page.evaluate(`(async () => {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, bubbles: true }));
      await new Promise((r) => setTimeout(r, 60));
      const fading = ${light};
      await new Promise((r) => setTimeout(r, 1200));
      return [fading, ${light}];
    })()`);
    expect(fading > gone * 1.05, `the circle vanished at once (${fading} against ${gone})`);
  }],
  ['carries a point over the side of a torus and back with undo', async (page) => {
    await start(page);
    await choose(page, 'Torus');
    await bent(page);
    // The rectangle is 12 by 8, and its middle stands higher the taller the panel is: at 360 where the letters are large.
    await page.key('s');
    await page.click(400, 330);
    await page.click(880, 440);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment on the torus');
    let draft = await page.draft();
    expect(draft.geometry.family === 'torus', 'the document is not a torus');
    const x = (d) => d.objects[1].kind.data.position.x;
    const before = x(draft);
    await page.key('v');
    // Past the right side of the rectangle, where the point comes in on the left.
    await page.drag([880, 440], [1060, 440]);
    await page.untilDraft((list) => x({ objects: list }) < 0, 'the point to come in on the other side');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => Math.abs(x({ objects: list }) - before) < 1e-9, 'the drag to be undone');
  }],
  ['turns the torus into a Möbius strip and back, keeping what is built', async (page) => {
    const built = async () => JSON.stringify((await page.draft()).objects);
    const before = await built();
    const fits = `(() => { const box = document.querySelector('.bend-panel').getBoundingClientRect(); return [...document.querySelectorAll('.bend-head > *, .domain-row > *')].map((n) => n.getBoundingClientRect()).every((r) => r.left >= box.left + 8 && r.right <= box.right - 8); })()`;
    for (const [name, family] of [['Möbius strip', 'mobius'], ['Klein bottle', 'klein_bottle']]) {
      await choose(page, name);
      await page.until(isFamily(family), name);
      expect((await built()) === before, `the ${name} changed the construction`);
      await page.until(fits, `everything in the panel of the ${name} inside it`, 3000);
      await page.key('z', 'ctrl');
      await page.until(isFamily('torus'), 'undo to bring the torus back');
    }
  }],
  ['measures the torus flat or round, each point staying in its place', async (page) => {
    const heights = async () => (await page.objects()).filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position.y);
    const flat = await heights();
    // Off the middle line, so that another height of the rectangle would show.
    expect(flat.every((y) => Math.abs(y) > .1), `the points are at the heights ${flat}`);
    const ring = (size) => `(() => { const s = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.surface; return s?.kind === 'ring' && Math.abs(s.size - ${size}) < 1e-9; })()`;
    await page.press('button[aria-label="Round torus"]');
    await page.until(ring(.55), 'the round torus');
    const high = 12 * .55 / Math.sqrt(1 - .55 ** 2);
    expect((await heights()).every((y, i) => Math.abs(y / high - flat[i] / 8) < 1e-9), 'a point left its place in the rectangle');
    await page.press('.bend-marks button', 'fat');
    await page.until(ring(.8), 'the fat torus');
    // In space there is the same choice.
    await page.press('button.mode-toggle');
    await page.until(`document.querySelector('button.mode-toggle').textContent.includes('3D')`, 'the 3D view');
    await page.press('button[aria-label="Round torus"]');
    await page.until(isFamily('torus'), 'the flat torus');
    expect((await heights()).every((y, i) => Math.abs(y - flat[i]) < 1e-9), 'the way back moved a point');
    // The Klein bottle has no picture there.
    await choose(page, 'Klein bottle');
    await page.until(`document.querySelector('button.mode-toggle') === null`, 'the flat view of the Klein bottle');
  }],
  ['draws an arc and tangents over the side of a torus, and keeps a distance the short way round', async (page) => {
    await start(page);
    await choose(page, 'Torus');
    await bent(page);
    // The rectangle is 8 high and stands clear of the panel, with room for a line of words.
    const place = async (x, y) => {
      const [left, top] = await onScreen(page, x, y);
      return [left, top + await page.evaluate(`Math.min(0, document.getElementById('bend-panel').offsetTop - 34 - (innerHeight + 8 * .52 * parseInt(document.querySelector('.zoom-pill > span').textContent)) / 2)`)];
    };
    const click = async (x, y) => page.click(...await place(x, y));
    // From above the centre round to its right, which is beyond the side: the end comes in on the left.
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Arc (centre');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    for (const at of [[5.2, 1], [5.2, 2], [-5.8, 1]]) await click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,arc', 'an arc');
    await page.key('Escape');
    await page.key('v');
    await still(page);
    // How bright the picture is within two pixels of a place of the plane.
    const light = async (x, y) => {
      const [left, top] = await place(x, y);
      return page.evaluate(`(() => {
        const c = ${drawn()}, box = c.getBoundingClientRect(), s = c.width / box.width;
        const { data } = c.getContext('2d').getImageData(Math.round((${left} - box.x - 2) * s), Math.round((${top} - box.y - 2) * s), Math.round(5 * s), Math.round(5 * s));
        let most = 0;
        for (let i = 0; i < data.length; i += 4) most = Math.max(most, Math.max(data[i], data[i + 1], data[i + 2]) * data[i + 3] / 255);
        return most;
      })()`);
    };
    const turn = Math.PI / 9;
    const [on, off] = [await light(5.2 + Math.cos(turn) - 12, 1 - Math.sin(turn)), await light(5.2 + Math.cos(turn) - 12, 1 + Math.sin(turn))];
    expect(on > 120 && off < 60, `beyond the side the arc is ${on} bright and the place across from it ${off}`);
    // A circle on the left, and its two tangents from a point that sees it over the side.
    await page.key('q');
    await click(-5, -2.2);
    await page.untilDraft((list) => kinds(list).endsWith(',circle_radius'), 'a circle');
    await page.key('j');
    await click(3, -2);
    await click(-3, -2.2);
    await page.untilDraft((list) => kinds(list).endsWith('point,tangent,tangent'), 'two tangents');
    // The centre and the end of the arc are 1 apart over the side and are pushed to 3.
    const apart = (list) => { const [a, , b] = list.map((o) => o.kind.data.position), x = a.x - b.x; return Math.hypot(x - 12 * Math.round(x / 12), a.y - b.y - 8 * Math.round((a.y - b.y) / 8)); };
    await page.key('4');
    await click(5.2, 1);
    await click(-5.8, 1);
    await page.untilDraft((list) => Math.abs(apart(list) - 3) < 1e-6, 'the points to be 3 apart over the side');
    await page.key('Escape');
    await page.key('v');
    await still(page);
    const { x, y } = (await page.objects())[0].kind.data.position;
    await page.drag(await place(x, y), await place(x, y + 1.5));
    await page.untilDraft((list) => Math.abs(list[0].kind.data.position.y - y) > .5 && Math.abs(apart(list) - 3) < 1e-6, 'the distance to be kept in a drag');
  }],
  ['keeps the length of a segment while p goes from taxicab to Euclid', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(560, 420);
    await page.click(700, 300);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment');
    await page.key('Escape');
    await choose(page, 'ℓp');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.gauge?.q === 1`, 'the taxicab plane');
    expect(kinds(await page.objects()) === 'point,point,segment', 'the segment did not come along');
    expect(await page.evaluate(`document.querySelector('button.curv-toggle').textContent.includes('Taxicab')`), 'the geometry button does not name the norm');
    const ends = (d) => d.objects.filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position);
    const [a, b] = ends(await page.draft());
    const taxicab = Math.abs(b.x - a.x) + Math.abs(b.y - a.y);
    await page.until(`!!document.querySelector('input[aria-label^="p:"]')`, 'the p slider');
    await page.evaluate(`(async () => {
      const input = document.querySelector('input[aria-label^="p:"]');
      input.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      for (let i = 1; i <= 30; i++) {
        input.value = String(0.5 * i / 30);
        input.dispatchEvent(new Event('input', { bubbles: true }));
        await new Promise((r) => setTimeout(r, 16));
      }
      input.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }));
    })()`);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.gauge?.q === 0.5`, 'p to reach 2');
    const [c, d] = ends(await page.draft());
    const euclid = Math.hypot(d.x - c.x, d.y - c.y);
    expect(Math.abs(euclid - taxicab) < 1e-6, `the segment measured ${euclid}, not ${taxicab}`);
    // A circle is placed with its guide, and one undo brings the drag of p back.
    await page.key('c');
    await page.click(640, 360);
    await page.click(700, 360);
    await page.untilDraft((list) => kinds(list).endsWith('circle'), 'a circle of the normed plane');
    for (let i = 0; i < 4 && kinds(await page.objects()) !== 'point,point,segment'; i++) {
      await page.key('z', 'ctrl');
      await sleep(300);
    }
    expect(kinds(await page.objects()) === 'point,point,segment', 'undo did not take the circle away');
    expect((await page.draft()).geometry.gauge.q === 0.5, 'undoing the circle changed p');
    await page.key('z', 'ctrl');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.gauge?.q === 1`, 'one undo to bring p back');
  }],
  ['shapes the unit circle by its corners, both sides at once, and leaves the points alone', async (page) => {
    const at = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    await openDraft(page, { family: 'normed', model: 'normed_plane', gauge: { kind: 'hexagon' } }, [at(1, -2, -1), at(2, 2, 1)]);
    const gauge = async () => (await page.draft()).geometry.gauge;
    const { middle, empty, find } = await unitCircle(page);
    await empty();
    const right = await find(middle, [1, 0]);
    // It moves by as much as the pointer, so the corner is where the pointer takes it.
    const wide = (right[0] - middle[0]);
    await page.drag(right, [right[0] + .3 * wide, right[1] - .2 * wide]);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave'))?.geometry?.gauge?.corners?.length === 6`, 'the unit circle shaped by hand');
    const shaped = await gauge(), [one, , , other] = shaped.corners;
    expect(shaped.kind === 'polygon' && Math.abs(one.x - 1.3) < .08 && Math.abs(one.y - .2) < .08, `the corner is at ${JSON.stringify(one)}`);
    expect(one.x === -other.x && one.y === -other.y, `across from it is ${JSON.stringify(other)}`);
    expect(JSON.stringify((await page.objects())[0].kind.data.position) === '{"x":-2,"y":-1}', 'the point moved');
    // One drag, one step.
    await page.key('z', 'ctrl');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.kind === 'hexagon'`, 'one undo to bring the hexagon back');
    // The middle of a side pulled out is a corner, and there is one more across; a corner pushed in is gone.
    const side = await find(middle, [Math.cos(Math.PI / 6), -Math.sin(Math.PI / 6)]);
    await page.drag(side, [middle[0] + (side[0] - middle[0]) * 1.35, middle[1] + (side[1] - middle[1]) * 1.35]);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.corners?.length === 8`, 'two more corners');
    await page.drag(await find(middle, [1, 0]), [middle[0] + 20, middle[1]]);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.corners?.length === 6`, 'two corners to go');
    await page.press('.bend-panel button.link', 'Regular hexagon');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.kind === 'hexagon' && !document.querySelector('.bend-panel button.link')`, 'the regular hexagon again');
    // A point that lies on a corner is taken before it.
    await empty();
    const corner = await find(middle, [1, 0]);
    await page.key('p');
    await page.click(...corner);
    await page.untilDraft((list) => list.length === 3, 'a point on the corner');
    await page.key('Escape');
    await page.key('v');
    await empty();
    await page.drag(corner, [corner[0] + 40, corner[1] + 60]);
    await page.untilDraft((list) => list[2].kind.data.position.y < -.2, 'the point to be dragged');
    expect((await gauge()).kind === 'hexagon', 'the corner under the point was dragged');
    // The place on the diagonal of an lp circle says what p is.
    await choose(page, 'ℓp');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.q === 1`, 'the taxicab plane');
    await empty();
    const diagonal = await find(middle, [Math.SQRT1_2, -Math.SQRT1_2]);
    await page.drag(diagonal, [middle[0] + (diagonal[0] - middle[0]) * 2.4, middle[1] + (diagonal[1] - middle[1]) * 2.4]);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.kind === 'lp' && !JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.q`, 'the square of Chebyshev');
  }],
  ['raises a wind by the middle of the unit circle, and lets it die down', async (page) => {
    const at = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    await openDraft(page, { family: 'normed', model: 'normed_plane', gauge: { kind: 'lp', q: .5 } }, [at(1, -2, -1), at(2, 2, 1)]);
    const wind = async () => (await page.draft()).geometry.gauge.wind, blows = `!!JSON.parse(localStorage.getItem('pnm-autosave')).geometry.gauge.wind`;
    const { middle, empty } = await unitCircle(page), points = JSON.stringify((await page.objects()).slice(0, 2));
    await empty();
    expect(!(await page.evaluate(`document.querySelector('.bend-panel').textContent.includes('Still air')`)), 'a wind to be stilled where there is none');
    await page.drag(middle, [middle[0] + 60, middle[1]]);
    await page.until(blows, 'a wind');
    const there = await wind();
    expect(there.x > .15 && there.x < .9 && Math.abs(there.y) < .02, `the wind is ${JSON.stringify(there)}`);
    expect(JSON.stringify(await page.objects()) === points, 'the points moved');
    // It dies down smoothly, in one step.
    await page.press('.bend-panel button.link', 'Still air');
    await page.until(`!(${blows}) && !document.querySelector('.bend-panel button.link')`, 'still air');
    await page.key('z', 'ctrl');
    await page.until(blows, 'one undo to bring the wind back');
    expect(JSON.stringify(await wind()) === JSON.stringify(there), 'another wind came back');
    await page.key('z', 'ctrl');
    await page.until(`!(${blows})`, 'one more undo to still it');
    // Under a point the mark hangs below, and both can be taken.
    await page.key('p');
    await page.click(...middle);
    await page.untilDraft((list) => list.length === 3, 'a point in the middle');
    await page.key('Escape');
    await page.key('v');
    await empty();
    await page.drag([middle[0], middle[1] + 30], [middle[0] - 10, middle[1] - 90]);
    await page.until(blows, 'a wind from under the point');
    const up = await wind(), [, , point] = await page.objects();
    expect(up.y > .3 && Math.abs(up.x) < .2, `the wind is ${JSON.stringify(up)}`);
    expect(Math.hypot(point.kind.data.position.x, point.kind.data.position.y) < .05, 'the point went along');
  }],
  ['shapes a domain on the canvas: corners dragged, added and taken away, in one step each', async (page) => {
    const at = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    await openDraft(page, { family: 'hilbert', model: 'hilbert_domain', domain: { kind: 'triangle', funk: true } }, [at(1, .1, .1), at(2, -.1, -.1)]);
    // Two points put on the screen tell where every other place is.
    await page.key('p');
    await page.click(560, 440);
    await page.click(700, 360);
    const [p, q] = (await page.untilDraft((list) => list.length === 4, 'two points')).slice(2).map((o) => o.kind.data.position);
    const scale = 140 / (q.x - p.x), screen = (x, y) => [560 + (x - p.x) * scale, 440 - (y - p.y) * scale];
    await page.key('z', 'ctrl');
    await page.key('z', 'ctrl');
    await page.key('v');
    const domain = async () => (await page.draft()).geometry.domain, has = (n) => page.until(`(JSON.parse(localStorage.getItem('pnm-autosave')).geometry.domain.corners ?? []).length === ${n}`, `${n} corners`);
    const [cos, sin] = [Math.cos(Math.PI / 6), Math.sin(Math.PI / 6)];
    await sleep(400);
    await page.drag(screen(cos, -sin), screen(1.1, .1));
    await has(3);
    const shaped = await domain();
    expect(shaped.kind === 'polygon' && shaped.funk === true && shaped.corners.some((c) => Math.hypot(c.x - 1.1, c.y - .1) < .02), JSON.stringify(shaped));
    expect(JSON.stringify((await page.objects())[0].kind.data.position) === '{"x":0.1,"y":0.1}', 'the points moved');
    // The side on the left, pulled out.
    await page.drag(screen(-cos / 2, (1 - sin) / 2), screen(-.8, .7));
    await has(4);
    // Its corner pushed far over the line between its neighbours, where it is gone; the pointer is over the figure then.
    await page.drag(screen(-.8, .7), screen(.2, -.1));
    await has(3);
    await page.key('z', 'ctrl');
    await has(4);
    // The other distance keeps the shape, and a shape from the row takes its place.
    await page.press('.domain-row button[role="switch"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.domain.funk === undefined`, 'the other distance');
    await has(4);
    await page.press('.domain-row button', 'Square');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.domain.kind === 'square'`, 'the square');
    // With another tool in hand a press on a corner is for the tool.
    await page.key('p');
    await page.until(`document.querySelector('.dock-button[aria-label="Point"]').getAttribute('aria-pressed') === 'true'`, 'the point tool');
    expect(!(await page.evaluate(`document.querySelector('.geometry-canvas').classList.contains('hovering')`)), 'the marks are still there');
  }],
  ['measures inside a Hilbert domain and switches to Funk', async (page) => {
    await start(page);
    await choose(page, 'Hilbert');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'hilbert' || !!document.querySelector('.domain-row')`, 'the Hilbert geometry');
    await page.press('.domain-row button', 'Square');
    await page.key('c');
    await page.click(640, 400);
    await page.click(690, 400);
    await page.untilDraft((list) => kinds(list) === 'point,point,circle', 'a circle inside the domain');
    expect((await page.draft()).geometry.domain.kind === 'square', 'the domain is not the square');
    await page.press('.domain-row .bend-switch');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.domain?.funk === true`, "Funk's distance");
    expect(await page.evaluate(`document.querySelector('button.curv-toggle').textContent.includes('Funk')`), 'the geometry button does not say Funk');
  }],
  ['rules a Hilbert domain up to its edge and changes its shape in one step', async (page) => {
    await start(page);
    await choose(page, 'Hilbert');
    const domain = (kind) => page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.domain?.kind === '${kind}'`, `the domain ${kind}`);
    await page.press('.domain-row button', 'Hexagon');
    await domain('hexagon');
    // It stands between the tools and the panel: both ends of it on the column just beside the middle.
    await page.until(`(() => { const c = ${drawn()}, s = c.width / c.clientWidth; const d = c.getContext('2d').getImageData(Math.round(643 * s), 0, 1, c.height).data; const v = [...Array(c.height).keys()].filter((i) => d[4 * i + 3] > 60 && d[4 * i] + d[4 * i + 1] + d[4 * i + 2] > 150).map((i) => i / s); return v[0] > document.querySelector('.dock').getBoundingClientRect().bottom + 20 && v.at(-1) < document.getElementById('bend-panel').getBoundingClientRect().top - 20 && v.at(-1) - v[0] > 500; })()`, 'the whole hexagon between the tools and the panel');
    // The places of the lines on a row from just inside the edge, at 400, to the middle: rings and net, nearer one another towards the edge.
    const lines = `(() => { const c = ${drawn()}, s = c.width / c.clientWidth; const d = c.getContext('2d').getImageData(Math.round(405 * s), Math.round(409 * s), Math.round(231 * s), 1).data; const v = [...Array(d.length / 4).keys()].map((i) => d[4 * i] + d[4 * i + 1] + d[4 * i + 2] + d[4 * i + 3]); return v.flatMap((x, i) => (i > 2 && i < v.length - 3 && x > v[i - 1] && x >= v[i + 1] && x > 6 + Math.min(v[i - 3], v[i - 2], v[i + 2], v[i + 3]) ? [i / s] : [])); })()`;
    await page.until(`(() => { const at = ${lines}; return at.filter((x) => x < 77).length > at.filter((x) => x > 154).length + 3; })()`, 'lines that crowd towards the edge');
    await page.press('button[aria-label="Toggle grid"]');
    await page.until(`${lines}.length === 0`, 'the domain without lines');
    await page.press('button[aria-label="Toggle grid"]');
    // Another shape chosen on the way waits for the first; each is a step of its own.
    await page.press('.domain-row button', 'Square');
    await page.press('.domain-row button', 'Triangle');
    await domain('triangle');
    await page.key('z', 'ctrl');
    await domain('square');
    await page.key('z', 'ctrl');
    await domain('hexagon');
    // A point set on the way finds the shape it is going to be.
    await page.press('.domain-row button', 'Square');
    await page.key('p');
    await page.click(600, 380);
    await page.untilDraft((list) => kinds(list) === 'point', 'a point');
    await domain('square');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => !list.length, 'no point');
    await page.key('z', 'ctrl');
    await domain('hexagon');
    // The edge can be looked at from nearby.
    const zoom = `parseFloat([...document.querySelectorAll('span')].find((b) => /^\\d+%$/.test(b.textContent.trim())).textContent)`;
    const before = await page.evaluate(zoom);
    await page.press('button[aria-label="Zoom in"]');
    await page.until(`${zoom} > ${before}`, 'a nearer view');
  }],
  ['bends the plane with a black hole, and undoes it in one step', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(440, 330);
    await page.click(840, 330);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment of the flat plane');
    await choose(page, 'Black holes');
    // The hole comes in the middle of the view and grows: the plane bends round it.
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && o.kind.data.mass > .59), 'a hole with its whole mass');
    expect((await page.draft()).geometry.family === 'riemannian', 'the plane is not the Riemannian one');
    const box = await page.evaluate(`(() => { const b = document.querySelector('.bend-panel input').getBoundingClientRect(); return [b.right - 8, b.top + b.height / 2]; })()`);
    await page.click(...box);
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && o.kind.data.mass > 1.8), 'a heavy hole');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && Math.abs(o.kind.data.mass - .6) < 1e-9), 'the mass from before the slider');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'the flat plane again');
    expect(((await page.draft()).geometry ?? null) === null, 'the plane is still bent');
  }],
  ['sends a fan of light past two black holes and leaves with the figure', async (page) => {
    await start(page);
    await choose(page, 'Black holes');
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && o.kind.data.mass > .59), 'the first hole');
    const tool = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await tool('Black hole');
    await page.click(860, 300);
    await page.untilDraft((list) => list.filter((o) => o.kind.type === 'hole' && o.kind.data.mass > .59).length === 2, 'the second hole');
    await tool('Light fan');
    await page.click(340, 420);
    await page.click(460, 410);
    await page.untilDraft((list) => kinds(list).endsWith('point,point,beam'), 'the fan of light');
    await page.key('s');
    await page.click(460, 560);
    await page.click(820, 540);
    await page.untilDraft((list) => kinds(list).endsWith('segment'), 'a segment');
    // Back on the flat plane the holes are gone; the fan of light has no meaning there and is asked about.
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Euclidean"]');
    await page.press('.bend-blocked button', 'Delete and switch');
    await page.until(`!JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry`, 'the flat plane');
    expect(!(await page.draft()).objects.some((o) => ['hole', 'beam'].includes(o.kind.type)), 'a hole or its light is left on the flat plane');
    expect((await page.draft()).objects.some((o) => o.kind.type === 'segment'), 'the segment is gone');
  }],
  ['puts cosmic strings in the flat plane, which take the full turn away among them', async (page) => {
    const parts = (list) => list.filter((o) => o.kind.type === 'hole').map((o) => o.kind.data.mass);
    const near = (list, ...wanted) => { const now = parts(list); return now.length === wanted.length && now.every((m, i) => Math.abs(m - wanted[i]) < 1e-6); };
    await start(page);
    await page.key('s');
    await page.click(440, 330);
    await page.click(840, 330);
    await choose(page, 'Cosmic strings');
    // The black hole goes, one string comes in the middle of the view, and the figure stays.
    await page.untilDraft((list) => near(list, .125), 'a string round which 45° are missing');
    expect((await page.draft()).geometry.strings === true && kinds(await page.objects()).startsWith('point,point,segment'), 'the figure or its plane is another');
    expect(!(await page.evaluate(`!!document.querySelector('button[aria-label="Colour by curvature"]')`)), 'a flat plane offers to colour its curvature');
    await page.press('.bend-marks button', 'half a turn');
    await page.untilDraft((list) => near(list, .5), 'half a turn missing');
    await page.until(`document.querySelector('.bend-panel input[type="range"]').getAttribute('aria-valuetext') === '180°'`, 'the slider to say so');
    // A second one, chosen as it is made, gets no more than the first leaves.
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Cosmic string');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await page.click(860, 300);
    await page.untilDraft((list) => near(list, .5, .125), 'the second string');
    await page.press('.bend-marks button', 'half a turn');
    await page.untilDraft((list) => parts(list).reduce((a, b) => a + b, 0) > .9, 'what the first string leaves');
    expect(parts(await page.objects()).reduce((a, b) => a + b, 0) < .95 + 1e-9, 'more than there is room for is missing');
    await choose(page, 'Black holes');
    await page.untilDraft((list) => parts(list).length === 1 && parts(list)[0] > .59, 'one black hole and no string');
    expect(!(await page.draft()).geometry.strings, 'the black hole stands among strings');
  }],
  ['curves the plane into a wormhole and a torus, each in one undo step', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(440, 330);
    await page.click(840, 330);
    await page.key('p');
    await page.click(1200, 400);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment,point', 'a segment and a point far out');
    await choose(page, 'Black holes');
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && o.kind.data.mass > .59), 'the black hole');
    const surface = (kind, size) => page.until(`(() => { const s = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.surface; return s?.kind === '${kind}' && Math.abs(s.size - ${size}) < 1e-9; })()`, `the ${kind} of size ${size}`);
    // The hole and its centre belong to the plane of the holes; the figure stays.
    await choose(page, 'Wormhole');
    await surface('wormhole', 1.5);
    expect(kinds(await page.objects()) === 'point,point,segment,point', `on the wormhole there are ${kinds(await page.objects())}`);
    await page.press('.bend-marks button', 'wide');
    await surface('wormhole', 3);
    // The rectangle of the torus has no room for the point far out.
    await choose(page, 'Torus');
    await page.until(`document.querySelector('.bend-blocked')`, 'the far point to be named');
    await page.press('.bend-blocked button', 'Delete and switch');
    await page.until(isFamily('torus'), 'the flat torus');
    expect(kinds(await page.objects()) === 'point,point,segment', 'the far point is still there');
    await page.press('button[aria-label="Round torus"]');
    await surface('ring', .55);
    await page.key('z', 'ctrl');
    await page.until(isFamily('torus'), 'the flat torus again');
    for (const size of [3, 1.5]) {
      await page.key('z', 'ctrl');
      await surface('wormhole', size);
    }
    expect(kinds(await page.objects()) === 'point,point,segment,point', 'undo did not bring the far point back');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && o.kind.data.mass > .59), 'the black hole again');
  }],
  ['turns the plane on a potter’s wheel, whose outline is shaped in the panel and on the body in 3D', async (page) => {
    const outline = async () => (await page.draft()).geometry?.surface?.outline?.map((p) => [p.x, p.y]) ?? null;
    const shaped = (rule, what) => page.until(`(() => { const o = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.surface?.outline?.map((p) => [p.x, p.y]); return !!o && (${rule})(o); })()`, what);
    const vase = '(o) => o.length === 5 && o[2][0] === 2.5 && o[2][1] === -.2';
    await start(page);
    await page.key('s');
    await page.click(440, 330);
    await page.click(840, 330);
    await choose(page, 'Pottery');
    await shaped(vase, 'the vase');
    expect(kinds(await page.objects()).startsWith('point,point,segment'), 'the figure is another');
    await page.until(`document.querySelector('.bend-panel input[type="range"]').getAttribute('aria-valuenow') === '1' || document.querySelector('.bend-panel input[type="range"]').value === '1'`, 'the outline to be turned up');
    // The widest place of the vase, as the canvas draws it: 1.6 units of the surface are one of the picture.
    const canvas = async () => page.evaluate(`(() => { const b = document.querySelector('canvas.outline').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2, b.width / 7.6]; })()`);
    const [x, y, scale] = await canvas();
    const place = (r, z) => [x + r / 1.6 * scale, y - z / 1.6 * scale];
    await page.drag(place(2.5, -.2), place(2.8, -.2));
    await shaped('(o) => o.length === 5 && Math.abs(o[2][0] - 2.8) < .06', 'a wider belly');
    await page.key('z', 'ctrl');
    await shaped(vase, 'the vase again after one undo');
    // By the keyboard, and another outline to begin with.
    await page.evaluate(`document.querySelector('canvas.outline').focus()`);
    await page.key('PageUp');
    await page.key('ArrowRight');
    await shaped('(o) => o[1][0] > 1.95', 'the first place moved by an arrow key');
    await page.press('.outlines button', 'Bowl');
    await shaped('(o) => o.length === 4 && o[3][0] === 3', 'the bowl');
    await page.key('z', 'ctrl');
    await page.key('z', 'ctrl');
    await shaped(vase, 'the vase after two undos');
    // In 3D the panel leaves the outline to the body, whose rim has the same places.
    await page.press('button.mode-toggle');
    await page.until(`document.querySelector('button.mode-toggle').textContent.includes('3D')`, 'the 3D view');
    await page.until(`!document.querySelector('canvas.outline')`, 'the outline to leave the panel');
  }],
  ['lays a solid flat, lights up the edges that are glued, and folds it up in 3D', (page) => watched(page, async () => {
    const solid = (rule, what) => page.until(`(() => { const g = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry; return (${rule})(g?.polyhedron, g); })()`, what);
    await start(page);
    await page.key('s');
    await page.click(590, 330);
    await page.click(690, 330);
    await choose(page, 'Polyhedra');
    await solid('(p) => p?.kind === "box" && p.size.join() === "4,3,2"', 'the box');
    expect(kinds(await page.objects()).startsWith('point,point,segment'), 'the figure is another');
    // Dudeney's room of 30 × 12 × 12 feet, five feet to a unit: from the spider to the fly it is 40 feet, over five of its sides.
    await openDraft(page, { family: 'polyhedral', model: 'polyhedron_net', polyhedron: { kind: 'box', size: [6, 2.4, 2.4] } }, [spot(1, -5.2, 0), spot(2, 3.2, 0), { id: 3, kind: { type: 'segment', data: { start: 1, end: 2 } } }]);
    // The solids and the edges of the box are unfolded from the name of the solid, in the place of the slider.
    const unfold = async (open) => {
      await page.press('.solid-pick');
      await page.until(`!!document.querySelector('#solid-sheet') === ${open} && !!document.querySelector('.time-slider') === ${!open}`, open ? 'the solids to choose from' : 'the slider');
      await still(page);
    };
    await page.until(`!!window.eng && document.querySelector('.solid-pick')?.textContent.trim() === 'Box'`, 'the panel');
    expect(await page.evaluate(`!document.querySelector('.edges') && !document.querySelector('.domain-row')`), 'the solids are unfolded from the start');
    await still(page);
    const way = await page.evaluate(`eng.polyhedron_place(-9, 0)[2]`);
    expect(Math.abs(way - 3.6) < 1e-9, `a place beside the net is ${way} away from it`);
    const long = await page.evaluate(`(() => { const run = eng.hyperbolic_curves(52, .25); let sum = 0; for (let i = 4; i < run.length; i += 2) { const step = Math.hypot(run[i] - run[i - 2], run[i + 1] - run[i - 1]); if (step < 7) sum += step; } return sum; })()`);
    expect(Math.abs(long - 8) < 1e-6, `the shortest way is ${long} long`);
    // A cut edge that is pointed at lights up with the one it is glued to, here at the other end of the net.
    const amber = (left, right) => `(() => { const c = ${drawn()}, s = c.width / c.clientWidth, d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) { const x = (i / 4) % c.width / s; if (x > ${left} && x < ${right} && d[i] > 150 && d[i + 1] > 100 && d[i + 2] < 110 && d[i] - d[i + 2] > 80) n++; } return n; })()`;
    // The net reaches from −5.4 to 11.4, and its middle is that of the picture.
    const [[middle], [x, y]] = [await amid(page, 0, 0), await amid(page, 8.4, 0)];
    expect(await page.evaluate(amber(0, 2000)) === 0, 'an edge is lit already');
    await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await page.until(`${amber(0, middle)} > 100 && ${amber(middle, 2000)} > 100`, 'both copies of the edge to light up');
    await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 640, y: 740 });
    await page.until(`${amber(0, 2000)} === 0`, 'the light to go out');
    // One step of a slider is one undo step.
    await unfold(true);
    await page.evaluate(`document.querySelector('input[aria-label="Width of the box"]').focus()`);
    await page.key('ArrowRight');
    await solid('(p) => p?.size[1] === 2.5', 'a wider box');
    await page.press('button[aria-label="Undo"]');
    await solid('(p) => p?.size[1] === 2.4', 'the box as it was');
    await unfold(false);
    // The slider leads into space, where the net closes and opens again.
    const fold = (at) => page.until(`document.querySelector('button.mode-toggle').textContent.includes('3D') && document.querySelector('input[aria-label^="Fold"]').value === '${at}'`, `the fold at ${at}`);
    await page.press('.time-slider .bend-marks button', '1 solid');
    await fold(1);
    await page.press('.time-slider .bend-marks button', '0 net');
    await fold(0);
    // The spider sits beside the net of the octahedron.
    await unfold(true);
    await page.press('.domain-row[aria-label="Solid"] button', 'Octahedron');
    await page.until(`!!document.querySelector('.bend-blocked')`, 'the question');
    await page.press('.bend-blocked button', 'Delete and switch');
    await solid('(p) => p?.kind === "octahedron" && !p.size', 'the octahedron');
    await page.until(`!document.querySelector('.edges') && document.querySelector('.solid-pick').textContent.trim() === 'Octahedron'`, 'the sizes of the box to go');
    await choose(page, 'Torus');
    await solid('(p, g) => !p && g?.family === "torus"', 'the torus');
  })],
  ['builds in a plane of a few points, slides its prime and rolls it up into a torus', (page) => inked(page, async () => {
    const plane = (p, what = `the points mod ${p}`) => page.until(`(() => { const g = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry; return g?.family === 'finite' && g.finite.p === ${p}; })()`, what);
    const places = (list) => list.filter((o) => o.kind.type === 'point').map((o) => `${o.kind.data.position.x},${o.kind.data.position.y}`).join(' ');
    await start(page);
    await page.key('l');
    await page.click(590, 430);
    await page.click(700, 380);
    await page.untilDraft((list) => kinds(list) === 'point,point,line', 'a line');
    const before = places(await page.objects());
    await page.key('v');
    await choose(page, 'Finite');
    await plane(7);
    expect(places(await page.objects()).split(/[ ,]/).every((n) => Number.isInteger(Number(n)) && Math.abs(n) <= 3), 'a point is not at a place of the plane');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => places(list) === before, 'the plane as it was, in one step');
    // A click goes to the nearest place, and takes the point that is there.
    await openDraft(page, { family: 'finite', model: 'finite_grid', finite: { p: 7 } }, [spot(1, -1, -1), spot(2, 3, 2)]);
    await page.until('!!window.eng', 'the engine');
    await still(page);
    const click = async (x, y) => page.click(...await amid(page, x, y));
    await page.key('l');
    await click(-1.3, -.8);
    await click(1.3, .2);
    await page.untilDraft((list) => kinds(list) === 'point,point,point,line' && places(list) === '-1,-1 3,2 1,0' && list[3].kind.data.start === 1, 'a line through the point that was there');
    const dots = (id) => page.evaluate(`(() => { const all = eng.finite_dots(); for (let i = 0; i < all.length;) { const [of, count] = [all[i], all[i + 1]]; if (of === ${id}) return count / 2; i += 2 + count; } return 0; })()`);
    expect(await dots(4) === 7, `the line has ${await dots(4)} points`);
    await page.key('c');
    await click(3, 2);
    await click(1, 0);
    await page.untilDraft((list) => kinds(list).endsWith('line,circle') && list[4].kind.data.center === 2 && list[4].kind.data.through === 3, 'a circle by the points that are there');
    expect(await dots(5) === 8, `the circle has ${await dots(5)} points`);
    await page.key('Escape');
    await pick(page, 'Quadrance');
    await click(-1, -1);
    await click(3, 2);
    await page.untilDraft((list) => list.at(-1).kind.type === 'measure' && list.at(-1).kind.data.quantity === 'quadrance', 'the quadrance');
    // 4² + 3² is 25, which is 4 more than three times 7.
    const worth = await page.evaluate('eng.measurements(52)[1]');
    expect(worth === 4, `the quadrance is ${worth}, not 4`);
    await page.key('Escape');
    await page.key('v');
    // Where the points were is remembered while the slider is dragged, however few there are on the way, and it is one step.
    const drawing = places(await page.objects()), slide = (key) => page.key(key);
    await page.evaluate(`document.querySelector('input[aria-label^="p:"]').focus()`);
    await slide('ArrowRight');
    await plane(11);
    expect(places(await page.objects()) === drawing, 'a larger prime moved the points');
    await page.press('button[aria-label="Undo"]');
    await plane(7);
    const track = await page.evaluate(`(() => { const r = document.querySelector('input[aria-label^="p:"]').getBoundingClientRect(); return [r.x, r.y + r.height / 2, r.width]; })()`), on = (i) => [track[0] + 8 + (track[2] - 16) * i / 7, track[1]];
    const mouse = (type, [x, y]) => page.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
    await mouse('mousePressed', on(2));
    await mouse('mouseMoved', on(0));
    await plane(3);
    await mouse('mouseMoved', on(4));
    await mouse('mouseReleased', on(4));
    await plane(13);
    expect(places(await page.objects()) === drawing, 'the points did not come back from the smallest plane');
    await page.press('button[aria-label="Undo"]');
    await plane(7, 'the drag of the slider to be one step');
    // A point goes from place to place, and by the keys to the next one.
    await still(page);
    await page.drag(await amid(page, -1, -1), await amid(page, -2.2, 1.3));
    await page.untilDraft((list) => places(list).startsWith('-2,1 '), 'the point to be dragged');
    await page.key('ArrowUp');
    await page.untilDraft((list) => places(list).startsWith('-2,2 '), 'the point to go one place up');
    await page.press('button.mode-toggle');
    await page.until(`document.querySelector('button.mode-toggle').textContent.includes('3D')`, 'the torus');
    expect(await page.evaluate(`document.querySelectorAll('input[aria-label^="p:"]').length`) === 1, 'the slider is not there on the torus');
    // On the torus a point is taken before the dots of the line and the circle that pass there.
    await page.evaluate('words = {}');
    await still3d(page);
    const at = () => page.evaluate(`eng.snapshot().objects.filter((o) => o.kind.type === 'point').map((o) => o.kind.data.position.x + ',' + o.kind.data.position.y).join(' ')`), first = await at();
    let taken = null;
    for (const name of ['P1', 'P2', 'P3']) {
      const { x, y } = await page.evaluate(`words[${JSON.stringify(name)}]`), hold = [x - 9, y + 9];
      await page.drag(hold, [hold[0] + 60, hold[1] + 25]);
      if (await at() !== first) { taken = name; break; }
    }
    expect(taken, 'no point can be dragged on the torus');
  })],
  ['folds a sheet of paper by each of the seven axioms, each with its tool', (page) => watched(page, async () => {
    const paper = await sheet(page), { by, fold, tap, drag, points, said } = paper;
    const all = () => page.press('.fold-all');
    const [A, B, C, D] = [[-4, -4], [4, -4], [4, 4], [-4, 4]];
    const through = ([a, b, d], [x, y]) => Math.abs(a * x + b * y - d) < 1e-9;
    await by(1);
    let [f] = await fold(1, async () => { await tap(...A); await tap(...C); await tap(1, -1); });
    expect(f.how === 'through through' && through(f.crease, A) && through(f.crease, C), `O1: ${JSON.stringify(f)}`);
    await by(2);
    [f] = await fold(1, () => drag(A, B));
    expect(f.how === 'onto' && near(across(f.crease, A), B), `O2: ${JSON.stringify(f)}`);
    // Tapped one after the other they say the same, and what is tapped again is let go of.
    [f] = await fold(1, async () => { await tap(...D); await tap(...D); await tap(...A); await tap(...C); });
    expect(f.how === 'onto' && near(across(f.crease, A), C), `O2 by tapping: ${JSON.stringify(f)}`);
    await by(3);
    [f] = await fold(1, async () => { await tap(-4, 1); await tap(4, 1); });
    expect(f.how === 'align' && Math.abs(f.crease[1]) < 1e-9 && Math.abs(f.crease[2]) < 1e-9, `O3 by tapping: ${JSON.stringify(f)}`);
    [f] = await fold(1, () => drag([2, -4], [4, 1]));
    expect(f.how === 'align' && through(f.crease, B) && through(f.crease, D), `O3: ${JSON.stringify(f)}`);
    // Tapped on the paper, a place becomes a point, named after the corners.
    await by(4);
    [f] = await fold(1, async () => { await tap(-2.5, 1.5); await tap(-1.6, -4); });
    const { E } = await points();
    expect(E && near(E, [-2.5, 1.5], .05), `the point is ${JSON.stringify(await points())}`);
    expect(f.how === 'through itself' && through(f.crease, E) && Math.abs(f.crease[1]) < 1e-9, `O4: ${JSON.stringify(f)}`);
    // The nearer point is brought onto the lower side in two ways, and a third point is too far from the side to be.
    await by(5);
    await drag([-1.4, .1], [1.4, -4]);
    await tap(-1, -2);
    await page.until(`document.querySelector('.fold-said:last-of-type')?.textContent === 'O5 · 2 folds'`, 'the two folds of O5');
    let two = await fold(2, all);
    const { F, G } = await points();
    expect(two.every(({ how, crease }) => how === 'onto through' && through(crease, G) && Math.abs(across(crease, F)[1] + 4) < 1e-9) && !near(two[0].crease, two[1].crease, .1), `O5: ${JSON.stringify(two)}`);
    const back = async (count) => { for (let i = 0; i < count; i++) await page.key('z', 'ctrl'); };
    await back(2);
    await by(6);
    await drag([1.5, -3.1], [2.6, -4]);
    await drag([1, 2], [-4, 2.7]);
    await page.until(`document.querySelector('.fold-said:last-of-type')?.textContent === 'O6 · 3 folds'`, 'the three folds of O6');
    const three = await fold(3, all), now = await points(), [H, I] = Object.values(now).slice(-2);
    expect(three.every(({ how, crease }) => how === 'onto onto' && Math.abs(across(crease, H)[1] + 4) < 1e-9 && Math.abs(across(crease, I)[0] + 4) < 1e-9), `O6: ${JSON.stringify(three)} for ${H} and ${I}`);
    // Pointed at, one of them is tried, and a click takes it alone.
    await back(3);
    for (const spot of [H, [2.6, -4], I, [-4, 2.7]]) await tap(...spot);
    await page.until(`!!document.querySelector('.fold-all')`, 'the three folds again');
    const [na, nb, nd] = three[1].crease, foot = [na * nd, nb * nd];
    [f] = await fold(1, () => tap(...foot));
    expect(near(f.crease, three[1].crease), `the click took ${JSON.stringify(f)}, not ${JSON.stringify(three[1])}`);
    await by(7);
    [f] = await fold(1, async () => { await drag([2.6, -1], [3.1, -4]); await tap(4, .7); });
    expect(f.how === 'onto itself' && Math.abs(f.crease[0]) < 1e-9, `O7: ${JSON.stringify(f)}`);
    expect(await said() === 'O7', 'something is still said of a fold that is made');
    // What cannot be done is said, and leaves nothing.
    await by(5);
    await fold(0, async () => { await drag([1.2, 2.6], [2.2, -4]); await tap(2.8, 1.8); });
    await page.until(`document.querySelector('.fold-said:last-of-type')?.textContent === 'O5 · no fold'`, 'no fold through a point that is too near');
    await page.key('Escape');
    await page.until(`document.querySelector('.fold-said:last-of-type').textContent === 'O5'`, 'what was said to go');
  })],
  ['folds thirds after Haga, the double of a cube after Messer, a triangle, and an angle in three after Abe', (page) => watched(page, async () => {
    const [A, B, C, D] = [[-4, -4], [4, -4], [4, 4], [-4, 4]];
    let paper = await sheet(page);
    const measure = async (from, to) => { await pick(page, 'Distance between two points'); await paper.tap(...from); await paper.tap(...to); return page.evaluate('eng.measurements(52)[1]'); };
    const meet = async (one, other) => { await page.key('x'); await paper.tap(...one); await paper.tap(...other); await paper.by(2); return Object.values(await paper.points()).at(-1); };
    // The middle of the upper side, and the corner A onto it: the crease cuts AD at 3/8.
    await paper.fold(1, () => paper.drag(A, B));
    const E = await meet([0, 1], [2, 4]);
    expect(near(E, [0, 4]), `the middle of CD is at ${E}`);
    const [haga] = await paper.fold(1, () => paper.drag(A, E));
    const F = await meet([-4, -2], [-3, haga.crease[2] / haga.crease[1] + 3 * haga.crease[0] / haga.crease[1]]);
    expect(Math.abs(apart(D, F) / 8 - 3 / 8) < 1e-9, `DF is ${apart(D, F) / 8} of the side`);
    // B lands on the line that cuts BC at two thirds from C.
    await pick(page, 'Where it lands');
    await paper.tap(...B);
    await paper.tap(2, (haga.crease[2] - 2 * haga.crease[0]) / haga.crease[1]);
    const landed = across(haga.crease, B);
    expect(near(Object.values(await paper.points()).at(-1), landed), `B lands at ${Object.values(await paper.points()).at(-1)}, not ${landed}`);
    await page.key('s');
    await paper.tap(...E);
    await paper.tap(...landed);
    const G = await meet([2, 4 - 2 * (4 - landed[1]) / landed[0]], [4, 2]);
    expect(Math.abs(apart(C, G) / 8 - 2 / 3) < 1e-9, `CG is ${apart(C, G) / 8} of the side`);
    expect(Math.abs(await measure(C, G) - 16 / 3) < 1e-9, 'the length CG is not measured');
    // Creases at a third and two thirds, then B onto AD while G goes onto the upper one: AD is cut in the ratio of the edges of two cubes.
    await paper.by(4);
    await paper.fold(1, async () => { await paper.tap(...G); await paper.tap(4, 1); });
    await paper.by(3);
    await paper.fold(1, () => paper.drag([-2.5, 4], [-2.5, -4 / 3]));
    await paper.by(6);
    await paper.drag(B, [-4, 2.6]);
    await paper.drag(G, [-1.6, 4 / 3]);
    await page.until(`/^O6 ·/.test(document.querySelector('.fold-said:last-of-type')?.textContent ?? '') || eng.snapshot().objects.at(-1).kind.data.conditions?.length === 2`, 'the fold of Messer');
    if (/ · /.test(await paper.said())) await page.press('.fold-all');
    const ratios = (await paper.folds()).filter((f) => f.how === 'onto onto').map(({ crease }) => across(crease, B)).map((at) => (4 - at[1]) / (at[1] + 4));
    expect(ratios.some((r) => Math.abs(r - Math.cbrt(2)) < 1e-9 || Math.abs(1 / r - Math.cbrt(2)) < 1e-9), `the ratios are ${ratios}`);
    // B onto the middle line by a crease through A: the third corner of an equilateral triangle.
    paper = await sheet(page);
    await paper.fold(1, () => paper.drag(A, B));
    await paper.by(5);
    const [third] = await paper.fold(1, async () => { await paper.drag(B, [0, 1]); await paper.tap(...A); }), top = across(third.crease, B);
    expect(Math.abs(apart(A, top) - 8) < 1e-9 && Math.abs(apart(B, top) - 8) < 1e-9, `the third corner is at ${top}`);
    // Abe: two creases at the same distance, then the corner onto the lower one and the end of the upper onto the leg.
    paper = await sheet(page);
    await paper.fold(1, () => paper.drag(A, D));
    await paper.by(3);
    await paper.fold(1, () => paper.drag([1.5, -4], [1.5, 0]));
    const Q = await meet([1.5, 0], [-4, 1.6]);
    await page.key('s');
    await paper.tap(...A);
    await paper.tap(1, 3);
    const P = Object.values(await paper.points()).at(-1);
    await paper.by(6);
    await paper.drag(A, [2.6, -2]);
    await paper.drag(Q, [A[0] + (P[0] - A[0]) * .42, A[1] + (P[1] - A[1]) * .42]);
    await page.until(`/^O6 · \\d folds/.test(document.querySelector('.fold-said:last-of-type')?.textContent ?? '') || eng.snapshot().objects.at(-1).kind.data.conditions?.length === 2`, 'the folds of Abe');
    if (/ · /.test(await paper.said())) await page.press('.fold-all');
    const angle = Math.atan2(P[1] - A[1], P[0] - A[0]), parts = (await paper.folds()).filter((f) => f.how === 'onto onto').map(({ crease }) => across(crease, A)).map((at) => Math.atan2(at[1] - A[1], at[0] - A[0]));
    expect(parts.some((part) => Math.abs(part - angle / 3) < 1e-9), `an angle of ${angle} has the parts ${parts}`);
  })],
  ['folds a seventh of a turn, which needs three folds of O6 at once', (page) => watched(page, async () => {
    const paper = await sheet(page), { by, fold, drag, tap } = paper;
    // Halves of halves: x = 0 and -2, y = 0, ±1 and ±2.
    for (const [from, to] of [[[-4, -4], [4, -4]], [[-4, -4], [-4, 4]], [[1.5, 4], [1.5, 0]], [[2.6, 2], [2.6, 0]], [[1.5, -4], [1.5, 0]], [[2.6, -2], [2.6, 0]], [[-4, 3], [0, 3]]]) {
      const nth = Math.abs(from[0]) === 4 && Math.abs(from[1]) === 4 ? 2 : 3;
      if (await paper.said() !== `O${nth}`) await by(nth);
      await fold(1, () => drag(from, to));
    }
    await page.key('x');
    for (const spot of [[0, 3], [1.5, 1], [-2, 3], [1.5, -2]]) await tap(...spot);
    await by(6);
    const { E, F } = await paper.points();
    expect(E && F && near(E, [0, 1]) && near(F, [-2, -2]), `the points are ${JSON.stringify(await paper.points())}, ${await page.evaluate(`document.querySelector('.hint').textContent`)}`);
    await drag(E, [3.2, -1]);
    await drag(F, [0, 3]);
    await page.until(`document.querySelector('.fold-said:last-of-type')?.textContent === 'O6 · 3 folds'`, 'three folds');
    const slopes = (await fold(3, () => page.press('.fold-all'))).map(({ crease: [a, b] }) => -a / b).sort((a, b) => b - a);
    expect(slopes.every((t, k) => Math.abs(t - 2 * Math.cos(2 * Math.PI * (k + 1) / 7)) < 1e-9), `the slopes are ${slopes}`);
  })],
  ['solves a cubic after Beloch in its example, whose three folds follow the sliders', (page) => watched(page, async () => {
    await example(page, 'Three folds that solve a cubic', '2D');
    // t^3 + a t^2 + b t + c = 0.
    const solved = async (a, b, c) => {
      const slopes = (await creases(page)).map(({ crease: [x, y] }) => -x / y), off = slopes.map((t) => Math.abs(t ** 3 + a * t * t + b * t + c));
      expect(slopes.length === 3 && off.every((v) => v < 1e-9) && new Set(slopes.map((t) => t.toFixed(6))).size === 3, `the slopes are ${slopes}`);
    };
    await solved(0, -3, 1);
    // The points, the lines and the folds follow the sliders: the second point is at (c - a, b).
    for (const [name, value, x, y] of [['a', .99, .01, -3], ['b', -1.98, .01, -1.98], ['c', -.99, -1.98, -1.98]]) {
      await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Parameter ${name}"]'); box.value = '${value}'; box.dispatchEvent(new Event('input', { bubbles: true })); box.dispatchEvent(new Event('change', { bubbles: true })); })()`);
      await page.until(`(() => { const all = eng.point_positions(); for (let i = 0; i < all.length; i += 3) if (Math.abs(all[i + 1] - ${x}) < 1e-9 && Math.abs(all[i + 2] - ${y}) < 1e-9) return true; return false; })()`, `the point to follow ${name}`);
    }
    await solved(.99, -1.98, -.99);
  })],
  ['has nothing round the paper: no grid, no axes and no formulas', (page) => watched(page, async () => {
    const offered = () => page.evaluate(`[...document.querySelectorAll('button[aria-label="Toggle grid"], button[aria-label="Toggle axes"], .dock-button[aria-label="Function"]')].map((b) => b.getAttribute('aria-label')).join()`);
    await start(page);
    expect(/Toggle grid.*Toggle axes/.test(await offered()), `the plane offers ${await offered()}`);
    await sheet(page);
    expect(await offered() === '', `the paper still offers ${await offered()}`);
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    const found = await page.evaluate(`[...document.querySelectorAll('[role="option"]')].map((o) => o.textContent).filter((t) => /formula|slider|grid|axes/i.test(t)).join()`);
    expect(found === '', `the palette offers ${found}`);
  })],
  ['shows why a crease is where it is, and sweeps out a parabola and an ellipse', (page) => inked(page, async () => {
    const paper = await sheet(page), { fold, drag, tap } = paper;
    const kinds = () => page.evaluate(`eng.snapshot().objects.filter((o) => !o.kind.type.startsWith('paper')).map((o) => o.kind.type).join()`);
    /** Whether a long stroke of the last picture keeps to a curve of the paper, given by how far a place is from it. */
    const drawn = async (off, what) => {
      const [ox, oy] = await paper.at(0, 0), [x1] = await paper.at(1, 0), unit = x1 - ox;
      await page.until(`strokes.some(({ lines }) => lines.some((run) => run.length > 40 && run.every(([sx, sy]) => { const x = (sx - ${ox}) / ${unit}, y = (${oy} - sy) / ${unit}; return Math.abs(${off}) < .03; })))`, what);
    };
    const parabola = 'Math.hypot(x, y + 2) - (y + 4)'; // focus (0, -2), directrix y = -4
    await page.key('p');
    await tap(0, -2);
    // Only a fold that lands on a line has such a curve.
    expect(await page.evaluate(`!document.querySelector('button[aria-label="Show why"]')`), 'there is a switch with nothing to show');
    await paper.by(5);
    // The switch slides in with the tool: pressed on its way, it would not be hit.
    await still(page);
    await page.press('button[aria-label="Show why"]');
    await page.until(`document.querySelector('button[aria-label="Show why"]').getAttribute('aria-checked') === 'true'`, 'the switch to be on');
    await still(page);
    await drag([0, -2], [1, -4]);
    await drawn(parabola, 'the parabola of a point that is brought onto a side');
    // The crease through a second point touches it, and the two lengths at that place are equal.
    const [{ id, crease }] = await fold(1, () => tap(-4, -4));
    const why = JSON.parse(await page.evaluate(`eng.fold_reasons(eng.snapshot().objects.find((o) => o.id === ${id}).kind.data.conditions, eng.crease(${id}))`));
    expect(why.curves.map((c) => c.name).join() === 'parabola,circle' && why.touches.length === 1, JSON.stringify(why.touches));
    const [px, py, x, y, qx, qy] = why.touches[0];
    expect(near(across(crease, [px, py]), [qx, qy]) && Math.abs(Math.hypot(x - px, y - py) - Math.hypot(x - qx, y - qy)) < 1e-9, JSON.stringify(why.touches));
    await page.press('button[aria-label="Show why"]');
    // All the folds that bring it there, and the curve they touch; one step to undo.
    const before = await kinds();
    await drag([0, -2], [1, -4]);
    await page.press('.fold-all', 'Trace');
    await page.until(`eng.swept_creases().length > 4 * 40`, 'the creases');
    expect(await kinds() === `${before},point_on,fold,envelope`, await kinds());
    await drawn(parabola, 'the envelope of the creases');
    await page.key('z', 'ctrl');
    await page.until(`eng.swept_creases().length === 0`, 'the trace to be undone');
    expect(await kinds() === before, await kinds());
    // On a round sheet the rim is the target, and the creases touch an ellipse.
    await takeSheet(page, 'Circle');
    await page.until(`!!document.querySelector('.bend-blocked') || eng.snapshot().geometry.paper.kind === 'circle'`, 'the round sheet');
    if (await page.evaluate(`!!document.querySelector('.bend-blocked')`)) await page.press('.bend-blocked button', 'Delete and switch');
    await page.until(`eng.snapshot().geometry.paper.kind === 'circle'`, 'the round sheet');
    await still(page);
    await paper.by(5);
    const radius = await page.evaluate('eng.snapshot().geometry.paper.size');
    // The paper is folded over the rim by the time the point is let go there.
    const [from, to] = [await paper.at(0, -2), await paper.at(radius, 0)];
    await press(page, 'mousePressed', ...from);
    for (const part of [.3, .7, 1]) await press(page, 'mouseMoved', ...from.map((v, i) => v + (to[i] - v) * part));
    const flap = `(() => { const all = eng.folded_view(); let n = 0; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0 && all[i + 3]) n++; return n; })()`;
    await page.until(`${flap} === 2`, 'the paper to be on its way');
    await sleep(300);
    await press(page, 'mouseReleased', ...to);
    await page.press('.fold-all', 'Trace');
    // The slider comes with the first crease, and the sheet makes room for it.
    await still(page);
    await drawn(`Math.hypot(x, y) + Math.hypot(x, y + 2) - ${radius}`, 'the ellipse');
  })],
  ['folds lines for good part by part, checks a corner, and mends it', (page) => watched(page, async () => {
    const paper = await sheet(page), { fold, tap } = paper;
    const folded = () => page.evaluate(`(() => { const all = eng.folded_parts(), out = {}; for (let i = 0; i < all.length; i += 3 + all[i + 2]) (out[all[i]] ??= [0, 0, 0])[all[i + 1]] += all[i + 2] / 4; return JSON.stringify(out); })()`);
    const corner = () => page.evaluate(`JSON.parse(eng.corner_checks())[0]`);
    // Two creases that cross in the middle: four parts.
    const [{ id: across }] = await fold(1, () => paper.drag([-4, -4], [-4, 4]));
    const [{ id: down }] = await fold(1, () => paper.drag([-4, -4], [4, -4]));
    expect(await page.evaluate(`document.querySelector('.fold-note:last-of-type').textContent`) === 'The last crease', 'the slider does not say what it folds');
    await page.key('n');
    await page.until(`document.querySelectorAll('.fold-bar .fold-chip').length === 3`, 'the ways to fold a line');
    await tap(2, 0);
    await page.until(`!!document.querySelector('.paper-fold')`, 'the Fold slider');
    // The sheet makes room for the slider.
    await still(page);
    expect(await folded() === JSON.stringify({ [across]: [1, 0, 1] }), await folded());
    await tap(-2, 0);
    await tap(0, 2);
    await page.press('.fold-bar button', 'Mountain');
    await tap(0, -2);
    expect(await folded() === JSON.stringify({ [across]: [0, 0, 2], [down]: [0, 1, 1] }), await folded());
    // Tapped again a part is not folded any more, and back it comes.
    await tap(0, -2);
    expect(await folded() === JSON.stringify({ [across]: [0, 0, 2], [down]: [1, 0, 1] }), await folded());
    await page.key('z', 'ctrl');
    expect(await folded() === JSON.stringify({ [across]: [0, 0, 2], [down]: [0, 1, 1] }), await folded());
    // Four right angles, three valleys and one mountain fold flat, as Kawasaki and Maekawa say.
    await page.key('a');
    await tap(0, 0);
    let check = await corner();
    expect(check?.verdict === 'flat' && near(check.sums, [180, 180]) && check.mountains === 1 && check.valleys === 3, JSON.stringify(check));
    await page.until(`document.querySelector('.hint').textContent.includes('folds flat')`, 'the verdict');
    // With as many mountains as valleys it does not, and one of them is turned over.
    await page.key('n');
    await tap(0, 2);
    check = await corner();
    expect(check.verdict === 'count' && check.mountains === 2, JSON.stringify(check));
    await page.key('v');
    await page.press('button[aria-label="Objects and properties"]');
    await page.until(`(() => { const row = [...document.querySelectorAll('.inspector .object-row')].find((e) => e.textContent.includes('Vertex check')); row?.scrollIntoView({ block: 'center' }); return !!row; })()`, 'the vertex check among the objects');
    await page.press('.inspector .object-row', 'Vertex check');
    await page.until(`(() => { const button = document.querySelector('.corner-card button'); button?.scrollIntoView({ block: 'center' }); return !!button; })()`, 'the way to mend the corner');
    await page.press('.corner-card button', 'Make it fold flat');
    check = await corner();
    expect(check.verdict === 'flat' && Math.abs(check.mountains - check.valleys) === 2, JSON.stringify(check));
    await page.key('z', 'ctrl');
    expect((await corner()).verdict === 'count', 'mending the corner is not undone');
    // The whole of a line at once.
    await page.key('n');
    await page.press('.fold-bar button', 'Whole line');
    await page.press('.fold-bar button', 'Valley');
    await tap(0, 2);
    expect(JSON.parse(await folded())[down]?.join() === '0,0,2', await folded());
  })],
  ['folds one crease with the slider, in a panel that nothing sticks out of and that covers no paper', (page) => watched(page, async () => {
    /** What of the panel sticks out of it, and how the sheet lies between the tools and what is under it. */
    const lies = () => page.evaluate(`(() => {
      const panel = document.getElementById('bend-panel').getBoundingClientRect(), out = [...document.querySelectorAll('#bend-panel *')].filter((e) => { const r = e.getBoundingClientRect(); return !e.closest('.ck-menu') && r.width && r.height && (r.left < panel.left - 1 || r.right > panel.right + 1); });
      const low = document.querySelector('.app-shell.low'), bar = document.querySelector('.fold-bar')?.getBoundingClientRect(), ring = [...eng.paper_outline()].filter((_, i) => i % 2), scale = .52 * parseInt(document.querySelector('.zoom-pill > span').textContent);
      return { out: out.map((e) => e.getAttribute('aria-label') ?? e.className).join(), high: (Math.max(...ring) - Math.min(...ring)) * scale, room: (low ? bar.top : Math.min(panel.top, bar.top)) - document.querySelector('.dock').getBoundingClientRect().bottom };
    })()`);
    /** Which pieces of the interface lie over one another. */
    const clash = () => page.evaluate(`(() => {
      const all = ['.fold-bar', '.hint3d', '.guide-button', '.zoom-pill', '#bend-panel', '.dock', '.hud-right'].flatMap((name) => { const e = document.querySelector(name), r = e?.getBoundingClientRect(); return r?.width && getComputedStyle(e).visibility !== 'hidden' ? [[name, r]] : []; });
      return all.flatMap(([a, p], i) => all.slice(i + 1).filter(([, q]) => Math.min(p.right, q.right) - Math.max(p.left, q.left) > 1 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 1).map(([b]) => a + ' over ' + b)).join();
    })()`);
    await sheet(page);
    const blank = await page.evaluate('eng.to_json()');
    try {
      for (const [width, height, mobile, theme] of [[800, 653, false, 'space'], [1366, 650, false, 'manim'], [820, 1180, true, 'manim'], [375, 700, true, 'space'], [844, 390, true, 'space'], [667, 331, true, 'manim']]) {
        const where = `${width}×${height}, ${theme}`;
        await page.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile });
        await page.load('/empty');
        await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-theme', '${theme}'); localStorage.setItem('pnm-autosave', ${JSON.stringify(blank)})`);
        await page.load('/');
        await page.press('button.origin');
        await page.until(`!document.querySelector('.landing') && !!window.eng && !!document.querySelector('.paper-pick')`, 'the sheet of paper');
        await page.key('2');
        await still(page);
        expect(await page.evaluate(`!document.querySelector('.paper-fold') && !document.querySelector('.papers')`), `${where}: a slider with nothing to fold, or the sheets unfolded`);
        const seen = async (what) => { const { out, high, room } = await lies(); expect(out === '' && high < room, `${where}, ${what}: ${out || 'nothing'} sticks out, and the sheet of ${Math.round(high)} px has ${Math.round(room)}`); };
        await seen('blank');
        const low = await page.evaluate(`!!document.querySelector('.app-shell.low')`);
        if (!low) {
          const at = async (x, y) => { const [u, v] = await amid(page, x, y); return [u, v - 8]; };
          await page.click(...await at(-4, -4));
          await page.click(...await at(-4, 4));
          await page.until(`document.querySelector('.fold-note:last-of-type')?.textContent === 'The last crease'`, `${where}: the slider of the crease`);
          await still(page);
          await seen('with a crease');
          expect(await page.evaluate(`!document.querySelector('button[aria-label="Two colours"], button[aria-label="Show why"]') && !!document.querySelector('button[aria-label="Creases"]')`), `${where}: a switch with nothing to show`);
          // The slider folds the paper along it, and opens it again.
          const halves = async () => (await faces(page)).map(({ area }) => Math.round(area)).join();
          await page.press('.paper-fold button', 'folded');
          await page.until(`document.querySelector('.fold-note:last-of-type').textContent === 'Folded flat'`, `${where}: the paper to be folded`);
          expect(await halves() === '32,32', `${where}: folded, the paper has the parts ${await halves()}`);
          await page.press('.paper-fold button', 'flat');
          await page.until(`document.querySelector('.paper-fold input').value === '0'`, `${where}: the paper to be flat`);
        }
        await page.press('.paper-pick');
        await page.until(`!!document.querySelector('.papers')`, 'the sheets');
        await still(page);
        await seen('with the sheets');
        await page.press('.paper-pick');
        await still(page);
        expect(await clash() === '', `${where}: ${await clash()}`);
        await page.press('button.mode-toggle');
        await page.until(`!!document.querySelector('.hint3d')`, 'the words of the 3D view');
        await still3d(page);
        expect(await clash() === '', `${where}, in 3D: ${await clash()}`);
      }
    } finally { await page.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false }); }
  })],
  ['folds the crease that is chosen with the slider, whatever else is on the paper, on the page and in space', (page) => watched(page, async () => {
    const paper = await sheet(page), note = (text) => page.until(`document.querySelector('.fold-note:last-of-type')?.textContent === '${text}'`, `the words "${text}"`);
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await paper.fold(1, () => paper.drag([-4, -4], [-4, 4]));
    /** How many parts the paper has when the slider has folded it, and in how many places its four corners are then. */
    const folded = async () => {
      await page.press('.paper-fold button', 'folded');
      await page.until(`document.querySelector('.paper-fold input').value === '1'`, 'the paper to be folded');
      await still(page);
      const out = await page.evaluate(`(() => { const all = eng.folded_view(), corners = new Set(eng.snapshot().objects.filter((o) => o.kind.type === 'paper_corner').map((o) => o.id)), places = new Set(); let parts = 0; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0) parts++; else if (all[i] === 2 && corners.has(all[i + 1])) places.add([all[i + 4], all[i + 5]].map((v) => Math.round(v * 10)).join()); return [parts, places.size].join(); })()`);
      await page.press('.paper-fold button', 'flat');
      await page.until(`document.querySelector('.paper-fold input').value === '0'`, 'the paper to be flat');
      await still(page);
      return out;
    };
    await page.key('v');
    await note('The last crease');
    expect(await folded() === '2,2', 'the last crease is not the one that is folded');
    // Along the diagonal two of the corners stay where they are.
    await paper.tap(2, -2);
    await note('The chosen crease');
    expect(await folded() === '2,3', 'the chosen crease is not the one that is folded');
    // Both are folded for good: all of it at once as long as none is chosen, or the one that is.
    await page.key('n');
    await page.press('.fold-bar button', 'Whole line');
    await paper.tap(2, -2);
    await paper.tap(2, 0);
    await page.key('v');
    await page.key('Escape');
    await note('All marked creases');
    expect((await folded()).startsWith('4,'), 'not everything that is marked is folded');
    await paper.tap(3, 0);
    await note('The chosen crease');
    expect(await folded() === '2,2', 'the chosen crease is not folded alone');
    // The paper follows the slider little by little, and it does so in space.
    await page.press('button[aria-label="Switch to 3D"]');
    await still3d(page);
    await page.evaluate(`(() => { window.turns = []; const see = () => { const all = eng.folded_view(); let low = Infinity; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0) for (let k = i + 7; k < i + 4 + all[i + 3]; k += 2) low = Math.min(low, all[k]); turns.push(low); if (turns.length < 90) requestAnimationFrame(see); }; see(); })()`);
    await page.press('.paper-fold button', 'folded');
    await page.until(`turns.length === 90 && document.querySelector('.paper-fold input').value === '1'`, 'the paper to be folded in space');
    expect(await page.evaluate(`new Set(turns.map((y) => y.toFixed(1))).size`) > 6, 'the paper is folded at once');
  })],
  ['deletes all that was put on the paper, and nothing of the sheet', (page) => watched(page, async () => {
    const paper = await sheet(page), kinds = () => page.evaluate(`eng.snapshot().objects.map((o) => o.kind.type.split('_')[0]).join()`), alone = 'paper,paper,paper,paper,paper,paper,paper,paper';
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await paper.by(1);
    await paper.fold(1, async () => { await paper.drag([-4, 1], [4, 2]); await paper.tap(0, 3); });
    await page.key('s');
    await paper.tap(-1, -1);
    await paper.tap(2, -2);
    const before = await kinds();
    await page.key('a', 'ctrl');
    await page.key('Delete');
    await page.until(`eng.snapshot().objects.length === 8`, 'the paper to be blank');
    expect(await kinds() === alone, await kinds());
    await page.key('z', 'ctrl');
    expect(await kinds() === before, `undone: ${await kinds()}, not ${before}`);
    // In space it is the same, also with what is folded for good.
    await still(page);
    await page.key('n');
    await paper.tap(1, -1);
    await page.press('button[aria-label="Switch to 3D"]');
    await still3d(page);
    await page.key('a', 'ctrl');
    await page.key('Delete');
    await page.until(`eng.snapshot().objects.length === 8`, 'the paper in space to be blank');
    expect(await kinds() === alone, `in space: ${await kinds()}`);
  })],
  ['folds everything that is marked with one slider, on the page and in space, in two colours', (page) => watched(page, async () => {
    const paper = await sheet(page), { fold, tap } = paper;
    await fold(1, () => paper.drag([-4, -4], [-4, 4]));
    await fold(1, () => paper.drag([-4, -4], [4, -4]));
    await page.key('n');
    await tap(2, 0);
    // The sheet makes room for the slider also when the canvas is pressed meanwhile.
    await page.until(`!!document.querySelector('.paper-fold')`, 'the Fold slider');
    await page.click(60, 400);
    await still(page);
    for (const place of [[-2, 0], [0, 2]]) await tap(...place);
    await page.press('.fold-bar button', 'Mountain');
    await tap(0, -2);
    await page.key('v');
    /** The faces as they are seen: how large each is, and how many show their back. */
    const faces = () => page.evaluate(`(() => { const all = eng.folded_view(), out = []; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0) { const ring = [...all.slice(i + 6, i + 4 + all[i + 3])]; let area = 0; for (let k = 0; k < ring.length; k += 2) { const n = (k + 2) % ring.length; area += (ring[k] * ring[n + 1] - ring[n] * ring[k + 1]) / 2; } out.push({ area: Math.abs(area), back: all[i + 2] }); } return out; })()`);
    const foldTo = async (name) => { await page.press('.paper-fold button', name); await page.until(`document.querySelector('.fold-note:last-of-type').textContent === '${name === 'folded' ? 'Folded flat' : 'All marked creases'}'`, `the paper to be ${name}`); };
    await page.press('.paper-fold button', 'folded');
    await page.until(`[...document.querySelectorAll('.fold-note')].some((n) => n.textContent === 'Simulated')`, 'what is said of the paper on its way');
    await foldTo('folded');
    const shut = await faces();
    expect(shut.length === 4 && shut.every(({ area }) => Math.abs(area - 16) < 1e-6) && shut.filter(({ back }) => back).length === 2, JSON.stringify(shut));
    // Drawing on it opens it out first.
    await page.key('s');
    await foldTo('flat');
    await page.press('button[aria-label="Two colours"]');
    expect(await page.evaluate(`(() => { const all = eng.two_colours(); let n = 0, second = 0; for (let i = 0; i < all.length; i += 2 + all[i + 1]) { n++; second += all[i]; } return [n, second].join(); })()`) === '4,2', 'the faces are not in two colours');
    // In space the same slider folds the same sheet.
    await page.press('button[aria-label="Switch to 3D"]');
    await still3d(page);
    const inSpace = () => page.evaluate(`JSON.parse(eng.space_json()).items.filter((i) => i.label?.startsWith('paper')).length`);
    await foldTo('folded');
    expect(await inSpace() === 4, `${await inSpace()} faces in space`);
    await foldTo('flat');
    await page.press('button[aria-label="Switch to 2D"]');
    await still(page);
    await page.press('button[aria-label="Two colours"]');
    // With three creases at a point the paper cannot be shut, and that is said.
    await page.key('n');
    await page.press('.fold-bar button', 'Mountain');
    await tap(0, -2);
    await page.key('v');
    await page.press('.paper-fold button', 'folded');
    await page.until(`!!document.querySelector('.fold-note.wrong')`, 'the paper that does not fold flat');
  })],
  ['stops a crease at the angle that is typed, alone and with the rest', (page) => watched(page, async () => {
    const paper = await sheet(page), { fold, tap } = paper;
    await fold(1, () => paper.drag([0, -4], [0, 4]));
    // The crease goes across: the middle of the lower side came onto that of the upper one.
    await page.key('n');
    await still(page);
    await tap(1, 0);
    await page.key('v');
    await still(page);
    await tap(1, 0);
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    const box = 'input[aria-label="How far the crease is folded, in degrees"]', value = () => page.evaluate(`document.querySelector('${box}').value`);
    await page.until(`!!document.querySelector('${box}')`, 'the field for the angle');
    expect(await value() === '180°', `the field says ${await value()}`);
    const type = (words) => page.evaluate(`(() => { const box = document.querySelector('${box}'); box.value = '${words}'; box.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    const angle = () => page.evaluate(`eng.snapshot().objects.find((o) => o.folds?.length).folds[0].angle ?? 180`);
    for (const wrong of ['0', '200', 'half']) { await type(wrong); expect(await value() === '180°' && await angle() === 180, `${wrong} is taken as ${await angle()}`); }
    await type('90');
    expect(await value() === '90°' && await angle() === 90, `90 is taken as ${await angle()}`);
    // Seen from above the part that stands upright has no area: with the crease alone, and with all that is marked.
    const seen = async () => (await faces(page)).map(({ area }) => Math.round(area)).sort((a, b) => a - b).join();
    const shut = async () => { await page.press('.paper-fold button', 'folded'); await page.until(`document.querySelector('.fold-note:last-of-type')?.textContent === 'Folded'`, 'the paper to be folded'); };
    await shut();
    expect(await seen() === '0,32', `folded alone it has the faces ${await seen()}`);
    await page.press('.paper-fold button', 'flat');
    await page.until(`document.querySelector('.paper-fold input').value === '0'`, 'the paper to be open');
    await page.click(60, 400);
    await page.until(`document.querySelector('.fold-note:last-of-type')?.textContent === 'All marked creases'`, 'the slider to fold all');
    await shut();
    expect(await seen() === '0,32', `folded with all it has the faces ${await seen()}`);
    await page.key('z', 'ctrl');
    await page.until(`!eng.snapshot().objects.find((o) => o.folds?.length).folds[0].angle`, 'the angle to be undone');
  })],
  ['keeps the paper folded, folds all its layers, and opens it fold by fold', (page) => watched(page, async () => {
    const paper = await sheet(page), count = async () => (await faces(page)).map(({ area }) => +area.toFixed(6)).join();
    await quarter(page, paper);
    expect(await count() === '16,16,16,16', `the quarter has the layers ${await count()}`);
    // The second fold went through two layers: over it is a valley in one, and a mountain in the other.
    const ways = () => page.evaluate(`(() => { const all = eng.folded_parts(), long = [0, 0, 0]; for (let i = 0; i < all.length;) { const way = all[i + 1], end = i + 3 + all[i + 2]; for (i += 3; i < end; i += 4) long[way] += Math.hypot(all[i + 2] - all[i], all[i + 3] - all[i + 1]); } return long.map((l) => +l.toFixed(6)).join(); })()`);
    expect(await ways() === '0,4,12', `not folded, mountains, valleys: ${await ways()}`);
    await page.key('z', 'ctrl');
    await page.until(`JSON.parse(eng.kept_paper())?.folds.length === 1`, 'the second fold to be undone');
    await still(page);
    expect(await count() === '32,32', `after undoing: ${await count()}`);
    await page.key('y', 'ctrl');
    await still(page);
    expect(await count() === '16,16,16,16', `after doing it again: ${await count()}`);
    // Half open the first fold is there and the second one is not.
    const [x, y] = await page.evaluate(`(() => { const b = [...document.querySelectorAll('.paper-fold input[type="range"]')].at(-1).getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
    await page.click(x, y);
    await page.until(`document.querySelector('.paper-fold b').textContent === '0.50'`, 'the slider in the middle');
    await still(page);
    const seen = (await faces(page)).reduce((sum, { area }) => sum + area, 0);
    expect(Math.abs(seen - 64) < 1e-6, `the paper has shrunk to ${seen}`);
    await page.press('.paper-fold button', 'flat');
    await still(page);
    // Only the topmost layer is folded with "1 layer".
    await page.press('.paper-fold button', 'folded');
    await still(page);
    await page.press('.fold-bar button', 'All layers');
    await paper.fold(1, () => paper.drag([4, 4], [2, 2]));
    await still(page);
    const parts = (await faces(page)).map(({ area }) => area).sort((a, b) => a - b);
    expect(parts.length === 5 && Math.abs(parts[0] - 2) < .1 && Math.abs(parts[0] + parts[1] - 16) < 1e-6, `one layer was to be folded: ${parts}`);
  })],
  ['draws a crease across the paper, caught by corners and middles, and folds the side that is chosen', (page) => watched(page, async () => {
    const paper = await sheet(page, 1), { fold, drag, tap } = paper;
    const said = () => page.evaluate(`document.querySelector('.hint').textContent`), through = ([a, b, d], [x, y]) => Math.abs(a * x + b * y - d) < 1e-9;
    /** The parts of the paper that are turned over, by the middle of each. */
    const over = () => page.evaluate(`(() => { const all = eng.folded_view(), out = []; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0 && all[i + 2]) { const ring = all.slice(i + 6, i + 4 + all[i + 3]); let x = 0, y = 0; for (let k = 0; k < ring.length; k += 2) { x += 2 * ring[k] / ring.length; y += 2 * ring[k + 1] / ring.length; } out.push([x, y]); } return out; })()`);
    // From near one corner to near the other: nothing is folded before a side is chosen.
    await drag([-3.9, -3.85], [3.9, 3.9]);
    await page.until(`/side that is to fold/.test(document.querySelector('.hint').textContent)`, 'the question for the side');
    expect((await paper.folds()).length === 0, 'it folds before a side is chosen');
    const [f] = await fold(1, () => tap(2, -2), false);
    expect(f.how === 'through through' && through(f.crease, [-4, -4]) && through(f.crease, [4, 4]), JSON.stringify(f));
    await page.until(`(() => { const all = eng.folded_view(); for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0 && all[i + 2]) return true; return false; })()`, 'the paper to turn over');
    const [flap] = await over();
    expect(flap[1] > flap[0], `the side at (2, -2) was to turn over, and what turned lies about ${flap}`);
    await still(page);
    // Two taps, near the middles of two sides, which become points; the crease goes on over the whole sheet.
    const before = Object.keys(await paper.points()).length;
    await tap(.1, -4);
    expect(/other end/.test(await said()), await said());
    await tap(.1, 3.95);
    const [g] = await fold(1, () => tap(-2, 0));
    expect(through(g.crease, [0, -4]) && through(g.crease, [0, 4]), JSON.stringify(g));
    expect(Object.keys(await paper.points()).length === before + 2, 'the two middles are no points');
    // One step takes all of it back.
    await still(page);
    await page.key('z', 'ctrl');
    expect((await paper.folds()).length === 1 && Object.keys(await paper.points()).length === before, 'undoing leaves something');
    // Esc drops the line, and another one takes its place.
    await drag([-4, 0], [4, 0]);
    await page.key('Escape');
    expect(/Drag across the paper/.test(await said()), await said());
    await drag([-4, 0], [4, 0]);
    await drag([0, -4], [0, 4]);
    const [h] = await fold(1, () => tap(2, 1));
    expect(Math.abs(h.crease[1]) < 1e-9, `the first line was folded: ${h.crease}`);
    await still(page);
    // A line that misses the paper is none.
    await drag([-3.4, 4.6], [3.4, 4.7]);
    expect((await paper.folds()).length === 2, 'a line beside the paper was folded');
  })],
  ['keeps what is drawn folded, through all its layers, and folds in space and with a finger', (page) => inked(page, async () => {
    let paper = await sheet(page, 1);
    const areas = async () => (await faces(page)).map(({ area }) => +area.toFixed(6)).join(), kept = (n) => page.until(`JSON.parse(eng.kept_paper())?.folds.length === ${n} && document.querySelector('.paper-fold b')?.textContent === '1.00'`, `the paper to stay folded ${n} times`);
    await page.press('.fold-bar button', 'Keep folded');
    // The lower half over the upper one, and then the left over the right, through both layers.
    await paper.drag([-4, 0], [4, 0]);
    await paper.fold(1, () => paper.tap(1, -2));
    await kept(1);
    await still(page);
    await paper.drag([0, 0], [0, 4]);
    await paper.fold(1, () => paper.tap(-2, 2));
    await kept(2);
    await still(page);
    expect(await areas() === '16,16,16,16', `the quarter has the layers ${await areas()}`);
    const corner = await page.evaluate(`(() => { const all = eng.folded_view(); let far = Infinity; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0) for (let k = i + 6; k < i + 4 + all[i + 3]; k += 2) far = Math.min(far, all[k], all[k + 1]); return far; })()`);
    expect(corner > -1e-9, `the paper goes down to ${corner}, so another side was folded`);
    // In space, on a new sheet: the line follows the pointer, and the side that is clicked turns.
    paper = await sheet(page, 1);
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!document.querySelector('.app-shell.mode-3d') && !!words.A`, 'the sheet in space');
    await still3d(page);
    const where = (name) => page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(), { x, y } = words[${JSON.stringify(name)}]; return [b.x + x - 9, b.y + y + 9]; })()`);
    let [a, b, c, d] = await Promise.all(['A', 'B', 'C', 'D'].map(where));
    const mid = (...all) => [0, 1].map((k) => all.reduce((sum, p) => sum + p[k], 0) / all.length);
    await page.drag(a, c);
    expect((await paper.folds()).length === 0, 'it folds before a side is chosen');
    await page.click(...mid(a, b, c));
    const [f] = await creases(page);
    expect(f && Math.abs(f.crease[0] + f.crease[1]) < 1e-9 && Math.abs(f.crease[2]) < 1e-9, `the crease in space is ${JSON.stringify(f)}`);
    await still3d(page);
    // With a finger: two taps and a third one on the side. The sheet has made room for the slider of the first crease.
    [a, b, d] = await Promise.all(['A', 'B', 'D'].map(where));
    const finger = async ([x, y]) => { await page.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] }); await page.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); await sleep(120); };
    await finger(b);
    await finger(d);
    await finger(mid(a, b, d));
    await page.until(`eng.snapshot().objects.filter((o) => o.kind.type === 'fold').length === 2`, 'the crease of the finger');
    const [, g] = await creases(page);
    expect(Math.abs(g.crease[0] - g.crease[1]) < 1e-9, `the finger drew ${JSON.stringify(g)}`);
  })],
  ['hides the creases of paper that is folded, and shows them again when asked to', (page) => inked(page, async () => {
    const paper = await sheet(page);
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await page.key('n');
    await paper.tap(1, -1);
    await still(page);
    const on = () => page.evaluate(`document.querySelector('button[aria-label="Creases"]').getAttribute('aria-checked') ?? document.querySelector('button[aria-label="Creases"]').getAttribute('aria-pressed')`);
    expect(await on() === 'true', 'the creases are hidden on a flat sheet');
    await page.press('.paper-fold button', 'folded');
    await page.until(`document.querySelector('.paper-fold input').value === '1'`, 'the paper to be folded');
    await still(page);
    expect(await on() === 'false', 'the creases stay on the folded paper');
    const seen = () => page.evaluate(`${drawn()}.toDataURL()`), without = await seen();
    await page.press('button[aria-label="Creases"]');
    await still(page);
    expect(await on() === 'true' && await seen() !== without, 'the creases do not come back');
    await page.press('button[aria-label="Creases"]');
    await still(page);
    await page.press('.paper-fold button', 'flat');
    await page.until(`document.querySelector('.paper-fold input').value === '0'`, 'the paper to be flat');
    await still(page);
    expect(await on() === 'true', 'the creases do not come back on the flat sheet');
  })],
  ['repeats a cell of creases over the paper, as often as it is asked to', (page) => watched(page, async () => {
    const paper = await sheet(page), { fold, tap } = paper;
    // The lower half, with a crease in its middle.
    await fold(1, () => paper.drag([-4, -4], [-4, 4]));
    await page.key('x');
    await tap(0, 0);
    await tap(-4, 2);
    await paper.by(2);
    await fold(1, () => paper.drag([-4, -4], [-4, 0]));
    await page.key('n');
    // The sheet moves up a little as the slider comes into the panel.
    for (const height of [0, -2]) { await tap(2, height); await still(page); }
    await page.key('w');
    for (const place of [[-4, -4], [4, -4], [-4, 0]]) await tap(...place);
    // Creases at the heights -2, 0 and 2, and those on the edge of the paper fold nothing.
    const heights = () => page.evaluate(`(() => { const all = eng.folded_parts(), out = new Set(); for (let i = 0; i < all.length;) { const end = i + 3 + all[i + 2]; for (i += 3; i < end; i += 4) out.add(+all[i + 1].toFixed(1)); } return [...out].filter((y) => Math.abs(y) < 3.9).sort((a, b) => a - b).join(); })()`);
    expect(await heights() === '-2,0,2', `creases at ${await heights()}`);
    await page.press('.paper-fold button', 'folded');
    await still(page);
    expect((await faces(page)).length === 4, `${(await faces(page)).length} faces`);
    await page.press('.paper-fold button', 'flat');
    await still(page);
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    await page.until(`document.querySelector('.corner-card')?.textContent.includes('Rows')`, 'the card of the cell');
    const rows = (n) => page.evaluate(`(() => { const s = document.querySelectorAll('.corner-card input[type="range"]')[1]; s.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); for (const v of [2, ${n}]) { s.value = v; s.dispatchEvent(new Event('input', { bubbles: true })); } })()`);
    await rows(1);
    expect(await heights() === '-2,0', `one row: ${await heights()}`);
    // The whole drag is one step.
    await page.key('z', 'ctrl');
    expect(await heights() === '-2,0,2', `undone: ${await heights()}`);
  })],
  ['cuts the folded paper once, and opens it with a hole of four sides', (page) => watched(page, async () => {
    const paper = await sheet(page), whole = async () => (await faces(page)).reduce((sum, { area }) => sum + area, 0);
    await quarter(page, paper);
    await page.key('b');
    expect((await faces(page)).length === 4, 'the scissors have opened the paper');
    await paper.drag([-.5, 3], [3, -.5]);
    await page.until(`eng.snapshot().objects.some((o) => o.kind.type === 'cut')`, 'the cut');
    await still(page);
    expect(Math.abs(await whole() - 51.5) < .4, `${await whole()} of the paper is left`);
    await page.press('.paper-fold button', 'flat');
    await still(page);
    const gone = () => page.evaluate(`[[.3, .3], [-1, .8], [2, 2], [-3, -1]].map(([x, y]) => eng.paper_beneath(x, y).length).join()`);
    expect(Math.abs(await whole() - 51.5) < .4 && await gone() === '0,0,2,2', `open it has ${await whole()}, and at four places ${await gone()}`);
    await page.key('z', 'ctrl');
    await still(page);
    expect(await page.evaluate(`!eng.snapshot().objects.some((o) => o.kind.type === 'cut') && eng.paper_beneath(.3, .3).length === 2`), 'the cut and its points are one step');
  })],
  ['opens the examples of folding, turns the neck of a crane up, and takes it through a .fold file', (page) => watched(page, async () => {
    for (const [title, folds] of [['Three folds that solve a cubic', 3], ['An angle cut in three', 1], ['Thirds from one fold', 1]]) {
      await example(page, title, '2D');
      expect(await page.evaluate(`eng.snapshot().objects.filter((o) => o.kind.type === 'fold' && eng.crease(o.id).length).length`) === folds, `${title} has not ${folds} creases`);
    }
    const said = await page.evaluate(`JSON.stringify(eng.live_texts())`);
    expect(said.includes('0.6667'), `Haga's thirds: ${said}`);
    for (const [title, view, faces] of [['Folded flat round a point', '2D', 4], ['Miura-ori', '3D', 72], ['Lonely crane', '3D', 62], ['Crane', '3D', 58]]) {
      await example(page, title, view);
      const [state, count] = await page.evaluate(`(() => { const all = eng.two_colours(); let n = 0; for (let i = 0; i < all.length; i += 2 + all[i + 1]) n++; return [eng.pattern_state()[0], n]; })()`);
      // The creases of the cranes stop at angles, so they are not flat in the end.
      expect(state === (title.endsWith('rane') ? 2 : 1) && count === faces, `${title}: flat ${state}, ${count} faces`);
    }
    // While it folds in space nothing the graphics card has drawn is copied back onto the canvas, which some browsers are slow at.
    await page.evaluate(`(() => { window.copied = 0; const draw = CanvasRenderingContext2D.prototype.drawImage; CanvasRenderingContext2D.prototype.drawImage = function (of, ...rest) { if (this.canvas.classList.contains('space3d') && of.width === this.canvas.width && of.height === this.canvas.height) copied++; return draw.call(this, of, ...rest); }; })()`);
    await page.press('.paper-fold button', 'folded');
    await page.until(`document.querySelector('.paper-fold input').value === '1'`, 'the crane to be folded');
    await page.evaluate(`new Promise((done) => { let n = 0; const next = () => (++n < 60 ? requestAnimationFrame(next) : done()); next(); })`);
    expect(await page.evaluate('copied') === 0, `${await page.evaluate('copied')} copies of a layer while the crane folds`);
    // Seen from above, the wings are together while the crane closes, and spread in the end; its head and its tail are before and behind them.
    const span = (share, a, b) => page.evaluate(`(() => { eng.set_folded(${share}); const all = eng.folded_view(), at = {}; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 2) at[all[i + 1]] = [all[i + 4], all[i + 5]]; return Math.hypot(at[${a}][0] - at[${b}][0], at[${a}][1] - at[${b}][1]); })()`);
    const [shut, spread, long] = [await span(.8, 2, 4), await span(1, 2, 4), await span(1, 1, 3)];
    expect(shut < .1 && spread > 4.5 && long > 4, `the wings are ${shut} apart when it is closed and ${spread} in the end, head and tail ${long}`);
    await page.until(`document.querySelector('.fold-note:last-of-type')?.textContent === 'Folded'`, 'what is said of a crane that does not lie flat');
    await page.evaluate('eng.set_folded(0)');
    await page.evaluate(`(() => { window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { if (/json/.test(blob.type)) void blob.text().then((text) => saved.push(text)); return make(blob); }; })()`);
    await page.press('button[aria-label="Menu"]');
    await page.press('[role="menuitem"]', 'Export crease pattern');
    await page.until('saved.length === 1', 'the .fold file');
    const file = JSON.parse(await page.evaluate('saved[0]')), ways = (way) => file.edges_assignment.filter((a) => a === way).length;
    expect(file.frame_classes[0] === 'creasePattern' && ways('M') + ways('V') === 99 && file.faces_vertices.length === 58 && file.edges_foldAngle.filter((a) => Math.abs(a) === 85).length === 6, `the file has ${ways('M')} mountains, ${ways('V')} valleys and ${file.faces_vertices.length} faces`);
    await page.evaluate(`(() => { const data = new DataTransfer(); data.items.add(new File([saved[0]], 'bird.fold')); document.querySelector('.canvas-wrap, main').dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: data })); })()`);
    await page.until(`document.querySelector('.report')?.textContent.includes('FOLD import')`, 'the report of the import');
    expect(await page.evaluate(`document.querySelector('.file-name').textContent.trim() === 'bird' && eng.pattern_state()[0] === 2 && eng.snapshot().geometry.paper.kind === 'square'`), 'the crane is not what it was');
  })],
  ['folds the paper in a presentation', (page) => watched(page, async () => {
    const paper = await sheet(page), { fold, tap } = paper;
    await fold(1, () => paper.drag([-4, -4], [4, -4]));
    await page.key('n');
    await tap(0, 1);
    await page.key('v');
    await page.press('button[aria-label="Presentation mode"]');
    await page.press('.present button', '+ Fold the paper');
    await page.press('.present button', '+ Fold the paper');
    const share = `(() => { const all = eng.folded_view(); let n = 0; for (let i = 0; i < all.length; i += 4 + all[i + 3]) if (all[i] === 0 && all[i + 2]) n++; return n; })()`;
    expect(await page.evaluate(share) === 0, 'the paper is folded from the start');
    await page.key('ArrowRight');
    await page.until(`${share} === 1 && [...document.querySelectorAll('.present button')].some((b) => b.textContent === 'Play')`, 'the paper to be folded');
    await page.key('ArrowRight');
    await page.until(`${share} === 0 && [...document.querySelectorAll('.present button')].some((b) => b.textContent === 'Play')`, 'the paper to be opened');
    await page.press('.present button', 'Exit');
  })],
  ['folds the paper crease by crease in a presentation, which stands beside the sheet', (page) => inked(page, async () => {
    const paper = await sheet(page);
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await paper.fold(1, () => paper.drag([4, -4], [-4, 4]));
    await page.key('v');
    await page.key('Escape');
    await page.press('button[aria-label="Presentation mode"]');
    const steps = `[...document.querySelectorAll('.present li > span')].map((s) => s.textContent)`;
    await page.press('.present button', '+ Fold 2 creases, one by one');
    await page.until(`${steps}.length === 2 && ![...document.querySelectorAll('.present button')].some((b) => /^\\+ Fold/.test(b.textContent))`, 'a step for each crease');
    expect(await page.evaluate(`${steps}.join()`) === 'fold O2 · A → C · 3200 ms,fold O2 · B → D · 3200 ms', `the steps are ${await page.evaluate(`${steps}.join()`)}`);
    await still(page);
    /** How much of the panel lies on the sheet, whose colour is nowhere else. */
    const covered = `(() => {
      const whole = ${drawn()}, box = whole.getBoundingClientRect(), panel = document.querySelector('.present').getBoundingClientRect(), k = whole.width / box.width;
      const { data } = whole.getContext('2d').getImageData((panel.x - box.x) * k, (panel.y - box.y) * k, panel.width * k, panel.height * k);
      let n = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i + 3] > 200 && data[i + 2] > 40 && data[i + 2] > 2 * data[i]) n++;
      return n;
    })()`;
    expect(await page.evaluate(covered) === 0, `${await page.evaluate(covered)} pixels of the sheet lie under the panel`);
    // Every frame of the first step: the paper goes over and comes back, along the first crease alone.
    await page.evaluate(`(() => {
      window.seen = { most: 0, now: 0, along: new Set() };
      const { set_folding } = eng.constructor.prototype;
      eng.constructor.prototype.set_folding = function (crease, toward, share, ...rest) { seen.now = crease.length ? share : 0; seen.most = Math.max(seen.most, seen.now); if (crease.length && share) seen.along.add([...crease].map((v) => v.toFixed(3)).join(' ')); return set_folding.call(this, crease, toward, share, ...rest); };
    })()`);
    const rests = `[...document.querySelectorAll('.present button')].some((b) => b.textContent === 'Play')`, crease = async (nth) => (await creases(page))[nth].crease.map((v) => v.toFixed(3)).join(' ');
    await page.key('ArrowRight');
    await page.until(`${rests} && seen.most > .99 && seen.now === 0`, 'the paper to go over and come back');
    expect(await page.evaluate(`[...seen.along].join()`) === await crease(0), `it was folded along ${await page.evaluate(`[...seen.along].join()`)}`);
    // The second one stays folded when it is told to, and the paper opens as the presentation is left.
    await page.evaluate(`(() => { seen.most = 0; seen.along.clear(); [...document.querySelectorAll('.present .step-edit button')][1].click(); })()`);
    await page.until(`[...document.querySelectorAll('.present .step-edit button')].map((b) => b.textContent).join() === 'opens again,stays folded'`, 'the second step to stay folded');
    await page.key('ArrowRight');
    await page.until(`${rests} && seen.now === 1`, 'the paper to stay folded');
    expect(await page.evaluate(`[...seen.along].join()`) === await crease(1), `then along ${await page.evaluate(`[...seen.along].join()`)}`);
    await page.press('.present button', 'Exit');
    await page.until(`seen.now === 0 && !document.querySelector('.present')`, 'the paper to open');
    await still(page);
    // In space a crease is not seen before its step either.
    await page.press('button[aria-label="Switch to 3D"]');
    await still3d(page);
    await page.press('button[aria-label="Presentation mode"]');
    await still3d(page);
    const space = () => page.evaluate(`document.querySelector('canvas.space3d').toDataURL()`), before = await space();
    await page.evaluate('seen.most = 0');
    await page.key('ArrowRight');
    await page.until(`${rests} && seen.most > .99 && seen.now === 0`, 'the paper to go over and come back in space');
    await still3d(page);
    expect(await space() !== before, 'a crease is seen in space before it is folded');
  })],
  ['calls creases and points on paper by what they are, and folds along a crease from its menu', (page) => watched(page, async () => {
    const paper = await sheet(page);
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await page.key('p');
    await paper.tap(0, 4);
    await page.key('v');
    await page.key('Escape');
    if (await page.evaluate(`document.querySelector('button[aria-label="Objects and properties"]').getAttribute('aria-expanded') !== 'true'`)) await page.press('button[aria-label="Objects and properties"]');
    const row = `(name) => [...document.querySelectorAll('.object-text')].find((r) => r.querySelector('.object-label').textContent === name)?.querySelector('small').textContent`;
    await page.until(`(${row})('O2 · A → C')?.startsWith('Fold ')`, 'the crease by its axiom');
    const half = await page.evaluate(`[...document.querySelectorAll('.object-text small')].map((s) => s.textContent).filter((s) => s.startsWith('1/2 of ')).join()`);
    expect(half === '1/2 of CD', `the point in the middle of the side is ${half}`);
    // The menu of the crease, at a place where nothing else is.
    const menu = `[...document.querySelectorAll('[role="menuitem"]')].map((b) => b.textContent.trim())`;
    const open = async () => { await still(page); await page.click(...await paper.at(1, -1), 'right'); await page.until(`${menu}.length > 0`, 'the menu'); return page.evaluate(menu); };
    let has = await open();
    expect(has.slice(0, 3).join() === 'Fold along this,Mountain,Valley', `the menu has ${has}`);
    await page.press('[role="menuitem"]', 'Fold along this');
    await page.until(`document.querySelector('.paper-fold input').value === '1'`, 'the paper to be folded');
    expect((await faces(page)).length === 2, 'it is not folded along one crease');
    await page.press('.paper-fold button', 'flat');
    await page.until(`document.querySelector('.paper-fold input').value === '0'`, 'the paper to be flat');
    has = await open();
    await page.press('[role="menuitem"]', 'Mountain');
    const ways = `eng.snapshot().objects.find((o) => o.kind.type === 'fold').folds?.map((f) => f.way).join() ?? ''`;
    await page.until(`${ways} === 'mountain'`, 'a mountain');
    has = await open();
    expect(has.slice(0, 3).join() === 'Fold along this,Valley,Not folded', `the menu of a mountain has ${has}`);
    await page.press('[role="menuitem"]', 'Not folded');
    await page.until(`${ways} === ''`, 'a crease that is not folded');
    // The key that fits the view is the one the menu names, and no functions are offered on paper.
    await page.click(...await paper.at(5.6, 0), 'right');
    await page.until(`${menu}.includes('Fit to view0')`, 'the key of the view');
    await page.key('Escape');
    await page.press('button[aria-label="Menu"]');
    await page.until(`${menu}.some((t) => t.startsWith('Keyboard shortcuts'))`, 'the main menu');
    expect(!await page.evaluate(`${menu}.some((t) => t.startsWith('Functions'))`), 'the menu offers functions on paper');
    await page.key('Escape');
  })],
  ['exports the paper as it lies folded', (page) => watched(page, async () => {
    const paper = await sheet(page);
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await page.key('v');
    await page.key('Escape');
    await page.evaluate(`(() => { window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { void blob.text().then((text) => saved.push(text)); return make(blob); }; })()`);
    const svg = async () => { const n = await page.evaluate('saved.length'); await pick(page, 'Export SVG'); await page.until(`saved.length === ${n + 1}`, 'the picture'); return page.evaluate(`saved[${n}]`); };
    const count = (text, part) => text.split(part).length - 1;
    const flat = await svg();
    await page.press('.paper-fold button', 'folded');
    await page.until(`document.querySelector('.paper-fold input').value === '1'`, 'the paper to be folded');
    await still(page);
    const over = await svg();
    expect(count(flat, 'fill-opacity="1"') === 0 && count(over, 'fill-opacity="1"') === 2, `${count(flat, 'fill-opacity="1"')} faces flat, ${count(over, 'fill-opacity="1"')} folded`);
    // The frame is the same, A lies on C, and a crease that is hidden on the screen is not drawn.
    const size = (text) => text.match(/viewBox="[^"]+"/)[0];
    expect(size(flat) === size(over), `${size(flat)} flat and ${size(over)} folded`);
    expect(count(flat, 'stroke-dasharray') === 1 && count(over, 'stroke-dasharray') === 0, 'the crease is drawn on the folded paper');
    await page.press('button[aria-label="Creases"]');
    await still(page);
    expect(count(await svg(), 'stroke-dasharray') > 0, 'the crease is not drawn though it is shown');
  })],
  ['shows with arrows which way the paper goes, on the page, in space and in the exports', (page) => inked(page, async () => {
    const paper = await sheet(page);
    await paper.fold(1, () => paper.drag([4, -4], [-4, 4]));
    await paper.fold(1, () => paper.drag([-4, -4], [4, 4]));
    await page.key('v');
    await page.key('Escape');
    await still(page);
    /** The pixels of a view in the ink of the arrows. */
    const red = (view) => page.evaluate(`(() => { const c = ${view}, { data } = c.getContext('2d').getImageData(0, 0, c.width, c.height); let n = 0; for (let i = 0; i < data.length; i += 4) if (data[i] > 180 && data[i] > 1.4 * data[i + 1] && data[i] > 1.4 * data[i + 2] && data[i + 3] > 200) n++; return n; })()`);
    expect(await red(drawn()) === 0, 'there are arrows before they are asked for');
    // They grow little by little.
    await page.evaluate(`(() => { window.grown = []; const { set_fold_arrows } = eng.constructor.prototype; eng.constructor.prototype.set_fold_arrows = function (id, toward, share, below, much) { if (id !== undefined && much !== grown[grown.length - 1]) grown.push(much); return set_fold_arrows.call(this, id, toward, share, below, much); }; })()`);
    await page.press('button[aria-label="Arrows"]');
    await page.until('grown[grown.length - 1] === 1', 'the arrow to grow');
    expect(await page.evaluate('grown.length > 2 && grown.every((v, i) => !i || v > grown[i - 1])'), `the arrow comes at once: ${await page.evaluate('grown.join()')}`);
    const slide = async (share) => { await page.evaluate(`(() => { const s = document.querySelector('.paper-fold input'); s.value = ${share}; s.dispatchEvent(new Event('input', { bubbles: true })); })()`); await page.until(`Math.abs(document.querySelector('.paper-fold .time-name b').textContent - ${share}) < .006`, `the paper to be at ${share}`); await still(page); };
    await slide(.25);
    expect(await red(drawn()) > 100, `${await red(drawn())} pixels of the arrow on the page`);
    // The picture has the arrow and its head, and of the two creases the one that is folded.
    await page.evaluate(`(() => { window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { void blob.text().then((text) => saved.push(text)); return make(blob); }; })()`);
    const svg = async () => { const n = await page.evaluate('saved.length'); await pick(page, 'Export SVG'); await page.until(`saved.length === ${n + 1}`, 'the picture'); return page.evaluate(`saved[${n}]`); };
    const count = (text, part) => text.split(part).length - 1, told = (text) => `${count(text, '#d0453a')} of the arrow and ${count(text, 'stroke-dasharray')} of creases`; // each half of a crease by itself
    let picture = await svg();
    expect(told(picture) === '2 of the arrow and 2 of creases', `the picture has ${told(picture)}`);
    // In space it rises with the paper.
    await page.press('button[aria-label="Switch to 3D"]');
    await still3d(page);
    expect(await red(`document.querySelector('canvas.space3d')`) > 60, `${await red(`document.querySelector('canvas.space3d')`)} pixels of the arrow in space`);
    await page.press('button[aria-label="Switch to 2D"]');
    await page.until(`!document.querySelector('.passing')`, 'the page');
    await still(page);
    // It is gone as the paper lands, and without the switch.
    await slide(1);
    picture = await svg();
    expect(told(picture) === '0 of the arrow and 0 of creases', `the picture of the paper that has landed has ${told(picture)}`);
    await slide(.25);
    await page.press('button[aria-label="Arrows"]');
    await still(page);
    expect(await red(drawn()) === 0, 'the arrows stay though they are switched off');
  })],
  ['presents one step at a time with the keys of a clicker', async (page) => {
    await start(page);
    await page.press('button[aria-label="Presentation mode"]');
    for (let i = 0; i < 3; i++) await page.press('.present button', '+ Pause');
    const now = `(() => { const box = document.querySelector('.present input[type="range"], .present [role="slider"]'); return +(box.value ?? box.getAttribute('aria-valuenow')); })()`;
    const at = async (ms) => { await page.until(`Math.abs(${now} - ${ms}) < 2 && [...document.querySelectorAll('.present button')].some((b) => b.textContent === 'Play')`, `the presentation to stop at ${ms} ms`); };
    await at(0);
    await page.key('ArrowRight');
    await at(800);
    await page.key('PageDown');
    await at(1600);
    await page.key('PageUp');
    await at(800);
    await page.press('.present button[aria-label="Next step"]');
    await at(1600);
    // A press while a step is playing finishes it and goes on with the next.
    await page.key('ArrowLeft');
    await at(800);
    await page.key('ArrowRight');
    await page.key('ArrowRight');
    await at(2400);
    await page.press('.present button', 'Exit');
  }],
  ['changes the sheet of paper, asks before a fold is lost, and folds in space what it folds on the page', (page) => inked(page, async () => {
    const paper = await sheet(page), { fold, drag, points } = paper;
    const now = () => page.evaluate(`eng.snapshot().geometry.paper`), corners = async () => Object.keys(await points()).join('');
    const choose = async (name, kind) => { await takeSheet(page, name); await page.until(`eng.snapshot().geometry.paper.kind === '${kind}'`, `the sheet: ${name}`); await still(page); };
    await fold(1, () => drag([-4, 4], [4, -4]));
    await takeSheet(page, 'Pentagon');
    await still(page);
    expect((await paper.folds()).length === 1 && await corners() === 'ABCDE', `the pentagon has ${await corners()} and ${(await paper.folds()).length} creases`);
    // A triangle has no corner D, which the crease was folded from.
    await takeSheet(page, /* the first of the two triangles */ 'Triangle');
    await page.until(`!!document.querySelector('.bend-blocked')`, 'the question');
    await page.press('.bend-blocked button', 'Delete and switch');
    await page.until(`eng.snapshot().geometry.paper.kind === 'triangle'`, 'the triangle');
    expect((await paper.folds()).length === 0 && await corners() === 'ABC', 'the crease is still there');
    await choose('Circle', 'circle');
    // A round sheet has no corners to begin with, so a square one is drawn over.
    await choose('Your own', 'drawn');
    expect(await corners() === 'ABCD', `a sheet of one's own begins with ${await corners()}`);
    await page.key('v');
    await page.drag(await paper.at(-4, -4), await paper.at(-3, -1.5));
    await page.until(`(() => { const [x, y] = eng.paper_outline(); return Math.abs(x + 3) < .1 && Math.abs(y + 1.5) < .1; })()`, 'the corner to be dragged');
    await page.key('z', 'ctrl');
    await page.until(`eng.paper_outline()[0] === -4 && eng.paper_outline()[1] === -4`, 'the corner to come back in one step');
    await choose('Square', 'square');
    expect((await now()).size === 8, `the square is ${(await now()).size} wide`);
    // The sheet tilts from the page into space: the first picture there has its corners where they were.
    await paper.by(2);
    const where = (name) => page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(), { x, y } = words[${JSON.stringify(name)}]; return [b.x + x - 9, b.y + y + 9]; })()`);
    const flat = await paper.at(4, 4);
    await page.evaluate(`words = {}; window.first = null; (function look() { if (document.querySelector('canvas.space3d') && words.C) first = { ...words.C }; else requestAnimationFrame(look); })(); document.querySelector('button.mode-toggle').click()`);
    await page.until('!!first', 'the sheet in space');
    const from = await page.evaluate('[first.x - 9, first.y + 9]');
    expect(apart(from, flat) < 40, `the corner jumps from ${flat} to ${from}`);
    await still3d(page);
    const [a, c] = [await where('A'), await where('C')];
    await page.drag(a, c);
    await page.until(`eng.snapshot().objects.some((o) => o.kind.type === 'fold')`, 'a fold in space');
    const [{ crease }] = await paper.folds();
    expect(near(across(crease, [-4, -4]), [4, 4]), `the crease in space is ${crease}`);
    await page.press('button.mode-toggle');
    await page.until(`document.querySelector('button.mode-toggle').textContent.includes('2D')`, 'the page again');
    await still(page);
    await fold(1, () => drag([-4, -4], [4, -4]));
  })],
  ['builds in spherical space, whose lines close up, and turns its far half near', (page) => inked(page, async () => {
    const places = [[-.5, -.3, 0, 'A'], [.1, -.4, 0, 'B'], [-.2, .3, 0, 'C']];
    const solids = places.map(([x, y, z, label], i) => ({ id: i + 1, label, kind: { type: 'point', data: { position: { x, y, z } } } }));
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file([spot(1, .6, .5)], { solids, next_solid_id: 4, geometry: { family: 'spherical', model: 'sphere', space: true } }))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`['A', 'B', 'C'].every((name) => words[name])`, 'the points in the space');
    await still3d(page);
    expect(await page.evaluate(`document.querySelector('button.view-toggle').textContent`) === '3D space', 'the space does not open');
    const all = () => page.evaluate('JSON.parse(eng.solids_json())');
    const built = async (count, what) => { await page.until(`JSON.parse(eng.solids_json()).length === ${count}`, what); await still3d(page); return (await all()).at(-1); };
    const where = async (name) => { const { x, y } = await page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(), { x, y } = words[${JSON.stringify(name)}]; return { x: b.x + x - 9, y: b.y + y + 9 }; })()`); return [x, y]; };
    const click = async (...names) => { for (const name of names) await page.click(...await where(name)); };
    await pick(page, 'Cube');
    expect(await page.evaluate(`!!document.querySelector('.dock-button[aria-label="Cube (its angles are above 90°)"]')`), 'the cube is not named by its angles');
    await click('A', 'B', 'C');
    expect((await built(4, 'a cube')).kind.type === 'cube', 'the cube');
    await pick(page, 'Volume');
    const [[a, b], c] = [await Promise.all([where('A'), where('B')]), await where('C')];
    await page.click((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - 12);
    expect((await built(5, 'the volume of the cube')).kind.data.targets[0] === 4, `the volume is of ${JSON.stringify((await all()).at(-1).kind)}`);
    await pick(page, 'Line');
    await click('A', 'C');
    expect((await built(6, 'a line')).kind.type === 'line', 'the line');
    await page.key('Escape');
    await page.key('v');
    // Half a turn is only a way to look: what is drawn moves and the document does not.
    const kept = JSON.stringify(await all()), slider = 'input[aria-label^="Turn: brings the far half"]';
    if (!await page.evaluate(`!!document.querySelector('${slider}')`)) await page.press('button[aria-label="Geometry"]');
    await page.until(`document.querySelector('${slider}')`, 'the Turn slider');
    await still3d(page);
    const near = await where('A');
    await page.press('.bend-marks button', '180°');
    await page.until(`document.querySelector('${slider}').value > 3.1`, 'the slider at half a turn');
    await still3d(page);
    const far = await where('A');
    expect(Math.hypot(far[0] - near[0], far[1] - near[1]) > 20, 'the space did not turn');
    expect(JSON.stringify(await all()) === kept, 'the turn changed the document');
    // A point is dragged where it is seen, and goes with the pointer.
    await page.drag(far, [far[0] + 30, far[1] + 10]);
    await page.until(`JSON.stringify(eng.solids_json()) !== ${JSON.stringify(JSON.stringify(kept))}`, 'the point to be dragged');
    await still3d(page);
    const then = await where('A');
    expect(Math.hypot(then[0] - far[0] - 30, then[1] - far[1] - 10) < 6, `the point went from ${far} to ${then}`);
    await page.press('button[aria-label="Undo"]');
    await page.until(`JSON.parse(eng.solids_json())[0].kind.data.position.x === -.5`, 'the drag to be one step');
    // The globe has no room for what is built in the space.
    await page.press('.surface-wrap > button');
    await page.press('.curv-menu button', 'Globe');
    await page.until(`document.body.innerText.includes('No meaning there: the 3D objects')`, 'why the globe cannot be shown');
    expect((await all()).length === 6, 'the solids are gone');
  })],
  ['opens drawings on the saddle and in the disk, which are no longer offered to others', async (page) => {
    // Of the picker, which is opened to see; the choice closes it.
    const listed = async () => {
      await page.press('button[aria-label="Geometry"]');
      await page.until(`!!document.querySelector('.geo-list')`, 'the list of geometries');
      return page.evaluate(`[...document.querySelectorAll('#geo-riemann .geo-row')].map((b) => b.querySelector('b').textContent + (b.classList.contains('current') ? '*' : '')).join()`);
    };
    await openDraft(page, { family: 'riemannian', model: 'conformal_plane', surface: { kind: 'saddle', size: .25 } }, [{ id: 1, kind: { type: 'point', data: { position: { x: 1, y: 2 } } } }]);
    let rows = await listed();
    expect(rows === 'Torus,Möbius strip,Klein bottle,Two-holed torus,Cosmic strings,Polyhedra,Black holes,Wormhole,Saddle*,Pottery', `with a drawing on the saddle there are ${rows}`);
    expect(kinds(await page.objects()) === 'point', 'the point on the saddle is gone');
    await choose(page, 'Wormhole');
    await page.until(`!document.querySelector('.geo-list') && JSON.parse(localStorage.getItem('pnm-autosave')).geometry.surface.kind === 'wormhole'`, 'the wormhole');
    rows = await listed();
    expect(rows === 'Torus,Möbius strip,Klein bottle,Two-holed torus,Cosmic strings,Polyhedra,Black holes,Wormhole*,Pottery', `off the saddle there are ${rows}`);
    await page.key('Escape');
    const domains = `[...document.querySelectorAll('.domain-row[aria-label="Domain"] button[role="radio"]')].map((b) => b.textContent + (b.classList.contains('current') ? '*' : '')).join()`;
    await openDraft(page, { family: 'hilbert', model: 'hilbert_domain', domain: { kind: 'disk', funk: true } }, [{ id: 1, kind: { type: 'point', data: { position: { x: .2, y: .3 } } } }]);
    await page.until(`${domains} === 'Triangle,Square,Hexagon,Disk*'`, 'the disk with its place in the row');
    expect(kinds(await page.objects()) === 'point', 'the point in the disk is gone');
    await page.press('.domain-row button', 'Square');
    await page.until(`${domains} === 'Triangle,Square*,Hexagon'`, 'the row without the disk');
  }],
  ['twists a wormhole open in 3D, and builds and drags on it', async (page) => {
    await start(page);
    await choose(page, 'Black holes');
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'hole' && o.kind.data.mass > .59), 'the black hole');
    await choose(page, 'Wormhole');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.surface?.size === 1.5`, 'the wormhole');
    await page.press('button.mode-toggle');
    await page.until(`document.querySelector('.time-row')`, 'the Twist slider');
    await sleep(1200);
    // On the far side of the upper plane, which is seen from above.
    const [near, next] = [await amid(page, -170, 85, 1), await amid(page, -120, 100, 1)];
    await page.key('p');
    await page.click(...near);
    await page.untilDraft((list) => kinds(list) === 'point', 'a point on the wormhole');
    await page.key('v');
    const at = async () => (await page.objects())[0].kind.data.position;
    const before = await at();
    await page.drag(near, next);
    await page.until(`(() => { const p = JSON.parse(localStorage.getItem('pnm-autosave')).objects[0].kind.data.position; return Math.hypot(p.x - ${before.x}, p.y - ${before.y}) > .1; })()`, 'the point to be dragged on the surface');
    const dragged = await at();
    await page.press('.time-row button', 'helicoid');
    await page.until(`document.querySelector('.time-name b').textContent === '1.00'`, 'the helicoid');
    const after = await at();
    expect(after.x === dragged.x && after.y === dragged.y, 'twisting moved the point on the surface');
    // Colours are a matter of the picture and are remembered.
    await page.press('button[aria-label="Colour by curvature"]');
    await page.until(`localStorage.getItem('pnm-curvature-colour') === 'false' && document.querySelector('button[aria-label="Colour by curvature"]').getAttribute('aria-checked') === 'false'`, 'the colours to be put out');
  }],
  ['carries the inversive plane along a flow, and builds and drags on the moved picture', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(440, 330);
    await page.click(840, 330);
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'a segment of the flat plane');
    await choose(page, 'Inversive');
    await page.untilDraft((list) => kinds(list) === 'point,point,segment,point,point,flow', 'the figure with the first flow');
    const motion = (test, what) => page.until(`(() => { const g = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry, m = g?.motion ?? { flow: 0, ball: [1, 0, 0, 0] }; return g?.family === 'inversive' && ${test}; })()`, what);
    const built = JSON.stringify(await page.objects());
    await page.press('.bend-marks button', '+1');
    await motion('m.flow === 1', 'the end of the flow');
    expect(JSON.stringify(await page.objects()) === built, 'the flow changed the figure itself');
    // Half a spiral later a place of the picture is another place of the figure: a point is built where it is clicked.
    await page.key('p');
    await page.click(700, 560);
    const list = await page.untilDraft((l) => l.length === 7, 'a point on the moved picture');
    const { x, y } = list[6].kind.data.position, [sx, sy] = await onScreen(page, x, y);
    expect(Math.hypot(sx - 700, sy - 560) > 60, 'the point was put down as if nothing had moved');
    await page.key('v');
    await page.drag([700, 560], [740, 520]);
    await page.untilDraft((l) => Math.hypot(l[6].kind.data.position.x - x, l[6].kind.data.position.y - y) > .05, 'the point to be dragged on the moved picture');
    // Neither undo nor the way back is a step of the other.
    await page.key('z', 'ctrl');
    await page.key('z', 'ctrl');
    await page.untilDraft((l) => l.length === 6, 'the point undone');
    await motion('m.flow === 1', 'the picture to stay where it was moved');
    await page.press('.bend-marks button', 'as drawn');
    await motion('m.flow === 0', 'the picture as it was drawn');
    await page.key('z', 'ctrl');
    await page.untilDraft((l) => kinds(l) === 'point,point,segment', 'the flat plane again, in one step');
    expect(((await page.draft()).geometry ?? null) === null, 'the plane is still the inversive one');
  }],
  ['touches three circles, and draws a line by the point at infinity', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } }), circle = (id, center, through) => ({ id, kind: { type: 'circle', data: { center, through } } });
    await openDraft(page, { family: 'inversive', model: 'inversive_plane' }, [point(1, -3, 1), point(2, -3, 2.5), point(3, 3, 1), point(4, 3, 2.2), point(5, 0, -2.5), point(6, 0, -1.5), circle(7, 1, 2), circle(8, 3, 4), circle(9, 5, 6)]);
    await still(page);
    const tool = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await tool('Circles touching three');
    for (const at of [[-4.5, 1], [4.2, 1], [-.8, -1.9]]) await page.click(...await onScreen(page, ...at));
    await page.untilDraft((list) => list.filter((o) => o.kind.type === 'apollonius').length === 8, 'the eight circles of Apollonius');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => list.length === 9, 'all eight undone in one step');
    // The mark at the upper edge stands for infinity, and a circle through it is a line.
    await tool('Point at infinity');
    await page.untilDraft((list) => list.at(-1).kind.type === 'infinity', 'the point at infinity');
    await tool('Circle through 3 points');
    await page.click(...await onScreen(page, -3, 1));
    await page.click(...await onScreen(page, 3, 1));
    await page.click(640, 128);
    await page.untilDraft((list) => { const last = list.at(-1).kind; return last.type === 'circle_through_three' && JSON.stringify(Object.values(last.data).flat()) === '[1,3,10]'; }, 'a circle through two points and infinity');
  }],
  ['repeats the mirrors of a limit set, or a figure chosen after them', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } }), circle = (id, center, through) => ({ id, kind: { type: 'circle', data: { center, through } } });
    await openDraft(page, { family: 'inversive', model: 'inversive_plane' }, [point(1, -3, 1), point(2, -3, 2), point(3, 3, 1), point(4, 3, 2), point(5, 0, -2), point(6, 0, -1), circle(7, 1, 2), circle(8, 3, 4), circle(9, 5, 6),
      point(10, 0, .5), point(11, .4, .5), circle(12, 10, 11)]);
    await still(page);
    const mirrors = async () => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type('Limit set of mirrors');
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
      for (const at of [[-4, 1], [4, 1], [.352, -1.064]]) await page.click(...await onScreen(page, ...at));
    };
    const button = (name) => `[...document.querySelectorAll('.finish-chip button')].find((b) => b.textContent === '${name}')`;
    const made = async (figure, what) => { const list = await page.untilDraft((list) => list.at(-1).kind.type === 'limit_set', what), { data } = list.at(-1).kind; expect(JSON.stringify([data.mirrors, data.figure]) === JSON.stringify([[7, 8, 9], figure]), `${what} is ${JSON.stringify(data)}`); };
    await mirrors();
    await page.until(`!!${button('Repeat a figure')}`, 'the choice of a figure');
    await page.key('Enter');
    await made([7, 8, 9], 'the limit set of mirrors that repeat themselves');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => list.length === 12, 'undo');
    await mirrors();
    await page.until(`!!${button('Repeat a figure')}`, 'the choice of a figure again');
    await page.evaluate(`${button('Repeat a figure')}.click()`);
    await page.until(`!${button('Repeat a figure')} && !!${button('Done')}`, 'the figure to be chosen');
    // A mirror can be part of it too.
    await page.click(...await onScreen(page, .4, .5));
    await page.click(...await onScreen(page, 4, 1));
    await page.evaluate(`${button('Done')}.click()`);
    await made([11, 8], 'the limit set with a figure of its own');
  }],
  ['puts Möbius maps among the mirrors of a limit set, or takes them alone', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } }), places = [[-3, 1], [-3, -1], [-2, 2], [3, 1], [3, -1]];
    await openDraft(page, { family: 'inversive', model: 'inversive_plane' }, [...places.map(([x, y], i) => point(i + 1, x, y)), point(6, 0, -2), point(7, 0, -1), { id: 8, kind: { type: 'circle', data: { center: 6, through: 7 } } }]);
    await still(page);
    const shown = (...names) => page.until(`[...document.querySelectorAll('.finish-chip button')].map((b) => b.textContent).join() === '${names.join()}'`, `the buttons ${names}`);
    const choose = (name) => page.evaluate(`[...document.querySelectorAll('.finish-chip button')].find((b) => b.textContent === '${name}').click()`);
    const click = async (x, y) => page.click(...await onScreen(page, x, y)), mirror = [.352, -1.064];
    const map = async () => {
      await choose('Add a map');
      await shown('Cancel');
      await click(...places[0]);
      await click(...places[0]);
      await page.until(`document.body.innerText.includes('Choose a different object')`, 'the same point to be refused');
      // The third point stays where it is.
      for (const i of [1, 2, 3, 4, 2]) await click(...places[i]);
      await shown('Done', 'Repeat a figure', 'Add a map', 'Cancel');
    };
    const made = async (mirrors, what) => {
      await choose('Done');
      const { data } = (await page.untilDraft((list) => list.at(-1).kind.type === 'limit_set', what)).at(-1).kind;
      expect(JSON.stringify([data.mirrors, data.maps, data.figure]) === JSON.stringify([mirrors, [[1, 2, 3, 4, 5, 3]], [8]]), `${what} is ${JSON.stringify(data)}`);
      await shown('Add a map');
    };
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Limit set of mirrors');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await shown('Add a map');
    await map();
    await click(...mirror);
    await made([8], 'the limit set of a map and a mirror');
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    await page.until(`document.body.innerText.includes('Mirrors #8 · P1 P2 P3 → P4 P5 P3')`, 'the map in the panel');
    // The panel lies over two of the points.
    await page.press('button[aria-label="Objects and properties"]');
    await page.until(`!document.querySelector('.inspector-open')`, 'the panel to close');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => list.length === 8, 'undo');
    await still(page);
    await map();
    await choose('Repeat a figure');
    await shown('Done', 'Cancel');
    await click(...mirror);
    await made([], 'the limit set of a map alone');
  }],
  ['turns the Riemann sphere, and the picture in the plane with it', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    await openDraft(page, { family: 'inversive', model: 'inversive_plane' }, [point(1, 0, 0), point(2, 1.5, 0), { id: 3, kind: { type: 'circle', data: { center: 1, through: 2 } } }]);
    const before = JSON.stringify(await page.objects());
    await page.key('v');
    await page.press('button[aria-label="Switch to 3D"]');
    const ball = () => page.evaluate(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.motion?.ball?.[0] ?? 1`);
    await sleep(1200);
    await page.drag([640, 330], [720, 400]);
    await page.until(`(JSON.parse(localStorage.getItem('pnm-autosave')).geometry.motion?.ball?.[0] ?? 1) < .999`, 'the ball to turn');
    // The drawing may have been kept while the ball was still turning.
    await page.until(`(async () => { const kept = () => localStorage.getItem('pnm-autosave'), was = kept(); await new Promise((done) => setTimeout(done, 600)); return was === kept(); })()`, 'the ball to be kept as it lies');
    expect(JSON.stringify(await page.objects()) === before, 'turning the ball changed the figure itself');
    const turned = await ball();
    // Beside the ball the view goes round it instead.
    await page.drag([1150, 300], [1050, 320]);
    await page.key('p');
    await page.click(640, 330);
    await page.untilDraft((list) => kinds(list) === 'point,point,circle,point', 'a point on the ball');
    expect(await ball() === turned, 'a drag beside the ball turned it');
    await page.press('.bend-marks button', 'as drawn');
    await page.until(`!JSON.parse(localStorage.getItem('pnm-autosave')).geometry.motion`, 'the ball to turn back');
  }],
  ['repeats the figure in a kaleidoscope, where a copy can be dragged and the plane bends to the numbers', async (page) => {
    await start(page);
    await page.key('s');
    await page.click(...await onScreen(page, .5, .2));
    await page.click(...await onScreen(page, 1.6, .5));
    await page.untilDraft((list) => kinds(list) === 'point,point,segment', 'the segment');
    await page.press('button[aria-label="Geometry"]');
    await page.press('.symmetry-switch');
    const geometry = (test, what) => page.until(`(() => { const g = JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry ?? {}, s = g.symmetry; return ${test}; })()`, what);
    await geometry('s?.p === 4 && s.q === 4', 'the kaleidoscope of squares');
    await page.key('v');
    await still(page);
    const end = async () => (await page.objects())[1].kind.data.position;
    const { x, y } = await end();
    // Its image in the upright mirror: pulled to the left, the point itself goes to the right.
    await page.drag(await onScreen(page, -x, y), await onScreen(page, -x - .5, y + .3));
    await page.until(`Math.abs(JSON.parse(localStorage.getItem('pnm-autosave')).objects[1].kind.data.position.x - ${x + .5}) < .06`, 'the point to follow its copy');
    expect(Math.abs((await end()).y - y - .3) < .06, 'the point went another way than its copy');
    const sides = (p) => page.evaluate(`{ const e = document.querySelector('.order-row input'); e.value = ${p}; e.dispatchEvent(new Event('input', { bubbles: true })); }`);
    await sides(6);
    await geometry(`g.family === 'hyperbolic' && s?.p === 6 && s.q === 4`, 'the hyperbolic plane for six sides');
    await bent(page);
    await sides(3);
    await geometry(`g.family === 'spherical' && s?.p === 3 && s.q === 4`, 'the sphere for three sides');
    await bent(page);
    await page.press('.symmetry-switch');
    await geometry(`g.family === 'spherical' && !s`, 'the figure alone, on the same sphere');
    await page.key('z', 'ctrl');
    await geometry(`g.family === 'spherical' && s?.p === 3`, 'the copies again');
    await page.key('z', 'ctrl');
    await geometry(`g.family === 'hyperbolic' && s?.p === 6`, 'six sides again, in one step');
    expect(kinds(await page.objects()) === 'point,point,segment', 'the figure was changed');
  }],
  ['draws the copies with WebGL and with Canvas 2D', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    // The last point keeps the origin in the middle of the view, which goes to the middle of the figure.
    const figure = [point(1, .6, .2), point(2, 1.7, .9), { id: 3, kind: { type: 'segment', data: { start: 1, end: 2 } }, style: { width: 5 } }, point(4, -1.7, -.9)];
    const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `{
      const real = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, options) {
        if (kind !== 'webgl2') return real.call(this, kind, options);
        return localStorage.getItem('refuse') ? null : (window.layer = real.call(this, kind, { ...options, failIfMajorPerformanceCaveat: false }));
      };
    }` });
    try {
      for (const refuse of [true, false]) for (const symmetry of [undefined, { p: 4, q: 4, plain: true }]) {
        await openDraft(page, { family: 'euclidean', model: 'cartesian', ...(symmetry ? { symmetry } : {}) }, figure);
        await page.evaluate(`localStorage.${refuse ? "setItem('refuse', '1')" : "removeItem('refuse')"}`);
        await page.load('/');
        await page.press('button.origin');
        await page.until(`!document.querySelector('.landing')`, 'the canvas');
        await still(page);
        if (!refuse) expect(await page.evaluate('!!window.layer'), 'WebGL 2 was not used');
        // The middle of the segment, and of its images in both mirrors through the origin.
        const light = async (x, y) => {
          const [left, top] = await onScreen(page, x, y);
          return page.evaluate(`(() => {
            const from = ${drawn()}, box = from.getBoundingClientRect(), copy = document.createElement('canvas'), c = copy.getContext('2d');
            copy.width = copy.height = 1;
            c.drawImage(from, -Math.round(${left} - box.x) * from.width / box.width, -Math.round(${top} - box.y) * from.height / box.height);
            const [r, g, b, a] = c.getImageData(0, 0, 1, 1).data;
            return Math.max(r, g, b) * a / 255;
          })()`);
        };
        const how = refuse ? 'Canvas 2D' : 'WebGL';
        expect(await light(1.15, .55) > 120, `${how}: the segment is not there`);
        for (const [x, y] of [[-1.15, .55], [-.55, -1.15]]) {
          const seen = await light(x, y);
          expect(symmetry ? seen > 60 : seen < 40, `${how}, ${symmetry ? 'with' : 'without'} mirrors: the light at ${x}, ${y} is ${seen}`);
        }
      }
    } finally {
      await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
      await page.evaluate(`localStorage.removeItem('refuse')`);
    }
  }],
  ['drags the figure by a copy on the ball', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    await openDraft(page, { family: 'spherical', model: 'sphere', symmetry: { p: 5, q: 3 } }, [point(1, .03, .008), point(2, .14, .024), point(3, .18, .068), { id: 4, kind: { type: 'polygon', data: { vertices: [1, 2, 3] } } }]);
    await page.key('v');
    await page.press('button[aria-label="Switch to 3D"]');
    const before = (await page.objects())[2].kind.data.position;
    await still3d(page);
    // The third point in its copy to the left of the middle.
    await page.drag([593, 333], [575, 350]);
    await page.until(`(() => { const p = JSON.parse(localStorage.getItem('pnm-autosave')).objects[2].kind.data.position; return Math.hypot(p.x - ${before.x}, p.y - ${before.y}) > .015; })()`, 'the point to follow its copy');
  }],
  ['draws a conic through five points in the de Sitter plane', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="de Sitter"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k1 === -1`, 'the de Sitter plane');
    await bent(page);
    await page.key('Escape');
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Conic through 5');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    for (const [x, y] of [[700, 400], [640, 360], [580, 400], [640, 440], [690, 370]]) await page.click(x, y);
    await page.untilDraft((list) => kinds(list).endsWith('conic_five'), 'the conic');
  }],
  ['builds on the quadric of anti-de Sitter in 3D', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Anti-de Sitter"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === -1`, 'anti-de Sitter');
    await page.key('Escape');
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`document.body.innerText.includes('The quadric of the plane')`, 'the quadric');
    await sleep(1200);
    await page.key('p');
    await page.click(640, 300);
    await page.untilDraft((list) => kinds(list) === 'point', 'a point on the quadric');
  }],
  ['writes measurements, angles and texts on the quadric of a plane, in 3D', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Anti-de Sitter"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === -1`, 'anti-de Sitter');
    await page.key('p');
    for (const [x, y] of [[640, 400], [680, 380], [690, 410]]) await page.click(x, y);
    await page.untilDraft((l) => l.length === 3, 'three events');
    // The same document with an angle, a distance and a text of two lines.
    const doc = await page.draft();
    const [a, b, c] = doc.objects.map((o) => o.id);
    const add = (type, data) => doc.objects.push({ id: doc.next_id++, kind: { type, data } });
    add('angle', { a: b, vertex: a, b: c });
    add('measure', { quantity: 'distance', targets: [a, b] });
    add('text', { content: 'first line\nsecond line', position: { x: .2, y: -.4 } });
    await page.load('/empty');
    await page.evaluate(`localStorage.setItem('pnm-autosave', ${JSON.stringify(JSON.stringify(doc))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    await page.evaluate(`(() => {
      window.written = { flat: new Set(), space: new Set() };
      const plain = CanvasRenderingContext2D.prototype.fillText;
      CanvasRenderingContext2D.prototype.fillText = function (text, ...at) { window.written[this.canvas.classList.contains('space3d') ? 'space' : 'flat'].add(text); return plain.call(this, text, ...at); };
    })()`);
    await page.press('button[aria-label="Switch to 3D"]');
    const said = `[...window.written.space]`;
    await page.until(`${said}.includes('first line') && ${said}.includes('second line')`, 'the text on the quadric');
    await page.until(`${said}.some((t) => /^φ = [0-9.]+$/.test(t)) && ${said}.some((t) => /^[στ] = [0-9.]+$/.test(t))`, 'the angle and the distance on the quadric');
  }],
  ['lets the quadric of a plane run on and dissolve, in 3D', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Galilean"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.signature?.k2 === 0`, 'the Galilean plane');
    await page.key('Escape');
    await page.press('button.mode-toggle');
    await page.until(`document.body.innerText.includes('The quadric of the plane')`, 'the quadric');
    // Until the view has changed there may be an older picture on its canvases, which nobody sees.
    await page.until(`!document.querySelector('.app-shell.passing')`, 'the view to have changed');
    // How strongly the grid is drawn, on average over what is drawn at all, by the distance from the middle.
    const ink = `(() => {
      const canvas = ${drawn('.space3d')}, { width, height } = canvas;
      const data = canvas.getContext('2d').getImageData(0, 0, width, height).data;
      const sums = [0, 0, 0, 0], counts = [0, 0, 0, 0];
      for (let y = 0; y < height; y += 2) for (let x = 0; x < width; x += 2) {
        const alpha = data[(y * width + x) * 4 + 3];
        const band = Math.floor(Math.abs(x - width / 2) / (width / 8));
        if (alpha > 1 && band < 4) { sums[band] += alpha; counts[band]++; }
      }
      return sums.map((s, i) => [counts[i], counts[i] ? s / counts[i] : 0]);
    })()`;
    await page.until(`${ink}[3][0] > 200`, 'the grid to reach the sides of the window');
    const bands = await page.evaluate(ink);
    expect(bands[3][1] < bands[1][1] * .8, `the grid does not dissolve outward: ${JSON.stringify(bands)}`);
    // The flat canvas rests while it is out of sight; what is built meanwhile is on it when it comes back.
    const flat = `(() => {
      const canvas = ${drawn()}, { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
      let bright = 0;
      for (let i = 3; i < data.length; i += 4) if (data[i] > 200) bright++;
      return bright;
    })()`;
    await page.until(`getComputedStyle(document.querySelector('.figure')).transform === 'matrix(0.95, 0, 0, 0.95, 0, 0)'`, 'the flat canvas to be out of sight');
    const before = await page.evaluate(flat);
    await page.key('p');
    await page.click(640, 400);
    await page.untilDraft((l) => l.length === 1, 'a point on the quadric');
    await page.press('button.mode-toggle');
    await page.until(`${flat} > ${before} + 20`, 'the point on the flat canvas');
  }],
  ['shows spacetime in 3D, with an event that is far away, and builds on it there', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-cell[aria-label^="Minkowski"]');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'minkowski'`, 'the plane of spacetime');
    await page.key('Escape');
    // About ten units from the origin, where the sheets have dissolved unless they are shown in a longer unit.
    await page.key('p');
    await page.click(1100, 170);
    await page.untilDraft((l) => l.length === 1, 'an event');
    await page.press('button.mode-toggle');
    await page.until(`document.body.innerText.includes('two flat sheets')`, 'the sheets');
    await page.until(`(() => {
      const canvas = ${drawn('.space3d')}, { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
      let bright = 0;
      for (let i = 3; i < data.length; i += 4) if (data[i] > 200) bright++;
      return bright > 20;
    })()`, 'the event on a sheet');
    await page.key('p');
    await page.click(560, 330);
    await page.untilDraft((l) => l.length === 2, 'an event placed on a sheet');
  }],
  ['opens the examples of other geometries', async (page) => {
    const open = [['The twin paradox', 'minkowski', 11], ['One triangle, nine planes', 'cayley_klein', 9], ['Light in de Sitter space', 'cayley_klein', 8], ['Light at a wormhole', 'riemannian', 7], ['Two triangles on a torus', 'riemannian', 14], ['Seven lines, every point once', 'finite', 15], ['Three heights among 121 points', 'finite', 10], ['A chain that always closes', 'inversive', 8], ['Circles all the way down', 'inversive', 8], ['Circles of a normed plane', 'normed', 8]];
    for (const [title, family, count] of open) {
      await start(page);
      await page.press('button[aria-label="Menu"]');
      // They are folded away until they are asked for, and unfold gradually.
      expect(await page.evaluate(`!document.querySelector('#menu-examples') && document.querySelector('.menu').textContent.includes('Examples')`), 'the examples are not folded away');
      expect(await page.evaluate(`![...document.querySelectorAll('.menu [aria-expanded]')].some((row) => row.querySelector('i'))`), 'a row that unfolds looks like a switch');
      await page.evaluate(`(() => { window.heights = []; const see = () => { heights.push(document.querySelector('#menu-examples')?.getBoundingClientRect().height ?? 0); if (heights.length < 400) requestAnimationFrame(see); }; see(); })()`);
      await findExample(page, title);
      expect(await page.evaluate(`heights.some((h) => h > 0 && h < heights.at(-1) * .9)`), 'the examples were there at once');
      await page.press('[role="menuitem"]', title);
      await page.until(`JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === ${JSON.stringify(family)}`, title);
      const objects = await page.objects();
      expect(objects.length === count, `${title} has ${objects.length} objects, not ${count}`);
      // It opens with what there is to see and to do in it.
      expect((await page.evaluate(`document.querySelector('.hint').textContent.trim().length`)) > 60, `${title} does not say what it shows`);
    }
    expect((await page.draft()).geometry.gauge.q === 1, 'the normed example is not the taxicab plane');
    await page.key('0');
    await page.until(`document.querySelector('.hint')?.textContent.includes('Fitted to construction')`, 'the camera to frame the circles by their points');
  }],
  ['names what a glued surface has no room for, and deletes it when asked', async (page) => {
    await start(page);
    await page.key('p');
    await page.click(640, 400);
    await page.click(1200, 400);
    await page.untilDraft((list) => kinds(list) === 'point,point', 'two points');
    await choose(page, 'Torus');
    await page.until(`document.querySelector('.bend-blocked')`, 'the far point to be named');
    await sleep(600);
    const among = await page.draft();
    const flat = `(JSON.parse(localStorage.getItem('pnm-autosave')).geometry?.family ?? 'euclidean') === 'euclidean'`;
    expect((await page.evaluate(flat)) && kinds(among.objects) === 'point,point', 'the plane changed with a point outside the rectangle');
    await page.press('.bend-blocked button', 'Delete and switch');
    await bent(page);
    await page.until(isFamily('torus'), 'the torus');
    expect((await page.objects()).length === 1, 'the far point was not deleted');
    await page.key('z', 'ctrl');
    await page.until(flat, 'undo to bring the plane back');
    expect(JSON.stringify((await page.draft()).objects) === JSON.stringify(among.objects), 'undo did not bring the point back');
  }],
  ['drags the end of a segment of given length about its start, keeping the length', async (page) => {
    await start(page);
    await page.key('k', 'ctrl');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
    await page.type('Segment with given length');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await page.click(500, 400);
    await page.untilDraft((list) => kinds(list) === 'point,offset,segment', 'the segment of length 3');
    const degrees = async () => (await page.draft()).objects[1].kind.data.degrees;
    await page.key('v');
    await sleep(700);
    // The origin is at the middle of the window, so where the start was clicked says how long a unit is.
    const unit = -140 / (await page.draft()).objects[0].kind.data.position.x;
    await page.drag([500 + 3 * unit, 400], [500, 200]);
    await page.untilDraft((list) => Math.abs(list[1].kind.data.degrees - 90) < 2, 'the end to turn above the start');
    expect((await page.draft()).objects[1].kind.data.length === 3, 'the length changed');
    await page.key('z', 'ctrl');
    await sleep(900);
    expect(Math.abs(await degrees()) < 1e-9, 'undo did not turn the end back');
  }],
  ['leaves nothing of the old canvas when a new one is made', async (page) => {
    await start(page);
    await page.key('p');
    await page.click(500, 300);
    await page.click(700, 450);
    await page.untilDraft((list) => kinds(list) === 'point,point', 'two points');
    await page.key('v');
    await page.press('button[aria-label="Zoom in"]');
    await page.press('button[aria-label="Menu"]');
    await page.press('[role="menuitem"]', 'New');
    await sleep(900);
    expect((await page.objects()).length === 0, 'the old points are still there');
    expect(await page.evaluate(`document.querySelector('.zoom-pill > span').textContent === '100%'`), 'the old view stayed');
    const spent = `[...document.querySelectorAll('button[aria-label="Undo"], button[aria-label="Redo"]')].every((b) => b.disabled)`;
    expect(await page.evaluate(spent), 'the old history stayed');
    // A geometry the plane does not turn into starts a new canvas too: what was undone before belongs to the old one.
    await page.key('p');
    await page.click(500, 300);
    await page.untilDraft((list) => list.length === 1, 'a point');
    await page.key('z', 'ctrl');
    await page.until(`!document.querySelector('button[aria-label="Redo"]').disabled`, 'the point to be undone');
    await page.key('v');
    await choose(page, 'Projective');
    await page.until(isFamily('projective'), 'the projective plane');
    await page.until(spent, 'the old history to be gone', 3000);
  }],
  ['opens a large draft without drawing it behind the landing page or listing every row at once', async (page) => {
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(scene(1500, null))})`);
    await page.load('/');
    await page.until(`(() => { const b = document.querySelector('button.origin'); return b && !b.disabled; })()`, 'the engine');
    await sleep(300);
    // The canvas is invisible until the origin is clicked: drawing a large draft there only held the click up.
    expect(await page.evaluate(`(() => { const c = ${drawn()}; return !c.getContext('2d').getImageData(0, 0, c.width, c.height).data.some((v) => v); })()`), 'the hidden canvas was drawn on');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    // 750 points, 500 segments and 250 circles: each group shows 200 rows, and more as the list is scrolled to them.
    await page.press('button[aria-label="Objects and properties"]');
    const rows = `document.querySelectorAll('.object-row').length`;
    await page.until(`${rows} === 600 && document.querySelectorAll('.more-rows').length === 3`, 'the first 200 rows of each group');
    await page.evaluate(`(() => { const panel = document.querySelector('.inspector'); panel.scrollTop = panel.scrollHeight; })()`);
    await page.until(`${rows} === 650 && document.querySelectorAll('.more-rows').length === 2`, 'the last circles once scrolled to');
  }],
  ['fades the sky while the machine lags and brings it back after', async (page) => {
    await start(page);
    await page.key('p');
    await page.click(640, 400);
    await page.untilDraft((list) => kinds(list) === 'point', 'a point');
    await page.key('v');
    // Every frame is made to take 60 ms, as on a machine that cannot keep up.
    await page.evaluate(`(() => { window.burn = true; const step = () => { const until = performance.now() + 60; while (performance.now() < until); if (window.burn) requestAnimationFrame(step); }; requestAnimationFrame(step); })()`);
    await page.drag([640, 400], [800, 300]);
    await page.drag([800, 300], [500, 500]);
    await page.until(`document.querySelector('.cosmos.faded')`, 'the sky to fade');
    await page.evaluate(`window.burn = false`);
    await page.until(`!document.querySelector('.cosmos.faded')`, 'the sky to come back');
  }],
  ['keeps the names of a still drawing drawn, with the same pixels', async (page) => {
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-theme', 'manim'); localStorage.setItem('pnm-autosave', ${JSON.stringify(scene(1000, null))})`);
    await page.load('/');
    await page.until(`(() => { const b = document.querySelector('button.origin'); return b && !b.disabled; })()`, 'the engine');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    // Counts the names written on any canvas and the times the canvas in front is emptied, once for every frame drawn.
    await page.evaluate(`{
      window.written = 0; window.laid = 0;
      const { fillText, clearRect } = CanvasRenderingContext2D.prototype;
      const canvas = document.querySelector('canvas[aria-label="Geometry construction canvas"]');
      CanvasRenderingContext2D.prototype.fillText = function (...a) { window.written++; return fillText.apply(this, a); };
      CanvasRenderingContext2D.prototype.clearRect = function (...a) { if (this.canvas === canvas) window.laid++; return clearRect.apply(this, a); };
      const picture = () => {
        // On black: the colour of a pixel that is all but clear means nothing.
        const copy = document.createElement('canvas');
        copy.width = canvas.width; copy.height = canvas.height;
        const c = copy.getContext('2d');
        c.fillStyle = '#000'; c.fillRect(0, 0, copy.width, copy.height); c.drawImage(${drawn()}, 0, 0);
        return c.getImageData(0, 0, copy.width, copy.height).data;
      };
      window.apart = (a, b) => { let far = 0; for (let i = 0; i < a.length; i++) far = Math.max(far, Math.abs(a[i] - b[i])); return far; };
      // Passes the pointer over the drawing, which draws it again, and waits until it stands still.
      window.pass = async () => {
        const wait = (ms) => new Promise((done) => setTimeout(done, ms));
        const move = (x, y) => canvas.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, clientX: x, clientY: y }));
        window.written = 0; window.laid = 0;
        for (let x = 400; x <= 880; x += 40) { move(x, 400); await wait(30); }
        move(3, 3);
        let last = picture();
        for (let i = 0; i < 40; i++) {
          await wait(150);
          const now = picture();
          if (window.laid && !apart(last, now)) return { written, laid, now };
          last = now;
        }
        return { written, laid, now: null };
      };
    }`);
    // In Manim's theme there are no glows, which come and go with the speed of the machine.
    const { still, kept, fresh, far } = await page.evaluate(`(async () => {
      await pass();
      const kept = await pass();
      document.fonts.dispatchEvent(new Event('loadingdone'));
      const fresh = await pass();
      return { still: !!kept.now && !!fresh.now, kept: kept.written, fresh: fresh.written, far: kept.now && fresh.now ? apart(kept.now, fresh.now) : -1 };
    })()`);
    expect(still, 'the drawing did not come to rest');
    expect(kept === 0 && fresh > 200, `${kept} names written while the pointer passed over a still drawing, ${fresh} after the fonts changed`);
    expect(far === 0, `a name written anew differs by ${far} from the one that was kept`);
  }],
  ['draws the same with WebGL as with Canvas 2D, in both themes, and again after the graphics card drops the layer', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    const object = (id, type, data, style) => ({ id, kind: { type, data }, ...(style ? { style } : {}) });
    const objects = [[-6, 2], [-2, 3.3], [-4, -1], [1, 1], [3, 2.5], [5, -1], [2, -3], [-5, -3], [6.5, 3], [-7, 0]].map(([x, y], i) => point(i + 1, x, y)).concat([
      object(11, 'segment', { start: 1, end: 2 }), object(12, 'line', { start: 3, end: 4 }), object(13, 'circle', { center: 4, through: 5 }), object(14, 'circle', { center: 6, through: 4 }),
      object(15, 'polygon', { vertices: [3, 7, 8] }), object(16, 'segment', { start: 5, end: 9 }, { arrow: true, width: 3 }), object(17, 'segment', { start: 10, end: 8 }, { dash: 'dashed', color: '#ff8866' }),
      object(18, 'circle', { center: 7, through: 6 }, { dash: 'dash_dot', width: 2.5 }), object(19, 'segment', { start: 1, end: 7 }, { dash: 'dotted', width: 4, opacity: .6 }), object(20, 'midpoint', { a: 1, b: 2 }),
      object(21, 'arc', { center: 8, start: 3, end: 10 }),
    ]);
    const draft = JSON.stringify({ schema_version: 2, next_id: 22, metadata: {}, objects });
    const canvas = drawn();
    // The picture on black, compared with the one kept in this page's session: its light, and the pixels that are far off.
    const look = (keep) => page.evaluate(`(() => {
      const from = ${canvas}, copy = document.createElement('canvas');
      copy.width = from.width; copy.height = from.height;
      const c = copy.getContext('2d');
      c.fillStyle = '#000'; c.fillRect(0, 0, copy.width, copy.height); c.drawImage(from, 0, 0);
      const now = c.getImageData(0, 0, copy.width, copy.height).data;
      if (${keep}) { window.kept = now; return null; }
      let light = 0, was = 0, far = 0;
      for (let i = 0; i < now.length; i += 4) {
        light += now[i] + now[i + 1] + now[i + 2]; was += kept[i] + kept[i + 1] + kept[i + 2];
        if (Math.max(Math.abs(now[i] - kept[i]), Math.abs(now[i + 1] - kept[i + 1]), Math.abs(now[i + 2] - kept[i + 2])) > 100) far++;
      }
      return { ratio: light / was, far, was };
    })()`);
    // `window.refuse` turns WebGL 2 away; otherwise it is given even where it runs on the processor.
    const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `{
      const real = HTMLCanvasElement.prototype.getContext;
      window.refuse = true;
      HTMLCanvasElement.prototype.getContext = function (kind, options) {
        if (kind !== 'webgl2') return real.call(this, kind, options);
        const made = window.refuse ? null : real.call(this, kind, { ...options, failIfMajorPerformanceCaveat: false });
        if (made) layers.push(made);
        return made;
      };
      // The view of space gets layers of its own ready, which are not on the page before it is.
      window.layers = [];
      Object.defineProperty(window, 'layer', { get: () => layers.findLast((l) => l.canvas.isConnected) });
    }` });
    try {
      for (const theme of ['space', 'manim']) {
        const open = async (refuse) => {
          await page.load('/empty');
          await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-theme', '${theme}'); localStorage.setItem('pnm-autosave', ${JSON.stringify(draft)})`);
          await page.load('/');
          await page.evaluate(`window.refuse = ${refuse}`);
          await page.press('button.origin');
          await page.until(`!document.querySelector('.landing')`, 'the canvas');
          await page.until(`(async () => { const before = ${canvas}.toDataURL(); await new Promise((done) => setTimeout(done, 700)); return before === ${canvas}.toDataURL(); })()`, 'the drawing to come to rest');
        };
        await open(true);
        await look(true);
        const kept = await page.evaluate(`(() => { let text = ''; for (let i = 0; i < kept.length; i += 32768) text += String.fromCharCode(...kept.subarray(i, i + 32768)); return btoa(text); })()`);
        await open(false);
        expect(await page.evaluate('!!window.layer'), 'WebGL 2 was not used');
        await page.evaluate(`window.kept = Uint8ClampedArray.from(atob('${kept}'), (c) => c.charCodeAt(0)); 0`);
        const near = async (when) => {
          const { ratio, far, was } = await look(false);
          expect(was > 1e6, 'the drawing is empty');
          expect(Math.abs(ratio - 1) < .02 && far < 200, `${theme}, ${when}: ${(ratio * 100).toFixed(1)}% of the light, ${far} pixels far off`);
        };
        await near('drawn by WebGL');
        await page.evaluate(`{ window.first = window.layer; window.layer.getExtension('WEBGL_lose_context').loseContext(); }`);
        await page.until('window.layer && window.layer !== window.first', 'a new layer');
        await sleep(200);
        await near('after the layer was lost');
      }
    } finally {
      await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
  }],
  ['embeds a figure without the landing page and the tools, and leaves the device as it was', (page) => watched(page, async () => {
    await withDraft(page);
    await page.load(link(page, 'triangle.pnm.json', '&embed=1'));
    await opened(page);
    const shown = await page.evaluate(`['.landing', '.dock', '.hud-left', '.hud-right', '.bend-panel', '.inspector', '.guide-button', '.hint', '.params', '.zoom-pill'].filter((s) => document.querySelector(s)).join(' ')`);
    expect(shown === '.params .zoom-pill', `on the page: ${shown}`);
    const buttons = await page.evaluate(`[...document.querySelectorAll('.zoom-pill button')].map((b) => b.getAttribute('aria-label')).join()`);
    expect(buttons === 'Zoom out,Zoom in,Reset', `the buttons are ${buttons}`);
    await page.drag(await framed(page, -2, -1), await framed(page, -1, 0));
    await page.until(`eng.snapshot().objects[0].kind.data.position.x > -1.5`, 'the point to move');
    await page.click(...await framed(page, 1.5, .8), 'right');
    expect(!await page.evaluate(`!!document.querySelector('[role="menuitem"]')`), 'a context menu opened');
    const used = await page.evaluate('stored.join()');
    expect(used === '', `localStorage was used: ${used}`);
    expect(await draftLeft(page) === LAST, 'the draft changed');
  })],
  ['drags an embedded point by its name, and leaves the names where they are', (page) => watched(page, async () => {
    await page.load(link(page, 'named.json', '&embed=1'));
    await opened(page);
    const before = await page.evaluate('eng.to_json()');
    // A name stands up and to the right of its point. That of a midpoint, which nobody can drag, is not there for the pointer.
    const [x, y] = await framed(page, -2, -1), scale = (await framed(page, -1, -1))[0] - x, middle = await framed(page, 0, -1);
    await page.drag([middle[0] + 15, middle[1] - 14], [middle[0] + 60, middle[1] - 60]);
    expect(await page.evaluate('eng.to_json()') === before, 'the name of a midpoint moved something');
    await page.press('button[aria-label="Reset"]');
    await opened(page);
    await page.drag([x + 15, y - 14], [x + 15 + scale, y - 14 - scale / 2]);
    await page.until(`eng.snapshot().objects[0].kind.data.position.x > -1.5`, 'the point to move with its name');
    const [a] = await page.evaluate('eng.snapshot().objects'), { x: px, y: py } = a.kind.data.position;
    expect(Math.abs(px + 1) < .02 && Math.abs(py + .5) < .02, `the point is at ${px}, ${py}: it did not keep its place from the pointer`);
    expect(!a.style?.name_offset, 'the name was moved');
    // By finger, in a page that scrolls.
    await page.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    try {
      const frame = 'frames[0]', top = () => page.evaluate('Math.round(scrollY)');
      const swipe = async (x, y, by) => {
        await page.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
        for (let i = 1; i <= 12; i++) { await page.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: y + (by * i) / 12 }] }); await sleep(16); }
        await page.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      };
      await page.load(`/around?frame=${encodeURIComponent(link(page, 'named.json', '&embed=1'))}`);
      await opened(page, frame);
      const c = await framed(page, 0, 1, frame);
      await swipe(c[0] + 15, c[1] - 14, 130);
      await page.until(`${frame}.eng.snapshot().objects[3].kind.data.position.y < .5`, 'the point to follow the finger on its name');
      expect(await top() === 0, 'the page scrolled while a point was held by its name');
      const m = await framed(page, 0, -1, frame);
      await swipe(m[0] + 15, m[1] - 14, -200);
      await page.until('scrollY > 50', 'the page to follow the finger on the name of a midpoint');
    } finally {
      await page.send('Emulation.setTouchEmulationEnabled', { enabled: false });
    }
  })],
  ['catches a dragged point only on lines that are shown', (page) => watched(page, async () => {
    await page.load(link(page, 'veiled.json', '&embed=1'));
    await opened(page);
    // The hidden line runs along y = -1, right under the pointer; the one that is seen, four pixels above it.
    await page.drag(await framed(page, 0, 1), await framed(page, .5, -1));
    await page.until(`eng.snapshot().objects[6].kind.data.position.y < -.5`, 'the point to move');
    expect(await place(page, 7) === '0.500,-0.970', `the point is at ${await place(page, 7)}`);
  })],
  ['drags an embedded point in an equation, and a point on its curve', (page) => watched(page, async () => {
    await page.load(link(page, 'conic.json', '&embed=1'));
    await opened(page);
    expect(await follows(page, 10), 'the point is not on the curve at first');
    // M goes over to a hyperbola, with the curve and the point on it at its heels.
    const before = await at(page, 10);
    await page.drag(await framed(page, 1, 1.5), await framed(page, -1, 1));
    await page.until(`eng.snapshot().objects[4].kind.data.position.x < -.9`, 'M to move');
    expect(await follows(page, 10), 'the point left the curve');
    expect((await at(page, 10)).join() !== before.join(), 'the point stood still');
    await opened(page);
    const m = await at(page, 5), mirrored = await framed(page, m[0], -m[1]);
    expect((await textured(page, [mirrored]))[0].strokes > 20, 'the curve does not pass below M');
    // The point goes where the curve comes closest to the pointer.
    const n = await at(page, 10);
    await page.drag(await framed(page, ...n), await framed(page, m[0] - .2, -m[1]));
    await page.until(`(() => { const p = eng.point_positions(); for (let i = 0; i < p.length; i += 3) if (p[i] === 10) return Math.hypot(p[i + 1] - ${m[0]}, p[i + 2] + ${m[1]}) < .25; })()`, 'the point to follow the pointer');
    expect(await follows(page, 10), 'the dragged point left the curve');
    expect((await at(page, 5)).join() === m.join(), 'M moved with it');
  })],
  ['resets an embedded figure, and takes no keys there', (page) => watched(page, async () => {
    await withDraft(page);
    await page.load(link(page, 'triangle.pnm.json', '&embed=1'));
    await opened(page);
    const before = await page.evaluate('eng.to_json()');
    await page.drag(await framed(page, -2, -1), await framed(page, -1, 0));
    await page.until(`eng.snapshot().objects[0].kind.data.position.x > -1.5`, 'the point to move');
    const moved = await page.evaluate('eng.to_json()');
    // The point is still selected.
    for (const keys of [['z', 'ctrl'], ['Delete'], ['a', 'ctrl'], ['Delete'], ['p']]) await page.key(...keys);
    await page.click(...await framed(page, 1.5, .8));
    expect(await page.evaluate('eng.to_json()') === moved, 'a key changed the figure');
    const slider = await page.evaluate(`(() => { const b = document.querySelector('.params input[type="range"]').getBoundingClientRect(); return [b.x + b.width * .8, b.y + b.height / 2]; })()`);
    await page.click(...slider);
    await page.until(`JSON.parse(eng.parameters_json())[0].value > 3`, 'the slider');
    await page.press('button[aria-label="Reset"]');
    await page.until(`eng.to_json() === ${JSON.stringify(before)}`, 'the figure as it was opened');
    await page.until(`document.querySelector('.params input.num').value === '1'`, 'the slider to go back');
    expect(await page.evaluate('eng.can_undo()') === false, 'something is left to undo');
  })],
  ['opens the figure of a link and keeps the draft until the figure is changed', (page) => watched(page, async () => {
    const change = {
      point: async () => { await page.drag(await framed(page, -2, -1), await framed(page, -1, 0)); return `list[0]?.kind.data.position.x > -1.5 && list.length === 4`; },
      slider: async () => { await page.click(...await page.evaluate(`(() => { const b = document.querySelector('.params input[type="range"]').getBoundingClientRect(); return [b.x + b.width * .8, b.y + b.height / 2]; })()`)); return `saved.parameters?.[0].value > 3`; },
    };
    const inDraft = (test) => `(() => { const saved = JSON.parse(localStorage.getItem('pnm-autosave')), list = saved.objects; return ${test}; })()`;
    for (const [what, act] of Object.entries(change)) {
      await withDraft(page);
      // Only looked at: read once as it is opened, and once more when the draft would have been written.
      await page.load(link(page, 'triangle.pnm.json', '&grid=0&other=1'));
      await opened(page);
      expect(!await page.evaluate(`!!document.querySelector('.landing')`) && await page.evaluate(`!!document.querySelector('.dock')`), 'the whole app is not there');
      expect(await page.evaluate(`document.querySelector('button[aria-label="Toggle grid"]').ariaPressed`) === 'false', 'the grid is on');
      await page.until('told >= 2', 'the draft to be looked at');
      expect(await draftLeft(page) === LAST, 'looking at a figure changed the draft');
      await page.load(link(page, 'triangle.pnm.json', '&grid=0&other=1'));
      await opened(page);
      const changed = await act();
      await page.until(inDraft(changed), `the draft after the ${what}`);
      await page.until(`location.search === '?other=1'`, 'the link to leave the address');
      await page.send('Page.reload');
      await page.until(`document.readyState === 'complete' && !!document.querySelector('button.origin:not(:disabled)')`, 'the landing page');
      await page.press('button.origin');
      await page.until(`!document.querySelector('.landing')`, 'the canvas');
      expect(await page.evaluate(`(() => { const saved = JSON.parse(eng.to_json()), list = saved.objects; return ${changed}; })()`), `the ${what} is lost after a reload`);
    }
  })],
  ['copies one line of HTML that shows the figure on another page, in any geometry', (page) => watched(page, async () => {
    // How each opens in the app, and the view it is copied in.
    const figures = [
      ['Light at a wormhole', '2D', '2D'], ['The spider and the fly', '2D', '3D'], ['Three heights among 121 points', '2D', '2D'], ['Points and lines change places', '2D', '2D'],
      ['Four corners, all of them right', '3D', '3D'], ['Miura-ori', '3D', '3D'],
    ];
    for (const [title, opens, view] of figures) {
      await example(page, title, opens, title === 'Miura-ori');
      if (view !== opens) await page.press(`button[aria-label="Switch to ${view}"]`);
      if (title === 'Miura-ori') { await page.press('.paper-fold button', 'folded'); await page.until(`document.querySelector('.paper-fold .time-name b').textContent === '1.00'`, 'the paper to fold'); }
      await page.evaluate(`navigator.clipboard.write = async ([item]) => { window.copied = await (await item.getType('text/plain')).text(); }`);
      const was = await page.evaluate('eng.to_json()');
      await page.press('button[aria-label="Menu"]');
      await page.press('[role="menuitem"]', 'Copy embed code');
      await page.until('!!window.copied', `the line for “${title}”`);
      // The page of the slide: it has nothing but that line.
      const src = await page.evaluate(`new DOMParser().parseFromString(window.copied, 'text/html').querySelector('body > iframe:only-child').src`);
      expect(src.startsWith(`${page.origin}/?embed=1&`) && src.length < 4000, `“${title}”: ${src.length} letters, ${src.slice(0, 80)}`);
      await page.load(src.slice(page.origin.length));
      await page.until(`!!window.eng && !document.querySelector('.canvas-overlay') && !!document.querySelector('.zoom-pill')`, `“${title}” in the frame`);
      expect(await page.evaluate('eng.to_json()') === was, `“${title}” is another figure in the frame`);
      expect(await page.evaluate(`!!document.querySelector('.mode-3d')`) === (view === '3D'), `“${title}” is not in ${view}`);
      const fold = await page.evaluate(`document.querySelector('.paper-fold input[type="range"]')?.value`);
      expect(fold === (title === 'Miura-ori' ? '1' : undefined), `the slider Fold of “${title}” is at ${fold}`);
      expect(await page.evaluate(`!!document.querySelector('.bend-panel')`) === src.includes('controls=1'), `“${title}”: the panel of the geometry does not follow the line`);
      expect(await page.evaluate('stored.join()') === '', `“${title}” used localStorage`);
    }
    // The paper of the last one is opened with the slider in its frame.
    await page.evaluate(`(() => { const s = document.querySelector('.paper-fold input'); s.value = 0; s.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await page.until(`document.querySelector('.paper-fold .time-name b').textContent === '0.00'`, 'the paper to open');
    // The panel of the geometry is there if the address asks for it, and for paper unless it says no.
    const folded = await page.evaluate('location.href');
    for (const [figure, more, there] of [['triangle.pnm.json', '', false], ['triangle.pnm.json', '&controls=1', true], ['miura', '', true], ['miura', '&controls=0', false]]) {
      await page.load(figure === 'miura' ? folded.slice(page.origin.length).replace(/&controls=\d/, more) : link(page, figure, `&embed=1${more}`));
      await page.until(`!!window.eng && !document.querySelector('.canvas-overlay') && !!document.querySelector('.zoom-pill')`, `${figure} with “${more}”`);
      expect(await page.evaluate(`!!document.querySelector('.bend-panel')`) === there, `${figure} with “${more}”: the panel of the geometry is ${there ? 'missing' : 'there'}`);
    }
    // A line that has lost its end says so.
    await page.load('/?embed=1#figure=7VZNb9s4EP0rBk8t');
    await page.until(`document.querySelector('.canvas-overlay')?.textContent.includes('is not whole')`, 'a broken line to say so');
  })],
  ['shows the bars of a frame only while the pointer is at its foot, and folds paper there', (page) => watched(page, async () => {
    const paper = await sheet(page);
    await paper.fold(1, () => paper.drag([4, -4], [-4, 4]));
    await paper.fold(1, () => paper.drag([-4, 0], [4, 0]));
    const note = (said) => page.until(`document.querySelector('.fold-note:last-of-type')?.textContent === '${said}'`, `the slider to say “${said}”`);
    const [first] = (await paper.folds()).map(({ id }) => id);
    await page.key('v');
    await page.key('Escape');
    // The first crease is folded a quarter of the way, with its arrow, and copied like that.
    await paper.tap(2, 2);
    await note('The chosen crease');
    const put = (value) => page.evaluate(`(() => { const s = document.querySelector('.paper-fold input'); s.value = ${value}; s.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    const at = (value) => page.until(`document.querySelector('.paper-fold .time-name b')?.textContent === '${value}'`, `the paper at ${value}`);
    await put(.25);
    await at('0.25');
    await page.press('button[aria-label="Arrows"]');
    await page.evaluate(`navigator.clipboard.write = async ([item]) => { window.copied = await (await item.getType('text/plain')).text(); }`);
    await page.press('button[aria-label="Menu"]');
    await page.press('[role="menuitem"]', 'Copy embed code');
    await page.until('!!window.copied', 'the line');
    const src = await page.evaluate(`new DOMParser().parseFromString(window.copied, 'text/html').querySelector('iframe').src`);
    expect(['fold=0.25', `crease=${first}`, 'arrows=1', 'controls=1'].every((part) => src.includes(part)), `the line says ${src.slice(0, src.indexOf('#'))}`);
    await page.load(src.slice(page.origin.length));
    await page.until(`!!window.eng && !document.querySelector('.canvas-overlay') && !!document.querySelector('.paper-fold')`, 'the frame');
    const mouse = (x, y) => page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y }), [wide, high] = await page.evaluate('[innerWidth, innerHeight]');
    const bars = `['.zoom-pill', '.bend-panel'].map((q) => getComputedStyle(document.querySelector(q)))`;
    const hidden = () => page.until(`${bars}.every((s) => s.filter === 'opacity(0)' && s.pointerEvents === 'none')`, 'the bars to go'), shown = () => page.until(`${bars}.every((s) => s.filter === 'none' && s.pointerEvents !== 'none')`, 'the bars to come');
    await mouse(wide / 2, high / 3);
    await hidden();
    // They come little by little, and stay while the mouse is on its way to them and at them.
    await page.evaluate(`(() => { window.seen = new Set(); const look = () => { seen.add(getComputedStyle(document.querySelector('.bend-panel')).filter); requestAnimationFrame(look); }; look(); })()`);
    await mouse(wide / 2, high - 12);
    await shown();
    expect(await page.evaluate('seen.size > 3'), `the panel comes at once: ${await page.evaluate('[...seen].join()')}`);
    await at('0.25');
    await note('The chosen crease');
    const [x, y, w] = await page.evaluate(`(() => { const b = document.querySelector('.paper-fold input').getBoundingClientRect(); return [b.x, b.y + b.height / 2, b.width]; })()`);
    await mouse(x + w / 4, y);
    await shown();
    // Held, the slider goes on wherever the mouse is.
    const hold = (type, u, v) => page.send('Input.dispatchMouseEvent', { type, x: u, y: v, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 });
    await hold('mousePressed', x + w / 4, y);
    for (const part of [.3, .5, .7]) await hold('mouseMoved', x + w * part, y - 200 * part);
    await page.until(`document.querySelector('.paper-fold .time-name b').textContent > .6`, 'the paper to follow the slider');
    await shown();
    await hold('mouseReleased', x + w * .7, y - 140);
    await hidden();
    // The figure goes into space and back, and the arrow on the page is there again after a reset.
    await mouse(wide / 2, high - 12);
    await shown();
    await page.press('.zoom-pill button[aria-label="Switch to 3D"]');
    await page.until(`!!document.querySelector('.mode-3d') && !document.querySelector('.passing')`, 'the sheet in space');
    await mouse(wide / 2, high - 12);
    await shown();
    await page.press('.zoom-pill button[aria-label="Reset"]');
    await page.until(`!document.querySelector('.mode-3d') && !document.querySelector('.passing')`, 'the page');
    await at('0.25');
    // A crease that is tapped is the one the slider folds, once the paper is open.
    await put(0);
    await at('0.00');
    await note('The last crease');
    await mouse(wide / 2, high / 3);
    await hidden();
    // The sheet has room for names above it and for the buttons under it.
    const strip = Math.min(96, high / 8), foot = Math.min(await page.evaluate(`document.querySelector('.zoom-pill').offsetTop - 24`), high - strip), middle = (strip + foot) / 2, unit = (foot - strip) / 8;
    await page.click(wide / 2 + 2 * unit, middle - 2 * unit);
    await note('The chosen crease');
    // A finger at the foot shows them as well, and one elsewhere sends them away.
    const tap = async (u, v) => { await page.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: u, y: v }] }); await page.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); };
    await tap(wide / 2, high - 30);
    await shown();
    await tap(wide / 2, 60);
    await hidden();
    expect(await page.evaluate('stored.join()') === '', 'the frame used localStorage');
  })],
  ['tells on the canvas what is wrong with a link, and keeps the draft', (page) => watched(page, async () => {
    const wrong = [['missing.json', 'error 404'], ['javascript:alert(1)', 'Only https'], ['http://example.com/a.json', 'Only https'], ['broken.json', ''], ['huge.json', 'too large'], ['closed.json', 'CORS']];
    for (const embed of ['&embed=1', '']) for (const [figure, words] of wrong) {
      await withDraft(page);
      await page.load(link(page, figure, embed));
      await page.until(`document.querySelector('.canvas-overlay')?.textContent.includes('This figure could not be opened') && document.querySelector('.canvas-overlay [role="alert"]').textContent.length > 5`, `${figure} to be refused`);
      const told = await page.evaluate(`document.querySelector('.canvas-overlay').textContent`);
      expect(told.includes(words), `${figure}: ${told}`);
      expect(told.includes('Open PnM without it') === !embed, `${figure}: ${told}`);
      if (!embed) await page.until('told >= 2', 'the draft to be looked at');
      expect(await draftLeft(page) === LAST, `${figure} changed the draft`);
    }
    await page.load('/?embed=1');
    await page.until(`document.querySelector('.canvas-overlay')?.textContent.includes('names no figure')`, 'an embed without a figure to say so');
  })],
  ['shows a link as it asks: in 3D, with or without grid and axes, in either theme', (page) => watched(page, async () => {
    await withDraft(page);
    await page.evaluate(`localStorage.setItem('pnm-theme', 'manim'); localStorage.setItem('pnm-show-grid', 'false')`);
    const in3d = `!!document.querySelector('.app-shell.mode-3d')`;
    for (const embed of ['&embed=1', '']) {
      await page.load(link(page, 'mixed.json', embed));
      await opened(page);
      expect(!await page.evaluate(in3d), 'a figure with a plane part opened in 3D');
      await page.load(link(page, 'mixed.json', `&view=3d${embed}`));
      await page.until(`!!window.eng && ${in3d}`, 'the 3D view');
      await page.until(`!document.querySelector('.canvas-overlay')`, 'the figure');
      expect(!embed || !await page.evaluate(`!!document.querySelector('.hint3d')`), 'the 3D view speaks of tools that are not there');
    }
    // A GeoGebra file is one by its name; what became of it is told in the whole app only.
    for (const embed of ['', '&embed=1']) {
      await page.load(link(page, 'hai điểm.ggb', embed));
      await opened(page);
      expect(await page.evaluate(`eng.snapshot().objects.map((o) => o.kind.type).join()`) === 'point,point,segment', 'the GeoGebra file is not all there');
      expect(await page.evaluate(`!!document.querySelector('.report')`) === !embed, `the import report${embed}`);
    }
    // What is drawn beside the triangle is the grid and the axes.
    const beside = async (more) => {
      await page.load(link(page, 'triangle.pnm.json', `&embed=1${more}`));
      await opened(page);
      const theme = await page.evaluate(`document.documentElement.dataset.theme ?? 'space'`);
      const lit = await page.evaluate(`(() => {
        const from = ${drawn()}, copy = document.createElement('canvas');
        copy.width = from.width; copy.height = from.height;
        const c = copy.getContext('2d');
        c.fillStyle = '#000'; c.fillRect(0, 0, copy.width, copy.height); c.drawImage(from, 0, 0);
        const seen = c.getImageData(copy.width * .3, copy.height * .3, copy.width * .1, copy.height * .15).data;
        let lit = 0; for (let i = 0; i < seen.length; i += 4) if (seen[i] + seen[i + 1] + seen[i + 2] > 12) lit++;
        return lit;
      })()`);
      return { theme, lit };
    };
    const plain = await beside(''), on = await beside('&theme=manim&grid=1&axes=1'), off = await beside('&grid=0&axes=0'), manim = await beside('&theme=manim');
    expect(plain.theme === 'space' && plain.lit > 0, `left alone, an embed is not in the Space theme with its grid: ${JSON.stringify(plain)}`);
    expect(on.theme === 'manim' && on.lit > 0, `theme=manim with a grid: ${JSON.stringify(on)}`);
    expect(off.theme === 'space' && off.lit === 0, `grid=0 and axes=0: ${JSON.stringify(off)}`);
    expect(manim.lit === 0, `theme=manim alone: ${JSON.stringify(manim)}`);
    // Without a figure they mean nothing, and what is kept on the device is as it was.
    await page.load('/?skip&view=3d&grid=1&axes=0&theme=space');
    await page.until(`!!document.querySelector('button.origin:not(:disabled)')`, 'the landing page');
    expect(await page.evaluate(`document.documentElement.dataset.theme === 'manim' && localStorage.getItem('pnm-theme') === 'manim' && localStorage.getItem('pnm-show-grid') === 'false'`), 'a link changed what is kept');
    await page.evaluate('localStorage.clear()');
  })],
  ['lets the page around an embedded figure scroll, by wheel and by finger', (page) => watched(page, async () => {
    const wheel = (x, y, held) => page.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY: 240, modifiers: held ? 2 : 0 });
    const top = () => page.evaluate('Math.round(scrollY)');
    const back = async () => { await page.evaluate('scrollTo(0, 0)'); await page.until('scrollY === 0', 'the page to go back'); };
    // A frame of another site, as it will be, and one of this site, which can be looked into.
    for (const view of ['', '&view=3d']) {
      const app = link(page, 'mixed.json', `&embed=1${view}`), canvas = drawn(view ? '.space3d' : '.geometry-canvas', 'frames[0]');
      await page.load(`/around?frame=${encodeURIComponent(page.origin.replace('127.0.0.1', 'localhost') + app)}`);
      // A turn of the wheel is lost while that frame is still starting, and it cannot be asked whether it is.
      for (let i = 0; i < 40 && !(await top()); i++) { await wheel(400, 100); await sleep(250); }
      expect(await top() > 0, `the page did not scroll over the frame of another site${view}`);
      await page.load(`/around?frame=${encodeURIComponent(app)}`);
      await opened(page, 'frames[0]');
      if (view) await page.until(`!!frames[0].document.querySelector('.app-shell.mode-3d')`, 'the 3D view');
      // A click stops the slow turn of a new 3D view.
      await page.click(700, 80);
      // On a slow machine the glows go while things move and come back within 1.4 s of the last motion.
      const picture = `(async () => { for (let was = ''; ; ) { const now = ${canvas}.toDataURL(); if (now === was) return now; was = now; await new Promise((done) => setTimeout(() => frames[0].requestAnimationFrame(done), 1600)); } })()`;
      await page.evaluate(`${picture}.then((p) => { window.was = p; })`);
      await wheel(400, 100);
      await page.until('scrollY > 0', `the page to scroll${view}`);
      await back();
      expect(await page.evaluate(`${picture}.then((p) => p === window.was)`), `the wheel alone changed the figure${view}`);
      await wheel(400, 100, true);
      await page.until(`${canvas}.toDataURL() !== window.was`, `Ctrl and the wheel to zoom${view}`);
      expect(await top() === 0, `Ctrl and the wheel scrolled the page${view}`);
    }
    await page.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    try {
      const swipe = async ([x, y], by) => {
        await page.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
        for (let i = 1; i <= 12; i++) { await page.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: y + (by * i) / 12 }] }); await sleep(16); }
        await page.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      };
      await page.load(`/around?frame=${encodeURIComponent(link(page, 'triangle.pnm.json', '&embed=1'))}`);
      await opened(page, 'frames[0]');
      const from = await framed(page, 0, 1, 'frames[0]');
      await swipe(from, 130);
      await page.until(`frames[0].eng.snapshot().objects[2].kind.data.position.y < .5`, 'the point to follow the finger');
      expect(await top() === 0, 'the page scrolled while a point was dragged');
      const at = await place(page, 3, 'frames[0]');
      await swipe([90, 400], -200);
      await page.until('scrollY > 50', 'the page to follow the finger');
      expect(await place(page, 3, 'frames[0]') === at, 'the figure changed as the page scrolled');
      // Two fingers are for the figure. The page may still glide on from the swipe, so it is opened anew.
      const picture = `${drawn('.geometry-canvas', 'frames[0]')}.toDataURL()`;
      await page.load(`/around?frame=${encodeURIComponent(link(page, 'triangle.pnm.json', '&embed=1'))}`);
      await opened(page, 'frames[0]');
      await page.evaluate(`{ window.was = ${picture}; }`);
      const pair = (y) => [{ x: 90, y: 300 - y, id: 1 }, { x: 90, y: 300 + y, id: 2 }];
      await page.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: pair(40).slice(0, 1) });
      await page.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: pair(40) });
      for (let i = 1; i <= 10; i++) { await page.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: pair(40 + i * 12) }); await sleep(16); }
      await page.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await page.until(`${picture} !== window.was`, 'two fingers to zoom');
      expect(await top() === 0, 'the page scrolled under two fingers');
      await page.load(`/around?frame=${encodeURIComponent(link(page, 'mixed.json', '&embed=1&view=3d'))}`);
      await opened(page, 'frames[0]');
      await swipe([90, 400], -200);
      await page.until('scrollY > 50', 'the page to follow the finger over the 3D view');
    } finally {
      await page.send('Emulation.setTouchEmulationEnabled', { enabled: false });
    }
  })],
  ['fits an embedded figure in a small frame, clear of the sliders, and one that was hidden as it opened', (page) => watched(page, async () => {
    for (const size of ['320x240', '360x420', '800x400', '1100x620']) {
      await page.load(`/around?size=${size}&frame=${encodeURIComponent(link(page, 'triangle.pnm.json', '&embed=1'))}`);
      await opened(page, 'frames[0]');
      await page.until(`frames[0].document.getAnimations().every((a) => a.playState !== 'running')`, 'the buttons to stand still');
      const wrong = await page.evaluate(`(() => {
        const box = (s) => frames[0].document.querySelector(s).getBoundingClientRect(), pill = box('.zoom-pill'), sliders = box('.params'), canvas = box('.geometry-canvas');
        const [width, height] = [frames[0].innerWidth, frames[0].innerHeight], said = [];
        for (const [name, b] of Object.entries({ pill, sliders })) if (b.left < 0 || b.top < 0 || b.right > width || b.bottom > height) said.push(name + ' reaches out of the frame');
        if (pill.left < sliders.right && sliders.left < pill.right && pill.top < sliders.bottom && sliders.top < pill.bottom) said.push('the sliders lie on the buttons');
        if (canvas.width !== width || canvas.height !== height) said.push('the canvas is ' + canvas.width + 'x' + canvas.height);
        return said.join(', ');
      })()`);
      expect(wrong === '', `${size}: ${wrong}`);
      // No point is under the sliders.
      await page.drag(await framed(page, -2, -1, 'frames[0]'), await framed(page, -1, 0, 'frames[0]'));
      await page.until(`frames[0].eng.snapshot().objects[0].kind.data.position.x > -1.5`, `the point on the left to be dragged in ${size}`);
      await page.drag(await framed(page, 2, -1, 'frames[0]'), await framed(page, 1, 0, 'frames[0]'));
      await page.until(`frames[0].eng.snapshot().objects[1].kind.data.position.x < 1.5`, `the point on the right to be dragged in ${size}`);
    }
    // Behind a tab or a fold of its page the frame has no size until it is shown.
    await page.load(`/around?frame=${encodeURIComponent(link(page, 'triangle.pnm.json', '&embed=1'))}&hidden=1`);
    await page.until(`!!frames[0].eng && !frames[0].document.querySelector('.canvas-overlay strong') && frames[0].eng.snapshot().objects.length > 0`, 'the hidden figure');
    await page.evaluate(`document.querySelector('iframe').style.display = 'block'`);
    await opened(page, 'frames[0]');
    await page.drag(await framed(page, -2, -1, 'frames[0]'), await framed(page, -1, 0, 'frames[0]'));
    await page.until(`frames[0].eng.snapshot().objects[0].kind.data.position.x > -1.5`, 'the figure to be framed as it is shown');
  })],
  ['puts an embedded figure on the colour of its page, where all of it can be read', (page) => inked(page, async () => {
    const ground = () => page.evaluate(`[getComputedStyle(document.querySelector('.app-shell')).backgroundColor, document.documentElement.dataset.ground ?? ''].join(' ')`);
    // What is no colour is passed over, and so is one for the whole app.
    for (const more of ['&embed=1', '&embed=1&bg=fff', '&embed=1&bg=xyzxyz', '&embed=1&bg=%23fcfdff', '&embed=1&bg=fcfdff00', '&bg=fcfdff']) {
      await page.load(link(page, 'closed.json', more));
      await page.until(`!!document.querySelector('.canvas-overlay strong')`, 'the refusal');
      expect(await ground() === 'rgb(0, 0, 0) ', `${more}: ${await ground()}`);
    }
    for (const theme of ['', '&theme=manim']) for (const [bg, rgb, kind] of [['FCFDFF', [252, 253, 255], 'light'], ['0e2723', [14, 39, 35], 'dark']]) {
      const where = `${bg}${theme}`;
      await page.load(link(page, 'ground.json', `&embed=1&grid=1&axes=1&bg=${bg}${theme}`));
      await opened(page);
      expect(await ground() === `rgb(${rgb.join(', ')}) ${kind}`, `${where}: the ground is ${await ground()}`);
      // Names, the size of the angle and the length, and a text in a pale yellow of its own.
      const words = await page.evaluate('words'), manim = theme !== '';
      for (const word of ['pale', '4', ...(manim ? [] : ['A', 'B', 'C', '45.0°'])]) expect(words[word] && contrast(words[word].ink, rgb) >= 4.5, `${where}: “${word}” is written in ${words[word]?.ink}`);
      const [letters, glass, field] = await page.evaluate(`[getComputedStyle(document.querySelector('.params b')).color, getComputedStyle(document.querySelector('.params')).backgroundColor, getComputedStyle(document.querySelector('.params .num')).color]`);
      const panel = glass.match(/[\d.]+/g).map(Number), behind = rgb.map((v, i) => panel[i] * panel[3] + v * (1 - panel[3]));
      for (const ink of [letters, field]) expect(contrast(ink, behind) >= 4.5, `${where}: the slider is written in ${ink} on ${behind}`);
      // The corners of the frame are the colour itself; the grid and an axis stand out from it, on the side that can be seen.
      const { data } = await page.send('Page.captureScreenshot', { format: 'png' });
      const [corners, beside] = await page.evaluate(`(async () => {
        const image = await createImageBitmap(await (await fetch('data:image/png;base64,${data}')).blob()), canvas = new OffscreenCanvas(image.width, image.height), context = canvas.getContext('2d');
        context.drawImage(image, 0, 0);
        const at = (x, y, w, h) => [...context.getImageData(x, y, w, h).data], [w, h] = [image.width, image.height], strip = at(Math.round(w * .3), Math.round(h * .2), Math.round(w * .4), 1);
        const greens = strip.filter((_, i) => i % 4 === 1);
        return [[[1, 1], [w - 2, 1], [1, h - 2], [w - 2, h - 2]].map(([x, y]) => at(x, y, 1, 1).slice(0, 3).join()), [Math.min(...greens), Math.max(...greens)]];
      })()`);
      expect(corners.every((c) => c === rgb.join()), `${where}: the corners are ${corners}`);
      expect(kind === 'light' ? beside[1] === rgb[1] && beside[0] < rgb[1] - 40 : beside[0] === rgb[1] && beside[1] > rgb[1] + 40, `${where}: beside the figure the green goes from ${beside}`);
    }
  })],
  ['shows the angles and the texts of a spherical triangle in the 3D view', (page) => inked(page, async () => {
    for (const embed of ['&embed=1', '']) {
      await page.load(link(page, 'octant.json', `&view=3d${embed}`));
      await page.until(`!!window.eng && document.querySelector('.globe-words')?.textContent.trim() === 'A + B + C = 270°' && !!words['90.0°'] && !!words.A`, 'three right angles and their sum');
      // Dragging a corner changes both.
      await page.until(`(async () => { const before = JSON.stringify(words); await new Promise((done) => setTimeout(done, 300)); return JSON.stringify(words) === before && document.getAnimations().every((a) => a.playState !== 'running'); })()`, 'the globe to come to rest');
      const { x, y } = await page.evaluate(`({ x: words.A.x - 9, y: words.A.y + 9 })`);
      await page.evaluate('words = {}');
      await page.drag([x, y], [x + 20, y + 40]);
      await page.until(`document.querySelector('.globe-words').textContent.trim() !== 'A + B + C = 270°' && Object.keys(words).filter((w) => /^\\d+\\.\\d°$/.test(w)).length >= 3`, 'the angles and the text to follow');
      const [text, sizes] = await page.evaluate(`(() => { const list = eng.snapshot().objects; return [document.querySelector('.globe-words').textContent, JSON.parse(eng.space_json()).items.filter((i) => i.label?.endsWith('°')).map((i) => Number.parseFloat(i.label))]; })()`);
      expect(sizes.length === 3 && Math.abs(sizes.reduce((a, b) => a + b) - Number(text.match(/= ([\d.]+)/)[1])) < .16, `“${text}” for ${sizes}`);
    }
    // The picture that is saved has them too.
    await page.evaluate(`window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { blob.text().then((text) => window.saved.push(text)); return make(blob); }`);
    await pick(page, 'Export SVG');
    await page.until(`saved.some((text) => text.includes('A + B + C = ') && text.split('°</text>').length === 5)`, 'the SVG with the text and three angles');
  })],
  ['builds a cone, a tilted plane, their section and the spheres that touch both', (page) => inked(page, async () => {
    // The apex, a point on the axis, a point of the plane and one that keeps the view as large as it is; then a place on the section, one of
    // the plane beside the cone and one of the cone alone.
    const places = [[0, 0, 0, 'S'], [0, 0, 2.4, 'O'], [0, 0, 1.2, 'I'], [3, 3, 0, 'E'], [1.2 * Math.tan(Math.PI / 6), 0, 1.2, 'R'], [1.5, 0, 1.2, 'P'], [0, -.8, -1.8, 'C']];
    const open = async (count) => {
      const solids = places.slice(0, count).map(([x, y, z, label], i) => ({ id: i + 1, label, kind: { type: 'point', data: { position: { x, y, z } } } }));
      await page.load('/empty');
      await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file([], { solids, next_solid_id: count + 1, parameters: [{ name: 't', value: 40, min: 0, max: 80 }] }))})`);
      await page.load('/');
      await page.press('button.origin');
      await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
      if (!await page.evaluate(`!!document.querySelector('.app-shell.mode-3d')`)) await page.press('button[aria-label="Switch to 3D"]');
      await page.until(`${JSON.stringify(places.slice(0, count).map((p) => p[3]))}.every((name) => words[name])`, 'the points in space');
      await still3d(page);
      return page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(); return Object.fromEntries(Object.entries(words).map(([name, { x, y }]) => [name, [b.x + x - 9, b.y + y + 9]])); })()`);
    };
    const spots = await open(7), { O } = await open(4);
    expect(Math.hypot(O[0] - spots.O[0], O[1] - spots.O[1]) < 1, `the view is another one without the marks: ${O} and ${spots.O}`);
    const solids = () => page.evaluate('JSON.parse(eng.solids_json())');
    const built = async (count, what) => { await page.until(`JSON.parse(eng.solids_json()).length === ${count}`, what); await still3d(page); return (await solids()).at(-1); };
    const formula = (label, text) => page.evaluate(`(() => { const input = document.querySelector('input[aria-label^="${label}"]'); input.value = '${text}'; input.dispatchEvent(new Event('input', { bubbles: true })); input.blur(); })()`);
    await pick(page, 'Cone of two nappes');
    await page.until(`!!document.querySelector('input[aria-label^="Half-angle"]')`, 'the box for the angle');
    await page.click(...spots.S);
    await page.click(...spots.O);
    const cone = await built(5, 'the cone');
    expect(cone.kind.type === 'cone' && cone.kind.data.degrees === 30 && !cone.kind.data.by, JSON.stringify(cone));
    await pick(page, 'Plane tilted on a cone');
    await page.until(`!!document.querySelector('input[aria-label^="Tilt"]')`, 'the box for the tilt');
    await formula('Tilt', 't');
    await page.click(...spots.C);
    await page.click(...spots.I);
    const plane = await built(6, 'the tilted plane');
    expect(plane.kind.type === 'tilted_plane' && plane.kind.data.by === 't' && plane.kind.data.cone === cone.id, JSON.stringify(plane));
    await pick(page, 'Intersect (line, plane, sphere, cone)');
    await page.click(...spots.C);
    await page.click(...spots.P);
    const section = await built(7, 'the section');
    expect(section.kind.type === 'plane_cone', JSON.stringify(section));
    // A point put on the section runs on it.
    await page.key('Escape');
    await page.key('p');
    await page.click(...spots.R);
    const point = await built(8, 'the point on the section');
    expect(point.kind.type === 'point_on' && point.kind.data.object === section.id, JSON.stringify(point));
    // Both spheres come together, each with its circle and its focus, and go with one undo.
    await pick(page, 'Dandelin spheres (cone, plane)');
    await page.click(...spots.C);
    await page.click(...spots.P);
    await built(14, 'the two spheres');
    const parts = (await solids()).slice(8).map((s) => s.kind.type).sort().join();
    expect(parts === 'cone_touch,cone_touch,dandelin,dandelin,plane_touch,plane_touch', parts);
    await page.key('z', 'ctrl');
    await built(8, 'the spheres to be undone');
    // The angle of the plane is a slider now.
    const tilt = `JSON.parse(eng.solids_json()).find((s) => s.id === ${plane.id}).kind.data`;
    await slide(page, 't', .75);
    await page.until(`eng.snapshot().parameters.find((p) => p.name === 't').value === 60`, 'the slider at 60');
    expect((await page.evaluate(tilt)).by === 't', 'the plane does not follow the slider any more');
  })],
  ['turns the plane of an embedded cone with a slider, and runs a point on the section', (page) => inked(page, async () => {
    await page.load(link(page, 'dandelin.json', '&embed=1&view=3d'));
    const says = (e) => `document.querySelector('.globe-words')?.textContent.includes('= ${e}')`;
    const names = (...list) => list.map((name) => `!!words['${name}']`).join(' && ');
    // The two distances of M are one number, written twice.
    const lengths = `[...new Set(Object.keys(words).filter((w) => /^\\d+(\\.\\d+)?$/.test(w)))].length === 1`;
    await page.until(`!!window.eng && ${says('0.74')} && ${names('S', 'M', 'F₁', 'F₂', 'Q₁', 'Q₂')} && ${lengths}`, 'the cone with both spheres');
    await still3d(page);
    const M = await page.evaluate('words.M');
    // The mouse over a point has the view drawn once more.
    const over = (x, y) => page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    // At the angle of a generator the section is a parabola with one sphere. M is as high as before, so it shows whether the view stands still.
    for (const [part, e, there, gone] of [[.75, '1.00', ['F₁', 'Q₁'], ['F₂', 'Q₂']], [.9375, '1.12', ['F₁', 'F₂', 'Q₁', 'Q₂'], []], [0, '0.00', ['F₁', 'F₂', 'Q₁', 'Q₂'], []]]) {
      await slide(page, 'θ', part);
      await page.until(says(e), `the text with e = ${e}`);
      await still3d(page);
      await page.evaluate('words = {}');
      await over(M.x - 9, M.y + 9);
      await page.until(`${names('S', 'M', ...there)} && ${lengths}`, `the figure with e = ${e}`);
      const now = await page.evaluate('words');
      expect(gone.every((name) => !now[name]), `e = ${e}: ${gone} are still there`);
      expect(Math.hypot(now.M.x - M.x, now.M.y - M.y) < 1, `e = ${e}: M went from ${M.x}, ${M.y} to ${now.M.x}, ${now.M.y}`);
      await over(40, 300);
    }
    // On the circle M runs round, and both distances stay equal.
    const held = `JSON.stringify(JSON.parse(eng.solids_json()).find((s) => s.label === 'M').kind.data.at)`;
    const before = await page.evaluate(held);
    await page.evaluate('words = {}');
    await page.drag([M.x - 9, M.y + 9], [M.x - 60, M.y + 25]);
    await page.until(`${held} !== ${JSON.stringify(before)} && words.M?.x < ${M.x - 20} && ${names('F₁', 'Q₁')}`, 'M to run on the section');
  })],
  ['shows an embedded flat sphere as large as there is room, with all its points and texts', (page) => inked(page, async () => {
    try {
      for (const [figure, width, height, least] of [['octant.json', 760, 420, .7], ['slid.json', 760, 420, .5], ['slid.json', 1000, 600, .7], ['octant.json', 375, 300, .4], ['south.json', 760, 420, .4]]) {
        const where = `${figure} in ${width}x${height}`;
        await page.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
        await page.load(link(page, figure, '&embed=1'));
        await opened(page);
        const look = `(() => { const p = eng.point_positions(), { x, y, r } = equator, at = []; for (let i = 0; i < p.length; i += 3) at.push([x + p[i + 1] * r / eng.curvature_rim(), y - p[i + 2] * r / eng.curvature_rim()]);
          const [name, text] = Object.entries(words).find(([word]) => word.startsWith('A + B')); return { at, text, r, bottom: Math.min(...[...document.querySelectorAll('.params, .zoom-pill')].map((e) => e.offsetTop)) }; })()`;
        const { at, text, r, bottom } = await page.evaluate(look);
        expect(2 * r / height >= least, `${where}: the equator takes ${(200 * r / height).toFixed(0)}% of the height`);
        for (const [x, y] of [...at, [text.x, text.y], [text.x + text.width, text.y]]) expect(x > 20 && y > 20 && x < width - 20 && y < bottom - 20, `${where}: something is at ${x}, ${y} above ${bottom}`);
        await page.press('.zoom-pill button[aria-label="Zoom in"]');
        await page.until(`equator.r > ${r * 1.1}`, 'the sphere to grow');
        await page.press('.zoom-pill button[aria-label="Reset"]');
        await page.until(`Math.abs(equator.r - ${r}) < .5`, 'the sphere to be framed again');
      }
      // A point next to the south pole is out of reach: the sphere stands in the middle, as large as in the app.
      await page.load(link(page, 'pole.json', '&embed=1'));
      await opened(page);
      const { x, y, r } = await page.evaluate('equator');
      expect(Math.abs(x - 380) < 1 && Math.abs(y - 210) < 1 && Math.abs(r - 84) < 1, `the equator is at ${x}, ${y} with radius ${r}`);
    } finally { await page.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false }); } // as all the tests have it
  })],
  ['runs a point along a graph with its tangent, and turns a secant into the tangent', (page) => watched(page, async () => {
    await lesson(page, [{ id: 1, kind: { type: 'function', data: { expression: 'a*x^2/2' } } }], [{ name: 'a', value: 1, min: -1, max: 3 }]);
    await page.key('p');
    await page.click(...await onScreen(page, 2, 2));
    await page.until(`eng.snapshot().objects.at(-1).kind.type === 'point_on'`, 'the point on the graph');
    const near = ([x, y], [u, v]) => Math.hypot(x - u, y - v) < .06;
    expect(near(await at(page, 2), [2, 2]), `the point is at ${await at(page, 2)}`);
    await page.key('z');
    await page.click(...await onScreen(page, 2, 2));
    await page.until(`eng.snapshot().objects.at(-1).kind.type === 'tangent_at'`, 'the tangent');
    expect(Math.abs(await page.evaluate(SLOPE(3)) - 2) < .06, `the tangent has the slope ${await page.evaluate(SLOPE(3))}`);
    await page.key('p');
    await page.click(...await onScreen(page, -1, .5));
    await page.key('l');
    await page.click(...await onScreen(page, 2, 2));
    await page.click(...await onScreen(page, -1, .5));
    await page.until(`eng.snapshot().objects.at(-1).kind.type === 'line'`, 'the secant');
    await page.key('v');
    // The pointer strays from the graph; the point does not.
    await page.drag(await onScreen(page, -1, .5), await onScreen(page, 1.7, 1.3));
    const second = await at(page, 4);
    expect(second[0] > 1.2 && second[0] < 2 && Math.abs(second[1] - second[0] ** 2 / 2) < 1e-9, `the second point is at ${second}`);
    const slopes = [await page.evaluate(SLOPE(5)), await page.evaluate(SLOPE(3))];
    expect(Math.abs(slopes[0] - slopes[1]) < .45, `the secant does not come near the tangent: ${slopes}`);
    await slide(page, 'a', .75);
    await page.until(`Math.abs(JSON.parse(eng.parameters_json())[0].value - 2) < .1`, 'the slider');
    const a = await page.evaluate(`JSON.parse(eng.parameters_json())[0].value`), first = await at(page, 2);
    expect(Math.abs(first[1] - a * first[0] ** 2 / 2) < 1e-9 && Math.abs(await page.evaluate(SLOPE(3)) - a * first[0]) < 1e-9, `with a = ${a} the point is at ${first}`);
  })],
  ['adds, scales, projects and multiplies vectors, which follow what they were made from', (page) => watched(page, async () => {
    await lesson(page, [spot(1, -3, 0), spot(2, -1, 1), arrow(3, 1, 2), spot(4, 1, -1), spot(5, 3, -1), arrow(6, 4, 5)], [{ name: 'k', value: 2, min: -2, max: 2 }]);
    const u = [-2, .5], v = [2, -1];
    const make = async (tool, first, second) => {
      const before = await page.evaluate('eng.snapshot().objects.length');
      await pick(page, tool);
      await page.click(...await onScreen(page, ...first));
      await page.click(...await onScreen(page, ...second));
      await page.until(`eng.snapshot().objects.length > ${before}`, tool);
      await page.key('Escape');
      return before;
    };
    /** The vector drawn last, from its tail to its tip. */
    const last = async () => {
      const { start, end } = await page.evaluate(`eng.snapshot().objects.filter((o) => o.kind.type === 'segment' && o.style?.arrow).at(-1).kind.data`);
      return [await at(page, start), await at(page, end)].map((p) => p.map((c) => +c.toFixed(3) + 0)).join(' ');
    };
    const undo = async (count) => { await page.key('z', 'ctrl'); await page.until(`eng.snapshot().objects.length === ${count}`, 'one step back to take all of it'); };
    let count = await make('parallelogram', u, v);
    expect(await last() === '-3,0 1,1', `the sum is ${await last()}`);
    await page.key('v');
    await page.drag(await onScreen(page, 3, -1), await onScreen(page, 3, 0));
    expect(await last() === '-3,0 1,2', `after a drag the sum is ${await last()}`);
    await page.key('z', 'ctrl');
    await undo(count);
    count = await make('tip to tail', u, v);
    expect(await last() === '-3,0 1,1', `tip to tail the sum is ${await last()}`);
    await undo(count);
    count = await make('Projection of a vector', u, v);
    expect(await last() === '-3,-1 -1,-1', `the projection is ${await last()}`);
    await undo(count);
    await pick(page, 'Vector times');
    await page.until(`!!document.querySelector('input.formula')`, 'the factor');
    await page.evaluate(`(() => { const box = document.querySelector('input.formula'); box.value = 'k/2'; box.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    count = await page.evaluate('eng.snapshot().objects.length');
    await page.click(...await onScreen(page, ...u));
    await page.click(...await onScreen(page, 0, 1));
    await page.until(`eng.snapshot().objects.length > ${count}`, 'the multiple');
    await page.key('Escape');
    expect(await last() === '0,1 2,2', `once the vector is ${await last()}`);
    await slide(page, 'k', 0);
    await page.until(`JSON.parse(eng.parameters_json())[0].value === -2`, 'the slider');
    expect(await last() === '0,1 -2,0', `turned round it is ${await last()}`);
    // Nothing is left of it at zero but a point, which is what the zero vector is.
    await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Value of k"]'); box.value = '0'; box.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    expect(await last() === '0,1 0,1', `at zero it is ${await last()}`);
    await page.evaluate(WRITTEN);
    await make('Dot product', u, v);
    await page.until(`[...written].some((t) => t.endsWith('= 4'))`, 'the dot product');
  })],
  ['puts points where graphs meet lines and each other', (page) => watched(page, async () => {
    await lesson(page, [{ id: 1, kind: { type: 'function', data: { expression: 'x^2/2 - k' } } }, spot(2, -3, 0), spot(3, 3, 0), { id: 4, kind: { type: 'line', data: { start: 2, end: 3 } } }, { id: 5, kind: { type: 'function', data: { expression: 'sin(2*x)' } } }], [{ name: 'k', value: 2, min: -3, max: 3 }]);
    const near = (p, x, y) => !!p && Math.hypot(p[0] - x, p[1] - y) < 1e-9, says = (text) => page.until(`document.body.innerText.includes(${JSON.stringify(text)})`, text);
    // A parabola and a line: both points at once, the left one first, in one step to undo.
    await page.key('x');
    await page.click(...await onScreen(page, 1, -1.5));
    await page.click(...await onScreen(page, 2.6, 0));
    await says('Created 2 intersections');
    expect(near(await at(page, 6), -2, 0) && near(await at(page, 7), 2, 0), `the points are at ${await at(page, 6)} and ${await at(page, 7)}`);
    await page.key('z', 'ctrl');
    await page.until('eng.snapshot().objects.length === 5', 'both points to go');
    await page.key('y', 'ctrl');
    await page.until('eng.snapshot().objects.length === 7', 'both points to come back');
    // A wave meets it again and again: the one by the click is made.
    await page.key('x');
    await page.click(...await onScreen(page, Math.PI / 4, 1));
    await page.click(...await onScreen(page, 1.35, 0));
    await says('where they meet again, click near it');
    expect(near(await at(page, 8), Math.PI / 2, 0), `the point is at ${await at(page, 8)}`);
    await still(page);
    // The parabola leaves the line: its points fade out, and are back where it returns.
    const fades = `(() => { window.fading = new Set(); let left = 60; const see = () => { if (!eng.point_positions().some((v, i) => i % 3 === 0 && v === 6)) { fading.add(${drawn()}.toDataURL().length); left--; } if (left) requestAnimationFrame(see); else window.faded = true; }; see(); })()`;
    await page.evaluate(fades);
    await slide(page, 'k', 0);
    await page.until('window.faded', 'the points to go');
    expect(await page.evaluate('fading.size') > 4, 'the points went at once');
    expect(await at(page, 7) === null && near(await at(page, 8), Math.PI / 2, 0), 'the wrong points went');
    await slide(page, 'k', .9);
    await page.until(`eng.point_positions().some((v, i) => i % 3 === 0 && v === 6)`, 'the points to come back');
    const k = await page.evaluate(`JSON.parse(eng.parameters_json())[0].value`);
    expect(k > 1 && near(await at(page, 6), -Math.sqrt(2 * k), 0) && near(await at(page, 7), Math.sqrt(2 * k), 0), `the points are at ${await at(page, 6)} and ${await at(page, 7)} for k = ${k}`);
  })],
  ['writes an equation with the points of the figure, whose curve and point follow them', (page) => watched(page, async () => {
    await lesson(page, FOCUS);
    await pick(page, 'Function graph');
    await page.until(`!!document.querySelector('input[aria-label="Function formula"]')`, 'the formula bar');
    const write = async (text) => {
      await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Function formula"]'); box.focus(); box.select(); })()`);
      await page.type(text);
    };
    await write('x^2 + y^2 = MQ^2');
    await page.until(`document.querySelector('.formula-error')?.textContent.includes('MQ')`, 'the word that means nothing');
    // The last word is a value of the figure, so Enter plots it and completes nothing.
    await write('x = MF');
    await page.until(`document.querySelector('.suggest')?.textContent.includes('its value in the figure') && !document.querySelector('.formula-error')`, 'the distance among the suggestions');
    await page.key('Enter');
    await page.until(`eng.snapshot().objects.length === 9`, 'the line x = MF');
    await page.key('Escape');
    await page.evaluate('document.activeElement?.blur()');
    await page.key('z', 'ctrl');
    await page.until(`eng.snapshot().objects.length === 8`, 'the line to go');
    await pick(page, 'Function graph');
    await page.until(`!!document.querySelector('input[aria-label="Function formula"]')`, 'the formula bar');
    await write(CONIC);
    await page.until(`!document.querySelector('.formula-error')`, 'the equation to be understood');
    await page.key('Enter');
    await page.until(`eng.snapshot().objects.at(-1).kind.type === 'implicit'`, 'the curve');
    await page.key('Escape');
    await page.evaluate('document.activeElement?.blur()');
    await still(page);
    const strokes = async (x, y) => (await textured(page, [await onScreen(page, x, y)]))[0].strokes;
    expect(await strokes(1, -1.5) > 20, 'the curve does not pass below M');
    await page.key('p');
    await page.click(...await onScreen(page, 1, -1.5));
    await page.until(`eng.snapshot().objects.at(-1).kind.type === 'point_on'`, 'the point on the curve');
    expect(await follows(page, 10), 'the point is not on the curve');
    await page.key('v');
    await page.drag(await onScreen(page, 1, 1.5), await onScreen(page, -1, 1));
    await page.until(`eng.snapshot().objects[4].kind.data.position.x < 0`, 'M to move');
    expect(await follows(page, 10), 'the point left the curve');
    await still(page);
    expect(await strokes(-1, -1) > 20 && await strokes(1, -1.5) < 5, 'the curve did not follow M');
    // On the directrix MH is 0. The curve and its point fade out over some frames, and both come back where they were.
    const kept = await at(page, 10);
    await page.evaluate(`(() => { window.fading = []; const seen = () => { if (eng.undefined_equations().length) fading.push(${drawn()}.toDataURL().length); if (fading.length < 40) requestAnimationFrame(seen); }; seen(); })()`);
    await page.drag(await onScreen(page, -1, 1), await onScreen(page, -2, 1));
    await page.until(`eng.undefined_equations().length === 1`, 'MH to be 0');
    expect(await at(page, 10) === null, 'the point is still there');
    await page.until(`fading.length === 40`, 'the fade');
    expect(await page.evaluate(`new Set(fading).size`) > 4, 'the curve went at once');
    await still(page);
    expect(await strokes(-1, -1) < 5, 'the curve is still there');
    await page.key('z', 'ctrl');
    await page.until(`eng.undefined_equations().length === 0`, 'the curve to come back');
    expect((await at(page, 10)).join() === kept.join(), `the point came back at ${await at(page, 10)}`);
    // Without M there is no such equation.
    await page.click(...await onScreen(page, -1, 1));
    await page.key('Delete');
    await page.until(`eng.snapshot().objects.every((o) => !['implicit', 'point_on'].includes(o.kind.type))`, 'the equation to go with M');
    await page.key('z', 'ctrl');
    await page.until(`eng.snapshot().objects.length === 10`, 'the figure to come back');
  })],
  ['shades what inequalities have in common, and puts points on its corners', (page) => watched(page, async () => {
    await lesson(page, []);
    const plot = async (text) => {
      await pick(page, 'Function graph');
      await page.until(`!!document.querySelector('input[aria-label="Function formula"]')`, 'the formula bar');
      await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Function formula"]'); box.focus(); box.select(); })()`);
      await page.type(text);
      await page.key('Enter');
    };
    await plot('x >= 0, y >= 0, x + 2y < 4, x + y <= 3');
    await page.until(`eng.snapshot().objects.length === 4`, 'the inequalities');
    const dashes = await page.evaluate(`eng.snapshot().objects.map((o) => o.style?.dash ?? 'solid').join()`);
    expect(dashes === 'solid,solid,dashed,solid', `the borders are ${dashes}`);
    await page.key('Escape');
    /** Hatched where all of them hold, with red crosses where one does not. */
    const lit = async (when) => {
      await still(page);
      const places = await Promise.all([[.8, .5], [3.6, 1.6], [3.6, -1.6], [-3, 1]].map((p) => onScreen(page, ...p)));
      const [inside, ...outside] = await textured(page, places);
      expect(inside.strokes > 50 && inside.red < 5, `${when} the common region is not hatched: ${JSON.stringify(inside)}`);
      expect(outside.every((o) => o.red > 10 && o.red > o.strokes), `${when} the rest is not crossed out: ${JSON.stringify(outside)}`);
    };
    await lit('at first');
    const before = await page.evaluate(`document.body.innerText.match(/(\\d+)%/)[1]`);
    await page.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: 640, y: 400, deltaX: 0, deltaY: -240 });
    await page.until(`document.body.innerText.match(/(\\d+)%/)[1] !== ${JSON.stringify(before)}`, 'the zoom');
    const place = await page.evaluate(`document.body.innerText.match(/(\\d+)%/)[1]`);
    expect(Number(place) > Number(before), `zoomed from ${before} to ${place}`);
    await lit('zoomed in');
    await pick(page, 'Corners of a region');
    await page.click(...await onScreen(page, .8, .4));
    await page.until(`eng.snapshot().objects.length === 8`, 'the corners');
    const corners = (await Promise.all([5, 6, 7, 8].map((id) => at(page, id)))).map((p) => p.map((c) => +c.toFixed(9) + 0).join()).sort().join(' ');
    expect(corners === '0,0 0,2 2,1 3,0', `the corners are ${corners}`);
    const svg = await page.evaluate(`eng.export_text('svg', 'dark', false, false, false)`);
    expect(svg.split('class="texture"').length === 3 && svg.includes('stroke-dasharray'), 'the picture has no texture or no dashes');
    // A slider is made where formulas are typed, and a border can hang on it.
    await plot('m = 2, 0..3');
    await page.until(`!!document.querySelector('input[aria-label="Parameter m"]')`, 'the slider');
    const slider = await page.evaluate('eng.parameters_json()');
    expect(slider === '[{"name":"m","value":2.0,"min":0.0,"max":3.0}]' || JSON.stringify(JSON.parse(slider)) === '[{"name":"m","value":2,"min":0,"max":3}]', `the slider is ${slider}`);
    await plot('x <= m');
    await page.until(`eng.snapshot().objects.length === 9`, 'the inequality with the slider');
    await page.key('Escape');
    const crossed = async () => { await still(page); return (await textured(page, [await onScreen(page, 1.5, .45)]))[0].red > 10; };
    expect(!await crossed(), 'the place is left out before the slider moves');
    await slide(page, 'm', 1 / 3);
    await page.until(`JSON.parse(eng.parameters_json())[0].value < 1.1`, 'the slider to move');
    expect(await crossed(), 'the region did not follow the slider');
    // While a formula needs it, it stays; once that is gone it goes, and undo brings both back.
    await page.press('button[aria-label="Remove the slider m"]');
    await page.until(`document.body.innerText.includes('the slider m is used by #')`, 'the reason why the slider stays');
    expect(await page.evaluate(`!!document.querySelector('input[aria-label="Parameter m"]')`), 'a slider in use was removed');
    await page.evaluate('document.activeElement?.blur()');
    await page.key('z', 'ctrl');
    await page.until(`eng.snapshot().objects.length === 8`, 'the inequality to go');
    await page.press('button[aria-label="Remove the slider m"]');
    await page.until(`!document.querySelector('.params')`, 'the slider to go');
    await page.evaluate('document.activeElement?.blur()');
    await page.key('z', 'ctrl');
    await page.until(`!!document.querySelector('input[aria-label="Parameter m"]')`, 'undo to bring the slider back');
  })],
  ['writes values of the figure in a text, and says why one is missing', (page) => watched(page, async () => {
    const named = (id, label, x, y) => ({ ...spot(id, x, y), label });
    await lesson(page, [named(1, 'A', -2, 1.5), named(2, 'B', -2, -1.5), named(3, 'C', 2, -1.5)]);
    await page.evaluate(WRITTEN);
    await pick(page, 'Text');
    await page.click(...await onScreen(page, 0, 1));
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Words of the text'`, 'the text box');
    const words = async (text) => {
      await page.evaluate(`(() => { const box = document.querySelector('textarea[aria-label="Words of the text"]'); box.focus(); box.select(); })()`);
      await page.type(text);
      await page.key('Tab');
    };
    await words('a² = {BC^2}, B = {∠ABC}, S = {area(ABC):2}');
    await page.until(`written.has('a² = 16, B = 90°, S = 6.00')`, 'the values');
    const svg = () => page.evaluate(`eng.export_text('svg', 'dark', false, false, false)`);
    expect((await svg()).includes('a² = 16, B = 90°, S = 6.00'), 'the picture has other numbers');
    await page.evaluate('document.activeElement?.blur()');
    await page.key('v');
    // While the point is dragged, not only once it is let go.
    const [from, to] = [await onScreen(page, 2, -1.5), await onScreen(page, 3, -1.5)];
    await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: from[0], y: from[1] });
    await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: from[0], y: from[1], button: 'left', clickCount: 1 });
    for (const part of [.3, .6, 1]) await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: from[0] + (to[0] - from[0]) * part, y: from[1], button: 'left', buttons: 1 });
    await page.until(`written.has('a² = 25, B = 90°, S = 7.50')`, 'the values during the drag');
    await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: to[0], y: to[1], button: 'left', clickCount: 1 });
    await page.click(...await onScreen(page, .3, 1.1));
    await page.until(`!!document.querySelector('textarea[aria-label="Words of the text"]')`, 'the text to be selected by its words');
    await words('BZ = {BZ}');
    await page.until(`written.has('BZ = ?') && document.querySelector('.text-problem')?.textContent.includes('BZ')`, 'the reason for the question mark');
    await words('{BC}');
    await page.until(`!document.querySelector('.text-problem')`, 'the reason to go');
    // A new name is carried into the text.
    await page.click(...await onScreen(page, -2, -1.5));
    await page.until(`document.querySelector('input[aria-label="Object name"]')?.value === 'B'`, 'the point to be selected');
    await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Object name"]'); box.focus(); box.select(); })()`);
    await page.type('D');
    await page.key('Tab');
    await page.until(`eng.snapshot().objects.at(-1).kind.data.content === '{DC}'`, 'the new name in the text');
    // A drawing is framed with its texts: with the points alone this one would open at 250%.
    const far = { id: 3, kind: { type: 'text', data: { content: 'far to the left', position: { x: -9, y: 0 } } } };
    await lesson(page, [spot(1, -1, 0), spot(2, 1, 0), far]);
    await page.until(`(() => { const zoom = +document.body.innerText.match(/(\\d+)%/)[1]; return zoom > 100 && zoom < 200; })()`, 'the text to be framed');
  })],
  ['moves everything of an embedded lesson with one slider', (page) => watched(page, async () => {
    await page.load(link(page, 'lesson.json', '&embed=1'));
    await opened(page);
    await page.evaluate(WRITTEN);
    const said = async () => page.evaluate(`JSON.parse(eng.live_texts())[0][1]`);
    expect(await said() === 'k = 1, y = 0.5', `at first it says ${await said()}`);
    await page.evaluate(`window.frame = ${drawn()}.toDataURL()`);
    await slide(page, 'k', 2 / 3);
    await page.until(`Math.abs(JSON.parse(eng.parameters_json())[0].value - 2) < .1`, 'the slider');
    const k = await page.evaluate(`JSON.parse(eng.parameters_json())[0].value`);
    await page.until(`written.has(JSON.parse(eng.live_texts())[0][1])`, 'the text on the canvas');
    expect((await said()).startsWith(`k = ${+k.toFixed(3)}, y = `), `then it says ${await said()}`);
    const [p, q] = [await at(page, 2), await at(page, 7)];
    expect(Math.abs(p[1] - k / 2) < 1e-9 && Math.abs(q[1] - (k - 1)) < 1e-9, `the point is at ${p}, the vector ends at ${q}`);
    expect(Math.abs(await page.evaluate(SLOPE(3)) - k) < 1e-9, 'the tangent');
    await opened(page);
    expect(await page.evaluate(`window.frame !== ${drawn()}.toDataURL()`), 'the canvas stayed as it was');
  })],
  ['builds solids, limiting parallels and tangents in hyperbolic space', (page) => inked(page, async () => {
    // Opened with something built in it, the 3D view shows the space. The side from A to B goes through the middle of the ball, so it looks straight.
    const places = [[-.3, 0, 0, 'A'], [.3, 0, 0, 'B'], [0, 0, .4, 'C'], [.1, -.5, -.4, 'D'], [-.5, .1, -.6, 'E'], [.6, .3, -.55, 'F']];
    const solids = places.map(([x, y, z, label], i) => ({ id: i + 1, label, kind: { type: 'point', data: { position: { x, y, z } } } }));
    solids.push({ id: 7, kind: { type: 'line', data: { a: 5, b: 6 } } });
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file([], { solids, next_solid_id: 8, geometry: { family: 'hyperbolic', model: 'poincare_disk' } }))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`${JSON.stringify(places.map((p) => p[3]))}.every((name) => words[name])`, 'the points in the ball');
    await still3d(page);
    expect(await page.evaluate(`document.querySelector('button.view-toggle').textContent`) === '3D space', 'what is built in the space does not open there');
    expect(await page.evaluate(`document.querySelector('.tag3d').textContent`) === '7 objects', `the bar counts ${await page.evaluate(`document.querySelector('.tag3d').textContent`)}`);
    const spots = await page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(); return Object.fromEntries(Object.entries(words).map(([name, { x, y }]) => [name, [b.x + x - 9, b.y + y + 9]])); })()`);
    const between = (p, q, part = .5) => spots[p].map((v, i) => v + part * (spots[q][i] - v));
    const built = async (count, what) => { await page.until(`JSON.parse(eng.solids_json()).length === ${count}`, what); await still3d(page); return (await page.evaluate('JSON.parse(eng.solids_json())')).at(-1); };
    // The tools of flat space alone are not offered.
    const tools = await page.evaluate(`(async () => { const all = []; for (const more of document.querySelectorAll('.dock button')) all.push(more.getAttribute('aria-label')); return all; })()`);
    expect(!tools.some((name) => /Prism|Dilate|Cone/.test(name)), `the toolbar offers ${tools}`);
    await pick(page, 'Limiting parallels to a line');
    await page.click(...spots.D);
    // The line from E to F bows: it is where the picture is brightest above the straight way between them.
    const onLine = (part) => page.evaluate(`(() => {
      const c = ${drawn('.space3d')}, b = c.getBoundingClientRect(), s = c.width / b.width, [x, low] = ${JSON.stringify(between('E', 'F', part))}, high = low - 60;
      const p = c.getContext('2d').getImageData(Math.round((x - b.x) * s), Math.round((high - b.y) * s), 1, Math.round((low - high) * s)).data;
      let best = 0;
      for (let i = 0; i < p.length; i += 4) if (p[i] > p[best]) best = i;
      return [x, high + best / 4 / s];
    })()`);
    await page.click(...await onLine(.5));
    const limit = await built(9, 'the two limiting parallels');
    expect(limit.kind.type === 'limiting_line' && limit.kind.data.index === 1 && limit.kind.data.line === 7, JSON.stringify(limit));
    await page.key('z', 'ctrl');
    await page.key('z', 'ctrl');
    await built(7, 'the parallels to be undone');
    await pick(page, 'Cube (its angles are below 90°)');
    for (const name of ['A', 'B', 'C']) await page.click(...spots[name]);
    const cube = await built(8, 'the cube');
    expect(cube.kind.type === 'cube', JSON.stringify(cube));
    await pick(page, 'Volume');
    await page.click(...between('A', 'B', .25));
    const volume = await built(9, 'its volume');
    expect(volume.kind.data.targets?.[0] === cube.id, JSON.stringify(volume));
    // A cube of the flat space with the same side, 2.476 long, would have more than twice the room.
    const says = await page.evaluate(`Object.keys(words).filter((word) => /^\\d+\\.\\d+$/.test(word))`);
    expect(says.length === 1 && Number(says[0]) > 1 && Number(says[0]) < 2.476 ** 3 / 2, `the cube is said to have ${says}`);
    // A point put on the line is held by it, and one of the space does not leave the ball.
    await page.key('Escape');
    await page.key('p');
    await page.click(...await onLine(.7));
    const held = await built(10, 'a point held on the line');
    expect(held.kind.type === 'point_on' && held.kind.data.object === 7, JSON.stringify(held));
    await page.key('v');
    const aside = [spots.F[0] - 60, spots.F[1] - 10], place = () => page.evaluate(`JSON.parse(eng.solids_json())[5].kind.data.position`);
    await page.drag(spots.F, aside);
    await page.until(`JSON.parse(eng.solids_json())[5].kind.data.position.x < .5`, 'F to be dragged');
    await page.drag(aside, [1270, 400]);
    await page.until(`document.querySelector('.hint3d')?.textContent === 'A point of hyperbolic space stays inside the ball'`, 'the edge of the ball to be told');
    const { x, y, z } = await place();
    expect(Math.hypot(x, y, z) < 1, `F was dragged to ${x}, ${y}, ${z}`);
  })],
  ['keeps the toolbar of the Euclidean plane in every geometry, less and more, and offers nothing that cannot be used', async (page) => {
    /** Every tool of the rail in its order, and the first of them that only some geometries have in each family. */
    const rail = async () => (await page.until(`document.getAnimations().every((a) => a.playState !== 'running')`, 'the toolbar to come to rest'), page.evaluate(`(async () => {
      const tools = [], own = [];
      for (const group of document.querySelectorAll('.tool-group')) {
        const button = group.querySelector('.dock-button');
        if (!group.classList.contains('multi')) { tools.push(button.getAttribute('aria-label')); continue; }
        button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
        while (!group.querySelector('.flyout')) await new Promise(requestAnimationFrame);
        tools.push(...[...group.querySelectorAll('.flyout-item span')].map((e) => e.textContent));
        own.push(...[...group.querySelectorAll('.flyout-line + .flyout-item span')].map((e) => e.textContent));
        button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
      }
      return { tools, own };
    })()`));
    await start(page);
    const euclid = (await rail()).tools;
    const [axes, model] = [true, true];
    for (const [geometry, more, has = {}] of [
      [{ family: 'hyperbolic', model: 'poincare_disk' }, ['Horocycle about a point on the boundary', 'Hypercycle of a line through a point'], { model }],
      [{ family: 'spherical', model: 'sphere' }, ['Antipode of a point'], { model }],
      [{ family: 'elliptic', model: 'elliptic_disk' }, ['Pole of a line'], { model }],
      [{ family: 'minkowski', model: 'minkowski_plane' }, ['Light cone of a point'], { axes }],
      [{ family: 'cayley_klein', model: 'cayley_klein_chart', signature: { k1: 0, k2: 0 } }, [], { axes }],
      [{ family: 'normed', model: 'normed_plane', gauge: { kind: 'lp', q: 1 } }, [], { axes }],
      [{ family: 'hilbert', model: 'hilbert_domain', domain: { kind: 'triangle' } }, []],
      [{ family: 'riemannian', model: 'conformal_plane' }, ['Black hole', 'Light fan (source, towards)']],
      [{ family: 'riemannian', model: 'conformal_plane', strings: true }, ['Cosmic string', 'Light fan (source, towards)']],
      [{ family: 'polyhedral', model: 'polyhedron_net', polyhedron: { kind: 'box', size: [4, 3, 2] } }, []],
      [{ family: 'inversive', model: 'inversive_plane' }, ['Circles touching three circles or points']],
      [{ family: 'klein_bottle', model: 'flat_klein_bottle' }, []],
      [{ family: 'finite', model: 'finite_grid', finite: { p: 7 } }, ['Quadrance between two points']],
      [{ family: 'projective', model: 'projective_disk' }, ['Perspectivity from a centre onto a line', 'Involution with a centre and an axis'], {}],
    ]) {
      await openDraft(page, geometry, []);
      const { tools, own } = await rail(), shared = tools.filter((name) => euclid.includes(name));
      expect(shared.join() === euclid.filter((name) => tools.includes(name)).join(), `${geometry.family} has another order: ${shared}`);
      expect(new Set(tools).size === tools.length && tools.length < euclid.length + 1, `${geometry.family} offers ${tools}`);
      for (const name of more) expect(tools.some((tool) => tool.startsWith(name.split(' ').slice(0, 2).join(' '))), `${geometry.family} does not offer ${name}: ${tools}`);
      expect(own.every((name) => !euclid.includes(name)), `the line in a family of ${geometry.family} stands before ${own}`);
      const seen = await page.evaluate(`({
        dimmed: [...document.querySelectorAll('.dock button, .hud button, .zoom-pill button')].filter((b) => b.disabled).map((b) => b.getAttribute('aria-label')),
        axes: !!document.querySelector('button[aria-label="Toggle axes"]'), model: !!document.querySelector('.hud-right .view-toggle:not([aria-label*="view"])'),
      })`);
      expect(seen.dimmed.every((name) => ['Undo', 'Redo'].includes(name)), `${geometry.family} dims ${seen.dimmed}`);
      expect(seen.axes === !!has.axes && seen.model === !!has.model, `${geometry.family} shows ${JSON.stringify(seen)}`);
    }
  }],
  ['folds away what a view has not, a little each frame, with its key and its line in the menus', async (page) => {
    await start(page);
    /** The widths of the bars in every frame while `act` changes the view. */
    const during = async (act) => {
      await page.evaluate(`(() => {
        window.widths = []; window.sampling = true;
        const look = () => { widths.push(['.zoom-pill', '.hud-right'].map((s) => document.querySelector(s).getBoundingClientRect().width)); if (sampling) requestAnimationFrame(look); };
        look();
      })()`);
      await act();
      await page.until(`document.getAnimations().every((a) => a.playState !== 'running')`, 'the bars to come to rest');
      return page.evaluate(`(sampling = false, widths)`);
    };
    /** Whether a bar went from one width to another through some between them. */
    const smooth = (widths, bar, what) => {
      const run = widths.map((w) => w[bar]), [from, to] = [run[0], run.at(-1)];
      expect(Math.abs(from - to) > 20, `${what} is as wide as before: ${from}, ${to}`);
      expect(run.some((w) => (w - from) * (w - to) < -25), `${what} jumped: ${[...new Set(run.map(Math.round))]}`);
    };
    const axes = () => page.evaluate(`!!document.querySelector('button[aria-label="Toggle axes"]')`), kept = () => page.evaluate(`localStorage.getItem('pnm-show-axes')`);
    expect(await axes(), 'the plane has no button for its axes');
    smooth(await during(async () => { await page.press('.bend-marks button', 'hyperbolic'); await bent(page); }), 0, 'the bar at the bottom');
    expect(!(await axes()), 'the hyperbolic plane offers axes');
    const before = await kept();
    await page.key('A', 'shift');
    expect((await kept()) === before, 'the key turns on axes that cannot be seen');
    await page.click(900, 300, 'right');
    await page.until(`!!document.querySelector('.context-menu')`, 'the menu of the canvas');
    const lines = await page.evaluate(`document.querySelector('.context-menu').innerText`);
    expect(lines.includes('Grid') && !lines.includes('Axes'), `the menu offers ${lines}`);
    await page.key('Escape');
    await page.press('button[aria-label="Menu"]');
    const rows = await page.evaluate(`document.querySelector('.menu').innerText`);
    expect(!/GeoGebra \(|Snap to grid/.test(rows), `the menu offers ${rows}`);
    await page.key('Escape');
    // Back on the flat plane all are there again.
    smooth(await during(async () => { await page.press('.bend-marks button', 'flat'); await bent(page); }), 0, 'the bar at the bottom');
    expect(await axes(), 'the axes did not come back');
    // The geometry can be chosen from every view.
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!document.querySelector('button[aria-label="Switch to 2D"]')`, 'the 3D view');
    expect(await page.evaluate(`!!document.querySelector('.curv-toggle')`), 'the geometry button is not there in 3D');
    await page.press('button[aria-label="Switch to 2D"]');
  }],
  ['keeps the grid on the screen and the figure in its place while one model turns into another', async (page) => {
    await start(page);
    await page.press('button[aria-label="Toggle axes"]');
    await still(page);
    const cell = async (name) => { await page.press('button[aria-label="Geometry"]'); await page.press('.ck-cell', name); };
    const model = () => page.press('button.view-toggle');
    /** The grid may turn, but where it is before and after there is some of it all the way. */
    const keeps = async (what, act) => {
      const light = (await trail(page, '.geometry-canvas', [[560, 330], [720, 330], [560, 470], [720, 470]], act).catch((e) => { throw new Error(`${what}: ${e.message}`); })).map((f) => f.reduce((sum, p) => sum + p.light, 0));
      const ends = Math.min(light[0], light.at(-1)), least = Math.min(...light);
      expect(ends > 1500, `${what}: there is no grid (${light[0]}, ${light.at(-1)})`);
      expect(least > .45 * ends, `${what}: the grid goes away, down to ${(least / ends).toFixed(2)} of what it is at rest`);
    };
    for (const plane of ['Co-Euclidean', 'de Sitter']) {
      await cell(plane);
      await bent(page);
      await keeps(`the ${plane} chart with true angles`, model);
      await keeps(`the ${plane} chart again`, model);
    }
    // A figure of one point, followed on its way from the sphere and the disk to the flat plane.
    await start(page);
    for (const guide of ['axes', 'grid']) await page.press(`button[aria-label="Toggle ${guide}"]`);
    await page.key('p');
    await page.click(760, 320);
    await page.key('v');
    await page.click(300, 200);
    for (const [bend, turns] of [['hyperbolic', 1], ['positive', 1], ['hyperbolic', 2]]) {
      await page.press('.bend-marks button', bend);
      await bent(page);
      for (let i = 0; i < turns; i++) { await model(); await bent(page); await still(page); }
      const way = await page.evaluate(`new Promise((done) => {
        const front = document.querySelector('.geometry-canvas'), small = document.createElement('canvas'), at = small.getContext('2d', { willReadFrequently: true }), way = [], from = performance.now();
        small.width = front.width / 2; small.height = front.height / 2;
        const step = (now) => {
          at.clearRect(0, 0, small.width, small.height);
          for (const layer of front.parentElement.querySelectorAll('canvas')) if (layer.style.display !== 'none') at.drawImage(layer, 0, 0, small.width, small.height);
          const d = at.getImageData(0, 0, small.width, small.height).data;
          let sum = 0, x = 0, y = 0;
          // The point is the only bright thing.
          for (let i = 0; i < d.length; i += 4) { const v = d[i] * d[i + 3] / 255; if (v > 200) { const p = i / 4; sum++; x += p % small.width; y += Math.floor(p / small.width); } }
          if (sum) way.push([now, 2 * x / sum, 2 * y / sum]);
          if (now - from < 2500) requestAnimationFrame(step); else done(way);
        };
        [...document.querySelectorAll('.bend-marks button')].find((b) => b.textContent.includes('flat')).click();
        requestAnimationFrame(step);
      })`);
      expect(way.length > 10, `the point is not seen on its way (${way.length})`);
      // Pixels in a millisecond, over the time of the last two frames, for one of them can be short after a long one.
      const speed = way.slice(2).map(([t, x, y], i) => Math.hypot(x - way[i + 1][1], y - way[i + 1][2]) / Math.max(33, t - way[i][0]));
      expect(Math.max(...speed) < .7, `from ${bend}, model ${turns}, the point jumps: ${Math.max(...speed).toFixed(2)} pixels in a millisecond`);
    }
  }],
  ['keeps the panel as high as it is while the kaleidoscope comes and goes, with Time beside it', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.until(`!!document.querySelector('.symmetry-switch') && document.getAnimations().every((a) => a.playState !== 'running')`, 'the panel');
    for (const [mark, shown] of [['Newtonian', false], ['rotation', true]]) {
      await page.evaluate(`(() => {
        window.seen = []; window.sampling = true;
        const mine = seen, look = () => {
          if (seen !== mine || !sampling) return;
          const box = (s) => document.querySelector(s)?.getBoundingClientRect();
          mine.push([box('.bend-panel').height, box('.k-row').height, box('.symmetry-switch')?.width ?? 0, box('.k-slider').width]);
          requestAnimationFrame(look);
        };
        look();
      })()`);
      await page.press('.time-slider .bend-marks button', mark);
      await page.until(`!!document.querySelector('.symmetry-switch') === ${shown}`, `the switch at ${mark}`);
      await page.until(`document.getAnimations().every((a) => a.playState !== 'running')`, 'the panel to come to rest');
      const seen = await page.evaluate(`(sampling = false, seen)`), of = (i) => seen.map((s) => s[i]);
      for (const i of [0, 1]) expect(Math.max(...of(i)) - Math.min(...of(i)) < 1, `the ${i ? 'row' : 'panel'} was ${[...new Set(of(i).map(Math.round))]} high on the way to ${mark}`);
      const [full, none] = [Math.max(...of(2)), 0];
      expect(of(2).some((w) => w > none + 5 && w < full - 5), `the switch jumped: ${[...new Set(of(2).map(Math.round))]}`);
      const steps = of(3).slice(1).map((w, k) => Math.abs(w - of(3)[k]));
      expect(Math.max(...steps) < full * .6, `the slider beside it jumped by ${Math.max(...steps)}`);
    }
    // Switched on, the kaleidoscope takes the place of Time, whose half closes from the side.
    for (const on of [true, false]) {
      await page.evaluate(`(() => {
        // Its own list: the loop of the turn before can still have a frame to come.
        const mine = window.seen = [];
        window.sampling = true;
        const look = () => {
          if (seen !== mine || !sampling) return;
          const panel = document.querySelector('.bend-panel').getBoundingClientRect(), time = document.querySelector('.time-row')?.getBoundingClientRect();
          mine.push([panel.height, panel.width, time?.width ?? 0, time ? time.top - panel.top : 0]);
          requestAnimationFrame(look);
        };
        look();
      })()`);
      await page.press('.symmetry-switch');
      await page.until(`!!document.querySelector('.time-row') === ${!on} && document.getAnimations().every((a) => a.playState !== 'running')`, `Time to ${on ? 'go' : 'come back'}`);
      const seen = await page.evaluate(`(sampling = false, seen)`), of = (i) => seen.map((s) => s[i]), what = `with Symmetry ${on ? 'on' : 'off'}`;
      expect(Math.max(...of(0)) - Math.min(...of(0)) < 1, `the panel was ${[...new Set(of(0).map(Math.round))]} high ${what}`);
      expect(of(1).some((w) => w > Math.min(...of(1)) + 9 && w < Math.max(...of(1)) - 9), `the panel jumped to its width ${what}`);
      expect(of(2).some((w) => w > 9 && w < Math.max(...of(2)) - 9), `Time ${on ? 'was gone' : 'was there'} at once`);
      const beside = seen.filter((s) => s[2]).map((s) => s[3]);
      expect(Math.max(...beside) - Math.min(...beside) < 1, `Time fell under the other slider ${what}: ${[...new Set(beside.map((y) => y.toFixed(1)))]}`);
    }
  }],
  ['groups the tools of space by what they make, and leads from a surface of the hyperbolic plane to its solids', async (page) => {
    await start(page);
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!document.querySelector('.dock-button[aria-label="Cube"]')`, 'the solids of space');
    /** The families of the toolbar, each with the names of its tools. */
    const families = async () => (await page.until(`!document.querySelector('.app-shell.passing') && document.getAnimations().every((a) => a.playState !== 'running')`, 'the toolbar to come to rest'), page.evaluate(`(async () => {
      const found = {};
      for (const group of document.querySelectorAll('.tool-group')) {
        const button = group.querySelector('.dock-button');
        if (!group.classList.contains('multi')) { found[button.getAttribute('aria-label')] = [button.getAttribute('aria-label')]; continue; }
        button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
        while (!group.querySelector('.flyout')) await new Promise(requestAnimationFrame);
        found[group.querySelector('.flyout').getAttribute('aria-label')] = [...group.querySelectorAll('.flyout-item span')].map((e) => e.textContent);
        button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
      }
      return found;
    })()`));
    const flat = await families();
    expect(flat.Polyhedra?.[0] === 'Cube' && flat.Polyhedra.length === 10 && flat['Round solids']?.some((name) => name.startsWith('Sphere')), `the solids are ${flat.Polyhedra} and ${flat['Round solids']}`);
    expect(flat.Planes?.length === 5 && flat.Planes.every((name) => name.includes('lane')), `the planes are ${flat.Planes}`);
    expect(!flat.Circle.some((name) => name.startsWith('Sphere')) && flat['Cone and its sections']?.length === 3, JSON.stringify(flat));
    await page.press('button[aria-label="Switch to 2D"]');
    await page.press('.bend-marks button', 'hyperbolic');
    await bent(page);
    await page.press('button[aria-label="Switch to 3D"]');
    // On the hemisphere the solids are there already, and choosing one goes to the space, tool in hand.
    const cube = '.dock-button[aria-label="Cube (its angles are below 90°)"]';
    await page.until(`document.querySelector('button.view-toggle')?.textContent === 'Hemisphere' && !!document.querySelector('${cube}')`, 'the cube beside the hemisphere');
    await page.press(cube);
    await page.until(`document.querySelector('button.view-toggle')?.textContent === '3D space' && document.querySelector('${cube}')?.getAttribute('aria-pressed') === 'true'`, 'the space with the cube in hand');
    const ball = await families();
    expect(ball.Planes?.length === 4 && ball.Polyhedra?.length === 2 && ball['Round solids']?.length === 2 && !ball['Cone and its sections'], JSON.stringify(ball));
    for (const [x, y] of [[600, 440], [690, 440], [650, 380]]) await page.click(x, y);
    await page.until(`(JSON.parse(localStorage.getItem('pnm-autosave') ?? '{}').solids ?? []).at(-1)?.kind.type === 'cube'`, 'a cube of hyperbolic space');
    // The ball is glass: it is lighter inside than the sky beside it, on both sides of the middle.
    await still3d(page);
    const light = await page.evaluate(`(() => {
      const c = ${drawn('.space3d')}, s = c.width / c.getBoundingClientRect().width, at = (x, y) => { const p = c.getContext('2d').getImageData(x * s - 20, y * s - 20, 40, 40).data; let sum = 0; for (let i = 0; i < p.length; i += 4) sum += (p[i] + p[i + 1] + p[i + 2]) * p[i + 3] / 255; return sum / p.length; };
      return { left: at(480, 400), right: at(800, 400), out: at(200, 400) };
    })()`);
    expect(light.left > light.out + 8 && light.right > light.out + 8, `the ball is as light as ${JSON.stringify(light)}`);
    // Leaving for the plane on the way to the space leaves the solid behind.
    await page.press('.surface-wrap > button');
    await page.press('.curv-menu button', 'Hemisphere');
    await page.until(`document.querySelector('button.view-toggle')?.textContent === 'Hemisphere'`, 'the hemisphere again');
    await still3d(page);
    await page.press(cube);
    await page.press('button[aria-label="Switch to 2D"]');
    await page.until(`!!document.querySelector('button[aria-label="Switch to 3D"]') && document.querySelector('.dock-button[aria-label="Move"]')?.getAttribute('aria-pressed') === 'true' && !document.querySelector('${cube}')`, 'the plane without the cube in hand');
  }],
  ['holds the names of the models on their button on a touch screen, and the panel clear of what is round it', async (page) => {
    await page.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
    try {
      for (const [width, height] of [[1180, 820], [820, 1180], [744, 1133]]) {
        await page.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: true });
        await start(page);
        expect(await page.evaluate(`matchMedia('(pointer: coarse)').matches`), 'this is no touch screen');
        const fits = async (name) => {
          await page.until(`document.querySelector('.view-toggle')?.textContent.trim() === '${name}' && document.getAnimations().every((a) => a.playState !== 'running')`, `the button to say ${name}`);
          const off = await page.evaluate(`(() => { const b = document.querySelector('.view-toggle'), words = document.createRange(); words.selectNodeContents(b); const [a, w] = [b.getBoundingClientRect(), words.getBoundingClientRect()]; return Math.min(w.left - a.left, a.right - w.right); })()`);
          expect(off >= 6, `at ${width} x ${height} ${name} is ${off} px from the edge of its button`);
        };
        await page.press('button[aria-label="Geometry"]');
        await page.press('.ck-cell[aria-label^="de Sitter"]');
        await bent(page);
        await fits('Chart');
        const over = await page.evaluate(`(() => {
          const box = (e) => e.getBoundingClientRect(), panel = box(document.querySelector('#bend-panel'));
          return [...document.querySelectorAll('.zoom-pill, .dock, .guide-button')].filter((e) => { const b = box(e); return b.left < panel.right && panel.left < b.right && b.top < panel.bottom && panel.top < b.bottom; }).map((e) => e.className);
        })()`);
        expect(over.length === 0, `at ${width} x ${height} the panel lies over ${over}`);
        // A finger finds both ends of both sliders, also where Time is at its end.
        for (const [mark, plane] of [['+1 rotation', 'Hyperbolic'], ['+1 positive', 'Spherical']]) {
          await page.press('.bend-marks button', mark);
          await page.until(`document.querySelector('.curv-toggle').getAttribute('aria-label').includes('${plane}')`, plane);
          await bent(page);
          await page.until(`document.getAnimations().every((a) => a.playState !== 'running')`, 'the panel to come to rest');
          const hidden = await page.evaluate(`[...document.querySelectorAll('.k-slider input, .time-slider input')].flatMap((input) => {
            const r = input.getBoundingClientRect();
            return [6, r.width - 6].map((x) => document.elementFromPoint(r.left + x, r.top + r.height / 2)).filter((e) => e !== input).map((e) => e.className);
          })`);
          expect(hidden.length === 0, `at ${width} x ${height} in the ${plane} plane ${hidden} lies over a slider`);
        }
      }
    } finally {
      await page.send('Emulation.setTouchEmulationEnabled', { enabled: false });
      await page.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    }
  }],
  ['goes between hyperbolic space and the surfaces of its plane, and keeps what is built in both', async (page) => {
    await start(page);
    await page.press('.bend-marks button', 'hyperbolic');
    await page.key('p');
    await page.click(600, 380);
    await page.untilDraft((list) => list.length === 1, 'a point of the plane');
    await page.press('button[aria-label="Switch to 3D"]');
    const choose = async (from, to) => {
      await page.until(`document.querySelector('button.view-toggle')?.textContent === '${from}'`, from);
      await still3d(page);
      await page.press('button.view-toggle', from);
      await page.press('[role="menuitemradio"]', to);
      await page.until(`document.querySelector('.hint3d')?.textContent.includes('drag to orbit')`, `the ${to}`);
    };
    const solids = `(JSON.parse(localStorage.getItem('pnm-autosave') ?? '{}').solids ?? [])`;
    await choose('Hemisphere', '3D space');
    await still3d(page);
    await page.key('p');
    await page.click(700, 420);
    await page.until(`${solids}.length === 1`, 'a point of the space');
    // Points are placed on the work plane, whose height the box beside the name sets.
    await page.evaluate(`(() => { const box = document.querySelector('.zchip input'); box.value = '.5'; box.dispatchEvent(new Event('input', { bubbles: true })); box.blur(); })()`);
    await page.click(640, 300);
    await page.until(`${solids}.length === 2 && ${solids}[1].kind.data.position.z === .5`, 'a point above the plane');
    await choose('3D space', 'Hyperboloid');
    await page.key('p');
    await page.click(640, 400);
    await page.untilDraft((list) => list.length === 2, 'a point on the hyperboloid');
    await choose('Hyperboloid', '3D space');
    expect(await page.evaluate(`${solids}.length`) === 2, 'the points of the space are gone');
    // Where the drawing is opened again, it shows the space.
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing')`, 'the canvas');
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`document.querySelector('button.view-toggle')?.textContent === '3D space'`, 'the space of the draft');
  }],
  ['measures the inner angle, which never passes 180°, and the other way round when asked', (page) => inked(page, async () => {
    await lesson(page, [{ ...spot(1, -2, 1.5), label: 'A' }, { ...spot(2, 2, 1.5), label: 'B' }, { ...spot(3, -1, -1.5), label: 'C' }]);
    await pick(page, 'Angle (point, vertex, point)');
    for (const [x, y] of [[2, 1.5], [-2, 1.5], [-1, -1.5]]) await page.click(...await onScreen(page, x, y));
    const list = await page.untilDraft((of) => kinds(of).endsWith('angle'), 'the angle');
    expect(list.at(-1).kind.data.inner === true, 'the tool made another kind of angle');
    await page.until(`!!words['71.6°']`, 'the size of the inner angle');
    // Once round the vertex, the number goes up to half a turn and down again.
    await page.key('Escape'); await page.key('v');
    const sizes = [], from = await onScreen(page, -1, -1.5);
    await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: from[0], y: from[1], button: 'left', clickCount: 1 });
    for (let step = 0; step <= 36; step++) {
      const turn = Math.atan2(-3, 1) + step * Math.PI / 18, [x, y] = await onScreen(page, -2 + 1.4 * Math.cos(turn), 1.5 + 1.4 * Math.sin(turn));
      await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'left', buttons: 1 });
      sizes.push(await page.evaluate(`new Promise((done) => requestAnimationFrame(() => done(eng.hyperbolic_angles()[5] * 180 / Math.PI)))`));
    }
    await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: from[0], y: from[1], button: 'left', clickCount: 1 });
    expect(sizes.every((size) => size >= 0 && size <= 180) && Math.max(...sizes) > 170 && Math.min(...sizes) < 10, `the sizes were ${sizes.map(Math.round)}`);
    expect(sizes.every((size, i) => !i || Math.abs(size - sizes[i - 1]) < 10.5), `the size jumped: ${sizes.map(Math.round)}`);
    await page.key('z', 'ctrl');
    await page.evaluate(`words = {}`);
    await page.press('button[aria-label="Objects and properties"]');
    await page.press('.inspector .object-row', 'Angle');
    await page.press('button[aria-label="Inner angle"]');
    await page.until(`!!words['288.4°']`, 'the angle all the way round');
    await page.key('z', 'ctrl');
    await page.evaluate(`words = {}`);
    await page.until(`!!words['71.6°'] && !words['288.4°']`, 'the inner angle after undo');
  })],
  ['shows the names of sides outside their triangle, also turned over, and lets them be moved, in the plane and in space', (page) => inked(page, async () => {
    const side = (id, start, end) => ({ id, kind: { type: 'segment', data: { start, end } } });
    await lesson(page, [spot(1, -2, -1), spot(2, 2, -1), spot(3, 0, 1), { id: 4, kind: { type: 'polygon', data: { vertices: [1, 2, 3] } } }, side(5, 2, 3), side(6, 1, 3)]);
    const menu = async (at) => { await page.click(...at, 'right'); await page.press('[role="menuitem"]', 'the name'); };
    // The polygon lies over its sides: its menu names them all.
    await menu(await onScreen(page, 1.2, -.2));
    await page.until('!!words.a && !!words.b', 'the names of two sides');
    // The third in Properties.
    await pick(page, 'Segment');
    await page.click(...await onScreen(page, -2, -1));
    await page.click(...await onScreen(page, 2, -1));
    await page.untilDraft((list) => list.length === 7, 'the third side');
    await page.key('Escape');
    await page.key('v');
    await page.press('button[aria-label="Objects and properties"]');
    await page.press('.inspector .object-row', 'Segment 7');
    await page.until(`(() => { const b = document.querySelector('button[aria-label="Name on canvas"]'); b?.scrollIntoView({ block: 'center' }); return !!b; })()`, 'the switch of the name');
    await page.press('button[aria-label="Name on canvas"]');
    await page.until('!!words.c', 'the names of all sides');
    expect(JSON.stringify((await page.evaluate('eng.snapshot().objects')).slice(4).map((o) => [o.label, o.style])) === '[["a",{"name_shown":true}],["b",{"name_shown":true}],["c",{"name_shown":true}]]', 'the names are kept in another way');
    await page.press('button[aria-label="Objects and properties"]');
    await page.key('Escape');
    // Where the middle of a name is in the plane.
    const names = (list) => page.evaluate(`(() => {
      const c = document.querySelector('.geometry-canvas'), k = 52 * parseInt(document.body.innerText.match(/(\\d+)%/)[1]) / 100;
      return ${JSON.stringify(list)}.map((n) => words[n] && [(words[n].x + words[n].width / 2 - c.clientWidth / 2) / k, (c.clientHeight / 2 - words[n].y + 3.85) / k]);
    })()`);
    const cross = (p, q, r) => (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    const outside = async (where) => {
      await still(page);
      const [A, B, C] = await page.evaluate(`[...eng.point_positions()].reduce((all, v, i) => (i % 3 ? all.at(-1).push(v) : all.push([]), all), [])`);
      const at = await names(['a', 'b', 'c']);
      for (const [i, [p, q, r]] of [[B, C, A], [A, C, B], [A, B, C]].entries()) {
        const n = at[i], off = Math.abs(cross(p, q, n)) / Math.hypot(q[0] - p[0], q[1] - p[1]) * 130; // at 250%
        expect(n && cross(p, q, n) * cross(p, q, r) < 0 && off > 8 && off < 30, `${where}, the name ${'abc'[i]} is at ${n} beside ${p} and ${q}, ${off} px away`);
      }
    };
    await outside('at first');
    for (const [to, where] of [[[.5, -2.1], 'turned over'], [[-3, 1], 'turned back']]) {
      await page.drag(await onScreen(page, ...(where === 'turned over' ? [0, 1] : [.5, -2.1])), await onScreen(page, ...to));
      await outside(where);
    }
    // A name is dragged like that of a point; its place turns with the side.
    const [c] = await names(['c']), from = await onScreen(page, ...c);
    await page.drag(from, [from[0] + 30, from[1] + 20]);
    await page.until(`eng.snapshot().objects[6].style.name_offset?.join() === '30,20'`, 'the place of the name');
    await page.key('z', 'ctrl');
    await page.until(`!eng.snapshot().objects[6].style.name_offset`, 'the name to go back');

    // In space, with a polygon seen from above.
    const point = (id, x, y, z, label) => ({ id, label, kind: { type: 'point', data: { position: { x, y, z } } } });
    const solid = (id, type, data) => ({ id, kind: { type, data } });
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file([], { next_solid_id: 9, solids: [point(1, 0, 0, 0, 'A'), point(2, 2, 0, 0, 'B'), point(3, 0, 2, 0, 'C'), solid(4, 'polygon', { vertices: [1, 2, 3] }), solid(5, 'segment', { a: 1, b: 2 }), solid(6, 'vector', { a: 2, b: 3 }), solid(7, 'line', { a: 1, b: 3 })] }))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    if (!await page.evaluate(`!!document.querySelector('.app-shell.mode-3d')`)) await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!words.A && !!words.B && !!words.C`, 'the points in space');
    await still3d(page);
    const places = () => page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(); return Object.fromEntries(Object.entries(words).map(([n, { x, y, width }]) => [n, 'ABC'.includes(n) ? [b.x + x - 9, b.y + y + 9] : [b.x + x + width / 2, b.y + y - 3.85]])); })()`);
    const { A, B, C } = await places(), mid = (p, q, t = .5) => [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
    await menu(mid(A, B)); await page.until('!!words.a && !!words.b', 'the names of the segment and the vector, two sides of the polygon');
    await menu(mid(A, C, 1.4)); await page.until('!!words.c', 'the name of the line');
    await page.key('Escape');
    await still3d(page);
    await page.evaluate('words = {}');
    await page.drag([200, 640], [260, 650]);
    await still3d(page);
    const seen = await places();
    for (const [n, p, q, r] of [['a', 'A', 'B', 'C'], ['b', 'B', 'C', 'A']]) expect(cross(seen[p], seen[q], seen[n]) * cross(seen[p], seen[q], seen[r]) < 0, `in space the name ${n} is inside: ${JSON.stringify(seen)}`);
    expect(Math.abs(cross(seen.A, seen.C, seen.c)) / Math.hypot(seen.C[0] - seen.A[0], seen.C[1] - seen.A[1]) < 30, `the name of the line is not beside it: ${JSON.stringify(seen)}`);
    await page.drag(seen.a, [seen.a[0] + 25, seen.a[1] + 25]);
    await page.until(`!!JSON.parse(eng.solids_json())[4].name_offset`, 'the moved name in space');
    await still3d(page);
    await page.click(...(await places()).a, 'right');
    await page.press('[role="menuitem"]', 'Rename');
    await page.until(`document.activeElement?.getAttribute('aria-label') === 'Name in space'`, 'the box for the name');
    await page.evaluate('document.activeElement.select()');
    await page.type('side');
    await page.key('Enter');
    await page.until(`!!words.side && JSON.parse(eng.solids_json())[4].label === 'side'`, 'the new name');
  })],
  ['marks equal and parallel segments and angles, with a square at 90°, in one size at every zoom', (page) => inked(page, async () => {
    const side = (id, start, end) => ({ id, kind: { type: 'segment', data: { start, end } } });
    await lesson(page, [spot(1, -1.5, -1), spot(2, 1.5, -1), spot(3, 1.5, 1), spot(4, -1.5, 1), side(5, 1, 2), side(6, 3, 4), { id: 7, kind: { type: 'angle', data: { a: 2, vertex: 1, b: 4, inner: true } } }]);
    const choose = async (row, button) => {
      await page.until(`(() => { const b = [...document.querySelectorAll('.inspector .object-row')].find((e) => e.textContent.includes('${row}')); b?.scrollIntoView({ block: 'center' }); return !!b; })()`, `the row “${row}”`);
      await page.press('.inspector .object-row', row);
      await page.until(`(() => { const b = document.querySelector('button[aria-label="${button}"]'); b?.scrollIntoView({ block: 'center' }); return !!b; })()`, `the switch “${button}”`);
      await page.press(`button[aria-label="${button}"]`);
      await still(page);
    };
    const style = (id) => page.evaluate(`JSON.stringify(eng.snapshot().objects.find((o) => o.id === ${id}).style ?? null)`);
    // Marks are strokes of two or three points; the arcs of the angle have only a radius.
    const marks = () => page.evaluate(`strokes.filter((s) => s.lines.length && s.lines.every((l) => l.length === 2 || l.length === 3) && s.lines.some((l) => l.length === 3)).map((s) => s.lines)`);
    const arcs = () => page.evaluate(`strokes.flatMap((s) => (s.lines.length ? [] : s.arcs)).filter((r) => r > 20 && r < 60)`);
    const square = () => page.evaluate(`strokes.some((s) => s.lines.some((l) => l.length === 49))`);
    await still(page);
    expect((await arcs()).join() === '26' && !await square(), 'an angle of an older drawing is not one arc');

    await page.press('button[aria-label="Objects and properties"]');
    for (const [row, equal] of [['Segment 5', 'Equal: 2'], ['Segment 6', 'Equal: 2']]) { await choose(row, equal); await choose(row, 'Parallel: 1'); }
    expect(await style(5) === '{"ticks":2,"parallel":1}' && await style(6) === await style(5), `the marks are kept as ${await style(5)}`);
    const seen = async (where) => {
      await still(page);
      const all = await marks();
      expect(all.length === 2, `${where}, ${all.length} segments have marks`);
      for (const [one, two, arrow] of all) {
        expect(Math.abs(Math.abs(one[0][1] - one[1][1]) - 12) < .01 && Math.abs(Math.abs(two[0][0] - one[0][0]) - 6) < .01, `${where}, the ticks are ${JSON.stringify([one, two])}`);
        // Both arrows point right, though the segments were drawn opposite ways.
        expect(arrow[1][0] > arrow[0][0] && arrow[0][0] > two[0][0], `${where}, an arrow goes ${JSON.stringify(arrow)}`);
      }
    };
    await seen('at first');
    await page.press('button[aria-label="Zoom in"]');
    await seen('larger');

    await choose('Angle 7', 'Square at 90°');
    expect(await square() && !(await arcs()).length && await style(7) === '{"square":true}', 'a right angle has no square');
    await choose('Angle 7', 'Size on canvas');
    await page.evaluate('words = {}');
    await choose('Angle 7', 'Equal: 3');
    expect(await page.evaluate(`!words['90.0°']`), 'the size is still written');
    await page.press('button[aria-label="Objects and properties"]');
    await page.key('Escape');
    await still(page);
    await page.drag(await onScreen(page, -1.5, 1), await onScreen(page, -1, 1.2));
    await still(page);
    expect((await arcs()).map(Math.round).join() === '26,31,36' && !await square(), `an angle of another size has the arcs ${await arcs()}`);
    await page.key('z', 'ctrl');
    await still(page);
    expect(await square() && !(await arcs()).length, `after undoing, there is ${await square() ? 'a' : 'no'} square, and the arcs ${await arcs()}`);
    // The Angle tool makes such angles.
    await pick(page, 'Angle (point');
    for (const at of [[-1.5, 1], [1.5, 1], [1.5, -1]]) await page.click(...await onScreen(page, ...at));
    await page.untilDraft((list) => list.length === 8, 'an angle');
    expect(await style(8) === '{"square":true}', `a new angle has the style ${await style(8)}`);
  })],
  ['gives a slider a step, which it keeps whether dragged, typed or moved by the keys', (page) => watched(page, async () => {
    await lesson(page, []);
    const slider = () => page.evaluate(`JSON.parse(eng.parameters_json())[0]`), box = 'input[aria-label="Value of n"]';
    const shown = () => page.evaluate(`document.querySelector('${box}').value`);
    const plot = async (text) => {
      await pick(page, 'Function graph');
      await page.until(`!!document.querySelector('input[aria-label="Function formula"]')`, 'the formula bar');
      await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Function formula"]'); box.focus(); box.select(); })()`);
      await page.type(text);
      await page.key('Enter');
      await page.until(`!!document.querySelector('input[aria-label="Parameter n"]')`, 'the slider');
      await page.until(`document.getAnimations().every((a) => a.playState !== 'running')`, 'the slider to stay where it is');
    };
    await plot('n = 3, 1..10');
    expect((await slider()).step === undefined, 'a slider has a step nobody asked for');
    await slide(page, 'n', .43);
    expect(!Number.isInteger((await slider()).value), 'without a step the slider goes to whole numbers only');
    await plot('n = 3, 1..10, 1');
    expect((await slider()).step === 1 && (await slider()).value === 3, `the slider is ${JSON.stringify(await slider())}`);
    expect(await shown() === '3', `the slider says ${await shown()}`);
    for (const part of [.71, .13, .48, 1, 0]) {
      await slide(page, 'n', part);
      const { value } = await slider();
      expect(value === Math.round(1 + 9 * part) && await shown() === String(value), `at ${part} of its way the slider is at ${value} and says ${await shown()}`);
    }
    await page.evaluate(`document.querySelector('input[aria-label="Parameter n"]').focus()`);
    for (const [key, to] of [['ArrowRight', 2], ['ArrowRight', 3], ['ArrowLeft', 2], ['End', 10], ['ArrowRight', 10]]) {
      await page.key(key);
      expect((await slider()).value === to, `${key} takes the slider to ${(await slider()).value}`);
    }
    for (const [typed, to] of [['4.4', 4], ['4.2', 4], ['99', 10]]) {
      await page.evaluate(`document.querySelector('${box}').focus(); document.querySelector('${box}').select()`);
      await page.type(typed);
      await page.evaluate('document.activeElement.blur()');
      await page.until(`document.querySelector('${box}').value === '${to}'`, `${typed} to become ${to}`);
      const { value, max } = await slider();
      expect(value === to && max === 10, `typing ${typed} gives ${value} of ${max}`);
    }
    // Only the last place is left out where the range is no whole number of steps; and no tails.
    await plot('n = 0.3, 0..1, 0.1');
    expect(await shown() === '0.3', `three steps of 0.1 are written ${await shown()}`);
    await page.evaluate('document.activeElement.blur()');
    await page.key('z', 'ctrl');
    expect((await slider()).step === 1 && (await slider()).max === 10, 'the step before does not come back');
    await page.key('y', 'ctrl');
    expect((await slider()).step === .1, 'the step does not come again');
    // Two values typed alone keep the step and the ends.
    await plot('n = 0.52');
    expect((await slider()).value === .5 && (await slider()).step === .1, `n = 0.52 makes ${JSON.stringify(await slider())}`);
  })],
  ['moves points with the keys alone, one undo step for each time a key is held', (page) => watched(page, async () => {
    const layered = (object, layer) => ({ ...object, layer });
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file([
      { ...spot(1, -1, 0), label: 'A' }, layered(spot(2, 0, 1.5), 1), { ...spot(3, 0, -1), hidden: true }, { ...spot(4, 1, 0), label: 'D' }, { id: 5, kind: { type: 'segment', data: { start: 1, end: 4 } } },
      { id: 6, label: 'E', kind: { type: 'point_on', data: { curve: 5, parameter: .5 } } }, { id: 7, kind: { type: 'midpoint', data: { a: 1, b: 4 } } }, spot(8, 1.5, -1),
    ], { locked_layers: 2, constraints: [{ type: 'fixed', data: { point: 8, x: 1.5, y: -1 } }] }))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    await still(page);
    await page.evaluate(KEYBOARD);
    const place = async (id) => (await at(page, id)).map((v) => +v.toFixed(6));
    // In, from point to point of those that can be moved, and out again; and the way back.
    for (let k = 0; k < 60 && !await page.evaluate('onCanvas()'); k++) await page.key('Tab');
    const way = [await page.evaluate('chosen()')];
    for (let k = 0; k < 12 && await page.evaluate('onCanvas()'); k++) { await page.key('Tab'); way.push(await page.evaluate('chosen()')); }
    expect(way.join() === 'A,D,E,out', `Tab goes through ${way}`);
    const back = [];
    for (let k = 0; k < 3; k++) { await page.key('Tab', 'shift'); back.push(await page.evaluate('chosen()')); }
    expect(back.join() === 'E,D,A', `Shift and Tab go back through ${back}`);
    expect(await page.evaluate(`document.querySelector('.hint').textContent.startsWith('A · (−1.00, 0.00)') || document.querySelector('.hint').textContent.startsWith('A · (-1.00, 0.00)')`), 'the name and place of a point are not said');
    // Ten pixels, one with Shift, and what is built on the point follows.
    const scale = 52 * await page.evaluate(`parseInt(document.body.innerText.match(/(\\d+)%/)[1]) / 100`), near = (a, b) => Math.abs(a - b) < 1e-5;
    const settled = () => still(page);
    await page.key('ArrowUp'); await settled();
    let [x, y] = await place(1);
    expect(near(x, -1) && near(y, 10 / scale), `an arrow moves the point to ${x}, ${y}`);
    await page.key('ArrowLeft', 'shift'); await settled();
    [x, y] = await place(1);
    expect(near(x, -1 - 1 / scale) && near(y, 10 / scale), `an arrow with Shift moves the point to ${x}, ${y}`);
    await page.hold('ArrowRight', 12); await settled();
    [x, y] = await place(1);
    expect(near(x, -1 + 119 / scale), `twelve steps to the right lead to ${x}`);
    const said = await page.evaluate(`document.querySelector('.hint').textContent`);
    expect(said.includes(x.toFixed(2)), `after a move the line of hints says “${said}”`);
    // Undone one hold at a time.
    for (const [ax, ay] of [[-1 - 1 / scale, 10 / scale], [-1, 10 / scale], [-1, 0]]) {
      await page.key('z', 'ctrl'); await settled();
      [x, y] = await place(1);
      expect(near(x, ax) && near(y, ay), `undo leads to ${x}, ${y} instead of ${ax}, ${ay}`);
    }
    // A point on a segment runs along it, and not off its end.
    await page.key('Tab'); await page.key('Tab');
    expect(await page.evaluate('chosen()') === 'E', 'Tab does not go on after a move');
    await page.key('ArrowRight'); await settled();
    [x, y] = await place(6);
    expect(near(x, 10 / scale) && near(y, 0), `the point on the segment is at ${x}, ${y}`);
    await page.key('ArrowUp'); await settled();
    expect(near((await place(6))[1], 0), 'the point left its segment');
    await page.hold('ArrowRight', 40); await settled();
    expect(near((await place(6))[0], 1), 'the point does not stop at the end of its segment');
    // From node to node of the grid.
    await page.key('g');
    await page.key('Tab', 'shift');
    await page.key('ArrowRight'); await settled();
    expect((await place(4)).join() === '1.5,0', `on the grid the point goes to ${await place(4)}`);
    await page.key('ArrowDown', 'shift'); await settled();
    expect((await place(4)).join() === '1.5,-0.5', `on the grid the point goes to ${await place(4)}`);
    await page.key('g');
    // The selection goes as one; what is locked stays.
    await page.key('a', 'ctrl');
    const before = [await place(1), await place(4), await place(2)];
    await page.key('ArrowUp'); await settled();
    const after = [await place(1), await place(4), await place(2)];
    expect([0, 1].every((k) => near(after[k][0], before[k][0]) && near(after[k][1], before[k][1] + 10 / scale)) && after[2].join() === before[2].join(), `the selection went from ${before.join(' ')} to ${after.join(' ')}`);
    await page.key('z', 'ctrl'); await settled();
    expect((await place(4)).join() === before[1].join(), 'undo does not bring the selection back');
    // Keys in a field and on a slider are theirs.
    await page.key('Escape');
    await page.key('ArrowUp'); await settled();
    expect((await place(4)).join() === before[1].join(), 'an arrow moves something though nothing is selected');
  })],
  ['moves points of space with the keys, in the plane that faces the eye', (page) => watched(page, async () => {
    await page.load(link(page, 'space.json', '&embed=1&view=3d'));
    await opened(page);
    await page.evaluate(KEYBOARD);
    const place = (id) => page.evaluate(`[...eng.space_point(${id})]`);
    const way = [];
    for (let k = 0; k < 5; k++) { await page.key('Tab'); way.push(await page.evaluate('chosen()')); }
    expect(way.join() === 'F,P,Q,R,out', `Tab goes through ${way}`);
    for (let k = 0; k < 3; k++) await page.key('Tab', 'shift');
    const from = await place(1);
    await page.key('ArrowRight'); await still3d(page);
    const right = await place(1);
    await page.key('ArrowUp'); await still3d(page);
    const up = await place(1), one = right.map((v, i) => v - from[i]), two = up.map((v, i) => v - right[i]);
    const size = (v) => Math.hypot(...v), dot = one.reduce((sum, v, i) => sum + v * two[i], 0);
    expect(size(one) > .01 && Math.abs(size(one) - size(two)) < .02 * size(one) && Math.abs(dot) < .02 * size(one) ** 2, `the arrows move the point by ${one} and ${two}`);
    // To the right on the screen nothing goes up, and up goes up.
    expect(Math.abs(one[2]) < 1e-9 && two[2] > 0, `the arrows move the point by ${one} and ${two}`);
    expect(/^Point P · \(/.test(await page.evaluate('spoken()')), `a reader is told “${await page.evaluate('spoken()')}”`);
    // A point held on a sphere stays on it.
    await page.key('Tab'); await page.key('Tab');
    const [r0] = [await place(5)];
    await page.hold('ArrowLeft', 3); await still3d(page);
    const r1 = await place(5), away = (p) => Math.hypot(p[0] - 2, p[1] - 1, p[2] - 1);
    expect(size(r1.map((v, i) => v - r0[i])) > .01 && Math.abs(away(r1) - away(r0)) < 1e-6, `the point on the sphere went from ${r0} to ${r1}`);
    // A point of the figure on the floor stays on the floor.
    for (let k = 0; k < 3; k++) await page.key('Tab', 'shift');
    await page.key('ArrowUp'); await still3d(page);
    const f = await at(page, 1);
    expect(Math.hypot(f[0] + 1, f[1] + 1) > .01, `the point on the floor is at ${f}`);
  })],
  ['moves the points of an embedded figure with Tab, the arrows and Escape, and takes no other key', (page) => watched(page, async () => {
    await page.load(link(page, 'named.json', '&embed=1'));
    await opened(page);
    await page.evaluate(KEYBOARD);
    const before = await page.evaluate('eng.to_json()');
    const way = [];
    for (let k = 0; k < 4; k++) { await page.key('Tab'); way.push(await page.evaluate('chosen()')); }
    expect(way.join() === 'A,B,C,out', `Tab goes through ${way}`);
    await page.key('Tab', 'shift');
    expect(await page.evaluate('chosen()') === 'C' && /^C · \(/.test(await page.evaluate('spoken()')), `a reader is told “${await page.evaluate('spoken()')}”`);
    for (const key of ['Delete', 'g', 'p', 'Backspace']) await page.key(key);
    await page.key('d', 'ctrl');
    expect(await page.evaluate('eng.to_json()') === before, 'a shortcut works in the frame');
    await page.key('ArrowDown'); await still(page);
    const moved = await page.evaluate('eng.to_json()');
    expect(moved !== before, 'an arrow does not move the point');
    await page.key('z', 'ctrl'); await still(page);
    expect(await page.evaluate('eng.to_json()') === moved, 'undo works in the frame');
    // In a page that scrolls, the arrows are taken from it only while a point is selected.
    await page.load(`/around?frame=${encodeURIComponent(link(page, 'named.json', '&embed=1'))}`);
    await opened(page, 'frames[0]');
    const top = () => page.evaluate('Math.round(scrollY)'), third = () => page.evaluate('frames[0].eng.snapshot().objects[0].kind.data.position.y');
    const start = await third();
    await page.evaluate(`frames[0].focus()`);
    for (let k = 0; k < 9 && !await page.evaluate(`frames[0].document.activeElement?.classList.contains('geometry-canvas')`); k++) await page.key('Tab');
    await page.hold('ArrowDown', 4);
    await page.until(`frames[0].eng.snapshot().objects[0].kind.data.position.y < ${start} - .05`, 'the point to go down');
    expect(await top() === 0, 'the page scrolled while a point was moved');
    await page.key('Escape');
    await page.hold('ArrowDown', 6);
    await page.until('scrollY > 20', 'the page to scroll once nothing is selected');
  })],
  ['typesets the formulas of texts on the figure, and keeps up while a point is dragged', (page) => watched(page, () => inked(page, async () => {
    const text = (id, content, x, y, more = { live: true, math: true }) => ({ id, kind: { type: 'text', data: { content, position: { x, y }, ...more } } });
    await lesson(page, [
      { ...spot(1, -3, 2), label: 'A' }, { ...spot(2, -3, -1), label: 'B' }, { ...spot(3, 1, -1), label: 'C' },
      text(4, '$a^2 = \\val{BC^2:2}$', 1.5, 1.5), text(5, '$\\frac{BC}{\\sin A} = \\val{BC/sin(∠BAC):2}$', 1.5, 0), text(6, 'Cost: $5 and $7', 1.5, -2, {}),
    ]);
    await page.until(`!!words['16.00'] && !!words['5.00'] && !!words['Cost: $5 and $7']`, 'the formulas and the old text');
    expect(!await page.evaluate(`Object.keys(words).some((w) => /[\\\\]|\\$a/.test(w))`), 'LaTeX is written on the canvas');
    // Dragged, the numbers are those of the moment in every frame, and the formula is not set again for each of them.
    await page.evaluate(`(() => {
      window.wrote = []; window.racks = 0;
      const { fillText } = CanvasRenderingContext2D.prototype;
      let now = null;
      CanvasRenderingContext2D.prototype.fillText = function (text, ...more) {
        if (/^\\d+\\.\\d\\d$/.test(text)) {
          if (now !== document.timeline.currentTime) { now = document.timeline.currentTime; wrote.push({ said: eng.live_texts().match(/\\d+\\.\\d\\d(?=})/g), wrote: [] }); }
          wrote.at(-1).wrote.push(text);
        }
        return fillText.call(this, text, ...more);
      };
      new MutationObserver((list) => { for (const m of list) if ([...m.addedNodes].some((n) => n.classList?.contains('katex'))) racks += 1; }).observe(document.body, { childList: true, subtree: true });
    })()`);
    // The old text stands half a unit to the right of the corner C and one below it.
    const c = await page.evaluate(`(() => { const { x, y } = words['Cost: $5 and $7'], scale = 52 * parseInt(document.body.innerText.match(/(\\d+)%/)[1]) / 100; return [x - 6 - scale / 2, y + 12 - scale]; })()`), to = [c[0] + 90, c[1] + 16];
    const mouse = (type, k) => page.send('Input.dispatchMouseEvent', { type, x: c[0] + (to[0] - c[0]) * k / 10, y: c[1] + (to[1] - c[1]) * k / 10, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 });
    await mouse('mousePressed', 0);
    for (let k = 1; k <= 10; k++) {
      const before = await page.evaluate('wrote.at(-1)?.wrote[0]');
      await mouse('mouseMoved', k);
      await page.until(`wrote.length && wrote.at(-1).wrote[0] !== ${JSON.stringify(before)}`, `another number than ${before} at step ${k}`);
    }
    await mouse('mouseReleased', 10);
    await still(page);
    const seen = await page.evaluate(`({ wrote, racks })`);
    for (const frame of seen.wrote) expect(frame.wrote.every((w, i) => w === frame.said[i % 2]), `a picture says ${frame.wrote} while it is ${frame.said}`);
    expect(seen.racks <= 6, `the formulas were set ${seen.racks} times`);
    // It is taken by its place on the figure, like other texts. A wrong formula shows as typed, and Properties says why.
    await page.evaluate('words = {}');
    await page.click(...to);
    await page.until(`!!words.s && !!words.n`, 'the sine to be drawn again');
    await page.click(...await page.evaluate(`[words.n.x, words.n.y - 4]`));
    await page.until(`document.querySelector('textarea[aria-label="Words of the text"]')?.value.startsWith('$\\\\frac')`, 'the formula to be selected');
    const write = (words) => page.evaluate(`(() => { const box = document.querySelector('textarea[aria-label="Words of the text"]'); box.value = ${JSON.stringify(words)}; box.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await write('so $\\frac{a$');
    await page.until(`/A formula cannot be read: ./.test(document.querySelector('.text-note').textContent) && !!words['$\\\\frac{a$']`, 'the reason and the words as typed');
    await write('$\\frac{1}{\\val{QQ}}$');
    await page.until(`document.querySelector('.text-note').textContent.includes('there is nothing called QQ') && !!words['?']`, 'the value that is missing');
    await write('\\$5, $\\sqrt{\\val{BC}}$');
    await page.until(`!!words['$5, '] && !document.querySelector('.text-problem')`, 'a dollar sign and a root');
    // Another name goes into the values.
    await page.evaluate(`eng.set_label(3, 'K')`);
    expect(await page.evaluate(`eng.snapshot().objects[4].kind.data.content`) === '\\$5, $\\sqrt{\\val{BK}}$', 'the new name is not in the formula');
  }))],
  ['saves formulas in every picture, and typesets them in the corner of the 3D view', (page) => watched(page, async () => {
    const text = (id, content, x, y, more = { live: true, math: true }) => ({ id, kind: { type: 'text', data: { content, position: { x, y }, ...more } } });
    await lesson(page, [{ ...spot(1, -3, -1), label: 'B' }, { ...spot(2, 2, -1), label: 'C' }, text(3, 'so $a^2 = \\val{BC^2:2}$ and $\\sqrt{\\frac{a}{b}}$', -2, 1)]);
    await page.evaluate(`(() => { window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { if (!/font|javascript/.test(blob.type)) blob.arrayBuffer().then((bytes) => saved.push({ type: blob.type, text: new TextDecoder('latin1').decode(bytes), utf: new TextDecoder().decode(bytes) })); return make(blob); }; })()`);
    const save = async (name, type) => {
      await page.evaluate('saved = []');
      await pick(page, `Export ${name}`);
      await page.until(`saved.some((f) => f.type.startsWith('${type}'))`, `the ${name}`);
      return page.evaluate(`saved.find((f) => f.type.startsWith('${type}'))`);
    };
    const svg = (await save('SVG', 'image/svg')).utf;
    const paths = svg.split('<path d="').length;
    expect(svg.includes('>so</text>') || svg.includes('>so </text>'), 'the words are not in the SVG');
    expect(paths === 9 && !svg.includes('$') && !svg.includes('\\'), `the formula is not drawn in the SVG: ${paths} outlines`);
    const tex = (await save('TikZ', 'text/x-tex')).utf;
    expect(tex.includes('so $a^2 = {25.00}$ and $\\sqrt{\\frac{a}{b}}$'), 'the formula is not in the TikZ');
    const pdf = (await save('PDF', 'application/pdf')).text;
    expect(pdf.split(' c\n').length > 60 && !pdf.includes('sqrt'), 'the formula is not drawn in the PDF');
    expect((await save('PNG', 'image/png')).text.slice(1, 4) === 'PNG', 'no PNG');
    // In a frame KaTeX is only fetched for a figure with a formula.
    const fetched = () => page.evaluate(`performance.getEntriesByType('resource').some((r) => /katex/i.test(r.name))`);
    for (const [figure, wanted] of [['octant.json', false], ['octant-formula.json', true]]) {
      await page.load(link(page, figure, '&embed=1&view=3d'));
      await page.until(`!!window.eng && !!document.querySelector('.globe-words')`, 'the text in the corner');
      await still3d(page);
      expect(await fetched() === wanted, `KaTeX was ${wanted ? 'not ' : ''}fetched for ${figure}`);
    }
    const drawn = await page.evaluate(`(() => { const c = document.querySelector('.globe-words canvas'), { data } = c.getContext('2d').getImageData(0, 0, c.width, c.height); let n = 0; for (let i = 3; i < data.length; i += 4) if (data[i] > 60) n += 1; return { n, h: c.clientHeight, words: c.textContent }; })()`);
    expect(drawn.n > 100 && drawn.h > 24 && drawn.words === '(A + B + C)/2 = 135°', `the corner has ${JSON.stringify(drawn)}`);
  })],
  ['builds a cylinder, a cone, a frustum and a solid of revolution, measures them and puts a point on one', (page) => inked(page, async () => {
    // The centres of the bases, and a point that keeps the view as large as it is.
    const places = [[0, 0, 0, 'O'], [0, 0, 5, 'T'], [5, -5, 0, 'E']];
    await page.load('/empty');
    const points = places.map(([x, y, z, label], i) => ({ id: i + 1, label, kind: { type: 'point', data: { position: { x, y, z } } } }));
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(file([], { solids: points, next_solid_id: 4, parameters: [{ name: 'r', value: 2, min: -1, max: 3 }] }))})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    if (!await page.evaluate(`!!document.querySelector('.app-shell.mode-3d')`)) await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!words.O && !!words.T && !!words.E`, 'the points in space');
    await still3d(page);
    const spots = await page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(); return Object.fromEntries(Object.entries(words).map(([name, { x, y }]) => [name, [b.x + x - 9, b.y + y + 9]])); })()`);
    const last = async (count, what) => { await page.until(`JSON.parse(eng.solids_json()).length === ${count}`, what); await still3d(page); return page.evaluate('JSON.parse(eng.solids_json()).at(-1)'); };
    const write = (label, text) => page.evaluate(`(() => { const input = document.querySelector('input[aria-label^="${label}"]'); input.value = '${text}'; input.dispatchEvent(new Event('input', { bubbles: true })); input.blur(); })()`);
    const side = [(spots.O[0] + spots.T[0]) / 2 + 12, (spots.O[1] + spots.T[1]) / 2];
    const measured = async (quantity, count, value) => {
      await page.evaluate('words = {}');
      await pick(page, `Measure ${quantity}`);
      await page.click(...side);
      await last(count, `the ${quantity}`);
      await page.until(`!!words['${value}']`, `the ${quantity} ${value}`);
      await page.key('z', 'ctrl');
      await last(count - 1, `the ${quantity} to be undone`);
    };
    // V = πr²h and S = 2πr² + 2πrh for r = 2 and h = 5, then the cone and the frustum on the same axis.
    for (const [tool, boxes, volume, area, radii] of [
      ['Cylinder', [['Radius of the base', 'r']], '62.832', '87.965', ['r', 'r']],
      ['Cone with a base', [['Radius of the base', 'r']], '20.944', '46.402', ['r', undefined]],
      ['Frustum of a cone', [['Radius of the base', 'r'], ['Radius of the other base', '1']], '36.652', '63.765', ['r', undefined]],
    ]) {
      await pick(page, tool);
      for (const [label, text] of boxes) { await page.until(`!!document.querySelector('input[aria-label^="${label}"]')`, label); await write(label, text); }
      await page.click(...spots.O);
      await page.click(...spots.T);
      const { kind } = await last(4, tool);
      expect(kind.type === 'frustum' && kind.data.by === radii[0] && kind.data.top_by === radii[1] && kind.data.radius === 2, JSON.stringify(kind));
      await measured('volume', 5, volume);
      await measured('area', 5, area);
      if (tool !== 'Frustum of a cone') { await page.key('z', 'ctrl'); await last(3, 'the solid to be undone'); }
    }
    // A point is put on it where the pointer is, and stays on it when the slider makes it thinner.
    await page.key('Escape');
    await page.key('p');
    await page.click(...side);
    const on = await last(5, 'the point on the frustum');
    expect(on.kind.type === 'point_on' && on.kind.data.object === 4, JSON.stringify(on));
    const off = `(() => { const [x, y, z] = eng.space_point(5), r = eng.snapshot().parameters[0].value; return Math.abs(Math.hypot(x, y) - (r + (1 - r) * z / 5)); })()`;
    expect(await page.evaluate(off) < 1e-6, 'the point is not on the frustum');
    await slide(page, 'r', .5);
    await page.until(`eng.snapshot().parameters[0].value === 1`, 'the slider at 1');
    expect(await page.evaluate(off) < 1e-6, 'the point left the frustum');
    // A negative radius makes no solid: it goes, and the view says why.
    await slide(page, 'r', 0);
    await page.until(`document.querySelector('.hint3d')?.textContent.includes('Frustum #4 is not drawn: a radius has to be')`, 'the reason');
    await slide(page, 'r', 1);
    await page.until(`!document.querySelector('.hint3d')?.textContent.includes('not drawn')`, 'the frustum to be back');
    // A graph is turned from its boxes. One that has no value on the way is refused.
    await pick(page, 'Solid of revolution about Ox');
    await page.until(`!!document.querySelector('input[aria-label^="Function whose graph"]')`, 'the boxes of the graph');
    await write('Function whose graph', 'ln(x)');
    await page.press('.turning button');
    await page.until(`document.querySelector('.hint3d')?.textContent.includes('no value at x = 0')`, 'the refusal');
    await write('Function whose graph', 'sqrt(x)');
    await write('By how many degrees', '90 r');
    await page.press('.turning button');
    const { id, kind } = await last(6, 'the solid of revolution');
    expect(kind.type === 'revolution' && kind.data.by === '90 r' && kind.data.degrees === 270 && !kind.data.to_by && kind.data.to === 4, JSON.stringify(kind));
    const V = await page.evaluate(`eng.add_solid(JSON.stringify({ type: 'measure', data: { quantity: 'volume', targets: [${id}] } })), JSON.parse(eng.space_json()).items.at(-1).label`);
    expect(Math.abs(V - 6 * Math.PI) < 1e-3, `its volume is ${V}`);
  })],
  ['shows round solids with their hidden lines from every side, and saves them in every format', (page) => watched(page, async () => {
    await page.load(link(page, 'round.json', '&embed=1&view=3d'));
    await page.until(`!!window.eng && !!document.querySelector('canvas.space3d.visible')`, 'the figure');
    await still3d(page);
    // Seen from any place, each line that is drawn begins and ends on the solid, and some are hidden.
    const seen = await page.evaluate(`[[30, 5, 12], [-20, 25, 9], [4, -30, -14], [0.1, 0.1, 60]].map(([x, y, z]) => { const n = eng.space_edges(x, y, z); const kinds = new Map(); for (let i = 0; i < n.length; i += 3 + 3 * n[i + 2]) { const k = kinds.get(n[i]) ?? [0, 0]; k[n[i + 1]]++; kinds.set(n[i], k); } return [...kinds.values()]; })`);
    for (const solids of seen) expect(solids.length === 2 && solids.every(([shown]) => shown > 0), JSON.stringify(seen));
    expect(seen.slice(0, 2).every((solids) => solids.every(([, hidden]) => hidden > 0)), `nothing is hidden: ${JSON.stringify(seen)}`);
    // The slider that turns the graph reshapes the solid without a refit of the view.
    const faces = `JSON.parse(eng.space_json()).items.length && eng.space_lines().length`;
    const whole = await page.evaluate(faces);
    await slide(page, 't', .25);
    await page.until(`${faces} < ${whole}`, 'a quarter of the turn');
    // In the app the view is saved, its hidden lines dashed.
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(FIGURES['round.json']())})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    if (!await page.evaluate(`!!document.querySelector('.app-shell.mode-3d')`)) await page.press('button[aria-label="Switch to 3D"]');
    await still3d(page);
    await page.evaluate(`(() => { window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { if (!/font|javascript/.test(blob.type)) blob.arrayBuffer().then((bytes) => saved.push({ type: blob.type, text: new TextDecoder('latin1').decode(bytes) })); return make(blob); }; })()`);
    for (const [name, type, parts] of [['SVG', 'image/svg', ['stroke-dasharray', '<path d="M', '>S</text>']], ['PDF', 'application/pdf', ['%PDF', ' 0 d\n', '(S) Tj', '\nf\nQ']], ['TikZ', 'text/x-tex', ['dash pattern', 'nonzero rule', '{S}']], ['PNG', 'image/png', ['PNG']]]) {
      await page.evaluate('saved = []');
      await pick(page, `Export ${name}`);
      await page.until(`saved.some((f) => f.type.startsWith('${type}'))`, `the ${name}`);
      const { text } = await page.evaluate(`saved.find((f) => f.type.startsWith('${type}'))`);
      for (const part of parts) expect(text.includes(part), `${JSON.stringify(part)} is not in the ${name}: ${text.slice(0, 300)}`);
    }
  })],
  ['writes what is measured in space into a text, as it is dragged and renamed', (page) => inked(page, async () => {
    const corner = (path) => `document.querySelector('.globe-words')?.textContent${path}`;
    await page.load('/empty');
    await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(FIGURES['cube.json']())})`);
    await page.load('/');
    await page.press('button.origin');
    await page.until(`!document.querySelector('.landing') && !!window.eng`, 'the canvas');
    if (!await page.evaluate(`!!document.querySelector('.app-shell.mode-3d')`)) await page.press('button[aria-label="Switch to 3D"]');
    await page.until(corner(`.includes("AC' = 3.464, ∠(d, P) = 35.264°") && ${corner(".includes(\"V = 8, d(C', P) = 2\")")}`), 'the numbers of the cube');
    await still3d(page);
    // Dragged, the corner says in every frame what the figure measures then.
    const spot = await page.evaluate(`(() => { const b = document.querySelector('canvas.space3d').getBoundingClientRect(), { x, y } = words["C'"]; return [b.x + x - 9, b.y + y + 9]; })()`);
    await page.evaluate(`(() => { window.seen = new Set(); window.wrong = []; const look = () => { const said = ${corner('.match(/= ([\\d.]+), ∠/)?.[1]')}, [x, y, z] = eng.space_point(5); if (said !== undefined) { seen.add(said); if (Math.abs(said - Math.hypot(x, y, z)) > 6e-4) wrong.push([said, Math.hypot(x, y, z)]); } window.looking = requestAnimationFrame(look); }; look(); })()`);
    await page.drag(spot, [spot[0] + 60, spot[1] + 30]);
    await page.until(`seen.size > 3`, 'the number to change on the way');
    await still3d(page);
    const { wrong, seen } = await page.evaluate(`(cancelAnimationFrame(looking), { wrong, seen: seen.size })`);
    expect(!wrong.length, `the text says ${JSON.stringify(wrong[0])} in one of ${seen} numbers`);
    await page.key('z', 'ctrl');
    await page.until(corner(`.includes("AC' = 3.464")`), 'the drag to be undone');
    // Another name goes into the text, and back out of it.
    const written = `eng.snapshot().objects[0].kind.data.content`;
    await page.evaluate(`words = {}`);
    await page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: spot[0], y: spot[1], button: 'right', buttons: 2, clickCount: 1 });
    await page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: spot[0], y: spot[1], button: 'right', buttons: 0, clickCount: 1 });
    await page.press('[role="menuitem"]', 'Rename…');
    await page.until(`document.activeElement?.tagName === 'INPUT'`, 'the box for the name');
    await page.evaluate(`document.activeElement.select()`);
    await page.type('S');
    await page.key('Enter');
    await page.until(`${written}.startsWith("AC' = {AS:3}, ∠(d, P) = {angle(d, P):3}") && ${written}.includes('{distance(S, P)}')`, 'the new name in the text');
    await page.until(corner(`.includes("AC' = 3.464")`), 'the same numbers');
    await page.key('z', 'ctrl');
    await page.until(`${written}.includes("{AC':3}")`, 'the old name back in the text');
    // The picture that is saved has the numbers.
    await page.evaluate(`window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { blob.text().then((text) => window.saved.push(text)); return make(blob); }`);
    await pick(page, 'Export SVG');
    await page.until(`saved.some((text) => text.includes('35.264°'))`, 'the SVG with the angle');
    await pick(page, 'Export TikZ');
    await page.until(`saved.some((text) => text.includes('tikzpicture') && text.includes('35.264'))`, 'the TikZ with the angle');
    // On the plane the same words are in the figure, and Properties says why there is a question mark.
    await page.press('button[aria-label="Switch to 2D"]');
    await still(page);
    await page.until(`Object.keys(words).some((w) => w.includes('35.264°'))`, 'the text on the plane');
    // It is where it was drawn: the plane is as large as before, not the size it had on its way back from the 3D view.
    await page.click(...await page.evaluate(`(() => { const [, { x, y }] = Object.entries(words).find(([w]) => w.includes('35.264°')); return [x + 6, y - 4]; })()`));
    await page.until(`!!document.querySelector('textarea[aria-label="Words of the text"]')`, 'the text to be selected');
    await page.evaluate(`(() => { const box = document.querySelector('textarea[aria-label="Words of the text"]'); box.value = '{area(d)}'; box.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await page.until(`document.querySelector('.text-note').textContent.includes('d has no area')`, 'the reason');
  })],
  ['shows the measures of space in an embedded figure', (page) => watched(page, async () => {
    for (const bg of ['191919', 'fcfdff']) {
      await page.load(link(page, 'cube.json', `&embed=1&view=3d&bg=${bg}`));
      await page.until(`document.querySelector('.globe-words')?.textContent.includes('∠(d, P) = 35.264°')`, `the numbers on ${bg}`);
    }
  })],
  ['goes by the name a function is written with, and plots its derivatives and its integral', (page) => watched(page, async () => {
    await lesson(page, [spot(1, -3, 1)]);
    await pick(page, 'Function graph');
    await page.until(`!!document.querySelector('input[aria-label="Function formula"]')`, 'the formula bar');
    const write = async (text) => {
      await page.evaluate(`(() => { const box = document.querySelector('input[aria-label="Function formula"]'); box.focus(); box.select(); })()`);
      await page.type(text);
    };
    const plot = async (text, count) => {
      await write(text);
      await page.key('Enter');
      await page.until(`eng.snapshot().objects.length === ${count}`, text);
    };
    await write("f'(x)");
    await page.until(`document.querySelector('.formula-error')?.textContent.includes("unknown name 'f'")`, 'f to be missed');
    await plot('f(x) = x^2', 2);
    await plot("f'(x)", 3);
    await plot('integral(f, 0, x)', 4);
    await plot("g(x) = |x|", 5);
    await plot("g'(x)", 6);
    const values = (id, x) => page.evaluate(`eng.function_samples(${id}, ${x}, ${x} + 1, 2)[1]`);
    expect(await page.evaluate(`eng.snapshot().objects[1].label`) === 'f', 'the graph has no name');
    expect(await values(3, 3) === 6 && Math.abs(await values(4, 3) - 9) < 1e-9, `f'(3) is ${await values(3, 3)} and the integral ${await values(4, 3)}`);
    expect(await values(6, -2) === -1 && await values(6, 2) === 1 && await page.evaluate(`Number.isNaN(eng.function_samples(6, 0, 1, 2)[1])`), 'the derivative of |x| has no break at 0');
    await write('h(x) = h\'(x) + 1');
    await page.until(`document.querySelector('.formula-error')?.textContent.includes('cannot be made from itself')`, 'the circle to be refused');
    // Another name of f is taken over by what calls it.
    await page.key('Escape');
    await page.evaluate(`eng.set_label(2, 'q')`);
    expect(await page.evaluate(`eng.snapshot().objects[3].kind.data.expression`) === 'integral(q, 0, x)', 'the integral still calls f');
  })],
  ['makes the region under a graph, and counts it as an integral, an area and a sum', (page) => inked(page, async () => {
    await lesson(page, [{ id: 1, label: 'f', kind: { type: 'function', data: { expression: 'f(x) = x^2' } } }, { ...spot(2, 3, -3), label: 'B' }, { id: 3, label: 'g', kind: { type: 'function', data: { expression: 'x + 1' } } }, { ...spot(4, -3, 3), label: 'C' }], [{ name: 'n', value: 6, min: 1, max: 12, step: 1 }]);
    const says = (text, what = text) => page.until(`Object.keys(words).includes(${JSON.stringify(text)})`, what);
    const choose = (label, value) => page.evaluate(`(() => { const box = document.querySelector('[aria-label="${label}"]'); box.value = ${JSON.stringify(value)}; box.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    const press = (label) => page.evaluate(`document.querySelector('button[aria-label="${label}"]').click()`);
    const tool = 'Region under a graph';
    // From a number to a point: the region follows the point.
    await pick(page, tool);
    await page.click(...await onScreen(page, 1, -2.5));
    expect(await page.evaluate(`document.body.innerText.includes('Click a graph where the region begins')`), 'an empty place began a region');
    await page.click(...await onScreen(page, 0, 0));
    await page.click(...await onScreen(page, 3, -3));
    await says('integral = 9');
    expect(await page.evaluate(`JSON.stringify(eng.snapshot().objects.at(-1).kind.data)`) === JSON.stringify({ function: 1, from: '0', to: 'x(B)', refs: [['B', 2]] }), 'the ends are not 0 and x(B)');
    await page.key('v');
    // Its strips, as many as the slider says.
    await page.click(...await onScreen(page, 2.5, 1.5));
    await page.until(`!!document.querySelector('select[aria-label="Sum of strips"]')`, 'the properties of the region');
    await choose('Sum of strips', 'lower');
    await says('lower sum (n = 6) = 6.875');
    await choose('Sum of strips', 'upper');
    await says('upper sum (n = 6) = 11.38');
    await choose('Number of strips: a number or a slider', 'n');
    await slide(page, 'n', 0);
    await says('upper sum (n = 1) = 27');
    // The old strips cross over into the new ones.
    await page.evaluate(`(() => { window.shades = new Set(); const seen = () => { shades.add(${drawn()}.toDataURL()); if (shades.size < 5) requestAnimationFrame(seen); }; seen(); })()`);
    await slide(page, 'n', 1);
    await says('upper sum (n = 12) = 10.16');
    await page.until('shades.size === 5', 'the strips to turn into others');
    // The heights are taken where one says: at one place of every strip, at another on each, or anywhere.
    await choose('Number of strips: a number or a slider', '3');
    await choose('Sum of strips', 'point');
    const XI = 'Where ξ is in its strip, from 0 to 1';
    await page.until(`!!document.querySelector('[aria-label="${XI}"]')`, 'the place of ξ');
    await choose(XI, '1');
    await says('sum at chosen points (n = 3) = 14');
    await choose(XI, 'if(i == 1, 1, 0)');
    await says('sum at chosen points (n = 3) = 6');
    const chosen = await page.evaluate(`(() => { const f = eng.graph_area(5, -5, -5, 5, 10, 400), end = f.length - 2; let i = end; while (i > 1 && !Number.isNaN(f[i - 2])) i -= 2; return [...f.slice(i, end)].join(); })()`);
    expect(chosen === '1,1,1,1,2,4', `the places are ${chosen}`);
    await page.evaluate('words = {}');
    await press('Choose every ξ at random');
    await page.until(`Object.keys(words).some((w) => /n = 3\\) = (?!14$|6$)/.test(w))`, 'other places');
    await choose(XI, '2');
    await page.until(`document.querySelector('.text-problem')?.textContent.includes('from 0, its left end, to 1')`, 'the reason why there is no sum');
    await choose('Sum of strips', 'upper');
    await choose('Number of strips: a number or a slider', 'n');
    await says('upper sum (n = 12) = 10.16');
    // A number that cannot be read is put back, and one that is no number says why.
    await choose('Number of strips: a number or a slider', 'x + 1');
    await page.until(`document.querySelector('[aria-label="Number of strips: a number or a slider"]').value === 'n'`, 'the slider to be put back');
    await choose('Sum of strips', '');
    await choose('From: a number, a slider or x(A)', '-3');
    await says('integral = 18');
    await page.evaluate('words = {}');
    await page.drag(await onScreen(page, 3, -3), await onScreen(page, 0, -3));
    await says('integral = 9', 'the region to follow B');
    // The second click on another graph makes it the region between the two.
    await pick(page, tool);
    await page.click(...await onScreen(page, -1, 1));
    await page.click(...await onScreen(page, 2, 3));
    await page.until(`eng.snapshot().objects.length === 6 && eng.snapshot().objects[5].kind.data.other === 3`, 'the region between the graphs');
    await page.until(`!!document.querySelector('[aria-label="Number of the region"]')`, 'its properties');
    await says('integral = −1.5');
    await press('Number of the region');
    await says('area = 2.227');
    await press('Number on canvas');
    await still(page);
    await page.evaluate('words = {}');
    await page.key('v');
    await page.drag(await onScreen(page, 0, -3), await onScreen(page, 1, -3));
    await page.until(`Object.keys(words).some((w) => w.startsWith('integral = 9.33'))`, 'the region to grow');
    expect(!await page.evaluate(`Object.keys(words).some((w) => w.startsWith('area'))`), 'the number is still on the canvas');
    // Without f there is nothing under it.
    await page.click(...await onScreen(page, -1.5, 2.25));
    await page.key('Delete');
    await page.until(`eng.snapshot().objects.length === 3`, 'the regions to go with their graph');
    await page.key('z', 'ctrl');
    await page.until(`eng.snapshot().objects.length === 6`, 'the figure to come back');
  })],
  ['shows a region with its sum on every ground, and saves it in every picture', (page) => inked(page, async () => {
    for (const theme of ['space', 'manim']) for (const bg of ['191919', 'fcfdff']) {
      await page.load(link(page, 'area.json', `&embed=1&theme=${theme}&bg=${bg}`));
      await page.until(`['S: upper sum (n = 6) = 11.38', 'T: area = 2.5', 'S is 11.375'].every((w) => w in words)`, `the numbers in ${theme} on ${bg}`);
      await opened(page);
      // Above the axis and below it there are two colours, and neither is the ground.
      const inks = await page.evaluate(`(() => {
        const c = ${drawn()}, box = c.getBoundingClientRect(), part = c.width / box.width, { x, y } = words['T: area = 2.5'];
        const image = c.getContext('2d').getImageData(0, 0, c.width, c.height).data, seen = {};
        for (let i = 0; i < image.length; i += 4) if (image[i + 3]) { const key = [image[i], image[i + 1], image[i + 2]].map((v) => v >> 3).join(); seen[key] = (seen[key] ?? 0) + 1; }
        return Object.values(seen).filter((n) => n > 1500 * part * part).length;
      })()`);
      expect(inks >= 2, `${inks} fills in ${theme} on ${bg}`);
    }
    await page.load(link(page, 'area.json'));
    await opened(page);
    await page.evaluate(`(() => { window.saved = []; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = (blob) => { if (/svg|tex|pdf|json/.test(blob.type)) void blob.text().then((text) => saved.push(text)); return make(blob); }; })()`);
    for (const [name, sign] of [['SVG', '</svg>'], ['TikZ', 'tikzpicture'], ['PDF', '%PDF']]) {
      await page.evaluate('saved.length = 0');
      await pick(page, `Export ${name}`);
      await page.until(`saved.some((text) => text.includes('${sign}'))`, name);
      const text = await page.evaluate(`saved.find((text) => text.includes('${sign}'))`);
      if (name !== 'PDF') for (const part of ['upper sum (n = 6) = 11.38', 'area = 2.5', '11.375', name === 'SVG' ? 'fill="#fc6255"' : 'fill opacity=0.22']) expect(text.includes(part), `the ${name} has no ${part}`);
    }
  })],
  ['copies no layer onto the canvas while it zooms, and fills no gradient there', async (page) => {
    // Firefox draws the canvas on the processor when a gradient is filled in every frame, and then waits 20 ms for each layer copied onto it.
    const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `{
      const real = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, options) {
        const context = real.call(this, kind, kind === 'webgl2' ? { ...options, failIfMajorPerformanceCaveat: false } : options);
        if (kind === 'webgl2' && context) layers.push(this);
        return context;
      };
      window.layers = [];
      Object.defineProperty(window, 'layer', { get: () => layers.findLast((canvas) => canvas.isConnected) });
    }` });
    try {
      const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
      const draft = JSON.stringify({ schema_version: 2, next_id: 5, metadata: {}, objects: [point(1, -2, -1), point(2, 2, -1), point(3, 0, 2), { id: 4, kind: { type: 'polygon', data: { vertices: [1, 2, 3] } } }] });
      await page.load('/empty');
      await page.evaluate(`localStorage.clear(); localStorage.setItem('pnm-autosave', ${JSON.stringify(draft)})`);
      await page.load('/');
      await page.press('button.origin');
      await page.until(`!document.querySelector('.landing')`, 'the canvas');
      await still(page);
      expect(await page.evaluate(`!!window.layer?.isConnected`), 'the WebGL layer is not on the page');
      await page.evaluate(`{
        window.seen = { frames: 0, copies: 0, gradients: 0 };
        const { drawImage, clearRect, fill, fillRect, stroke } = CanvasRenderingContext2D.prototype, C = CanvasRenderingContext2D.prototype;
        const ours = (context) => context.canvas.matches('.geometry-canvas, .layer');
        C.drawImage = function (source, ...a) { if (ours(this) && source === window.layer) seen.copies++; return drawImage.call(this, source, ...a); };
        C.clearRect = function (...a) { if (this.canvas.matches('.geometry-canvas')) seen.frames++; return clearRect.apply(this, a); };
        for (const [name, own, style] of [['fill', fill, 'fillStyle'], ['fillRect', fillRect, 'fillStyle'], ['stroke', stroke, 'strokeStyle']]) {
          C[name] = function (...a) { if (ours(this) && this[style] instanceof CanvasGradient) seen.gradients++; return own.apply(this, a); };
        }
      }`);
      for (const deltaY of [-120, -120, 120]) await page.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: 640, y: 400, deltaX: 0, deltaY });
      await page.until('seen.frames > 5', 'the zoom to be drawn');
      const { copies, gradients } = await page.evaluate('seen');
      expect(!copies && !gradients, `${copies} copies of the layer and ${gradients} fills with a gradient`);
    } finally {
      await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
  }],
  ['sweeps a circle as the engine arrives, closes it when the app is ready, and shrinks it into the origin', async (page) => {
    // Every frame in which the circle is to be seen, and where it ends.
    const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `{
      window.seen = [];
      const place = (node) => { const box = node.getBoundingClientRect(); return { x: box.x + box.width / 2, y: box.y + box.height / 2, width: box.width }; };
      const look = () => {
        requestAnimationFrame(look);
        const circle = document.getElementById('loading'), origin = document.querySelector('button.origin'), sweep = circle?.querySelector('.sweep');
        if (!circle?.getClientRects().length) return;
        const closing = circle.className === 'closing';
        seen.push({ part: 1 - parseFloat(getComputedStyle(sweep).strokeDashoffset), closing, ready: !!origin && !origin.disabled });
        if (!closing || window.end) return;
        const [shrink] = sweep.getAnimations();
        shrink.currentTime = shrink.effect.getComputedTiming().endTime - 1;
        window.end = { ring: place(sweep), origin: place(origin), dot: origin.firstElementChild.offsetWidth };
        shrink.currentTime = 0;
      };
      requestAnimationFrame(look);
    }` });
    const landed = `!document.getElementById('loading') && !!document.querySelector('button.origin')`;
    try {
      await page.load('/empty');
      await page.evaluate('localStorage.clear()');
      traffic.asked.length = 0;
      let arrive;
      traffic.hold = new Promise((done) => { arrive = done; });
      await page.send('Page.navigate', { url: `${page.origin}/` });
      await page.until(`window.seen?.at(-1)?.part > .4`, 'the circle to be swept as far as the engine has come');
      const early = await page.evaluate('seen');
      expect(early.every((frame) => frame.part < .5 && !frame.closing), `the circle is ahead of the engine: ${JSON.stringify(early.at(-1))}`);
      arrive();
      await page.until(landed, 'the landing page');
      const { seen, end } = await page.evaluate('({ seen, end })');
      const back = seen.findIndex((frame, i) => i > 0 && frame.part < seen[i - 1].part);
      expect(back < 0, `the sweep goes back: ${JSON.stringify(seen.slice(back - 1, back + 1))}`);
      const wrong = seen.find((frame) => (frame.closing ? frame.part < 1 || !frame.ready : frame.part >= 1));
      expect(!wrong, `the circle is closed though the app is not ready, or not closed as it shrinks: ${JSON.stringify(wrong)}`);
      expect(Math.hypot(end.ring.x - end.origin.x, end.ring.y - end.origin.y) < 1 && Math.abs(end.ring.width - end.dot) < 4, `the circle does not end as the dot at the origin: ${JSON.stringify(end)}`);
      const engine = traffic.asked.filter((url) => url.startsWith('/wasm/')).sort();
      expect(engine.length === 2 && /^\/wasm\/pnm_core\.js\?v=([0-9a-f]{12}) \/wasm\/pnm_core_bg\.wasm\?v=\1$/.test(engine.join(' ')), `the engine was not fetched once, with one hash: ${engine}`);

      traffic.hold = null;
      await page.load('/');
      await page.until(`!!document.querySelector('button.origin:not(:disabled)')`, 'the landing page');
      expect(await page.evaluate('location.search === "?skip" && seen.length === 0'), 'the circle is seen though it is skipped');

      // The line is cut half way.
      let cut;
      traffic.hold = new Promise((_, fail) => { cut = fail; });
      await page.send('Page.navigate', { url: `${page.origin}/` });
      await page.until(`window.seen?.at(-1)?.part > .4`, 'the circle to be swept as far as the engine has come');
      cut();
      await page.until(`${landed} && document.querySelector('.landing-hint').textContent.includes('Geometry engine unavailable')`, 'the error');
      expect(await page.evaluate('seen.length > 0 && !window.end'), 'the circle closes though the engine did not come');
    } finally {
      traffic.hold = null;
      await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
  }],
  ['lists every other geometry once, in the folder of the larger one it belongs to, and leads to each', async (page) => {
    await start(page);
    const list = async () => { if (!(await page.evaluate(`!!document.querySelector('.geo-list')`))) await page.press('button[aria-label="Geometry"]'); await page.until(`!!document.querySelector('.geo-list')`, 'the list of geometries'); };
    const folders = () => page.evaluate(`[...document.querySelectorAll('.geo-list .geo-head')].map((head) => head.querySelector('b').textContent + ': ' + [...(document.getElementById(head.getAttribute('aria-controls'))?.querySelectorAll('.geo-row') ?? [])].map((row) => row.dataset.geometry).join(' ')).join(' | ')`);
    await list();
    const all = 'Riemann: torus mobius klein_bottle double_torus strings polyhedral holes wormhole wheel | Finsler: lp hexagonal hilbert | Lorentz: universe horizon | Sub-Riemannian: car | Without lengths: affine projective moulton inversive laguerre | Other numbers: finite tropical padic | Constructions: origami';
    const reopen = async () => {
      await page.key('Escape');
      await page.until(`!document.querySelector('.geo-list')`, 'the picker to close');
      await list();
    };
    // All of them are closed at first, and one that is opened stays so on this device.
    expect((await folders()) === 'Riemann:  | Finsler:  | Lorentz:  | Sub-Riemannian:  | Without lengths:  | Other numbers:  | Constructions: ', `at first the list is ${await folders()}`);
    const fold = () => page.press('.geo-head[aria-controls="geo-finsler"]');
    await fold();
    await page.until(`document.querySelectorAll('#geo-finsler .geo-row').length === 3 && !document.getAnimations().some((a) => a.playState === 'running' && a.effect?.target?.id === 'geo-finsler')`, 'the folder to open');
    await reopen();
    expect((await folders()) === 'Riemann:  | Finsler: lp hexagonal hilbert | Lorentz:  | Sub-Riemannian:  | Without lengths:  | Other numbers:  | Constructions: ', `with one folder open the list is ${await folders()}`);
    await fold();
    await page.until(`!document.querySelector('#geo-finsler')`, 'the folder to close');
    await openFolders(page);
    expect((await folders()) === all, `the list is ${await folders()}`);
    const geometry = `(JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry ?? {})`;
    const leads = { holes: `family === 'riemannian' && !g.surface && !g.strings`, wormhole: `surface?.kind === 'wormhole'`, wheel: `surface?.kind === 'wheel'`, strings: `strings === true`, polyhedral: `family === 'polyhedral'`, torus: `family === 'torus'`, mobius: `family === 'mobius'`, klein_bottle: `family === 'klein_bottle'`, double_torus: `family === 'double_torus'`, affine: `family === 'affine'`, moulton: `family === 'moulton'`, tropical: `family === 'tropical'`, padic: `family === 'padic'`, universe: `family === 'universe'`, horizon: `family === 'horizon'`, laguerre: `family === 'laguerre'`, car: `family === 'car'`, inversive: `family === 'inversive'`, finite: `family === 'finite'`, origami: `family === 'origami'`, lp: `gauge?.q === 1`, hexagonal: `gauge?.kind === 'hexagon'`, hilbert: `family === 'hilbert'`, projective: `family === 'projective'` };
    // From one to the next; a flow has no place on the finite plane, and the last two begin a new drawing.
    for (const [id, test] of Object.entries(leads)) {
      if (id === 'finite' || id === 'hilbert' || id === 'projective') await start(page);
      await list();
      await openFolders(page);
      await page.until(`(() => { const row = document.querySelector('[data-geometry="${id}"]'); row?.scrollIntoView({ block: 'center' }); return !!row; })()`, id);
      const name = await page.evaluate(`document.querySelector('[data-geometry="${id}"] b').textContent`);
      await page.press(`[data-geometry="${id}"]`);
      if (id === 'hilbert' || id === 'projective') await page.until(`!!document.querySelector('.bend-panel') && document.querySelector('.bend-head strong').textContent.includes('${name}')`, `the panel of ${name}`);
      else await page.until(`((g) => g.${test})(${geometry})`, name);
      await page.until(`!document.querySelector('.geo-list')`, 'the picker to close');
      if (id !== 'lp' && id !== 'hexagonal' && id !== 'hilbert') await page.until(`document.querySelector('.plane-wrap .plane-pick').textContent.includes('${name}')`, `the button to say ${name}`);
      // Opened again, the picker shows the one in use.
      await list();
      await page.until(`(() => { const row = document.querySelector('.geo-row.current'); if (row?.dataset.geometry !== '${id}') return false; const r = row.getBoundingClientRect(), box = document.querySelector('.geo-list').getBoundingClientRect(); return r.top >= box.top && r.bottom <= box.bottom + 1; })()`, `${name} in sight in the list`);
    }
    // In space there are those that can be seen there.
    await start(page);
    await choose(page, 'Torus');
    await page.until(isFamily('torus'), 'the torus');
    await page.press('button.mode-toggle');
    await page.until(`document.querySelector('button.mode-toggle').textContent.includes('3D')`, 'the 3D view');
    await choose(page, 'Wormhole');
    await page.until(`((g) => g.surface?.kind === 'wormhole')(${geometry})`, 'the wormhole in space');
    expect(await page.evaluate(`document.querySelector('button.mode-toggle').textContent.includes('3D')`), 'the choice left the 3D view');
    await list();
    await openFolders(page);
    expect((await folders()) === all, `in space the list is ${await folders()}`);
    // One that is no surface of Riemann's is taken on in the plane: the figure is laid flat first.
    await page.evaluate(`document.querySelector('[data-geometry="hexagonal"]').scrollIntoView({ block: 'center' })`);
    await page.press('[data-geometry="hexagonal"]');
    await page.until(`((g) => g.${leads.hexagonal})(${geometry})`, 'the hexagonal plane chosen from space');
    expect(!(await page.evaluate(`!!document.querySelector('.mode-3d')`)), 'the hexagonal plane is not shown flat');
  }],
  ['shows the geometries as a map, says how the one pointed at is related to others, and opens it', async (page) => {
    await start(page);
    await page.press('button[aria-label="Geometry"]');
    await page.press('.ck-view button', 'Map');
    await page.until(`!!document.querySelector('.geo-map') && !document.querySelector('.ck-page.leaving')`, 'the map');
    // Every geometry of the list has its place there, and what is planned can be seen and not opened.
    const tiles = await page.evaluate(`[...document.querySelectorAll('.map-tile')].map((t) => [t.dataset.geometry, t.getAttribute('aria-disabled') === 'true'])`);
    const ready = tiles.filter(([, planned]) => !planned).map(([id]) => id), planned = tiles.filter(([, planned]) => planned).map(([id]) => id);
    expect(new Set(tiles.map(([id]) => id)).size === tiles.length, `a geometry is on the map twice: ${tiles}`);
    for (const id of ['euclidean', 'torus', 'double_torus', 'hilbert', 'affine', 'moulton', 'tropical', 'padic', 'universe', 'horizon', 'laguerre', 'car', 'origami']) expect(ready.includes(id), `${id} is not on the map: ${ready}`);
    expect(planned.length > 0, 'nothing planned is on the map');
    const at = (id) => page.evaluate(`(() => { const t = document.querySelector('.map-tile[data-geometry="${id}"]'); t.scrollIntoView({ block: 'center' }); const r = t.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    const rest = () => page.until(`document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity)`, 'the map to come to rest');
    await rest();
    const [left, right] = await page.evaluate(`(() => { const r = document.getElementById('ck-table').getBoundingClientRect(); return [r.left, innerWidth - r.right]; })()`);
    expect(Math.abs(left - right) < 2, `the map has ${left} px on its left and ${right} px on its right`);
    const [x, y] = await at('hilbert');
    await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await page.until(`document.querySelector('.map-words b')?.textContent.includes('Hilbert') && document.querySelectorAll('.map-tile.lit').length > 1 && !!document.querySelector('.map-link')`, 'what Hilbert is related to');
    await page.press(`.map-tile[data-geometry="${planned[0]}"]`);
    expect(await page.evaluate(`!!document.querySelector('.geo-map')`), 'what is only planned was opened');
    await page.press('.map-tile[data-geometry="moulton"]');
    await page.until(`!document.querySelector('.geo-map') && JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'moulton'`, 'the Moulton plane');
    // The picker opens as it was left.
    await page.press('button[aria-label="Geometry"]');
    await page.until(`document.querySelector('.map-tile.current')?.dataset.geometry === 'moulton'`, 'the map with the plane in use');
  }],
  ['builds in each of the planes with a module of its own, moves its slider, and keeps both', async (page) => {
    for (const [name, family, key] of [['Affine', 'affine'], ['Moulton', 'moulton', 'bend'], ['Two-holed torus', 'double_torus', 'flat'], ['Tropical', 'tropical', 'thin'], ['p-adic', 'padic', 'p'], ['Expanding universe', 'universe', 'Faster'], ['Event horizon', 'horizon', 'mass'], ['Laguerre', 'laguerre', 'grow']]) {
      await start(page);
      await choose(page, name);
      const geometry = `(JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry ?? {})`;
      await page.until(`!document.querySelector('.geo-list') && ${geometry}.family === '${family}'`, name);
      await bent(page);
      await page.key('l');
      // Nothing goes through the middle of a black hole.
      const aside = family === 'horizon' ? 200 : 0;
      await page.click(560 + aside, 330);
      await page.click(700 + aside, 420);
      const built = await page.untilDraft((list) => list.some((o) => o.kind.type === 'line'), `a line in ${name}`);
      if (key) {
        const before = await page.evaluate(`JSON.stringify(${geometry}.plane)`);
        // The growth of a universe is one of three, and the others have a slider.
        const preset = family === 'universe';
        if (preset) {
          await page.press('[aria-label="Growth"] button', key);
          await page.until(`document.querySelector('[aria-label="Growth"] .current')?.textContent === '${key}'`, `the growth ${key}`);
        } else await page.evaluate(`document.querySelector('.bend-panel input[type="range"]').focus()`);
        for (let i = 0; i < 3 && !preset; i++) await page.key(await page.evaluate(`(() => { const r = document.activeElement; return +r.value < +r.max ? 'ArrowRight' : 'ArrowLeft'; })()`));
        await page.until(`JSON.stringify(${geometry}.plane) !== ${JSON.stringify(before)}`, `the slider of ${name}`);
        await bent(page);
      }
      const kept = await page.evaluate(`JSON.stringify(${geometry})`);
      await page.load('/');
      await page.press('button.origin');
      await page.until(`!document.querySelector('.landing')`, 'the canvas');
      await page.until(`document.querySelector('button[aria-label="Geometry"]').textContent.includes('${name}')`, `${name} opened again`);
      expect(await page.evaluate(`JSON.stringify(${geometry})`) === kept, `${name} came back as ${await page.evaluate(`JSON.stringify(${geometry})`)} and was ${kept}`);
      expect(kinds(await page.objects()) === kinds(built), `the figure in ${name} came back as ${kinds(await page.objects())}`);
    }
  }],
  ['writes and takes the coordinates of an affine plane along its arrows, and keeps them while one is dragged', async (page) => {
    // The point of the numbers 2 and -1.
    await openDraft(page, { family: 'affine', model: 'own_plane', plane: { affine: { u: { x: 1, y: .25 }, v: { x: .5, y: 1 } } } }, [{ id: 1, kind: { type: 'point', data: { position: { x: 1.5, y: -.5 } } } }, { id: 2, kind: { type: 'point', data: { position: { x: -1.5, y: .5 } } } }]);
    await bent(page);
    await still(page);
    const field = (axis) => `document.querySelector('input[aria-label="${axis} coordinate"]')`, told = (x, y, what) => page.until(`${field('x')}?.value === '${x}' && ${field('y')}?.value === '${y}'`, what);
    const arrows = () => page.evaluate(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.affine`), at = (list) => list[0].kind.data.position;
    const along = ({ u, v }, x, y) => [x * u.x + y * v.x, x * u.y + y * v.y];
    await page.key('v');
    await page.click(...await onScreen(page, 1.5, -.5));
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    await told('2.000', '-1.000', 'the numbers along the arrows');
    await still(page);
    // The second arrow is taken where it is found, and dragged to the left.
    const before = await arrows(), middle = await onScreen(page, 0, 0);
    let grip = null;
    for (let off = 30; off < 260 && !grip; off += 5) {
      const spot = [middle[0] + .447 * off, middle[1] - .894 * off];
      await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: spot[0], y: spot[1] });
      if (await page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(document.querySelector('.geometry-canvas').classList.contains('hovering')))))`)) grip = [spot[0] + 3, spot[1] - 6];
    }
    expect(grip, 'the second arrow is nowhere');
    await page.drag(grip, [grip[0] - 45, grip[1]]);
    await page.until(`JSON.stringify(JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.affine) !== ${JSON.stringify(JSON.stringify(before))}`, 'the arrow dragged');
    const after = await arrows(), moved = at(await page.objects());
    expect(after.v.x < before.v.x && near([moved.x, moved.y], along(after, 2, -1)), `the point is at ${JSON.stringify(moved)} with the arrows ${JSON.stringify(after)}`);
    await told('2.000', '-1.000', 'the same numbers after the arrow was dragged');
    // What is typed is a number along the first arrow.
    await page.evaluate(`{ const e = ${field('x')}; e.focus(); e.select(); }`);
    await page.type('1');
    await page.key('Tab');
    const [x, y] = along(after, 1, -1);
    await page.untilDraft((list) => near([at(list).x, at(list).y], [x, y]), 'the point one arrow back');
    await told('1.000', '-1.000', 'the numbers to follow');
    await page.until(`document.body.innerText.includes('(1.00, -1.00)')`, 'the line to say the same numbers');
  }],
  ['goes deep into the p-adic plane, and lays a copy beside its original', async (page) => {
    const zero = { x: 0, y: 0 };
    await openDraft(page, { family: 'padic', model: 'own_plane', plane: { padic: { p: 3 } } }, [{ id: 1, kind: { type: 'point', data: { position: zero } } }]);
    await bent(page);
    await page.key('a', 'ctrl');
    await page.key('d', 'ctrl');
    const [, copy] = (await page.untilDraft((list) => list.length === 2, 'the copy')).map((o) => o.kind.data.position);
    // By 3 and -3: the squares of the second level stand 1.01 apart.
    expect(near([copy.x, copy.y], [1.0153, -1.0153], .001), `the copy is at ${JSON.stringify(copy)}`);
    for (let i = 0; i < 20; i++) await page.key('+');
    await page.until(`document.body.innerText.includes('6400%')`, 'the view 64 times as large');
  }],
  ['pulls a tropical curve by an edge, in one undo step', async (page) => {
    await openDraft(page, { family: 'tropical', model: 'own_plane', plane: { tropical: { thin: 1 } } }, [{ id: 1, kind: { type: 'built', data: { what: 'tropical_curve', of: [], numbers: [0, 0, 0, -2, 1, -2] } } }]);
    await bent(page);
    // Two points put on the screen tell where the places of the plane are.
    await page.key('p');
    await page.click(250, 200);
    await page.click(400, 560);
    const [p, q] = (await page.untilDraft((list) => list.length === 3, 'two points')).slice(1).map((o) => o.kind.data.position);
    await page.key('z', 'ctrl');
    await page.key('z', 'ctrl');
    await page.key('Escape');
    const size = 150 / (q.x - p.x), at = ([x, y]) => [250 + (x - p.x) * size, 200 + (p.y - y) * size];
    const numbers = (list) => JSON.stringify(list[0].kind.data.numbers), before = numbers(await page.untilDraft((list) => list.length === 1, 'the points to go'));
    // The level edge from (0, -1) to (2, -1).
    await page.drag(at([1, -1]), at([1, -1.6]));
    const pulled = await page.untilDraft((list) => numbers(list) !== before, 'the curve to follow');
    expect(pulled.length === 1, `pulling the curve made ${kinds(pulled)}`);
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => numbers(list) === before, 'one undo to bring it back');
  }],
  ['carries an arrow round a polygon and says how far it has turned', async (page) => {
    const corner = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } });
    const octant = [corner(1, 0, 0), corner(2, 1, 0), corner(3, 0, 1), { id: 4, kind: { type: 'polygon', data: { vertices: [1, 2, 3] } } }];
    const turns = (test, what) => page.until(`[...written].some((text) => ${test})`, what);
    await openDraft(page, { family: 'spherical', model: 'sphere' }, [...octant, { id: 5, kind: { type: 'measure', data: { quantity: 'turn', targets: [4] } } }]);
    await page.evaluate(WRITTEN);
    await bent(page);
    await page.click(200, 620);
    await turns(`text === 'turn = 90°'`, 'the turn round an eighth of the sphere');
    // Drawn by hand where the curvature is the other way, it comes back turned the other way.
    await openDraft(page, { family: 'hyperbolic', model: 'poincare_disk' }, []);
    await bent(page);
    const offers = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.until(`document.querySelector('[aria-label="Search commands"]').value === '${name}'`, 'the words to arrive');
      await page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))`);
      return page.evaluate(`document.querySelector('#palette-list').textContent.includes('${name}')`);
    };
    expect(await offers('Carry an arrow round'), 'the hyperbolic plane does not offer it');
    await page.key('Escape');
    await page.key('p');
    // The first side goes through the middle, so it is straight.
    const corners = [[560, 400], [720, 400], [640, 320]];
    for (const at of corners) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point', 'three points');
    await page.key('y');
    for (const at of [...corners, corners[0]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list).endsWith(',polygon'), 'the triangle');
    await page.evaluate(WRITTEN);
    await offers('Carry an arrow round');
    await page.key('Enter');
    await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    await page.click(600, 400);
    const made = (await page.untilDraft((list) => kinds(list).endsWith(',measure'), 'the arrow')).at(-1).kind.data;
    expect(made.quantity === 'turn', `it made ${JSON.stringify(made)}`);
    await turns(`/^turn = −\\d/.test(text)`, 'the turn in the hyperbolic plane');
    // Where nothing is curved there is nothing to see, and it is not offered.
    await openDraft(page, { family: 'euclidean', model: 'cartesian' }, []);
    expect(!await offers('Carry an arrow round'), 'the flat plane offers it');
  }],
  ['colours what is nearest to each of some points and joins the neighbours, in any geometry with a distance', async (page) => {
    const take = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.until(`document.querySelector('[aria-label="Search commands"]').value === '${name}' && document.querySelector('#palette-list').textContent.includes('${name}')`, `the tool ${name}`);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    await openDraft(page, { family: 'euclidean', model: 'cartesian' }, []);
    await take('Regions nearest to each point');
    for (const at of [[520, 300], [760, 330], [640, 500]]) await page.click(...at);
    await page.untilDraft((list) => kinds(list) === 'point,point,point', 'three points');
    await page.key('Enter');
    const made = (await page.untilDraft((list) => kinds(list).endsWith(',nearest'), 'the regions')).at(-1);
    expect(made.kind.data.points.length === 3 && !made.kind.data.links, `it made ${JSON.stringify(made)}`);
    // The same points, selected first: the tool takes them at once.
    await page.key('Escape');
    await page.key('v');
    await page.key('a', 'ctrl');
    await take('Triangles between neighbours');
    const joined = (await page.untilDraft((list) => kinds(list).endsWith(',nearest,nearest'), 'the triangle')).at(-1);
    expect(joined.kind.data.points.length === 3 && joined.kind.data.links, `it made ${JSON.stringify(joined)}`);
    // A line between two of them is picked where it is drawn, away from its middle, where the regions meet.
    await page.key('Escape');
    await page.key('v');
    await page.click(580, 307.5);
    await page.until(`document.querySelector('button[aria-label="Delete selection"]')`, 'the line between neighbours to be picked');
    await page.key('Delete');
    await page.untilDraft((list) => kinds(list) === 'point,point,point,nearest', 'the triangle to go');
  }],
  ['tries a figure in other positions and lists what always holds', async (page) => {
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } }), two = (id, type, data) => ({ id, kind: { type, data } });
    const triangle = [point(1, -2, -1), point(2, 2, -1), point(3, -.5, 2), two(4, 'line', { start: 2, end: 3 }), two(5, 'line', { start: 3, end: 1 }), two(6, 'line', { start: 1, end: 2 })];
    await openDraft(page, { family: 'euclidean', model: 'cartesian' }, [...triangle, ...[1, 2, 3].map((n) => two(6 + n, 'perpendicular', { through: n, reference: n + 3 }))]);
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    const button = `[...document.querySelectorAll('.inspector button')].find((b) => /^Try (the figure|again)/.test(b.textContent))`;
    await page.until(`(() => { const b = ${button}; b?.scrollIntoView({ block: 'center' }); return !!b; })()`, 'the section');
    await page.evaluate(`${button}.click()`);
    await page.until(`[...document.querySelectorAll('.always-row')].map((e) => e.textContent).join('|').endsWith('through one point')`, 'the three heights through one point');
    await page.evaluate(`document.querySelector('.always-row').click()`);
    await page.until(`document.querySelector('button[aria-label="Delete selection"]')`, 'the heights to be picked');
    // A plane without angles has no such trial.
    await openDraft(page, { family: 'projective', model: 'projective_homogeneous' }, [point(1, -2, -1), point(2, 2, -1), point(3, -.5, 2)]);
    if (!await page.evaluate(`!!document.querySelector('.inspector-open')`)) await page.press('button[aria-label="Objects and properties"]');
    await page.until(`document.querySelectorAll('.inspector .object-row').length >= 3`, 'the list of objects');
    expect(!await page.evaluate(`!!${button}`), 'the projective plane offers it');
  }],
  ['shapes the growth of a universe by hand, and has an event horizon only where it speeds up', async (page) => {
    const geometry = { family: 'universe', model: 'own_plane', plane: { universe: { nodes: [[.5, .63], [1.5, 1.31], [4, 2.52], [8, 4]].map(([x, y]) => ({ x, y })) } } };
    const point = (id, x, y) => ({ id, kind: { type: 'point', data: { position: { x, y } } } }), built = (id, what, of, numbers = []) => ({ id, kind: { type: 'built', data: { what, of, numbers } } });
    await openDraft(page, geometry, [point(1, -1, 1), point(2, .5, 1), built(3, 'galaxy', [1]), built(4, 'galaxy', [2]), built(5, 'signals', [3, 4], [.5, 5]), { id: 6, kind: { type: 'measure', data: { quantity: 'redshift', targets: [5] } } }]);
    await bent(page);
    const nodes = `JSON.stringify(JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.universe.nodes)`, before = await page.evaluate(nodes);
    // The node of the time 4 is pulled down and to the right.
    const at = (t, a) => page.evaluate(`(() => { const r = document.querySelector('canvas.outline').getBoundingClientRect(); return [r.x + (16 + 20.6 * ${t}) * r.width / 232, r.y + (140 - 20.6 * ${a}) * r.height / 156]; })()`);
    await page.drag(await at(4, 2.52), await at(4.6, 1.8));
    await page.until(`${nodes} !== ${JSON.stringify(before)}`, 'the curve to follow');
    const [, , third] = JSON.parse(await page.evaluate(nodes));
    expect(Math.abs(third.x - 4.6) < .15 && Math.abs(third.y - 1.8) < .15, `the node went to ${JSON.stringify(third)}`);
    await page.key('z', 'ctrl');
    await page.until(`${nodes} === ${JSON.stringify(before)}`, 'one undo to bring it back');
    // With matter alone all light arrives some day.
    const horizon = async () => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type('Cosmic event horizon');
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
      await page.click(860, 360);
    };
    await horizon();
    await page.until(`document.body.innerText.includes('There is no such horizon')`, 'the reason why there is no horizon');
    expect((await page.objects()).length === 6, `a horizon that is not there left ${kinds(await page.objects())}`);
    await page.key('Escape');
    await page.press('[aria-label="Growth"] button', 'Faster');
    await page.until(`document.querySelector('[aria-label="Growth"] .current')?.textContent === 'Faster'`, 'growth that speeds up');
    await horizon();
    const made = await page.untilDraft((list) => list.length === 9, 'the horizon with its event and its size');
    expect(made.some((o) => o.kind.data.what === 'event_horizon') && made.at(-1).kind.data.quantity === 'radius', `the tool made ${kinds(made)}`);
  }],
  ['touches three directed lines with one circle, turns a line round, and lets every radius grow', async (page) => {
    // The middle of the figure is that of the picture.
    const at = [[-3, -2.5], [3, -2.5], [0, 2.5]], line = (id, start, end) => ({ id, kind: { type: 'line', data: { start, end } } });
    await openDraft(page, { family: 'laguerre', model: 'own_plane', plane: { laguerre: { grow: 0 } } }, [...at.map(([x, y], i) => ({ id: i + 1, kind: { type: 'point', data: { position: { x, y } } } })), line(4, 1, 2), line(5, 2, 3), line(6, 3, 1)]);
    await bent(page);
    const take = async (name) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(name);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    // A place on each side, away from the corners and the arrowheads.
    const on = ([a, b], t) => onScreen(page, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t), sides = [[at[0], at[1]], [at[1], at[2]], [at[2], at[0]]];
    await take('Circle touching three lines');
    for (const side of sides) await page.click(...await on(side, .25));
    const made = await page.untilDraft((list) => list.length === 7, 'the circle');
    expect(made[6].kind.data.what === 'touching_circle' && made[6].kind.data.of.join() === '4,5,6', `the tool made ${JSON.stringify(made[6].kind)}`);
    await take('Turn the direction');
    await page.click(...await on(sides[0], .25));
    await page.untilDraft((list) => list.length === 7 && list[3].kind.data.what === 'turned_line', 'the line to go the other way');
    await page.key('z', 'ctrl');
    await page.untilDraft((list) => list[3].kind.type === 'line', 'one undo to turn it back');
    // The point grows to a circle of radius 1 about its place: there is nothing beside it before, and a line once it has.
    await page.key('v');
    await page.key('Escape');
    await still(page);
    const beside = await onScreen(page, at[2][0] + .28, at[2][1] + .96);
    const ink = () => page.evaluate(`(() => { const all = ${drawn()}, box = all.getBoundingClientRect(), k = all.width / box.width, d = all.getContext('2d').getImageData((${beside[0]} - 3 - box.x) * k, (${beside[1]} - 3 - box.y) * k, 7 * k, 7 * k).data; let most = 0; for (let i = 0; i < d.length; i += 4) most = Math.max(most, (d[i] + d[i + 1] + d[i + 2]) * d[i + 3] / 255); return most; })()`);
    const before = await ink();
    await page.evaluate(`(() => { const slider = document.querySelector('.bend-panel input[type="range"]'); slider.value = '1'; slider.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.laguerre.grow === 1`, 'the radii to grow by 1');
    await still(page);
    const after = await ink();
    expect(after > before + 60, `beside the point there is ${before} before and ${after} after it has grown`);
    expect((await page.objects())[2].kind.data.position.y === at[2][1], 'the point left its place');
  }],
  ['drives from one car to another by the shortest way, which follows when a car is turned and is never longer with reverse', async (page) => {
    await start(page);
    await choose(page, 'Car');
    await page.until(`!document.querySelector('.geo-list') && JSON.parse(localStorage.getItem('pnm-autosave') ?? 'null')?.geometry?.family === 'car'`, 'the plane of a car');
    await bent(page);
    const use = async (tool) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type(tool);
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
    };
    const of = (list, what) => list.filter((o) => o.kind.data?.what === what);
    // Two cars side by side, both looking to the right: the way makes the cars it needs.
    await use('Shortest way');
    await page.click(500, 400);
    await page.click(500, 320);
    let list = await page.untilDraft((all) => of(all, 'drive').length === 1, 'a way');
    expect(of(list, 'car').length === 2 && list.some((o) => o.kind.type === 'measure'), `the way came with ${kinds(list)}`);
    await page.key('v');
    // The second car is turned by its front until it looks to the left.
    await page.drag([525, 320], [470, 322]);
    list = await page.untilDraft((all) => Math.abs(of(all, 'car')[1].kind.data.numbers[0]) > 2.8, 'the car turned');
    expect(of(list, 'car')[0].kind.data.numbers[0] === 0, 'the other car turned too');
    await page.press('[aria-label="Gears"] button', 'With reverse');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.car.reverse === true`, 'the reverse gear');
    await page.key('z', 'ctrl');
    await page.until(`JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.car.reverse === false`, 'one undo to take it out again');
    await use('In reach');
    await page.click(500, 400);
    list = await page.untilDraft((all) => of(all, 'in_reach').length === 1, 'the region');
    expect(of(list, 'car').length === 2, 'the region did not take the car that is there');
    // A car goes as a whole, with what is built on it.
    await page.key('v');
    // By its side: a way begins under the middle of it.
    await page.click(512, 410);
    await page.key('Delete');
    await page.untilDraft((all) => of(all, 'car').length === 1 && all.filter((o) => o.kind.type === 'point').length === 1 && !of(all, 'drive').length && !of(all, 'in_reach').length, 'one car to be left, and nothing of the other');
  }],
  ['turns a black hole into the diagram of Penrose and back with everything in it, and lets nothing hover inside', async (page) => {
    await openDraft(page, { family: 'horizon', model: 'own_plane', plane: { horizon: { mass: 1, penrose: 0 } } }, [{ id: 1, kind: { type: 'point', data: { position: { x: 3, y: -1 } } } }, { id: 2, kind: { type: 'built', data: { what: 'faller', of: [1], numbers: [] } } }]);
    await bent(page);
    const view = `JSON.parse(localStorage.getItem('pnm-autosave')).geometry.plane.horizon.penrose`, place = async () => (await page.objects())[0].kind.data.position;
    await page.press('[aria-label="View"] button', 'Penrose');
    await page.until(`${view} === 1`, 'the diagram');
    const there = await place();
    expect(Math.abs(there.y) < 2.4 && Math.abs(there.x - 3) > .01, `in the diagram the event is at ${JSON.stringify(there)}`);
    await page.key('z', 'ctrl');
    await page.until(`${view} === 0`, 'one undo to go back');
    expect((await place()).x === 3, 'undo did not bring the event back');
    await page.press('[aria-label="View"] button', 'Penrose');
    await page.until(`${view} === 1`, 'the diagram again');
    await page.press('[aria-label="View"] button', 'Falling');
    await page.until(`${view} === 0`, 'the chart of those who fall');
    const back = await place();
    expect(Math.hypot(back.x - 3, back.y + 1) < 1e-6, `the event came back at ${JSON.stringify(back)}`);
    await bent(page);
    const hover = async (x) => {
      await page.key('k', 'ctrl');
      await page.until(`document.activeElement?.getAttribute('aria-label') === 'Search commands'`, 'the palette');
      await page.type('Hovering clock');
      await page.key('Enter');
      await page.until(`!document.querySelector('[aria-label="Search commands"]')`, 'the palette to close');
      await page.click(x, 300);
    };
    // The middle stands at 640, and the horizon about 90 pixels from it.
    await hover(680);
    await page.until(`document.body.innerText.includes('even light goes inwards')`, 'the reason why nothing hovers there');
    expect((await page.objects()).length === 2, `a clock that cannot be there left ${kinds(await page.objects())}`);
    await page.key('Escape');
    await hover(860);
    await page.untilDraft((list) => list.some((o) => o.kind.data.what === 'hovering'), 'a clock outside');
  }],
  ['keeps words, marks and scrollbars inside the panels in windows of every size', async (page) => {
    // Shown as on a desktop, where the system's bars take room.
    await page.send('Emulation.setScrollbarsHidden', { hidden: false });
    const faults = `(() => {
      const out = [], seen = (e) => e.checkVisibility({ visibilityProperty: true }) && e.getBoundingClientRect().width > .5, name = (e) => e.id || e.className || e.tagName, app = document.querySelector('.app-shell') ?? document.body;
      for (const e of app.querySelectorAll('*')) {
        const c = getComputedStyle(e);
        if (/auto|scroll/.test(c.overflowY) && seen(e) && e.offsetWidth - e.clientWidth - parseFloat(c.borderLeftWidth) - parseFloat(c.borderRightWidth) > 1) out.push('a scrollbar takes room from ' + name(e));
      }
      for (const box of app.querySelectorAll('.bend-panel, .menu, .geo-row, .ck-cell, .params, .inspector, .palette, .reference')) {
        if (!seen(box) || box.closest('[inert]')) continue;
        const b = box.getBoundingClientRect(), words = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
        if (box.matches('.bend-panel, .menu') && (b.left < 0 || b.right > innerWidth || b.top < 0 || b.bottom > innerHeight)) out.push(name(box) + ' reaches out of the window');
        while (words.nextNode()) {
          const n = words.currentNode, range = document.createRange();
          if (!n.textContent.trim() || !seen(n.parentElement) || n.parentElement.closest('.katex-mathml, .visually-hidden') || box.matches('.bend-panel') && n.parentElement.closest('.menu')) continue;
          range.selectNodeContents(n);
          const r = range.getBoundingClientRect();
          if (r.right > b.right + 1 || r.left < b.left - 1) out.push('"' + n.textContent.trim() + '" sticks out of ' + name(box));
        }
      }
      // Each mark stands where the thumb does when the slider is there.
      for (const marks of app.querySelectorAll('.stops')) {
        const input = marks.previousElementSibling.querySelector('input'), q = input.getBoundingClientRect();
        for (const b of marks.children) {
          const tick = getComputedStyle(b, '::before'), r = b.getBoundingClientRect(), at = b.matches('.last') ? r.right - parseFloat(tick.right) - .5 : r.left + parseFloat(tick.left) + .5;
          const off = at - (q.left + 8 + b.style.getPropertyValue('--stop') * (q.width - 16));
          if (Math.abs(off) > 1) out.push('the mark ' + b.textContent + ' of ' + input.ariaLabel + ' is ' + off.toFixed(1) + ' px off');
        }
        const words = [...marks.children].map((b) => { const range = document.createRange(); range.selectNodeContents(b); return range.getBoundingClientRect(); });
        words.forEach((r, i) => { if (i && r.left - words[i - 1].right < 6) out.push('"' + marks.children[i - 1].textContent + '" runs into "' + marks.children[i].textContent + '"'); });
      }
      return out;
    })()`;
    const rest = () => page.until(`document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity)`, 'the page to come to rest');
    // Each thing is opened once and then seen in every window, the last of them the one it was opened in.
    const check = async (what) => {
      for (const [width, height] of [[1366, 620], [1180, 800], [820, 1180], [390, 844], [320, 568], [844, 390], [568, 320], [1280, 800]]) {
        await page.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
        await page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))`);
        await rest();
        const found = await page.evaluate(faults);
        expect(!found.length, `${what} at ${width} × ${height}: ${found.join('; ')}`);
      }
    };
    try {
      await start(page);
      await check('the panel');
      await page.press('button[aria-label="Geometry"]');
      await check('the picker');
      await page.press('.ck-view button', 'Map');
      await page.until(`!!document.querySelector('.geo-map') && !document.querySelector('.ck-page.leaving')`, 'the map');
      await check('the map');
      await page.press('.ck-view button', 'List');
      await page.until(`!document.querySelector('.geo-map')`, 'the list');
      // Under the sliders of K and Time stand the names of a whole row of the table.
      for (const name of ['Galilean', 'de Sitter']) {
        await page.press('.ck-cell', name);
        await page.until(`!document.querySelector('.ck-menu') && document.querySelector('.stops .current span')?.textContent === '${name}'`, name);
        await check(name);
        await page.press('button[aria-label="Geometry"]');
      }
      for (const name of ['Finite', 'Black holes', 'Pottery', 'Polyhedra', 'Inversive', 'Affine', 'Moulton', 'Two-holed torus', 'Tropical', 'p-adic', 'Expanding universe', 'Event horizon', 'Laguerre', 'Car']) { await choose(page, name); await page.until(`!document.querySelector('.geo-list')`, 'the picker to close'); await check(name); }
      await page.key('k', 'ctrl');
      await check('the commands');
      await page.key('Escape');
      await page.press('button[aria-label="Menu"]');
      await check('the menu');
      await page.key('Escape');
    } finally {
      await page.send('Emulation.setScrollbarsHidden', { hidden: true });
      await page.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    }
  }],
  ['stands no panel over another and never moves the page, on a laptop, a tablet and a phone, also on its side', async (page) => {
    const faults = `(() => {
      const box = (e) => e.getBoundingClientRect(), out = [], sheet = innerWidth <= 760 && innerHeight > 520 && document.querySelector('.inspector-open');
      const meet = (a, b) => { const p = box(a), q = box(b); return Math.min(p.right, q.right) - Math.max(p.left, q.left) > 1 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 1; };
      // On a phone the list of objects is a sheet over what is at the bottom.
      const panels = [...document.querySelectorAll('.bend-panel, .inspector-open, .present, .params, .function-dock, .zoom-pill, .dock, .hud > .glass-button, .hud .curv-toggle')].filter((e) => e.checkVisibility() && !(sheet && e !== sheet && box(e).bottom > box(sheet).top));
      panels.forEach((a, i) => { for (const b of panels.slice(i + 1)) if (meet(a, b)) out.push((a.ariaLabel || a.className) + ' and ' + (b.ariaLabel || b.className)); });
      for (const e of document.querySelectorAll('.app-shell, .stage')) if (box(e).top || box(e).left) out.push('the page moved');
      return out;
    })()`;
    const rest = () => page.until(`document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity)`, 'the page to come to rest');
    const check = async (where) => { await rest(); const found = await page.evaluate(faults); expect(!found.length, `${where}: ${found.join('; ')}`); };
    try {
      for (const [width, height] of [[1280, 800], [1024, 700], [820, 1180], [390, 844], [360, 740], [844, 390], [568, 320]]) {
        await page.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
        await start(page);
        const at = `at ${width} × ${height}`;
        await page.press('.bend-marks button', 'positive');
        await bent(page);
        await check(`the sphere ${at}`);
        // The examples are far down in the menu: none of it may push the page up.
        await page.press('button[aria-label="Menu"]');
        await findExample(page, 'Waves');
        await rest();
        await page.press('#menu-examples button', 'Waves');
        await page.until(`!!document.querySelector('.params')`, 'the slider of the example');
        await check(`a slider ${at}`);
        await page.press('button[aria-label="Presentation mode"]');
        await check(`the timeline ${at}`);
        await page.press('button[aria-label="Objects and properties"]');
        await check(`the timeline and the objects ${at}`);
        if (width <= 760 || height <= 520) {
          // What the panel of the geometry made way for goes when it is asked for.
          expect(!await page.evaluate(`!!document.querySelector('.bend-panel')`), `the panel of the geometry stayed under the others ${at}`);
          await page.press('.curv-toggle');
          await page.until(`!!document.querySelector('.bend-panel') && !document.querySelector('.present, .inspector-open')`, 'the panel to come back');
        } else {
          await page.press('button[aria-label="Presentation mode"]');
          await page.press('button[aria-label="Objects and properties"]');
        }
        await check(`the panel again ${at}`);
        await pick(page, 'Function graph');
        await page.until(`!!document.querySelector('.function-dock')`, 'the list of functions');
        await check(`the functions ${at}`);
      }
    } finally {
      await page.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    }
  }],
  ['lets every grid go out from the origin and back there, and never jump', async (page) => {
    await start(page);
    await page.press('button[aria-label="Toggle axes"]');
    await still(page);
    const middle = [640, 400], toggle = () => page.press('button[aria-label="Toggle grid"]');
    const goes = async (what, inner, outer, act, view = '.geometry-canvas') => {
      const [near, far] = ways(await trail(page, view, [inner, outer], act).catch((e) => { throw new Error(`${what}: ${e.message}`); }));
      for (const [where, way] of [['in the middle', near], ['far out', far]]) {
        expect(way.change > 1500, `${what}: nothing changes ${where} (${way.change})`);
        expect(way.jump < .8, `${what}: it jumps ${where}, by ${way.jump.toFixed(2)} of its way in one frame`);
      }
      return [near.half, far.half];
    };
    const spreads = async (what, ...rest) => { const [near, far] = await goes(what, ...rest); expect(near < far, `${what}: it does not come from the origin (${near}, ${far})`); };
    const folds = async (what, ...rest) => { const [near, far] = await goes(what, ...rest); expect(far < near, `${what}: it does not go back to the origin (${near}, ${far})`); };
    await folds('the square grid switched off', middle, [1180, 300], toggle);
    await spreads('the square grid switched on', middle, [1180, 300], toggle);
    // The plane bends into the disk; its grid then goes in the same manner, up to the rim.
    await page.press('.bend-marks button', 'hyperbolic');
    await bent(page);
    await still(page);
    await folds('the grid of the disk switched off', middle, [640, 210], toggle);
    await spreads('the grid of the disk switched on', middle, [640, 210], toggle);
    // A geometry without lines of its own lets the grid of the next one come from the origin, too.
    await start(page);
    await choose(page, 'Finite');
    await still(page);
    await page.press('button[aria-label="Geometry"]');
    await spreads('the grid after the finite plane', [700, 460], [1180, 300], () => page.press('.ck-cell', 'Euclidean'));
    // In space: the floor. An empty scene turns by itself; one with a point in it does not.
    await page.press('button.mode-toggle');
    await page.until(`!!document.querySelector('.space3d.visible')`, 'the 3D view');
    await page.key('p');
    await page.click(600, 500);
    await still3d(page);
    await folds('the floor switched off', [640, 440], [250, 440], toggle, '.space3d');
    await spreads('the floor switched on', [640, 440], [250, 440], toggle, '.space3d');
    // A point far out makes the scene larger, step by step.
    const seen = (await trail(page, '.space3d', [[640, 640]], () => page.click(330, 330))).map(([f]) => f.print);
    expect(new Set(seen).size > 8, `the scene changes its size in ${new Set(seen).size} pictures`);
  }],
  ['draws every grid the same with WebGL as with Canvas 2D, at rest and on its way', async (page) => {
    // The clock of the page stands still when it is told to, so that both are seen at the same moment.
    const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `{
      const real = HTMLCanvasElement.prototype.getContext, now = performance.now.bind(performance), frame = window.requestAnimationFrame.bind(window);
      let held = null, lost = 0;
      performance.now = () => held ?? now() - lost;
      window.requestAnimationFrame = (f) => frame(() => f(performance.now()));
      window.hold = (ms) => { held = (held ?? now() - lost) + ms; };
      window.release = () => { lost = now() - held; held = null; };
      HTMLCanvasElement.prototype.getContext = function (kind, options) {
        if (kind !== 'webgl2') return real.call(this, kind, options);
        return window.name === 'refuse' ? null : (window.layer = real.call(this, kind, { ...options, failIfMajorPerformanceCaveat: false }));
      };
    }` });
    /** How light each 8 by 8 pixels of the picture are. */
    const look = () => page.evaluate(`(() => {
      const from = ${drawn()}, across = from.width >> 3, down = from.height >> 3, sums = Array(across * down).fill(0);
      const { data } = from.getContext('2d').getImageData(0, 0, from.width, from.height);
      for (let y = 0; y < down * 8; y++) for (let x = 0; x < across * 8; x++) { const i = 4 * (y * from.width + x); sums[(y >> 3) * across + (x >> 3)] += (data[i] + data[i + 1] + data[i + 2]) * data[i + 3] / 255; }
      return sums.map((v) => Math.round(v / 6.4) / 10);
    })()`);
    const seen = { layer: [], canvas: [] };
    try {
      for (const way of ['canvas', 'layer']) {
        await page.evaluate(`window.name = '${way === 'canvas' ? 'refuse' : ''}'`);
        await start(page);
        expect(await page.evaluate('!!window.layer') === (way === 'layer'), `the ${way} was not used`);
        for (const place of ['hyperbolic', 'positive', 'flat', 'Black holes', 'Torus', 'Taxicab']) {
          if (/^[a-z]/.test(place)) { await page.press('.bend-marks button', place); await bent(page); } else await choose(page, place);
          await still(page);
          seen[way].push([`${place}, at rest`, await look()]);
          await page.press('button[aria-label="Toggle grid"]');
          await still(page);
          await page.evaluate(`document.querySelector('button[aria-label="Toggle grid"]').click(); hold(0); new Promise((done) => { let left = 12; const on = () => { if (!left--) return done(); hold(40); requestAnimationFrame(on); }; requestAnimationFrame(on); })`);
          seen[way].push([`${place}, on its way`, await look()]);
          await page.evaluate('release()');
          await still(page);
        }
      }
    } finally {
      await page.evaluate(`window.name = ''`);
      await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
    seen.canvas.forEach(([what, was], i) => {
      const sum = (all) => all.reduce((a, v) => a + v, 0), light = sum(was), off = sum(seen.layer[i][1].map((v, k) => Math.abs(v - was[k]))) / light;
      expect(light > 5000, `${what}: the drawing is empty (${light})`);
      expect(off < .1, `${what}: ${(off * 100).toFixed(1)}% of the light is another`);
    });
  }],
  ['turns the plane into space and back seen from straight above, and nothing disturbs it', async (page) => {
    // Where the dots of the points were drawn last, on the plane and in space.
    const { identifier } = await page.send('Page.addScriptToEvaluateOnNewDocument', { source: `if (location.pathname !== '/empty') {
      const { getContext } = HTMLCanvasElement.prototype, { arc } = CanvasRenderingContext2D.prototype, frames = {};
      HTMLCanvasElement.prototype.getContext = function (kind, ...more) { return kind === 'webgl2' ? null : getContext.call(this, kind, ...more); };
      window.dots = { flat: [], deep: [] };
      CanvasRenderingContext2D.prototype.arc = function (x, y, r, ...rest) {
        const view = this.canvas.classList.contains('geometry-canvas') ? 'flat' : this.canvas.classList.contains('space3d') ? 'deep' : null;
        if (view) {
          if (frames[view] !== document.timeline.currentTime) { frames[view] = document.timeline.currentTime; dots[view] = []; }
          if (r < 9) dots[view].push([x, y]);
        }
        return arc.call(this, x, y, r, ...rest);
      };
    }` });
    /** What each frame of a change of view has: how much there is of either picture, and where the points are in both. */
    const watch = () => page.evaluate(`(() => {
      const flat = document.querySelector('.figure'), deep = document.querySelector('.figure3d'), seen = window.seen = [];
      const look = () => {
        if (window.seen !== seen) return;
        if (document.querySelector('.app-shell.passing')) seen.push({ flat: flat.style.opacity === '' ? null : flat.style.opacity ** 2, deep: deep.style.opacity === '' ? null : deep.style.opacity ** 2, tilt: flat.style.transform, dots: { flat: [...dots.flat], deep: [...dots.deep] } });
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    })()`);
    const passed = async (what) => {
      await page.until(`window.seen.length > 8 && !document.querySelector('.app-shell.passing')`, `${what} to arrive`);
      const seen = await page.evaluate('(() => { const seen = window.seen; window.seen = null; return seen; })()'), shared = seen.filter((f) => f.flat !== null);
      expect(shared.every((f) => Math.abs(f.flat + f.deep - 1) < .01), `${what}: the pictures do not take over from each other`);
      // A slow frame carries it on by 48 ms at most, which is .3 of the shortest fade.
      const step = Math.max(...shared.map((f, i) => (i ? Math.abs(f.flat - shared[i - 1].flat) : 0)));
      expect(step < .35, `${what}: a picture comes or goes at once (${step})`);
      // While both are seen the eye is straight above: every point of the plane has the same place in either.
      const both = shared.filter((f) => f.flat > .02 && f.deep > .02);
      expect(both.length > 0, `${what}: the pictures are never seen together`);
      for (const { dots, tilt } of both) {
        expect(tilt === 'none' || tilt === '', `${what}: the plane lies aslant, ${tilt}`);
        const off = Math.max(...dots.flat.map(([x, y]) => Math.min(...dots.deep.map(([u, v]) => Math.hypot(x - u, y - v)))));
        expect(dots.flat.length > 2 && off < 1, `${what}: a point is ${off.toFixed(2)} pixels from where it is in the other view (${dots.flat.length} and ${dots.deep.length} points)`);
      }
    };
    try {
      await start(page);
      const { innerWidth, innerHeight } = await page.evaluate('({ innerWidth, innerHeight })'), middle = [innerWidth / 2, innerHeight / 2 - 40];
      for (const name of ['the Euclidean plane', 'hyperbolic', 'positive', 'Torus', 'Polyhedra', 'Pottery', 'Galilean', 'Minkowski', 'Co-Minkowski', 'Anti-de Sitter', 'de Sitter', 'Co-Euclidean']) {
        if (/^[hp]/.test(name)) { await page.press('.bend-marks button', name); await bent(page); }
        else if (/Sitter|kowski|Gal|Co-/.test(name)) {
          if (!await page.evaluate(`!!document.querySelector('#ck-table')`)) await page.press('button[aria-label="Geometry"]');
          await page.press(`.ck-cell[aria-label^="${name}"]`);
          await bent(page);
        }
        else if (name[0] !== 't') { await choose(page, name); await page.until(`!document.querySelector('.geo-list')`, 'the picker to close'); await bent(page); }
        if (await page.evaluate(`document.querySelectorAll('.app-shell.mode-3d').length`)) { await page.press('button[aria-label="Switch to 2D"]'); await still(page); }
        if (await page.evaluate(`(JSON.parse(localStorage.getItem('pnm-autosave') ?? '{}').objects ?? []).filter((o) => o.kind.type === 'point').length`) < 3) {
          await page.key('p');
          for (const [x, y] of [[60, 20], [-50, 35], [15, -55]]) await page.click(middle[0] + x, middle[1] + y);
        }
        await still(page);
        for (const to of ['3D', '2D']) {
          await watch();
          await page.press(`button[aria-label="Switch to ${to}"]`);
          await passed(`${name} on its way to ${to}`);
        }
      }
      // On its way it can be watched only: the mouse, the wheel, the keys and the button itself do nothing.
      if (!await page.evaluate(`!!document.querySelector('#ck-table')`)) await page.press('button[aria-label="Geometry"]');
      await page.press('.ck-cell[aria-label^="Euclidean"]');
      await bent(page);
      await page.key('p');
      await still(page);
      const state = () => page.evaluate(`JSON.stringify([JSON.parse(localStorage.getItem('pnm-autosave') ?? '{}').objects, document.querySelector('.zoom-pill > span')?.textContent, document.querySelector('.mode-toggle').textContent])`);
      const [x, y] = middle, there = [], back = [];
      for (const disturbed of [false, true]) for (const [to, out] of [['3D', there], ['2D', back]]) {
        await page.press(`button[aria-label="Switch to ${to}"]`);
        if (disturbed) {
          await page.until(`!!document.querySelector('.app-shell.passing')`, 'the view to change');
          const button = await page.evaluate(`(() => { const b = document.querySelector('.mode-toggle').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
          await Promise.all([
            press(page, 'mousePressed', ...button), press(page, 'mouseReleased', ...button),
            press(page, 'mousePressed', x, y), press(page, 'mouseMoved', x + 90, y + 40), press(page, 'mouseReleased', x + 90, y + 40),
            page.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY: -240 }),
            ...['c', 'g', 'Delete'].map((key) => page.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code: key })),
          ]);
          expect(await page.evaluate(`!!document.querySelector('.app-shell.passing')`), 'the view had changed before it was disturbed');
        }
        await page.until(`!document.querySelector('.app-shell.passing')`, 'the view to have changed');
        if (to === '3D') await still3d(page); else await still(page);
        out.push([await state(), await page.evaluate(`${drawn(to === '3D' ? '.space3d' : '.geometry-canvas')}.toDataURL()`)]);
      }
      for (const [out, what] of [[there, 'space'], [back, 'the plane']]) {
        expect(out[0][0] === out[1][0], `${what}: ${out[0][0]} became ${out[1][0]}`);
        expect(out[0][1] === out[1][1], `${what} is seen from another place after it was disturbed`);
      }
    } finally {
      await page.send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
    }
  }],
  ['raises a pyramid from its base, and opens a tetrahedron to its net', async (page) => {
    await start(page);
    const solids = `(JSON.parse(localStorage.getItem('pnm-autosave') ?? '{}').solids ?? [])`, bar = (text) => `[...document.querySelectorAll('.finish-chip.in-space button')].some((b) => b.textContent === '${text}')`;
    /** Takes a tool of space by its name, from the family it is in. */
    const take = async (family, name) => {
      await page.evaluate(`(async () => {
        for (const group of document.querySelectorAll('.tool-group.multi')) {
          const button = group.querySelector('.dock-button');
          button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
          while (!group.querySelector('.flyout')) await new Promise(requestAnimationFrame);
          if (group.querySelector('.flyout').getAttribute('aria-label') === '${family}') { [...group.querySelectorAll('.flyout-item')].find((e) => e.querySelector('span').textContent.startsWith('${name}')).click(); return; }
          button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
        }
        throw new Error('no family ${family}');
      })()`);
    };
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!document.querySelector('.dock-button[aria-label="Cube"]') && !document.querySelector('.app-shell.passing')`, 'the solids of space');
    // The base ends at its first corner, and the top stands over its middle.
    await take('Polyhedra', 'Pyramid');
    for (const [x, y] of [[560, 430], [720, 430], [650, 520], [560, 430]]) await page.click(x, y);
    await page.until(bar('Raise it'), 'the base to be closed');
    await page.press('.finish-chip.in-space button', 'Raise it');
    await page.until(`${solids}.some((o) => o.kind.type === 'pyramid')`, 'the pyramid');
    await page.key('Escape');
    await page.key('z', 'ctrl');
    await page.until(`!${solids}.some((o) => o.kind.type === 'pyramid')`, 'the pyramid to be taken back');
    await take('Polyhedra', 'Tetrahedron');
    // An edge, and the side its base lies on.
    for (const [x, y] of [[560, 470], [700, 470], [640, 560]]) await page.click(x, y);
    await page.until(`${solids}.some((o) => o.kind.type === 'regular' && o.kind.data.shape === 'tetrahedron')`, 'the tetrahedron');
    await page.key('Escape');
    await still3d(page);
    // Chosen, it can be opened: its faces turn to the net and stay there, and one step takes that back.
    await page.press('button[aria-label="Select"], .dock-button[aria-label^="Select"]');
    await page.click(590, 500);
    await page.until(`!!document.querySelector('.unfold-bar')`, 'the slider of the net');
    const opened = `${solids}.find((o) => o.kind.type === 'regular')?.unfold ?? 0`;
    await page.press('.unfold-bar .bend-marks button', 'net');
    await page.until(`${opened} === 1`, 'the tetrahedron to lie open');
    await page.key('z', 'ctrl');
    await page.until(`${opened} === 0`, 'the tetrahedron to be closed again');
  }],
  ['gives the points a line is made of in a finite plane another colour than those that were placed', async (page) => {
    await start(page);
    await choose(page, 'Finite');
    await page.until(`!document.querySelector('.geo-list')`, 'the picker to close');
    await bent(page);
    await page.key('l');
    await page.click(560, 330);
    await page.click(700, 420);
    await page.untilDraft((list) => list.some((o) => o.kind.type === 'line'), 'a line of the finite plane');
    const colours = () => page.evaluate(`Object.fromEntries([...document.querySelectorAll('.object-dot')].map((dot) => [dot.closest('.object-row').querySelector('.object-label').textContent, getComputedStyle(dot).color]))`);
    if (!(await page.evaluate(`!!document.querySelector('.object-dot')`))) await page.press('button[aria-label="Objects and properties"]');
    await page.until(`document.querySelectorAll('.object-dot').length >= 3`, 'the list of objects');
    const seen = await colours(), kinds = new Set(Object.values(seen));
    expect(kinds.size === 2, `the colours are ${JSON.stringify(seen)}`);
  }],
  ['draws the points of the curves of a finite plane as open rings and those of the figure filled, on the page and in space', (page) => watched(page, async () => {
    /** How bright the middle of a dot is, and the brightest place of a ring round it. */
    const at = (x, y, r) => page.evaluate(`(() => { const c = ${drawn()}, s = c.width / c.clientWidth, box = c.getBoundingClientRect(), g = c.getContext('2d'), light = (u, v) => Math.max(...g.getImageData(Math.round((u - box.x) * s), Math.round((v - box.y) * s), 1, 1).data.slice(0, 3)); return [light(${x}, ${y}), Math.max(...Array.from({ length: 24 }, (_, i) => light(${x} + ${r} * Math.cos(i * Math.PI / 12), ${y} + ${r} * Math.sin(i * Math.PI / 12))))]; })()`);
    const objects = [spot(1, -1, -2), spot(2, 1, -1), spot(3, 0, 2), spot(4, -2, 2), { id: 5, kind: { type: 'line', data: { start: 1, end: 2 } } }, { id: 6, kind: { type: 'circle', data: { center: 3, through: 4 } } }];
    await openDraft(page, { family: 'finite', model: 'finite_grid', finite: { p: 7 } }, objects);
    await page.until('!!window.eng', 'the engine');
    await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 400 });
    await still(page);
    const dots = await page.evaluate(`(() => { const all = eng.finite_dots(), out = []; for (let i = 0; i < all.length; i += 2 + all[i + 1]) for (let k = i + 2; k < i + 2 + all[i + 1]; k += 2) out.push([all[i], all[k], all[k + 1]]); return out; })()`);
    const mine = new Set(['-1,-2', '1,-1', '0,2', '-2,2']), own = dots.filter(([, x, y]) => !mine.has(`${x},${y}`));
    expect(own.filter(([id]) => id === 5).length === 4 && own.filter(([id]) => id === 6).length === 7, `the points of the curves are ${JSON.stringify(own)}`);
    for (const [id, x, y] of own) {
      const [middle, ring] = await at(...await amid(page, x, y), id === 5 ? 2.2 : 4);
      expect(ring > 110 && middle < ring / 2, `the point (${x}, ${y}) of the ${id === 5 ? 'line' : 'circle'} is ${middle} bright in the middle and ${ring} round it`);
    }
    for (const [x, y] of [[-1, -2], [1, -1], [0, 2], [-2, 2]]) { const [middle] = await at(...await amid(page, x, y), 3); expect(middle > 200, `the point (${x}, ${y}) of the figure is ${middle} bright`); }
    // On the torus the rings are strokes round a disc, one for each of these points. What is pointed at is drawn anew.
    await page.press('button[aria-label="Switch to 3D"]');
    await page.until(`!!document.querySelector('.hint3d')`, 'the words of the 3D view');
    await still3d(page);
    await page.evaluate(`(() => { const of = CanvasRenderingContext2D.prototype, { arc, stroke, beginPath } = of; let last = null; window.rings = new Set();
      of.beginPath = function () { last = null; return beginPath.call(this); };
      of.arc = function (x, y, r, ...more) { last = r < 4 ? Math.round(x) + ',' + Math.round(y) : null; return arc.call(this, x, y, r, ...more); };
      of.stroke = function (...more) { if (last) window.rings.add(last); return stroke.apply(this, more); }; })()`);
    await page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 600, y: 404 });
    await page.until(`window.rings.size === ${dots.length}`, `${dots.length} rings on the torus`);
  })],
  ['shows the globe at its full size when it is opened while the tiles of its copies fade', async (page) => {
    await openDraft(page, { family: 'spherical', model: 'sphere', symmetry: { p: 5, q: 3 } }, [spot(1, .03, .008), spot(2, .14, .024), spot(3, .18, .068), { id: 4, kind: { type: 'polygon', data: { vertices: [1, 2, 3] } } }]);
    await still(page);
    // On the flat globe some copies lie far out; the size of the scene is not to be taken from there.
    await page.evaluate(`for (const name of ['Tiles', 'Switch to 3D']) document.querySelector('button[aria-label="' + name + '"]').click()`);
    await page.until(`!!document.querySelector('.app-shell.passing')`, 'the view to change');
    await page.until(`!document.querySelector('.app-shell.passing')`, 'the globe');
    await still3d(page);
    const wide = await page.evaluate(`(() => { const c = ${drawn('.space3d')}, { data } = c.getContext('2d').getImageData(0, 0, c.width, c.height); let from = c.width, to = 0; for (let i = 0; i < data.length; i += 4) if (data[i] > 110) { const x = (i / 4) % c.width; from = Math.min(from, x); to = Math.max(to, x); } return (to - from) * c.clientWidth / c.width; })()`);
    expect(wide > 350 && wide < 600, `the globe is ${Math.round(wide)} px wide`);
  }],
];

async function main() {
  if (!existsSync(join(dist, 'index.html'))) throw new Error('apps/web/dist is missing: run `npm run build` in apps/web first');
  const server = await serve();
  const browser = await launch();
  let failed = 0;
  try {
    const problems = [];
    browser.on((method, params) => {
      if (method === 'Page.javascriptDialogOpening') {
        problems.push(`unexpected dialog: ${params.message}`);
        void browser.send('Page.handleJavaScriptDialog', { accept: false }).catch(() => {});
      }
      if (method === 'Runtime.exceptionThrown') problems.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
      if (method === 'Runtime.consoleAPICalled' && params.type === 'error') problems.push(params.args.map((a) => a.value ?? a.description).join(' '));
      if (method === 'Runtime.consoleAPICalled' && params.type === 'info' && String(params.args[0]?.value).startsWith('bench ·')) console.log(params.args[0].value);
    });
    await browser.send('Runtime.enable');
    await browser.send('Page.enable');
    await browser.send('Emulation.setFocusEmulationEnabled', { enabled: true });
    await browser.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    const page = driver(browser, `http://127.0.0.1:${server.address().port}`);

    const interact = process.argv.indexOf('--bench-interact');
    if (interact >= 0) {
      await benchInteract(page, Math.max(10, Number(process.argv[interact + 1]) || 1000));
      return 0;
    }
    const open = process.argv.indexOf('--bench-open');
    if (open >= 0) {
      await benchOpen(page, Math.max(0, Number(process.argv[open + 1]) || 0));
      return 0;
    }
    const bench = process.argv.indexOf('--bench');
    if (bench >= 0) {
      const count = Math.max(1, Number(process.argv[bench + 1]) || 1000);
      await page.load('/empty');
      await page.evaluate('localStorage.clear()');
      // The page is busy for minutes at a time, so it is not asked anything: its last line ends the wait.
      const finished = new Promise((done) => browser.on((method, params) => {
        if (method === 'Runtime.consoleAPICalled' && String(params.args[0]?.value).includes('plus definitions')) done(true);
      }));
      await browser.send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/?bench=${count}` });
      const complete = await Promise.race([finished, sleep(20 * 60000).then(() => false)]);
      if (!complete) console.log('The benchmark did not finish within 20 minutes');
      return complete ? 0 : 1;
    }

    // `--only text` runs the tests whose name contains it.
    const only = process.argv.indexOf('--only');
    for (const [name, run] of TESTS) {
      if (only >= 0 && !name.includes(process.argv[only + 1] ?? '')) continue;
      try {
        await run(page);
        if (problems.length) throw new Error(`page errors: ${problems.splice(0).join(' | ')}`);
        console.log(`ok   ${name}`);
      } catch (error) {
        failed++;
        console.log(`FAIL ${name}\n     ${error.message}`);
        if (problems.length) console.log(`     page errors: ${problems.splice(0).join(' | ')}`);
      }
    }
    console.log(`${TESTS.length - failed} passed, ${failed} failed`);
  } finally {
    await browser.close();
    server.close();
  }
  return failed ? 1 : 0;
}

process.exit(await main());
