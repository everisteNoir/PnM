# Deploying PnM Web

PnM's web application is a static Vite site. The Rust geometry engine is compiled to WebAssembly during the deployment build; Tauri desktop binaries are not part of the web deployment.

## GitHub Pages (automatic)

## Product behavior: open and use

The hosted site is the application itself, not a landing page. Users can open it and create constructions immediately. No account, sign-in, server API, or database is required for the current workflows. Geometry processing runs in the browser through Rust/WebAssembly.

The app autosaves a small draft to the current browser profile. This is local to that browser and origin; it is not cloud backup and will not follow a user to another device. Browser localStorage is not encrypted by PnM, so users should not put secrets in construction files. Users should download `.pnm.json` projects for portable storage. File imports are read in the browser and are not uploaded to a PnM server.


The repository includes `.github/workflows/deploy-pages.yml`.

1. Push the project to the `main` branch of `https://github.com/everisteNoir/PnM`.
2. Open **Settings → Pages** in the GitHub repository.
3. Under **Build and deployment → Source**, select **GitHub Actions**.
4. Open the **Actions** tab and select **Deploy PnM Web to GitHub Pages** to inspect the first run. The workflow also supports **Run workflow** for a manual deployment.
5. After the deployment succeeds, the project site is available at `https://everistenoir.github.io/PnM/`.

After the one-time Pages setting is enabled, every push to `main` automatically:

- installs the Rust WebAssembly target and `wasm-pack`;
- installs the Svelte/Vite dependencies;
- runs `svelte-check`;
- builds `pnm-wasm` and the Vite static bundle;
- copies the PnM MIT license, direct dependency notices, and any generated full license reports into the web asset directory;
- publishes `apps/web/dist` to GitHub Pages.

The deployed attribution index is available at `https://everistenoir.github.io/PnM/third-party/THIRD_PARTY_LICENSES.html`. The report index links to the complete Rust/npm reports when those have been generated; see [LICENSING.md](LICENSING.md) before making a release.

Pull requests continue to run the normal CI checks, but they do not publish the production site. Merge the pull request into `main` to deploy it: the deployment starts when the CI run on `main` has passed, and publishes the commit it passed on. If CI fails on `main`, the site stays as it was; re-running CI until it passes deploys it.

### Documentation site

The same deployment publishes the documentation at `https://everistenoir.github.io/PnM/docs/`, a [docsify](https://github.com/docsifyjs/docsify) site (MIT). `scripts/build-docs-site.mjs` copies `docs/index.html` and every Markdown file under `docs/` into the site and writes the sidebar from each file's `# Title`, so adding or changing a `.md` file and merging it into `main` is enough.

To see it locally:

```powershell
npm --prefix apps/web run build
node scripts/build-docs-site.mjs apps/web/dist/docs
npx --prefix apps/web vite preview apps/web --port 4180
```

Then open `http://localhost:4180/docs/`. The page loads docsify 5.1.0 from `cdn.jsdelivr.net`; it is not part of the app, which loads nothing from other sites except a figure that a link names (see [EMBEDDING.md](EMBEDDING.md)).

### Base path

`apps/web/vite.config.ts` currently uses `base: './'`. This makes generated assets and the WebAssembly loader resolve relative to the deployed project directory (`/PnM/`) and also keeps local Vite and Tauri development paths usable. If the deployment location changes to a root-domain site or a custom base path, re-check the Vite `base` setting and the WebAssembly URL.

### Lockfiles

`apps/web/package-lock.json` is committed and the workflows install with `npm ci`, so a lockfile that does not match `package.json` fails the build. Update it with `npm install` locally and commit it together with the manifest change.

### Troubleshooting

- **Pages shows 404:** confirm **Settings → Pages → Source** is set to **GitHub Actions**, then inspect the latest workflow run.
- **The site loads but the geometry engine does not:** check that `apps/web/dist/wasm/pnm_core.js` and the corresponding `.wasm` file exist in the uploaded artifact; inspect the browser console for the failing URL.
- **Changes do not appear:** check that CI passed on the latest `main` commit and that the deployment run after it succeeded; perform a hard refresh after deployment.
- **A pull request did not update the live site:** that is intentional. Only pushes to `main` that pass CI, and manual workflow runs, deploy production.

GitHub Pages publishes a public website. Do not put secrets, private construction files, or credentials in the deployed site bundle.

## Other static hosts

The build output is `apps/web/dist`. It can also be deployed to a static hosting provider such as Cloudflare Pages. The build command is `npm run build` from `apps/web`; the output directory is `apps/web/dist`. The build environment needs a stable Rust toolchain, the `wasm32-unknown-unknown` target, `wasm-pack`, and Node.js 22 or later.
