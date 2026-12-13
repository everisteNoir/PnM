import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';

// iOS Safari still zooms the whole page on a pinch whatever the viewport says; the canvases do their own zooming.
// (Double-tap zoom is turned off with `touch-action: manipulation` in app.css, which keeps quick repeated taps working.)
for (const type of ['gesturestart', 'gesturechange', 'gestureend']) document.addEventListener(type, (event) => event.preventDefault());
const app = mount(App, {
  target: document.getElementById('app')!,
});

export default app;
