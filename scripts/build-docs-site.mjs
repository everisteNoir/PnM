// Copies the documentation site (docs/: index.html and every .md) into a folder and writes its sidebar
// from the files found there, so a new page needs no other change.
//   node scripts/build-docs-site.mjs apps/web/dist/docs
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const source = join(dirname(fileURLToPath(import.meta.url)), '..', 'docs');
const target = process.argv[2];
if (!target) throw new Error('usage: node scripts/build-docs-site.mjs <output folder>');
const out = resolve(target);
if (out === resolve(source)) throw new Error('the output folder must not be docs/ itself');

const files = readdirSync(source, { recursive: true }).map((file) => file.replaceAll('\\', '/')).filter((file) => file.endsWith('.md') || file === 'index.html').sort();
const pages = [];
for (const file of files) {
  mkdirSync(dirname(join(out, file)), { recursive: true });
  copyFileSync(join(source, file), join(out, file));
  const name = file.split('/').pop();
  if (file.endsWith('.md') && file !== 'README.md' && !name.startsWith('_')) {
    const heading = readFileSync(join(source, file), 'utf8').match(/^# +(.+?)\s*$/m)?.[1];
    pages.push({ file, title: (heading ?? name.slice(0, -3)).replace(/[[\]`*]/g, '') });
  }
}
pages.sort((a, b) => a.title.localeCompare(b.title, 'en'));
const sidebar = ['- [Home](/)', ...pages.map((page) => `- [${page.title}](/${encodeURI(page.file)})`)].join('\n');
writeFileSync(join(out, '_sidebar.md'), `${sidebar}\n`);
console.log(`documentation: ${pages.length + 1} pages written to ${out}`);
