/// <reference types="vite/client" />

interface Window {
  /** From index.html, where the engine is fetched before the scripts of the app are there. */
  pnmLoad: {
    code: Promise<Response>;
    /** The app is ready: sweeps the rest of the circle, and tells when it has closed. */
    close(): Promise<void>;
  };
}
