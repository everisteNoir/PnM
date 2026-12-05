# Deploying PnM Web

PnM's web application is a static Vite site. The Rust geometry engine is compiled to WebAssembly during the deployment build; Tauri desktop binaries are not part of the web deployment.

## GitHub Pages (automatic)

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
- publishes `apps/web/dist` to GitHub Pages.

Pull requests continue to run the normal CI checks, but they do not publish the production site. Merge the pull request into `main` to deploy it.

### Base path

`apps/web/vite.config.ts` currently uses `base: './'`. This makes generated assets and the WebAssembly loader resolve relative to the deployed project directory (`/PnM/`) and also keeps local Vite and Tauri development paths usable. If the deployment location changes to a root-domain site or a custom base path, re-check the Vite `base` setting and the WebAssembly URL.

### Lockfiles

The current starter source does not include `apps/web/package-lock.json`; the workflow therefore uses `npm install`, not `npm ci`. For fully repeatable frontend dependency resolution, run `npm install` in `apps/web` locally and commit the generated `package-lock.json`. Then change the workflow install step to `npm ci`.

### Troubleshooting

- **Pages shows 404:** confirm **Settings → Pages → Source** is set to **GitHub Actions**, then inspect the latest workflow run.
- **The site loads but the geometry engine does not:** check that `apps/web/dist/wasm/pnm_core.js` and the corresponding `.wasm` file exist in the uploaded artifact; inspect the browser console for the failing URL.
- **Changes do not appear:** check that the deployment run for the latest `main` commit succeeded; perform a hard refresh after deployment.
- **A pull request did not update the live site:** that is intentional. Only pushes to `main` and manual workflow runs deploy production.

GitHub Pages publishes a public website. Do not put secrets, private construction files, or credentials in the deployed site bundle.

## Other static hosts

The build output is `apps/web/dist`. It can also be deployed to a static hosting provider such as Cloudflare Pages. The build command is `npm run build` from `apps/web`; the output directory is `apps/web/dist`. The build environment needs a stable Rust toolchain, the `wasm32-unknown-unknown` target, `wasm-pack`, and Node.js 22 or later.
