import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const destination = path.join(root, 'apps/web/public/third-party');
fs.rmSync(destination, { recursive: true, force: true });
fs.mkdirSync(destination, { recursive: true });

const rootFiles = [
  'LICENSE',
  'THIRD_PARTY_NOTICES.md',
  'THIRD_PARTY_LICENSES.html',
  'THIRD_PARTY_LICENSES_NPM.json',
];
for (const name of rootFiles) {
  const source = path.join(root, name);
  if (fs.existsSync(source) && fs.statSync(source).isFile()) {
    fs.copyFileSync(source, path.join(destination, name));
  }
}

const licensingGuide = path.join(root, 'docs/LICENSING.md');
if (fs.existsSync(licensingGuide)) {
  const guideDestination = path.join(destination, 'docs');
  fs.mkdirSync(guideDestination, { recursive: true });
  fs.copyFileSync(licensingGuide, path.join(guideDestination, 'LICENSING.md'));
}

for (const name of fs.readdirSync(root)) {
  if (/^THIRD_PARTY_LICENSES_.*\.html$/i.test(name)) {
    fs.copyFileSync(path.join(root, name), path.join(destination, name));
  }
}

const npmLicenseSource = path.join(root, 'THIRD_PARTY_NPM_LICENSE_FILES');
if (fs.existsSync(npmLicenseSource)) {
  fs.cpSync(npmLicenseSource, path.join(destination, 'npm-license-files'), { recursive: true });
}

console.log(`Copied third-party notices to ${path.relative(root, destination)}.`);
