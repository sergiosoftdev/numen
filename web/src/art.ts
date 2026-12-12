import { kingdomRgb, type Rgb } from './colors';

/**
 * Pixel art detallado para cuando la cámara está cerca. Los humanos se componen por capas desde
 * rejillas de píxeles; los edificios, árboles y rocas se dibujan por código con sombreado, texturas
 * y el color del reino. Todo se cachea: cada sprite se genera una sola vez.
 */

const OUTLINE: Rgb = [14, 16, 24];
const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];

const mix = (a: Rgb, b: Rgb, t: number): Rgb => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const lighten = (c: Rgb, t: number) => mix(c, WHITE, t);
const darken = (c: Rgb, t: number) => mix(c, BLACK, t);
const hex = (c: Rgb) => `rgb(${Math.round(c[0])}, ${Math.round(c[1])}, ${Math.round(c[2])})`;

type Paint = (x: number, y: number, w: number, h: number, c: string) => void;

/** Lienzo con contorno oscuro de 1 px alrededor de todo lo dibujado. */
function paint(w: number, h: number, fn: (r: Paint) => void): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = w + 2;
  c.height = h + 2;
  const ctx = c.getContext('2d')!;
  fn((x, y, ww, hh, col) => {
    ctx.fillStyle = col;
    ctx.fillRect(x + 1, y + 1, ww, hh);
  });
  const img = ctx.getImageData(0, 0, w + 2, h + 2);
  const src = img.data;
  const out = new Uint8ClampedArray(src);
  const W = w + 2;
  for (let y = 0; y < h + 2; y++) {
    for (let x = 0; x < W; x++) {
      const i = (y * W + x) * 4;
      if (src[i + 3] > 0) continue;
      const near =
        (x > 0 && src[i - 4 + 3] > 0) || (x < W - 1 && src[i + 4 + 3] > 0) || (y > 0 && src[i - W * 4 + 3] > 0) || (y < h + 1 && src[i + W * 4 + 3] > 0);
      if (near) {
        out[i] = OUTLINE[0];
        out[i + 1] = OUTLINE[1];
        out[i + 2] = OUTLINE[2];
        out[i + 3] = 255;
      }
    }
  }
  ctx.putImageData(new ImageData(out, W, h + 2), 0, 0);
  return c;
}

/** Rejilla de caracteres a lienzo con contorno. Las filas cortas se rellenan con vacío. */
function fromRows(rows: string[], palette: Record<string, string>, mirror = false): HTMLCanvasElement {
  const w = Math.max(...rows.map((r) => r.length));
  return paint(w, rows.length, (r) => {
    rows.forEach((row, y) => {
      for (let x = 0; x < w; x++) {
        const ch = row[mirror ? w - 1 - x : x];
        const col = ch ? palette[ch] : undefined;
        if (col) r(x, y, 1, 1, col);
      }
    });
  });
}

const noise = (x: number, y: number, s = 0) => {
  let h = Math.imul(x * 374761393 + y * 668265263 + s * 2246822519, 1274126177) >>> 0;
  h ^= h >>> 13;
  return (Math.imul(h, 1103515245) >>> 0) / 4294967296;
};

// ------------------------------------------------------------------ Humanos

const SKIN: [string, string][] = [
  ['#f4cba3', '#d9a679'],
  ['#e2b085', '#c48d5e'],
  ['#c88d5e', '#a86d40'],
  ['#8e5b3b', '#6f4228'],
];
const HAIR: [string, string][] = [
  ['#3b2717', '#241609'],
  ['#6d4b2b', '#4c321a'],
  ['#d6b155', '#a98736'],
  ['#9c4426', '#702e17'],
];
/** Material de armadura por edad: cuero, bronce, hierro, acero. */
const ARMOR: { M: string; m: string; G: string; N: string; n: string; D: string; d: string }[] = [
  { M: '#9a6a3c', m: '#6e4a26', G: '#b98550', N: '#8a5a32', n: '#5e3a1d', D: '#a8763f', d: '#6e4a26' },
  { M: '#d98f3c', m: '#9b5f1f', G: '#f4c27a', N: '#8a5a32', n: '#5e3a1d', D: '#d98f3c', d: '#9b5f1f' },
  { M: '#b4bdca', m: '#727d8c', G: '#e6ecf3', N: '#8a5a32', n: '#5e3a1d', D: '#aab4c2', d: '#6a7482' },
  { M: '#e4edf6', m: '#8da2b8', G: '#ffffff', N: '#8a5a32', n: '#5e3a1d', D: '#dbe5ef', d: '#8296ac' },
];

const HEAD_SHORT = ['...hHHh...', '..hHHHHh..', '..HHSSHH..', '..SeSSeS..', '..sSSSSs..', '...sSSs...'];
const HEAD_LONG = ['...hHHh...', '..hHHHHh..', '..HHSSHH..', '.HSeSSeSH.', '.HsSSSSsH.', '.HHsSSsHH.'];
const BODY = ['.tuTTTTTt.', '.tTTTTTTt.', '.SKKkKKKS.', '..tTTTTt..'];
const LEGS_A = ['..PPPPPP..', '..PP..PP..', '..PP..PP..', '.OOO..OOO.'];
const LEGS_B = ['..PPPPPP..', '...PPPP...', '...PPPP...', '..OOOOOO..'];

const HATS: Record<number, string[]> = {
  1: ['...cCCc...', '..cCCCCc..', '.cCCCCCCc.'], // leñador: gorro de fieltro
  2: ['...yLLy...', '..yYYYYy..', '.yYYYYYYy.'], // minero: casco con lámpara
  3: ['....ww....', '..wWWWWw..', 'wWWWWWWWWw'], // granjero: sombrero de paja
};

const HELMS: string[][] = [
  ['...nNNn...', '..nNNNNn..', '..NNSSNN..'],
  ['....MM....', '..mMMMMm..', '..MMSSMM..'],
  ['...mMMm...', '..mMMMMm..', '..MMSSMM..', '..SemmeS..'],
  ['...RRRR...', '..mMMMMm..', '..MMMMMM..', '..MmmmmM..', '..MMMMMM..', '...mMMm...'],
];

const ARMOR_BODY = ['.mGMMMMMm.', '.mMMTTMMm.', '.SKMTTMKS.', '..tMTTMt..'];
const SHIELD = ['dDDd', 'DRRD', 'DRRD', 'dDDd', '.dd.'];

const humanCache = new Map<string, HTMLCanvasElement>();

/**
 * Persona detallada de 10×14 px. `job`: 0 vecino, 1 leñador, 2 minero, 3 granjero, 4 soldado.
 * `variant` (0-15) da piel y pelo; `age` es la edad tecnológica de su aldea.
 */
export function humanDetail(kingdom: number, job: number, age: number, variant: number, frame: number, facing: number): HTMLCanvasElement {
  const key = `${kingdom}|${job}|${job === 4 ? age : 0}|${variant}|${frame}|${facing}`;
  let s = humanCache.get(key);
  if (s) return s;

  const skin = variant & 3;
  const hair = (variant >> 2) & 3;
  const long = ((skin + hair) & 1) === 1;
  const rows: string[] = [...(long ? HEAD_LONG : HEAD_SHORT), ...BODY, ...(frame === 0 ? LEGS_A : LEGS_B)].map((r) => r);
  const patch = (r: number, src: string) => {
    rows[r] = src;
  };
  const kc = kingdom >= 0 ? kingdomRgb(kingdom) : ([150, 150, 150] as Rgb);
  const arm = ARMOR[Math.min(age, 3)];

  if (job >= 1 && job <= 3) HATS[job].forEach((row, i) => patch(i, row));
  if (job === 4) {
    HELMS[Math.min(age, 3)].forEach((row, i) => patch(i, row));
    if (age >= 1) ARMOR_BODY.forEach((row, i) => patch(6 + i, row));
    else patch(6, '.tuNNNNNt.');
    // Escudo en el brazo izquierdo.
    SHIELD.forEach((row, i) => {
      const y = 7 + i;
      patch(y, row.replace(/\./g, '').length === 0 ? rows[y] : [...rows[y]].map((ch, x) => (x < 4 && row[x] !== '.' ? row[x] : ch)).join(''));
    });
    if (age >= 2) {
      for (let y = 10; y < 14; y++) rows[y] = rows[y].replace(/O/g, 'm');
    }
  }

  const sk = SKIN[skin];
  const hr = HAIR[hair];
  const palette: Record<string, string> = {
    H: hr[0],
    h: hr[1],
    S: sk[0],
    s: sk[1],
    e: '#251a14',
    T: hex(kc),
    t: hex(darken(kc, 0.3)),
    u: hex(lighten(kc, 0.3)),
    R: hex(kc),
    K: '#5a3b20',
    k: '#e8c24a',
    P: '#4d4f66',
    p: '#363849',
    O: '#3a2a1e',
    C: '#4a8a40',
    c: '#2f6128',
    Y: '#e9b93a',
    y: '#a97a1a',
    L: '#fff4a8',
    W: '#e8cc72',
    w: '#b99440',
    M: arm.M,
    m: arm.m,
    G: arm.G,
    N: arm.N,
    n: arm.n,
    D: arm.D,
    d: arm.d,
  };
  s = fromRows(rows, palette, facing === 0);
  humanCache.set(key, s);
  return s;
}

// ------------------------------------------------------------------ Herramientas

const TOOL_GRIDS: Record<number, [string[], string[]]> = {
  // hacha
  1: [
    ['..GMM..', '..MMMm.', '...Wm..', '...W...', '...W...', '...W...', '...w...'],
    ['.......', '.......', '..mMM..', 'WWWMMG.', '..mMM..', '.......', '.......'],
  ],
  // pico
  2: [
    ['.mMMMm.', 'mM.W.Mm', '...W...', '...W...', '...W...', '...W...', '...w...'],
    ['.......', '.....M.', '.....Mm', 'WWWWWMG', '.....Mm', '.....M.', '.......'],
  ],
  // azada
  3: [
    ['...W...', '...W...', '...W...', '...W...', '...W...', '..mMM..', '..MM...'],
    ['.......', '.......', '.......', 'WWWWW..', '....mM.', '.....MM', '.......'],
  ],
  // espada
  4: [
    ['...G...', '...M...', '...M...', '...M...', '..kkk..', '...W...', '...w...'],
    ['.......', '.......', '..k....', 'WWkMMMG', '..k....', '.......', '.......'],
  ],
};

const toolCache = new Map<string, HTMLCanvasElement>();

export function toolDetail(job: number, swing: number, age: number, facing: number): HTMLCanvasElement {
  const key = `${job}|${swing}|${age}|${facing}`;
  let s = toolCache.get(key);
  if (!s) {
    const a = ARMOR[Math.min(age, 3)];
    s = fromRows(TOOL_GRIDS[job][swing], { W: '#8d6a3f', w: '#5e4224', M: age === 0 ? '#8d93a0' : a.M, m: age === 0 ? '#5f6572' : a.m, G: age === 0 ? '#c3c8d2' : a.G, k: '#e8c24a' }, facing === 0);
    toolCache.set(key, s);
  }
  return s;
}

// ------------------------------------------------------------------ Edificios

interface KPal {
  m: string;
  l: string;
  d: string;
  dd: string;
}

const kpal = (kingdom: number): KPal => {
  const c = kingdomRgb(kingdom);
  return { m: hex(c), l: hex(lighten(c, 0.32)), d: hex(darken(c, 0.28)), dd: hex(darken(c, 0.5)) };
};

/**
 * Estilos de construcción por cultura: 0 mediterráneo (cal y teja de barro), 1 nórdico (madera oscura y
 * tejado de turba), 2 eslavo (troncos y cúpulas de cebolla), 3 atlántico (piedra gris y entramado).
 * El tejado mezcla el color del reino con el material típico: el reino sigue reconociéndose.
 */
export const STYLE_NAMES = ['Mediterráneo', 'Nórdico', 'Eslavo', 'Atlántico'] as const;
const STYLES = [
  { roof: [196, 100, 62] as Rgb, mixR: 0.62, plaster: '#f6ecd2', plankA: '#e3cfa2', plankB: '#d2bb8a', plankE: '#9c7f4e', stone: '#e0cfa6', stoneD: '#b8a47c', stoneL: '#f2e6c6' },
  { roof: [84, 104, 66] as Rgb, mixR: 0.55, plaster: '#a5714a', plankA: '#6f4a2e', plankB: '#5f3f27', plankE: '#3b2616', stone: '#8b949c', stoneD: '#6a737b', stoneL: '#b4bdc4' },
  { roof: [150, 60, 48] as Rgb, mixR: 0.3, plaster: '#d4a46a', plankA: '#c0884f', plankB: '#a9743f', plankE: '#6e4824', stone: '#c98f7a', stoneD: '#a06c58', stoneL: '#e4b3a0' },
  { roof: [0, 0, 0] as Rgb, mixR: 0, plaster: '#efe3c4', plankA: '#b5895a', plankB: '#a67c4e', plankE: '#7a5530', stone: '#b3b7c1', stoneD: '#8b909b', stoneL: '#d5d8df' },
];
const styleOf = (style: number) => STYLES[Math.max(0, Math.min(3, style | 0))];

const kpalS = (kingdom: number, style: number): KPal => {
  const st = styleOf(style);
  const c = st.mixR > 0 ? mix(kingdomRgb(kingdom), st.roof, st.mixR) : kingdomRgb(kingdom);
  return { m: hex(c), l: hex(lighten(c, 0.32)), d: hex(darken(c, 0.28)), dd: hex(darken(c, 0.5)) };
};

/** Tejado a dos aguas con hileras de tejas y brillo en la cumbrera. */
function gable(r: Paint, cx: number, top: number, rows: number, spread: number, k: KPal, start = 2) {
  for (let y = 0; y < rows; y++) {
    const half = start + y * spread;
    const xl = Math.round(cx - half);
    const xr = Math.round(cx + half);
    const row = y % 2 === 0 ? k.m : k.d;
    r(xl, top + y, xr - xl, 1, row);
    r(xl, top + y, 1, 1, k.dd);
    r(xr - 1, top + y, 1, 1, k.dd);
    for (let x = xl + 1; x < xr - 1; x += 2) if (noise(x, y, 3) > 0.5) r(x, top + y, 1, 1, y % 2 === 0 ? k.l : k.m);
  }
  r(Math.round(cx) - 1, top, 2, 1, k.l);
}

function planks(r: Paint, x: number, y: number, w: number, h: number, a: string, b: string, edge: string) {
  for (let i = 0; i < w; i++) r(x + i, y, 1, h, i % 2 === 0 ? a : b);
  r(x, y, 1, h, edge);
  r(x, y + h - 1, w, 1, edge);
}

function bricks(r: Paint, x: number, y: number, w: number, h: number, base: string, dark: string, light: string) {
  r(x, y, w, h, base);
  for (let j = 0; j < h; j += 3) {
    r(x, y + j, w, 1, dark);
    for (let i = (j / 3) % 2 === 0 ? 0 : 3; i < w; i += 6) r(x + i, y + j + 1, 1, 2, dark);
  }
  r(x, y, w, 1, light);
  r(x, y, 1, h, light);
}

function windowAt(r: Paint, x: number, y: number, lit = true) {
  r(x - 1, y - 1, 5, 5, '#5a3b20');
  r(x, y, 3, 3, lit ? '#f7dc8a' : '#9db4c8');
  r(x + 1, y, 1, 3, '#5a3b20');
  r(x, y + 1, 3, 1, '#5a3b20');
}

const buildingCache = new Map<string, HTMLCanvasElement>();

/** Casa de 20×18 px que cambia con la edad: choza de pieles, cabaña, entramado, mansión de piedra. */
export function houseDetail(kingdom: number, rawAge: number, style = 3): HTMLCanvasElement {
  const age = Number.isFinite(rawAge) ? Math.max(0, Math.min(3, Math.floor(rawAge))) : 0;
  const key = `h|${kingdom}|${age}|${style}`;
  let s = buildingCache.get(key);
  if (s) return s;
  const k = kpalS(kingdom, style);
  const W = styleOf(style);
  s = paint(20, age === 2 ? 26 : age === 3 ? 34 : 18, (r) => {
    if (age === 0) {
      // Choza de pieles: cono de paja con banda del reino y postes cruzados.
      for (let y = 0; y < 13; y++) {
        const half = Math.min(9.5, 0.8 + y * 0.75);
        const xl = Math.round(10 - half);
        const xr = Math.round(10 + half);
        r(xl, 2 + y, xr - xl, 1, y % 3 === 0 ? '#b8923f' : '#d1ab56');
        r(xl, 2 + y, 1, 1, '#8a6a2a');
        r(xr - 1, 2 + y, 1, 1, '#8a6a2a');
        for (let x = xl + 1; x < xr - 1; x++) if (noise(x, y) > 0.72) r(x, 2 + y, 1, 1, '#ecc873');
      }
      r(9, 0, 1, 4, '#6b4a2a');
      r(11, 0, 1, 4, '#6b4a2a');
      for (let y = 8; y < 10; y++) {
        const half = Math.min(9.5, 0.8 + (y - 2) * 0.75);
        r(Math.round(10 - half) + 1, y + 2, Math.round(half * 2) - 2, 1, y === 8 ? k.l : k.m);
      }
      r(8, 14, 5, 4, '#2b1c10');
      r(9, 13, 3, 1, '#2b1c10');
      r(8, 14, 1, 4, k.d);
    } else if (age === 1) {
      // Cabaña de madera con tejado del reino y chimenea.
      planks(r, 3, 9, 14, 9, W.plankA, W.plankB, W.plankE);
      gable(r, 10, 2, 8, 1.25, k);
      r(14, 1, 3, 6, '#8a8f99');
      r(14, 1, 3, 1, '#c3c7d0');
      r(8, 12, 4, 6, '#4b3320');
      r(8, 12, 4, 1, '#6e4d2c');
      r(11, 15, 1, 1, '#f2d27a');
      windowAt(r, 4, 11);
    } else if (age === 2) {
      // Edificio de pisos: zócalo de piedra con tienda, dos plantas de entramado y tejado de tejas.
      r(2, 20, 16, 6, W.stoneD);
      for (let i = 0; i < 16; i += 4) r(2 + i, 20, 1, 6, '#7e838d');
      r(2, 22, 16, 1, '#7e838d');
      for (const y0 of [8, 14]) {
        r(2, y0, 16, 6, W.plaster);
        r(2, y0, 16, 1, '#5a3b20');
        r(2, y0 + 5, 16, 1, '#5a3b20');
        for (const x of [2, 7, 12, 17]) r(x, y0, 1, 6, '#5a3b20');
      }
      r(1, 13, 18, 1, '#6e4d2c');
      gable(r, 10, 0, 8, 1.3, k, 3);
      r(15, 0, 3, 5, '#8a8f99');
      windowAt(r, 3, 9);
      windowAt(r, 9, 9);
      windowAt(r, 14, 9);
      windowAt(r, 3, 15, noise(3, 15) > 0.4);
      windowAt(r, 9, 15);
      windowAt(r, 14, 15, noise(14, 15) > 0.4);
      r(8, 21, 4, 5, '#3f2a18');
      r(8, 21, 4, 1, '#6e4d2c');
      r(3, 22, 3, 3, '#f4d98a');
      r(14, 22, 3, 3, '#f4d98a');
    } else {
      // Bloque de piedra de cinco plantas con buhardillas, balcones y pendón.
      bricks(r, 2, 8, 16, 26, W.stone, W.stoneD, W.stoneL);
      gable(r, 10, 1, 7, 1.4, k, 2);
      r(8, 4, 4, 5, '#cfd3da');
      windowAt(r, 9, 5);
      for (const y0 of [10, 16, 22]) {
        r(1, y0 + 4, 18, 1, '#6c717c');
        windowAt(r, 3, y0, noise(3, y0) > 0.35);
        windowAt(r, 9, y0, noise(9, y0) > 0.35);
        windowAt(r, 14, y0, noise(14, y0) > 0.35);
      }
      r(8, 28, 4, 6, '#3f2a18');
      r(8, 28, 4, 1, '#6e4d2c');
      windowAt(r, 3, 28);
      windowAt(r, 14, 28);
      r(10, -1, 1, 3, '#2a2a33');
      r(11, -1, 3, 2, k.m);
      r(11, 0, 2, 1, k.l);
    }
  });
  buildingCache.set(key, s);
  return s;
}

/** Ayuntamiento de 30×24 px: sala de madera, sala de piedra o castillo, con banderas del reino. */
export function hallDetail(kingdom: number, rawAge: number, style = 3): HTMLCanvasElement {
  const age = Number.isFinite(rawAge) ? Math.max(0, Math.min(3, Math.floor(rawAge))) : 0;
  const key = `H|${kingdom}|${age >= 3 ? 3 : age >= 2 ? 2 : 0}|${style}`;
  let s = buildingCache.get(key);
  if (s) return s;
  const k = kpalS(kingdom, style);
  const banner = (r: Paint, x: number, y: number, len: number) => {
    r(x, y, 1, len + 3, '#2a2a33');
    r(x + 1, y + 1, 4, len, k.m);
    r(x + 1, y + 1, 4, 1, k.l);
    r(x + 1, y + len, 2, 1, k.d);
    r(x + 3, y + len, 2, 1, k.d);
  };
  s = paint(30, 24, (r) => {
    if (age < 2) {
      // Gran sala de madera con tejado de paja y pendones.
      for (let y = 0; y < 10; y++) {
        const half = Math.min(13, 3 + y * 1.1);
        const xl = Math.round(15 - half);
        const xr = Math.round(15 + half);
        r(xl, 3 + y, xr - xl, 1, y % 2 === 0 ? '#cda24f' : '#b8893a');
        r(xl, 3 + y, 1, 1, '#8a6a2a');
        r(xr - 1, 3 + y, 1, 1, '#8a6a2a');
        for (let x = xl + 1; x < xr - 1; x += 2) if (noise(x, y, 5) > 0.55) r(x, 3 + y, 1, 1, '#e8c873');
      }
      r(5, 8, 20, 2, k.m);
      r(5, 8, 20, 1, k.l);
      planks(r, 4, 13, 22, 11, '#b5895a', '#a67c4e', '#7a5530');
      r(12, 16, 6, 8, '#3f2a18');
      r(13, 15, 4, 1, '#3f2a18');
      r(12, 16, 6, 1, '#6e4d2c');
      r(14, 19, 1, 1, '#f2d27a');
      r(6, 17, 3, 3, '#f7dc8a');
      r(21, 17, 3, 3, '#f7dc8a');
      banner(r, 2, 10, 8);
      banner(r, 24, 10, 8);
    } else if (age === 2) {
      // Ayuntamiento de piedra con torre central y tejado del reino.
      bricks(r, 3, 12, 24, 12, '#b3b7c1', '#8b909b', '#d5d8df');
      gable(r, 15, 5, 7, 1.0, k, 5);
      bricks(r, 11, 3, 8, 10, '#bfc3cc', '#8b909b', '#dfe2e8');
      r(13, 5, 4, 4, '#f4efe0');
      r(14, 6, 1, 2, '#2a2a33');
      gable(r, 15, 0, 4, 1.4, k, 1);
      r(14, 1, 2, 1, k.l);
      r(12, 17, 6, 7, '#3f2a18');
      r(13, 16, 4, 1, '#3f2a18');
      r(14, 20, 1, 1, '#f2d27a');
      for (const x of [6, 21]) {
        r(x - 1, 15, 5, 5, '#5a3b20');
        r(x, 16, 3, 3, '#f7dc8a');
      }
      banner(r, 4, 7, 7);
      banner(r, 24, 7, 7);
    } else {
      // Castillo: dos torres con almenas y conos del reino, puerta con rastrillo.
      bricks(r, 5, 11, 20, 13, '#b3b7c1', '#8b909b', '#d5d8df');
      for (let x = 5; x < 25; x += 4) r(x, 9, 2, 3, '#b3b7c1');
      for (const tx of [1, 21]) {
        bricks(r, tx, 7, 8, 17, '#c1c5ce', '#8b909b', '#e2e5eb');
        for (let x = tx; x < tx + 8; x += 3) r(x, 5, 2, 3, '#c1c5ce');
        gable(r, tx + 4, 0, 6, 0.75, k, 1.2);
        r(tx + 3, 12, 2, 3, '#2a2a33');
      }
      r(12, 15, 6, 9, '#2a1d12');
      r(13, 14, 4, 1, '#2a1d12');
      for (let x = 13; x < 18; x += 2) r(x, 15, 1, 9, '#6a707b');
      for (let y = 17; y < 24; y += 3) r(12, y, 6, 1, '#6a707b');
      r(14, 5, 1, 6, '#2a2a33');
      r(15, 5, 6, 4, k.m);
      r(15, 5, 6, 1, k.l);
      r(15, 8, 2, 1, k.d);
      r(18, 8, 3, 1, k.d);
    }
  });
  buildingCache.set(key, s);
  return s;
}

// ------------------------------------------------------------------ Naturaleza

const treeCache = new Map<string, HTMLCanvasElement>();

function disc(r: Paint, cx: number, cy: number, rad: number, col: string) {
  for (let y = -rad; y <= rad; y++) {
    const half = Math.round(Math.sqrt(rad * rad - y * y));
    r(cx - half, cy + y, half * 2 + 1, 1, col);
  }
}

/** Árbol de 15×18 px con copa en racimos y volumen; cambia con la estación y se vuelve esqueleto con nieve en invierno. */
export function treeDetail(season: number, variant: number): HTMLCanvasElement {
  const key = `${season}|${variant}`;
  let s = treeCache.get(key);
  if (s) return s;
  const pal = [
    ['#8ee06a', '#5fbf48', '#3e9335'], // primavera
    ['#5fbf48', '#3f9a38', '#2a7028'], // verano
    ['#f4bf4a', '#e0842f', '#b0521d'], // otoño
  ][Math.min(season, 2)];
  s = paint(15, 18, (r) => {
    // Tronco con sombra
    r(6, 11, 3, 7, '#6e4829');
    r(6, 11, 1, 7, '#8a5e38');
    r(8, 12, 1, 6, '#4f321b');
    r(5, 16, 5, 2, '#4f321b');
    if (season === 3) {
      // Invierno: ramas desnudas con nieve.
      r(7, 4, 1, 8, '#5a4630');
      r(4, 6, 4, 1, '#5a4630');
      r(8, 5, 4, 1, '#5a4630');
      r(3, 4, 1, 3, '#5a4630');
      r(11, 3, 1, 3, '#5a4630');
      r(4, 5, 4, 1, '#f1f6fc');
      r(8, 4, 4, 1, '#f1f6fc');
      r(5, 10, 5, 1, '#f1f6fc');
      return;
    }
    const sh = variant === 1 ? 1 : 0;
    // Copa: base oscura, medio y luz arriba a la izquierda.
    disc(r, 7, 8 + sh, 6, pal[2]);
    disc(r, 4, 6, 3, pal[2]);
    disc(r, 10, 6, 3, pal[2]);
    disc(r, 7, 6 + sh, 5, pal[1]);
    disc(r, 5, 5, 3, pal[1]);
    disc(r, 9, 5, 3, pal[1]);
    disc(r, 6, 4 + sh, 3, pal[0]);
    disc(r, 4, 5, 2, pal[0]);
    for (let i = 0; i < 9; i++) {
      const x = 2 + Math.floor(noise(i, variant, 9) * 11);
      const y = 2 + Math.floor(noise(i, variant, 11) * 9);
      r(x, y, 1, 1, noise(i, variant, 13) > 0.5 ? pal[0] : pal[2]);
    }
  });
  treeCache.set(key, s);
  return s;
}

/** Pico rocoso de 18×13 px con cara iluminada, cara en sombra y cima nevada. */
export function peakDetail(variant: number): HTMLCanvasElement {
  const key = `peak|${variant}`;
  let s = treeCache.get(key);
  if (s) return s;
  const tall = 8 + (variant % 3);
  s = paint(18, 13, (r) => {
    const top = 13 - tall - 1;
    for (let y = 0; y <= tall; y++) {
      const half = 1 + y * (8 / tall);
      const xl = Math.round(9 - half);
      const xr = Math.round(9 + half);
      r(xl, top + y, xr - xl, 1, '#7c808c');
      // cara iluminada a la izquierda de la arista
      r(xl, top + y, Math.round((xr - xl) * 0.55), 1, '#9a9ea9');
      r(xl, top + y, 1, 1, '#b4b8c2');
      r(xr - 1, top + y, 1, 1, '#5d616d');
      for (let x = xl + 1; x < xr - 1; x++) if (noise(x, y, variant) > 0.8) r(x, top + y, 1, 1, '#6a6e7a');
    }
    // Nieve en la cima
    for (let y = 0; y < Math.min(4, tall); y++) {
      const half = 1 + y * (8 / tall);
      r(Math.round(9 - half), top + y, Math.round(half * 2), 1, y === 3 ? '#cfd6e2' : '#f2f6fb');
    }
  });
  treeCache.set(key, s);
  return s;
}

/** Peñasco suelto de 9×7 px. */
export function boulderDetail(variant: number): HTMLCanvasElement {
  const key = `boulder|${variant}`;
  let s = treeCache.get(key);
  if (s) return s;
  s = paint(9, 7, (r) => {
    disc(r, 4, 3, 3, '#8b8f9b');
    r(1, 3, 7, 3, '#8b8f9b');
    r(2, 1, 4, 2, '#adb1bc');
    r(1, 2, 2, 2, '#adb1bc');
    r(5, 4, 3, 2, '#666a76');
    r(2, 6, 6, 1, '#666a76');
    if (variant % 2) r(5, 2, 1, 1, '#ced2db');
  });
  treeCache.set(key, s);
  return s;
}

/** Entrada de mina de 16×12 px: marco de vigas, boca oscura y carretilla. */
export function mineDetail(): HTMLCanvasElement {
  let s = treeCache.get('mine');
  if (s) return s;
  s = paint(16, 12, (r) => {
    r(1, 2, 14, 10, '#6a6e7a');
    r(1, 2, 14, 1, '#9a9ea9');
    r(3, 4, 10, 8, '#1a1520');
    r(2, 3, 12, 1, '#8d6a3f');
    r(2, 3, 1, 9, '#8d6a3f');
    r(13, 3, 1, 9, '#8d6a3f');
    r(2, 3, 1, 9, '#a98050');
    r(4, 10, 8, 1, '#6e4d2c');
    r(5, 9, 4, 3, '#555a66');
    r(5, 9, 4, 1, '#8a909c');
    r(6, 11, 1, 1, '#2a2a33');
    r(8, 11, 1, 1, '#2a2a33');
  });
  treeCache.set('mine', s);
  return s;
}

/** Carro de mercader de 12×9 px con toldo del color de su reino. */
export function cartDetail(kingdom: number): HTMLCanvasElement {
  const key = `cart|${kingdom}`;
  let s = treeCache.get(key);
  if (s) return s;
  const k = kpal(kingdom);
  s = paint(13, 9, (r) => {
    r(1, 3, 10, 4, '#9a6a3c');
    r(1, 3, 10, 1, '#c08a52');
    r(1, 6, 10, 1, '#6e4a26');
    r(2, 0, 8, 3, k.m);
    r(2, 0, 8, 1, k.l);
    r(3, 3, 6, 1, '#d9c27a');
    r(2, 6, 3, 3, '#2a2a33');
    r(8, 6, 3, 3, '#2a2a33');
    r(3, 7, 1, 1, '#8a8f99');
    r(9, 7, 1, 1, '#8a8f99');
    r(11, 4, 2, 1, '#6e4a26');
  });
  treeCache.set(key, s);
  return s;
}

/** Puerto de 20×16 px: muelle de madera, cajas, grúa y pendón del reino. */
export function portDetail(kingdom: number): HTMLCanvasElement {
  const key = `port|${kingdom}`;
  let s = treeCache.get(key);
  if (s) return s;
  const k = kpal(kingdom);
  s = paint(20, 16, (r) => {
    // Tablones del muelle
    for (let x = 0; x < 20; x++) r(x, 10, 1, 4, x % 2 ? '#a8794a' : '#8d6338');
    r(0, 10, 20, 1, '#c79862');
    r(0, 13, 20, 1, '#5e4224');
    for (const x of [2, 9, 16]) r(x, 14, 2, 2, '#4a3520');
    // Cajas y barril
    r(3, 6, 5, 4, '#b5895a');
    r(3, 6, 5, 1, '#d1a56e');
    r(5, 6, 1, 4, '#6e4a26');
    r(8, 7, 4, 3, '#9a6a3c');
    r(9, 8, 2, 1, '#c79862');
    // Grúa
    r(14, 1, 1, 9, '#5e4224');
    r(10, 1, 6, 1, '#5e4224');
    r(10, 2, 1, 4, '#3b3b46');
    r(9, 6, 3, 2, '#8a8f99');
    // Pendón
    r(17, 0, 1, 7, '#2a2a33');
    r(18, 1, 2, 3, k.m);
    r(18, 1, 2, 1, k.l);
  });
  treeCache.set(key, s);
  return s;
}

/** Barco de 18×15 px con velas del color del reino. */
export function shipDetail(kingdom: number): HTMLCanvasElement {
  const key = `ship|${kingdom}`;
  let s = treeCache.get(key);
  if (s) return s;
  const k = kpal(kingdom);
  s = paint(18, 15, (r) => {
    r(8, 0, 1, 10, '#5e4224');
    // Vela mayor con franja del reino
    r(9, 1, 7, 7, '#efe7d2');
    r(9, 1, 7, 1, '#ffffff');
    r(9, 4, 7, 2, k.m);
    r(9, 4, 7, 1, k.l);
    r(10, 7, 6, 1, '#c8bfa6');
    // Vela de proa
    r(3, 3, 5, 5, '#e2d9c0');
    r(3, 3, 5, 1, '#ffffff');
    // Casco
    r(1, 10, 16, 2, '#8a5a32');
    r(2, 12, 14, 2, '#6e4a26');
    r(1, 10, 16, 1, '#b07a46');
    r(4, 11, 1, 1, '#2a2a33');
    r(8, 11, 1, 1, '#2a2a33');
    r(12, 11, 1, 1, '#2a2a33');
    r(15, 9, 2, 1, '#6e4a26');
  });
  treeCache.set(key, s);
  return s;
}

// ------------------------------------------------------------------ Edificios icónicos

const STONE = { l: '#e6e0cf', m: '#cdc5ae', d: '#9d957c', dd: '#6f6853' };

/** Elipse rellena por filas: devuelve para cada fila (y) el semiancho. */
function ellipseRows(r: Paint, cx: number, top: number, rx: number, ry: number, color: (y: number) => string) {
  for (let y = 0; y <= ry * 2; y++) {
    const t = (y - ry) / ry;
    const half = Math.round(rx * Math.sqrt(Math.max(0, 1 - t * t)));
    if (half > 0) r(cx - half, top + y, half * 2, 1, color(y));
  }
}

/**
 * Edificios que lucen las ciudades grandes. kind: 3 coliseo, 4 templo (catedral con la edad), 5 estatua,
 * 6 fuente, 7 biblioteca. El tamaño del lienzo sigue a la huella: 4×4, 3×3, 1×1, 2×2 y 3×3 tiles.
 */
export function landmarkDetail(kind: number, kingdom: number, rawAge: number, style = 3): HTMLCanvasElement {
  const age = Number.isFinite(rawAge) ? Math.max(0, Math.min(3, Math.floor(rawAge))) : 0;
  const key = `L|${kind}|${kingdom}|${kind === 4 ? (age >= 3 ? 1 : 0) : 0}|${style}`;
  let s = buildingCache.get(key);
  if (s) return s;
  const k = kpalS(kingdom, style);
  const W0 = styleOf(style);
  if (kind === 3) {
    // Coliseo: anfiteatro elíptico de arcos con arena al descubierto y pendón del reino.
    s = paint(40, 26, (r) => {
      ellipseRows(r, 20, 4, 19, 10, (y) => (y < 7 ? STONE.l : y < 14 ? STONE.m : STONE.d));
      ellipseRows(r, 20, 7, 13, 4, (y) => (y < 4 ? '#a98c55' : '#c4a76b'));
      for (let y = 1; y < 8; y++) r(11 + ((y * 7) % 18), 8 + (y % 3), 1, 1, '#8c7243');
      for (const row of [14, 18]) {
        for (let x = 5; x < 36; x += 4) {
          const t = (row + 2 - 14) / 10;
          const half = Math.round(19 * Math.sqrt(Math.max(0, 1 - (((row + 2 - 14) / 10) * 0.9) ** 2)));
          if (Math.abs(x - 20) < half - 2 && t < 1) {
            r(x, row + 1, 2, 3, STONE.dd);
            r(x, row, 2, 1, STONE.dd);
          }
        }
      }
      r(8, 13, 24, 1, STONE.l);
      r(19, 0, 1, 6, '#2a2a33');
      r(20, 0, 5, 3, k.m);
      r(20, 0, 3, 1, k.l);
    });
  } else if (kind === 4 && style === 2) {
    // Iglesia eslava: cuerpo encalado y cúpulas de cebolla del color del reino con cruz dorada.
    const onion = (r: Paint, cx: number, top: number, sc: number) => {
      const half = [1, 2, 3, 4, 4, 3, 2, 1];
      for (let y = 0; y < 8; y++) {
        const h = Math.max(1, Math.round(half[y] * sc));
        r(cx - h, top + y * sc, h * 2, Math.ceil(sc), y % 3 === 0 ? k.l : y > 5 ? k.d : k.m);
      }
      r(cx, top - 3, 1, 4, '#f4d98a');
      r(cx - 1, top - 2, 3, 1, '#f4d98a');
    };
    s = paint(30, 34, (r) => {
      r(6, 16, 18, 16, '#f2ecd9');
      r(6, 16, 18, 1, '#cfc7ae');
      r(11, 10, 8, 7, '#f2ecd9');
      onion(r, 15, 2, 1.4);
      for (const x of [7, 21]) {
        r(x, 11, 3, 6, '#f2ecd9');
        onion(r, x + 1, 6, 0.8);
      }
      for (const x of [9, 13, 18]) r(x, 20, 2, 4, '#3a2a1c');
      r(14, 26, 3, 6, '#3a2a1c');
      r(4, 32, 22, 2, '#cfc7ae');
    });
  } else if (kind === 4 && style === 1) {
    // Iglesia de madera de pie: tejados escalonados oscuros, entramado de tablas y cruz.
    s = paint(26, 36, (r) => {
      r(6, 24, 14, 10, '#4a3220');
      for (let x = 6; x < 20; x += 2) r(x, 24, 1, 10, '#3b2616');
      r(11, 27, 4, 7, '#1f140b');
      for (let t = 0; t < 4; t++) {
        const half = 11 - t * 2;
        const y = 22 - t * 6;
        for (let j = 0; j < 5; j++) r(13 - (half - j), y + j, (half - j) * 2, 1, j % 2 ? '#3a2a1c' : '#2d2118');
        r(13 - half, y + 5, half * 2, 1, k.d);
      }
      r(12, 0, 2, 3, '#2d2118');
      r(11, 1, 4, 1, '#2d2118');
      r(3, 33, 20, 3, '#6a737b');
    });
  } else if (kind === 4 && style === 0) {
    // Basílica de cúpula: columnas, cúpula de teja y linterna.
    s = paint(30, 30, (r) => {
      ellipseRows(r, 15, 2, 9, 8, (y) => (y < 5 ? k.l : y < 11 ? k.m : k.d));
      r(14, 0, 2, 3, '#f4d98a');
      r(5, 15, 20, 3, W0.stoneL);
      for (const x of [6, 11, 16, 21]) {
        r(x, 18, 3, 8, W0.plaster);
        r(x + 2, 18, 1, 8, W0.stoneD);
      }
      r(13, 20, 4, 6, '#3a2a1c');
      r(3, 26, 24, 4, W0.stone);
    });
  } else if (kind === 4 && age < 3) {
    // Templo clásico: escalinata, columnas y frontón triangular con el color del reino.
    s = paint(30, 26, (r) => {
      for (let y = 0; y < 7; y++) {
        const half = 2 + y * 2;
        r(15 - half, 1 + y, half * 2, 1, y % 2 ? STONE.m : STONE.l);
      }
      r(15 - 6, 5, 12, 2, k.m);
      r(3, 8, 24, 2, STONE.d);
      for (const x of [5, 9, 13, 17, 21]) {
        r(x, 10, 3, 11, STONE.l);
        r(x + 2, 10, 1, 11, STONE.d);
        r(x - 1, 10, 5, 1, STONE.m);
        r(x - 1, 20, 5, 1, STONE.m);
      }
      r(14, 12, 3, 8, '#3a2a1c');
      r(1, 21, 28, 2, STONE.m);
      r(0, 23, 30, 3, STONE.d);
    });
  } else if (kind === 4) {
    // Catedral: dos torres con agujas, nave con rosetón y portal.
    s = paint(30, 38, (r) => {
      for (const x0 of [3, 21]) {
        r(x0, 12, 6, 24, STONE.m);
        r(x0 + 5, 12, 1, 24, STONE.d);
        for (let y = 0; y < 10; y++) r(x0 + 3 - Math.floor(y / 3) * 1 - (y < 9 ? 0 : 0), 2 + y, Math.max(1, 2 + Math.floor(y / 3) * 2 - (y > 8 ? 2 : 0)), 1, y % 2 ? k.d : k.m);
        r(x0 + 2, 0, 1, 3, '#2a2a33');
        r(x0 + 1, 16, 1, 5, '#2a3a52');
        r(x0 + 4, 16, 1, 5, '#2a3a52');
        r(x0 + 1, 24, 1, 5, '#2a3a52');
        r(x0 + 4, 24, 1, 5, '#2a3a52');
      }
      r(9, 16, 12, 20, STONE.l);
      for (let y = 0; y < 6; y++) r(15 - (1 + y), 10 + y, 2 + y * 2, 1, y % 2 ? k.d : k.m);
      ellipseRows(r, 15, 19, 4, 4, (y) => (y % 2 ? '#e87aa0' : '#7ab8e8'));
      r(14, 22, 2, 2, '#f4d98a');
      r(12, 29, 6, 7, '#2e1e12');
      r(13, 28, 4, 1, '#2e1e12');
      r(8, 36, 14, 2, STONE.d);
    });
  } else if (kind === 5) {
    // Estatua heroica sobre pedestal, con la banda del reino.
    const pose = Math.abs(kingdom) % 3;
    s = paint(10, 22, (r) => {
      r(1, 18, 8, 4, STONE.m);
      r(1, 18, 8, 1, STONE.l);
      r(1, 21, 8, 1, STONE.d);
      r(2, 15, 6, 3, STONE.l);
      r(2, 17, 6, 1, k.m);
      r(3, 6, 4, 9, '#b9a26a');
      r(6, 6, 1, 9, '#8d7a47');
      r(3, 2, 4, 4, '#c8b077');
      r(4, 3, 1, 1, '#6b5a2c');
      if (pose === 0) {
        r(7, 1, 1, 9, '#d8dde5');
        r(6, 0, 3, 1, '#d8dde5');
      } else if (pose === 1) {
        r(1, 5, 2, 4, '#b9a26a');
        r(0, 4, 2, 2, '#b9a26a');
      } else {
        r(7, 4, 2, 6, '#b9a26a');
        r(8, 3, 2, 2, k.m);
      }
    });
  } else if (kind === 6) {
    // Fuente de plaza: pilón de piedra, agua y surtidor central.
    s = paint(18, 16, (r) => {
      ellipseRows(r, 9, 6, 8, 4, () => STONE.m);
      ellipseRows(r, 9, 7, 6, 3, (y) => (y % 2 ? '#6fb3ea' : '#8cc7f2'));
      r(8, 1, 2, 7, STONE.l);
      r(7, 7, 4, 1, STONE.d);
      for (const [x, y] of [[6, 2], [11, 3], [5, 5], [12, 5], [9, 0]]) r(x, y, 1, 1, '#c7e6ff');
    });
  } else if (kind === 8) {
    // Silo de misiles: losa de hormigón, compuertas de acero con franjas de peligro y antena.
    s = paint(20, 18, (r) => {
      ellipseRows(r, 10, 4, 9, 6, (y) => (y < 5 ? '#b4b8c0' : '#8a8f99'));
      ellipseRows(r, 10, 6, 6, 4, () => '#3a3f4a');
      r(4, 9, 6, 1, '#6c7380');
      r(10, 9, 6, 1, '#6c7380');
      r(9, 6, 2, 6, '#262a33');
      for (let x = 3; x < 17; x += 4) r(x, 12, 2, 1, '#e8c230');
      r(16, 0, 1, 6, '#2a2a33');
      r(15, 0, 3, 1, '#c9302c');
    });
  } else if (kind === 9) {
    // Aeropuerto: pista con marcas, terminal acristalada y torre de control.
    s = paint(34, 22, (r) => {
      r(0, 14, 34, 8, '#4b505b');
      r(0, 14, 34, 1, '#6c7380');
      for (let x = 2; x < 32; x += 5) r(x, 18, 3, 1, '#f3f5f9');
      r(0, 20, 34, 1, '#e8c230');
      r(4, 7, 18, 7, '#cfd5df');
      r(4, 7, 18, 1, '#f3f5f9');
      for (let x = 6; x < 21; x += 3) r(x, 9, 2, 3, '#7fc2f2');
      r(24, 2, 4, 12, '#9aa3b2');
      r(23, 0, 6, 3, '#6fb9ea');
      r(25, 0, 2, 1, '#d6efff');
      r(26, -1, 1, 2, '#2a2a33');
    });
  } else if (kind === 10) {
    // Rascacielos: torre de cristal escalonada con franja del reino y antena.
    s = paint(20, 46, (r) => {
      r(3, 12, 14, 34, '#5b7fa8');
      r(3, 12, 14, 1, '#a9c8ea');
      r(6, 4, 8, 9, '#6b8fb8');
      r(8, 0, 4, 5, '#7a9cc4');
      r(10, -3, 1, 4, '#2a2a33');
      for (let y = 14; y < 45; y += 3) {
        for (let x = 4; x < 16; x += 3) r(x, y, 2, 2, (x * 7 + y * 3) % 5 === 0 ? '#ffe9a0' : '#bfe0ff');
      }
      for (let y = 5; y < 12; y += 3) r(7, y, 6, 2, '#cfe6ff');
      r(3, 24, 14, 2, k.m);
      r(3, 44, 14, 2, '#3f4a5c');
    });
  } else if (kind === 11) {
    // Entrada de metro: quiosco con rótulo y escaleras.
    s = paint(12, 12, (r) => {
      r(1, 5, 10, 7, '#8a919e');
      r(1, 5, 10, 1, '#c3c9d4');
      r(4, 8, 4, 4, '#1f232b');
      r(3, 0, 6, 5, '#2a62c9');
      r(5, 1, 2, 3, '#ffffff');
      r(4, 2, 4, 1, '#ffffff');
    });
  } else if (kind === 12) {
    // Grúa portuaria: pórtico naranja con pluma y contenedores apilados.
    s = paint(26, 30, (r) => {
      r(2, 12, 2, 18, '#e0731f');
      r(14, 12, 2, 18, '#e0731f');
      r(0, 10, 20, 3, '#f08a2a');
      r(16, 4, 10, 2, '#f08a2a');
      r(14, 4, 2, 8, '#e0731f');
      r(22, 6, 1, 6, '#3a3f4a');
      r(21, 12, 3, 3, '#4f9bd9');
      for (let i = 0; i < 3; i++) {
        r(5 + i * 4, 24, 4, 3, ['#c9302c', '#4f9bd9', '#e8c230'][i]);
        r(5 + i * 4, 21, 4, 3, ['#4f9bd9', '#e8c230', '#c9302c'][i]);
      }
      r(0, 28, 26, 2, '#5b6474');
    });
  } else if (kind === 13) {
    // Hospital: edificio blanco con cruz roja, ventanas y entrada de ambulancias.
    s = paint(24, 22, (r) => {
      r(2, 5, 20, 17, '#eef1f6');
      r(2, 5, 20, 2, '#cfd6e2');
      r(9, 1, 6, 6, '#eef1f6');
      r(11, 2, 2, 4, '#d63a32');
      r(10, 3, 4, 2, '#d63a32');
      for (let y = 9; y < 18; y += 4) for (let x = 4; x < 20; x += 5) r(x, y, 3, 2, '#7fc2f2');
      r(9, 17, 6, 5, '#4b5565');
      r(0, 20, 24, 2, '#a9b2c0');
    });
  } else if (kind === 14) {
    // Estadio: gradas ovaladas con césped, focos y banderas del reino.
    s = paint(34, 24, (r) => {
      ellipseRows(r, 17, 3, 16, 9, (y) => (y < 4 ? '#e4e8f0' : y < 12 ? '#b9c0cc' : '#8a919e'));
      ellipseRows(r, 17, 7, 11, 5, () => '#4f9a45');
      for (let x = 8; x < 27; x += 4) r(x, 12, 1, 1, '#ffffff');
      r(6, 12, 22, 1, '#ffffff');
      r(1, 0, 1, 9, '#6c7380');
      r(32, 0, 1, 9, '#6c7380');
      r(0, 0, 3, 2, '#fff3b0');
      r(31, 0, 3, 2, '#fff3b0');
      r(15, 1, 4, 2, k.m);
    });
  } else if (kind === 15) {
    // Mercado: puestos con toldos del color del reino, cajas y sacos.
    s = paint(34, 22, (r) => {
      r(0, 17, 34, 4, '#a8905f');
      for (let i = 0; i < 3; i++) {
        const x = 2 + i * 11;
        r(x, 5, 9, 4, i % 2 ? k.m : '#f2ecd9');
        for (let q = 0; q < 9; q += 3) r(x + q, 5, 1, 4, k.d);
        r(x + 1, 9, 1, 8, '#6b4a2a');
        r(x + 7, 9, 1, 8, '#6b4a2a');
        r(x + 2, 13, 5, 3, ['#d9a441', '#c24b3a', '#7a9f45'][i]);
        r(x + 2, 12, 5, 1, '#8a6a3a');
      }
      r(15, 0, 1, 5, '#2a2a33');
      r(16, 0, 4, 2, k.m);
    });
  } else if (kind === 16) {
    // Granero: silo de madera con tejado a dos aguas y puerta grande.
    s = paint(24, 26, (r) => {
      r(3, 10, 18, 14, '#a97a46');
      for (let x = 4; x < 21; x += 3) r(x, 10, 1, 14, '#8a5f33');
      for (let y = 0; y < 8; y++) r(2 + y, 10 - y, 20 - y * 2, 1, y < 4 ? k.m : k.d);
      r(8, 15, 8, 9, '#4a3320');
      r(11, 15, 2, 9, '#6b4a2a');
      r(10, 5, 4, 3, '#2a1d12');
      r(1, 24, 22, 2, '#7a6a4a');
    });
  } else if (kind === 17) {
    // Faro: torre blanca y roja con luz.
    s = paint(14, 34, (r) => {
      r(4, 8, 6, 24, '#eef1f6');
      for (let y = 10; y < 30; y += 8) r(4, y, 6, 3, '#d63a32');
      r(3, 6, 8, 3, '#4b5565');
      r(5, 2, 4, 4, '#fff3b0');
      r(6, 0, 2, 2, '#4b5565');
      r(6, 24, 2, 5, '#3a2a1c');
      r(2, 31, 10, 3, '#8a919e');
    });
  } else {
    // Biblioteca o universidad: pórtico de columnas bajo una cúpula del color del reino.
    s = paint(30, 30, (r) => {
      ellipseRows(r, 15, 1, 8, 6, (y) => (y < 4 ? k.l : y < 8 ? k.m : k.d));
      r(14, 0, 2, 2, '#f4d98a');
      r(4, 12, 22, 3, STONE.l);
      r(4, 12, 22, 1, '#ffffff');
      for (const x of [5, 10, 15, 20]) {
        r(x, 15, 3, 10, STONE.l);
        r(x + 2, 15, 1, 10, STONE.d);
      }
      r(13, 17, 4, 8, '#3a2a1c');
      for (const x of [6, 21]) r(x, 17, 2, 3, '#f4d98a');
      r(2, 25, 26, 2, STONE.m);
      r(1, 27, 28, 3, STONE.d);
    });
  }
  buildingCache.set(key, s);
  return s;
}
