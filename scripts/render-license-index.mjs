import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const reports = [
  ['THIRD_PARTY_LICENSES_RUST_CORE.html', 'Rust core and WebAssembly dependency graph'],
  ['THIRD_PARTY_LICENSES_RUST_DESKTOP.html', 'Tauri desktop dependency graph'],
  ['THIRD_PARTY_LICENSES_NPM.html', 'Svelte/Vite/TypeScript dependency graph'],
  ['THIRD_PARTY_LICENSES_NPM.json', 'Machine-readable npm dependency inventory'],
];
const escapeHtml = (value) => String(value).replace(/[&<>"']/g, (c) => ({
  '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
})[c]);
const items = reports.map(([file, description]) => {
  const exists = fs.existsSync(path.join(root, file));
  return `<li>${exists ? `<a href="${encodeURIComponent(file)}">${escapeHtml(file)}</a>` : `<code>${escapeHtml(file)}</code> <span class="pending">(not generated)</span>`} — ${escapeHtml(description)}</li>`;
}).join('\n');
const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>PnM — Third-party licenses</title><style>body{max-width:850px;margin:48px auto;padding:0 20px;background:#fbfaf6;color:#252821;font:15px/1.6 system-ui,sans-serif}h1{font:500 38px/1.15 Georgia,serif}section{padding:20px;border:1px solid #deded5;border-radius:12px;background:#fff}li{margin:12px 0}.pending{color:#a95f43}a{color:#a95f43}</style></head><body><h1>PnM — Third-party licenses</h1><p>PnM original source is licensed under PolyForm Noncommercial 1.0.0. Third-party components keep their own licenses. Read the <a href="LICENSE">PnM license (PolyForm Noncommercial)</a> and <a href="THIRD_PARTY_NOTICES.md">direct dependency notices</a>.</p><section><h2>Generated dependency reports</h2><ul>${items}</ul><p>Also see <a href="THIRD_PARTY_NOTICES.md">THIRD_PARTY_NOTICES.md</a> and <a href="docs/LICENSING.md">docs/LICENSING.md</a>. Run the report generator after installing dependencies and creating lockfiles.</p></section></body></html>`;
fs.writeFileSync(path.join(root, 'THIRD_PARTY_LICENSES.html'), html, 'utf8');
console.log('Wrote THIRD_PARTY_LICENSES.html');
