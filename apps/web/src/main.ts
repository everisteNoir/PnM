import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import { asked, embedded } from './lib/embed';
import { onLight } from './lib/ground';
import { prefetchMath } from './lib/math';
import { prepareCopies } from './lib/renderer';
import { loadTheme } from './lib/theme';

// iOS Safari still zooms the whole page on a pinch whatever the viewport says; the canvases do their own zooming.
// (Double-tap zoom is turned off with `touch-action: manipulation` in app.css, which keeps quick repeated taps working.)
for (const type of ['gesturestart', 'gesturechange', 'gestureend']) document.addEventListener(type, (event) => event.preventDefault());
if (embedded) document.documentElement.dataset.embed = '';
if (asked.ground) {
  document.documentElement.style.setProperty('--bg', asked.ground);
  document.documentElement.dataset.ground = onLight ? 'light' : 'dark';
}
// Set before the first paint so the Manim theme does not flash the Space one.
loadTheme(asked.theme ?? (embedded ? 'space' : null));
// The browser paints the loading circle without waiting for the style sheet (`circleFirst` in vite.config.ts), and WebKit would start the app without it too.
const sheet = document.querySelector<HTMLLinkElement>('link[rel="stylesheet"]');
if (sheet && !sheet.sheet) await new Promise((done) => { sheet.onload = sheet.onerror = done; });
const app = mount(App, {
  target: document.getElementById('app')!,
});

// KaTeX comes once the app is up and the browser is idle, ready for the first formula. A frame has none but those of its figure.
if (!embedded) prefetchMath(prepareCopies);

export default app;
