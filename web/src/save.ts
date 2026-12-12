import type { ChronicleEntry } from './ui';

const DB_NAME = 'numen';
const STORE = 'saves';
const KEY = 'main';

export interface SaveRecord {
  bytes: Uint8Array;
  meta: { savedAt: number; year: number; pop: number; kingdoms: number };
  ui: {
    cam: { x: number; y: number; zoom: number };
    speed: number;
    showTerritory: boolean;
    showNames: boolean;
    showResources: boolean;
    chronicle: ChronicleEntry[];
  };
}

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function run<T>(mode: IDBTransactionMode, op: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const req = op(db.transaction(STORE, mode).objectStore(STORE));
    req.onsuccess = () => {
      db.close();
      resolve(req.result);
    };
    req.onerror = () => {
      db.close();
      reject(req.error);
    };
  });
}

/** Copia la partida guardada actual a otra clave, por si no se puede abrir y hay que conservarla. */
export async function backupSave(): Promise<void> {
  const cur = await run<SaveRecord | undefined>('readonly', (s) => s.get(KEY) as IDBRequest<SaveRecord | undefined>);
  if (cur) await run('readwrite', (s) => s.put(cur, 'backup'));
}

export const putSave = (rec: SaveRecord) => run('readwrite', (s) => s.put(rec, KEY));
export const getSave = () => run<SaveRecord | undefined>('readonly', (s) => s.get(KEY) as IDBRequest<SaveRecord | undefined>);
