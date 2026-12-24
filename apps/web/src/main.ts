import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import { asked, embedded } from './lib/embed';
import { prefetchMath } from './lib/math';
import { loadTheme } from './lib/theme';

// iOS Safari still zooms the whole page on a pinch whatever the viewport says; the canvases do their own zooming.
// (Double-tap zoom is turned off with `touch-action: manipulation` in app.css, which keeps quick repeated taps working.)
for (const type of ['gesturestart', 'gesturechange', 'gestureend']) document.addEventListener(type, (event) => event.preventDefault());
if (embedded) document.documentElement.dataset.embed = '';
// Set before the first paint so the Manim theme does not flash the Space one.
loadTheme(asked.theme ?? (embedded ? 'space' : null));
const app = mount(App, {
  target: document.getElementById('app')!,
});

// KaTeX comes once the app is up and the browser is idle, ready for the first formula.
prefetchMath();

export default app;
