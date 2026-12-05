import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const input = path.join(root, 'THIRD_PARTY_LICENSES_NPM.json');
const output = path.join(root, 'THIRD_PARTY_LICENSES_NPM.html');

if (!fs.existsSync(input)) {
  throw new Error(`Missing ${input}. Run the third-party license generation script first.`);
}

const packages = JSON.parse(fs.readFileSync(input, 'utf8'));
const escapeHtml = (value) => String(value ?? '').replace(/[&<>"']/g, (character) => ({
  '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
})[character]);
const entries = Object.entries(packages).sort(([a], [b]) => a.localeCompare(b));
const unknown = [];

const rows = entries.map(([packageId, metadata]) => {
  const license = Array.isArray(metadata.licenses)
    ? metadata.licenses.join(' OR ')
    : String(metadata.licenses ?? 'UNKNOWN');
  if (/^(UNKNOWN|UNLICENSED|UNLICENSE|SEE LICENSE)/i.test(license) || !license.trim()) {
    unknown.push(`${packageId}: ${license}`);
  }
  const repository = metadata.repository
    ? `<a rel="noreferrer" href="${escapeHtml(metadata.repository)}">upstream</a>`
    : '';
  const licenseFile = metadata.licenseFile
    ? `<code>${escapeHtml(path.basename(metadata.licenseFile))}</code>`
    : '<span class="muted">not found by scanner</span>';
  const guessed = license.includes('*') ? ' <strong class="warning">(detected from a license file; review)</strong>' : '';
  return `<tr><td><code>${escapeHtml(packageId)}</code></td><td>${escapeHtml(license)}${guessed}</td><td>${repository}</td><td>${licenseFile}</td></tr>`;
}).join('\n');

const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>PnM — npm third-party licenses</title>
<style>
:root{color-scheme:light;--ink:#252821;--muted:#686b62;--line:#deded5;--paper:#fbfaf6;--panel:#fff;--accent:#a95f43}
*{box-sizing:border-box}body{margin:0;background:var(--paper);color:var(--ink);font:14px/1.55 system-ui,-apple-system,"Segoe UI",sans-serif}
main{width:min(100% - 36px,1200px);margin:42px auto}h1{font:500 clamp(26px,4vw,40px)/1.15 Georgia,serif}
.summary,.table-wrap{padding:20px;border:1px solid var(--line);border-radius:12px;background:var(--panel);margin:18px 0}
.table-wrap{overflow:auto}table{width:100%;border-collapse:collapse;min-width:760px}th,td{text-align:left;vertical-align:top;padding:10px;border-bottom:1px solid var(--line)}th{font-size:12px;color:var(--muted)}code{overflow-wrap:anywhere;font:12px ui-monospace,Consolas,monospace}a{color:var(--accent)}.muted{color:var(--muted)}.warning{color:#a14e2f}
</style></head><body><main><h1>PnM — npm third-party licenses</h1>
<section class="summary"><strong>${entries.length} package entries</strong><p>This report is generated from the installed dependency tree under <code>apps/web</code>. License identifiers are read from package metadata or detected from package license files. Review any guessed or unknown entries before redistribution.</p>
<p>Discovered license files are copied to <code>THIRD_PARTY_NPM_LICENSE_FILES/</code> when available.</p>
${unknown.length ? `<p class="warning"><strong>${unknown.length} package(s) need manual license review.</strong></p><ul>${unknown.map((item) => `<li><code>${escapeHtml(item)}</code></li>`).join('')}</ul>` : '<p>No entries marked UNKNOWN/UNLICENSED by this report renderer.</p>'}</section>
<div class="table-wrap"><table><thead><tr><th>Package</th><th>License identifier</th><th>Upstream</th><th>License file</th></tr></thead><tbody>${rows}</tbody></table></div>
</main></body></html>`;
fs.writeFileSync(output, html, 'utf8');
console.log(`Wrote ${path.relative(root, output)} (${entries.length} packages).`);
if (unknown.length) {
  console.error('Unknown or unlicensed package entries were found. Review the report before distributing PnM.');
  process.exitCode = 2;
}
