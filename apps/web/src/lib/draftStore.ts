/**
 * The local draft. Small ones are kept in localStorage, which is written at once (even while the page is closing);
 * a document too large for it goes to IndexedDB. Exactly one of the two holds the draft at any time.
 */
const KEY = 'pnm-autosave';
/** Drafts up to this many characters are tried in localStorage first (browsers allow about 5 million per site). */
const SMALL = 2_000_000;
const DATABASE = 'pnm';
const STORE = 'drafts';

/** Whether IndexedDB may hold a draft; unknown at first, so the first small write clears it. */
let inDatabase = true;
let database: Promise<IDBDatabase> | undefined;

function open(): Promise<IDBDatabase> {
  database ??= new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => { database = undefined; reject(request.error); };
  });
  return database;
}

async function run<T>(mode: IDBTransactionMode, act: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const transaction = db.transaction(STORE, mode);
    const request = act(transaction.objectStore(STORE));
    transaction.oncomplete = () => resolve(request.result);
    transaction.onabort = transaction.onerror = () => reject(transaction.error);
  });
}

/** Saves the draft; rejects only when neither store could take it. */
export async function writeDraft(text: string): Promise<void> {
  if (text.length <= SMALL) {
    try {
      window.localStorage.setItem(KEY, text);
      if (inDatabase) { inDatabase = false; void run('readwrite', (store) => store.delete(KEY)).catch(() => {}); }
      return;
    } catch { /* Full or unavailable: try the database. */ }
  }
  await run('readwrite', (store) => store.put(text, KEY));
  inDatabase = true;
  try { window.localStorage.removeItem(KEY); } catch { /* Unavailable. */ }
}

export async function readDraft(): Promise<string | null> {
  try {
    const small = window.localStorage.getItem(KEY);
    if (small) return small;
  } catch { /* Unavailable. */ }
  try {
    const large = await run<unknown>('readonly', (store) => store.get(KEY));
    inDatabase = typeof large === 'string';
    return typeof large === 'string' ? large : null;
  } catch {
    return null;
  }
}
