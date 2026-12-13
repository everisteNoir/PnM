// Verifies that committed license reports match the lockfiles and the license policy.
// Fails (exit 1) with the offending package and license; never auto-approves anything.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => fs.readFileSync(path.join(root, p), 'utf8');
const policy = JSON.parse(read('scripts/license-policy.json'));
const errors = [];
const fail = (m) => errors.push(m);

// ---------- npm ----------
const lock = JSON.parse(read('apps/web/package-lock.json')).packages;
const report = JSON.parse(read('THIRD_PARTY_LICENSES_NPM.json'));
const globToRe = (g) => new RegExp('^' + g.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*') + '$');
const reviewFor = (license, name) => {
  const r = policy.reviewRequired[license];
  return r && r.packages.some((g) => globToRe(g).test(name)) ? r : null;
};
const lockEntries = Object.entries(lock).filter(([k]) => k.startsWith('node_modules/'))
  .map(([k, v]) => [k.replace(/^.*node_modules\//, ''), v]);
const reportByKey = new Map(Object.entries(report).map(([k, v]) => [k, v]));

for (const [name, v] of lockEntries) {
  const id = `${name}@${v.version}`;
  const lic = v.license;
  if (!lic) fail(`npm ${id}: no license field in package-lock.json`);
  else if (!policy.allowedLicenses.includes(lic) && !reviewFor(lic, name)) {
    fail(`npm ${id}: license "${lic}" is outside scripts/license-policy.json`);
  }
  // Non-optional packages must be in the generated report. Optional platform binaries only
  // appear for the platform that ran the scan, so their license is checked via the lockfile above.
  if (!v.optional) {
    const e = reportByKey.get(id);
    if (!e) fail(`npm ${id}: missing from THIRD_PARTY_LICENSES_NPM.json (report is stale)`);
    else {
      const rl = Array.isArray(e.licenses) ? e.licenses.join(' OR ') : String(e.licenses);
      if (rl !== lic) fail(`npm ${id}: report says "${rl}" but lockfile says "${lic}"`);
      if (!e.licenseFile) fail(`npm ${id}: no license text file in the report`);
    }
  }
}
const lockIds = new Set(lockEntries.map(([n, v]) => `${n}@${v.version}`));
for (const [id, e] of reportByKey) {
  if (!lockIds.has(id)) fail(`npm ${id}: in report but not in package-lock.json (report is stale)`);
  if (/\*|UNKNOWN|UNLICENSED/i.test(String(e.licenses))) fail(`npm ${id}: guessed/unknown license "${e.licenses}"`);
}
for (const [id, e] of reportByKey) {
  const parts = e.licenseFile ? e.licenseFile.split(/[\\/]/) : [];
  const at = parts.lastIndexOf('THIRD_PARTY_NPM_LICENSE_FILES');
  const rel = at >= 0 ? path.join(...parts.slice(at)) : null;
  if (e.licenseFile && !rel) fail(`npm ${id}: license file path is outside THIRD_PARTY_NPM_LICENSE_FILES`);
  if (rel && !fs.existsSync(path.join(root, rel))) fail(`npm ${id}: license file ${rel} is missing`);
}

// ---------- Rust ----------
const rustReports = [
  { dir: '.', lock: 'Cargo.lock', html: 'THIRD_PARTY_LICENSES_RUST_CORE.html',
    targets: ['wasm32-unknown-unknown', 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'x86_64-apple-darwin'], args: ['--workspace'] },
  { dir: 'src-tauri', lock: 'src-tauri/Cargo.lock', html: 'THIRD_PARTY_LICENSES_RUST_DESKTOP.html',
    targets: ['x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'x86_64-apple-darwin'], args: [] },
];
for (const r of rustReports) {
  const lockPkgs = new Set([...read(r.lock).matchAll(/\[\[package\]\]\nname = "(.*?)"\nversion = "(.*?)"/g)].map((m) => `${m[1]} ${m[2]}`));
  const reported = new Set([...read(r.html).matchAll(/<strong>(.*?)<\/strong> <code>(.*?)<\/code>/g)].map((m) => `${m[1]} ${m[2]}`));
  for (const p of reported) if (!lockPkgs.has(p)) fail(`rust ${p}: in ${r.html} but not in ${r.lock} (report is stale)`);
  // Every crate that cargo really resolves for a distributed target must be in the report.
  for (const t of r.targets) {
    let out;
    try {
      out = execFileSync('cargo', ['tree', '--locked', ...r.args, '--target', t, '-e', 'normal,build,dev', '--prefix', 'none', '--format', '{p}'],
        { cwd: path.join(root, r.dir), encoding: 'utf8', maxBuffer: 64 << 20 });
    } catch (e) { fail(`rust: cargo tree failed for ${r.dir} / ${t}: ${e.message.split('\n')[0]}`); continue; }
    for (const line of out.split('\n')) {
      const m = line.match(/^(\S+) v(\S+)/);
      if (m && !line.includes('(/') && !reported.has(`${m[1]} ${m[2]}`)) fail(`rust ${m[1]} ${m[2]}: used on ${t} but missing from ${r.html}`);
    }
  }
}

// ---------- First-party manifests ----------
for (const f of ['Cargo.toml', 'src-tauri/Cargo.toml']) if (!/^license = "PolyForm-Noncommercial-1.0.0"$/m.test(read(f))) fail(`${f}: license must be "PolyForm-Noncommercial-1.0.0"`);
if (JSON.parse(read('apps/web/package.json')).license !== 'PolyForm-Noncommercial-1.0.0') fail('apps/web/package.json: license must be "PolyForm-Noncommercial-1.0.0"');
if (!/^Required Notice: Copyright/m.test(read('LICENSE')) || !/## No Liability/.test(read('LICENSE'))) fail('LICENSE: required notice or liability section is missing');
if (/Copyright \(c\)[^\n]*(TODO|PLACEHOLDER|\[)/i.test(read('LICENSE'))) fail('LICENSE: copyright holder is still a placeholder');

if (errors.length) {
  console.error(`License check FAILED (${errors.length} problem${errors.length > 1 ? 's' : ''}):`);
  for (const e of errors) console.error(' - ' + e);
  process.exit(1);
}
const review = lockEntries.filter(([n, v]) => reviewFor(v.license, n)).map(([n, v]) => `${n}@${v.version} (${v.license})`);
console.log(`License check passed: ${lockEntries.length} npm lock entries, Rust reports cover all resolved crates.`);
if (review.length) console.log(`Needs owner review (policy reviewRequired): ${review.join(', ')}`);
