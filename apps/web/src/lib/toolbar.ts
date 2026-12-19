/**
 * The toolbar as the user arranged it: which tools are taken off it and in what order each family lists the rest.
 * Kept in localStorage, on this device only; documents are not affected. A hidden tool still answers to its
 * keyboard shortcut and to the command palette.
 */
export interface ToolbarPrefs {
  /** Tools taken off the toolbar. */
  hidden: string[];
  /** For each family, the order its tools were put in; tools missing from the list keep their place after these. */
  order: Record<string, string[]>;
}

const KEY = 'pnm-toolbar';
/** The one tool that always stays: without it nothing could be picked or moved. */
export const ALWAYS_SHOWN = 'select';

export const DEFAULT_TOOLBAR: ToolbarPrefs = { hidden: [], order: {} };

export function loadToolbar(): ToolbarPrefs {
  try {
    const saved = JSON.parse(window.localStorage.getItem(KEY) ?? 'null') as Partial<ToolbarPrefs> | null;
    const strings = (list: unknown): string[] => (Array.isArray(list) ? list.filter((item): item is string => typeof item === 'string') : []);
    if (!saved || typeof saved !== 'object') return DEFAULT_TOOLBAR;
    const order: Record<string, string[]> = {};
    for (const [group, tools] of Object.entries(saved.order ?? {})) order[group] = strings(tools);
    return { hidden: strings(saved.hidden).filter((id) => id !== ALWAYS_SHOWN), order };
  } catch {
    return DEFAULT_TOOLBAR;
  }
}

export function saveToolbar(prefs: ToolbarPrefs): void {
  try {
    if (!prefs.hidden.length && !Object.keys(prefs.order).length) window.localStorage.removeItem(KEY);
    else window.localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch { /* Storage may be unavailable: the arrangement then lasts for this visit. */ }
}

/** A family's tools in the user's order: the ones they placed first, in their order, then the rest as they come. */
export function ordered<T extends string>(group: string, tools: readonly T[], prefs: ToolbarPrefs): T[] {
  const placed = (prefs.order[group] ?? []).filter((id): id is T => tools.includes(id as T));
  return [...placed, ...tools.filter((id) => !placed.includes(id))];
}

/** The families as the toolbar shows them: hidden tools left out, the rest in order, empty families gone. */
export function arrange<T extends string, G extends { id: string; tools: T[] }>(groups: readonly G[], prefs: ToolbarPrefs): G[] {
  return groups
    .map((group) => ({ ...group, tools: ordered(group.id, group.tools, prefs).filter((id) => id === ALWAYS_SHOWN || !prefs.hidden.includes(id)) }))
    .filter((group) => group.tools.length > 0);
}

/** The arrangement with one tool shown or hidden. */
export function toggled(prefs: ToolbarPrefs, id: string): ToolbarPrefs {
  if (id === ALWAYS_SHOWN) return prefs;
  const hidden = prefs.hidden.includes(id) ? prefs.hidden.filter((item) => item !== id) : [...prefs.hidden, id];
  return { ...prefs, hidden };
}

/** The arrangement with a tool moved one place up (`step` -1) or down (+1) within its family. */
export function moved<T extends string>(prefs: ToolbarPrefs, group: string, tools: readonly T[], id: T, step: -1 | 1): ToolbarPrefs {
  const list = ordered(group, tools, prefs);
  const at = list.indexOf(id), to = at + step;
  if (at < 0 || to < 0 || to >= list.length) return prefs;
  [list[at], list[to]] = [list[to], list[at]];
  return { ...prefs, order: { ...prefs.order, [group]: list } };
}
