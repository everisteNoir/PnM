import { writeDraft } from './draftStore';
import { readGeogebraXml, writeGgb } from './ggb';
import { pngFromSvg } from './png';
import type { FormulaText } from './outlines';
import type { ExportFormat, ImportReport, PnmEngine } from './types';

// Reading and writing files and the local draft. What the app shows afterwards is left to it.

export const MAX_IMPORT_BYTES = 16 * 1024 * 1024;

export function downloadFile(content: string | Uint8Array | Blob, mime: string, name: string): void {
  const blob = new Blob([content as BlobPart], { type: mime });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

// Publication presets: what a finished figure should look like for its destination.
export const PRESETS = {
  paper: { label: 'Paper figure', theme: 'print', grid: false, axes: false, labels: true },
  worksheet: { label: 'Worksheet', theme: 'print', grid: true, axes: true, labels: true },
  slide: { label: 'Slide (flat dark)', theme: 'universe', grid: false, axes: false, labels: true },
  manim: { label: 'Manim scene', theme: 'manim', grid: true, axes: true, labels: true },
} as const;
export type PresetId = keyof typeof PRESETS;

/** Font for PDF labels: a built-in face, or a TrueType file the user picked (embedded in the PDF). */
export type PdfFace = 'helvetica' | 'times' | 'courier' | 'custom';

const bare = (filename: string) => filename.replace(/\.pnm\.json$/i, '').replace(/\.json$/i, '') || 'construction';

/** The letters a PDF is written in, as the page has them to measure words with. */
export async function measured(face: PdfFace, font: Uint8Array | null): Promise<string | undefined> {
  if (face !== 'custom' || !font) return { times: '"Times New Roman", Times, serif', courier: '"Courier New", Courier, monospace', helvetica: undefined, custom: undefined }[face];
  document.fonts.add(await new FontFace('PnM labels', font as BufferSource).load());
  return '"PnM labels"';
}

/** Exports the 2D figure and hands it over as a download. `formulas` are its texts with formulas, as they read now. */
export async function saveFigure(engine: PnmEngine, format: ExportFormat, filename: string, preset: PresetId, face: PdfFace, font: Uint8Array | null, formulas: FormulaText[]): Promise<void> {
  const name = bare(filename);
  const { theme, grid, axes, labels } = PRESETS[preset];
  let typeset: string | undefined;
  if (formulas.length && format !== 'tikz') {
    const { forEngine, typesetTexts } = await import('./outlines');
    typeset = forEngine(await typesetTexts(engine, formulas, format === 'pdf' ? await measured(face, font) : undefined));
  }
  if (format === 'pdf') {
    const bytes = face === 'custom' && font ? engine.export_pdf_with_font(theme, grid, axes, labels, font, typeset) : engine.export_pdf(theme, grid, axes, labels, face === 'custom' ? 'helvetica' : face, typeset);
    downloadFile(bytes, 'application/pdf', `${name}.pdf`);
  } else if (format === 'png') {
    downloadFile(await pngFromSvg(engine.export_text('svg', theme, grid, axes, labels, typeset), 2), 'image/png', `${name}.png`);
  } else {
    const text = engine.export_text(format, theme, grid, axes, labels, typeset);
    downloadFile(text, format === 'svg' ? 'image/svg+xml;charset=utf-8' : 'text/x-tex;charset=utf-8', `${name}.${format === 'svg' ? 'svg' : 'tex'}`);
  }
}

/** Saves the construction as a GeoGebra `.ggb` file; returns what could not be written. */
export function saveGeogebra(engine: PnmEngine, filename: string): string[] {
  const { xml, skipped } = JSON.parse(engine.export_geogebra()) as { xml: string; skipped: string[] };
  downloadFile(writeGgb(xml), 'application/vnd.geogebra.file', `${bare(filename)}.ggb`);
  return skipped;
}

/** Saves the creases of the sheet of paper as a `.fold` file; returns what could not be written. */
export function saveFold(engine: PnmEngine, filename: string): string[] {
  const { text, skipped } = JSON.parse(engine.export_fold()) as { text: string; skipped: string[] };
  downloadFile(text, 'application/json', `${bare(filename)}.fold`);
  return skipped;
}

/** Loads a PnM project (.json), or imports a GeoGebra file (.ggb) or a crease pattern (.fold), into the engine. */
export async function readFile(engine: PnmEngine, file: File): Promise<{ report: ImportReport | null; filename: string; status: string }> {
  if (/\.(ggb|fold)$/i.test(file.name)) {
    const report = JSON.parse(/\.fold$/i.test(file.name) ? engine.import_fold(await file.text(), file.name)
      : engine.import_geogebra(await readGeogebraXml(await file.arrayBuffer()), file.name)) as ImportReport;
    return {
      report,
      filename: `${file.name.replace(/\.(ggb|fold)$/i, '')}.pnm.json`,
      status: report.skipped === 0
        ? `Imported ${report.imported} objects from ${file.name}`
        : `Imported ${report.imported} of ${report.total} objects — ${report.skipped} not supported`,
    };
  }
  engine.load_json(await file.text());
  return { report: null, filename: file.name.endsWith('.pnm.json') ? file.name : `${file.name.replace(/\.json$/i, '')}.pnm.json`, status: `Opened ${file.name}` };
}

/** The local draft. Storage may be unavailable or full: `failed` is told once, until a write succeeds again. */
export class Draft {
  private timer: ReturnType<typeof setTimeout> | undefined;
  private told = false;

  /** `json` gives the document as saved, or null while there is none to save; `saved` is told of every write. */
  constructor(private json: () => string | null, private failed: () => void, private saved: () => void) {}

  cancel(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  save = (): void => {
    this.cancel();
    const fail = () => {
      if (!this.told) this.failed();
      this.told = true;
    };
    try {
      const text = this.json();
      if (text === null) return;
      writeDraft(text).then(() => { this.told = false; this.saved(); }, fail);
    } catch {
      fail();
    }
  };

  /** Saves in a moment: serialising the whole construction on every drag event is wasteful. */
  later(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(this.save, 350);
  }

  /** An edit still waiting for its delayed write is saved before the page is hidden or closed. */
  flush = (): void => { if (this.timer !== undefined) this.save(); };
}
