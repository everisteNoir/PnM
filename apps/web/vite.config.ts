import { defineConfig, type Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
// @ts-expect-error The types of Node are not installed; only this file runs in Node.
import { createHash } from 'node:crypto';
// @ts-expect-error
import { readFileSync } from 'node:fs';

/**
 * Writes into index.html which engine the page was built with. The hash of its two files is part of their addresses, so a
 * page never runs with an engine of another build out of the browser's cache; the loading circle counts up to the size.
 */
const engine: Plugin = {
  name: 'pnm-engine',
  transformIndexHtml: {
    order: 'pre',
    handler(html) {
      const [glue, code] = ['pnm_core.js', 'pnm_core_bg.wasm'].map((name) => readFileSync(new URL(`public/wasm/${name}`, import.meta.url)));
      return html.replaceAll('%ENGINE_HASH%', createHash('sha256').update(glue).update(code).digest('hex').slice(0, 12)).replace('%ENGINE_SIZE%', code.length);
    },
  },
};

/** The style sheet of the app comes after the loading circle, which has a style of its own: the browser paints the circle without waiting for it. */
const circleFirst: Plugin = {
  name: 'pnm-circle-first',
  transformIndexHtml: {
    order: 'post',
    handler(html) {
      const sheet = html.match(/ *<link rel="stylesheet"[^>]*>\n/)?.[0] ?? '';
      return html.replace(sheet, '').replace('    <div id="app">', `${sheet}$&`);
    },
  },
};

export default defineConfig({
  base: './',
  plugins: [svelte(), engine, circleFirst],
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
  },
  clearScreen: false,
  build: {
    target: 'es2022',
    sourcemap: false,
    rollupOptions: {
      output: {
        manualChunks: undefined,
      },
    },
  },
});
