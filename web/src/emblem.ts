import { hslToRgb, kingdomRgb, luminance, rgbToHsl, type Rgb } from './colors';

/** Escudos heráldicos en pixel art, generados siempre igual a partir del id del reino. */

const W = 14;
const H = 16;
/** Ancho de cada fila: cuerpo recto arriba y punta abajo. */
const WIDTHS = [14, 14, 14, 14, 14, 14, 14, 14, 13, 12, 11, 10, 8, 6, 4, 2];

const GOLD: Rgb = [246, 195, 67];
const SILVER: Rgb = [232, 236, 242];
const DARK: Rgb = [30, 34, 48];

const CHARGES = [
  ['..X..', '.XXX.', 'XXXXX', '.XXX.', '.X.X.'], // estrella
  ['.XXX.', 'XXXXX', 'XXXXX', 'XXXXX', '.XXX.'], // disco
  ['X.X.X', 'XXXXX', 'XXXXX', '.....', '.....'], // corona
  ['..X..', '.XXX.', 'XXXXX', '.XXX.', '..X..'], // rombo
  ['..X..', '..X..', 'XXXXX', '..X..', '..X..'], // cruz
  ['..X..', '.XXX.', 'XXXXX', 'XXXXX', '.....'], // pico
];

type Pattern = (x: number, y: number) => boolean;

const PATTERNS: Pattern[] = [
  () => false, // liso
  (x) => x >= 7, // partido
  (_x, y) => y >= 8, // cortado
  (x, y) => x > y * 0.85 + 1, // banda diagonal
  (x, y) => x >= 7 !== y >= 8, // cuartelado
  (x, y) => Math.abs(x - 6.5) <= 1.5 || Math.abs(y - 6) <= 1.5, // cruz
  (x, y) => Math.abs(x - 6.5 - (y - 7.5) * 0.9) <= 1.4 || Math.abs(x - 6.5 + (y - 7.5) * 0.9) <= 1.4, // aspa
  (x, y) => y > 6 + Math.abs(x - 6.5) * 0.9 && y < 10 + Math.abs(x - 6.5) * 0.9, // cheurón
  (x) => Math.floor(x / 3) % 2 === 1, // palos
  (_x, y) => y < 5, // jefe
  (x) => Math.abs(x - 6.5) <= 2, // palo central
];

/** Patrones que ya tapan el centro: la figura central se pone menos. */
const BUSY = new Set([5, 6, 7, 10]);

function rng(seed: number) {
  let t = seed >>> 0;
  return () => {
    t += 0x6d2b79f5;
    let r = Math.imul(t ^ (t >>> 15), 1 | t);
    r ^= r + Math.imul(r ^ (r >>> 7), 61 | r);
    return ((r ^ (r >>> 14)) >>> 0) / 4294967296;
  };
}

function rotate(rgb: Rgb, deg: number): Rgb {
  const [h, s, l] = rgbToHsl(rgb);
  return hslToRgb((h + deg) % 360, Math.min(0.85, s), Math.min(0.62, Math.max(0.35, l)));
}

const mix = (a: Rgb, b: Rgb, t: number): Rgb => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

const cache = new Map<number, { canvas: HTMLCanvasElement; url: string }>();

function generate(id: number) {
  const rand = rng(id * 7919 + 1013);
  const base = kingdomRgb(id);
  const light = luminance(base) > 0.58;

  // Regla heráldica: metal sobre color, color sobre metal.
  const options: Rgb[] = light ? [DARK, rotate(base, 180), rotate(base, 30)] : [GOLD, SILVER, rotate(base, 180), DARK];
  const second = options[Math.floor(rand() * options.length)];
  const pattern = Math.floor(rand() * PATTERNS.length);
  const secondIsGold = second === GOLD;
  const chargeColor = luminance(second) > 0.6 ? DARK : secondIsGold ? SILVER : GOLD;
  const chargeIdx = Math.floor(rand() * CHARGES.length);
  const hasCharge = !BUSY.has(pattern) || rand() < 0.35;

  const c = document.createElement('canvas');
  c.width = W + 2;
  c.height = H + 2;
  const ctx = c.getContext('2d')!;
  const img = ctx.createImageData(W + 2, H + 2);
  const px = (x: number, y: number, rgb: Rgb) => {
    const o = ((y + 1) * (W + 2) + x + 1) * 4;
    img.data[o] = rgb[0];
    img.data[o + 1] = rgb[1];
    img.data[o + 2] = rgb[2];
    img.data[o + 3] = 255;
  };
  const inside = (x: number, y: number) => y >= 0 && y < H && x >= 0 && x < W && Math.abs(x - 6.5) <= WIDTHS[y] / 2;
  const charge = hasCharge ? CHARGES[chargeIdx] : null;

  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      if (!inside(x, y)) continue;
      let col = PATTERNS[pattern](x, y) ? second : base;
      if (charge) {
        const cx = x - 4;
        const cy = y - 5;
        if (cx >= 0 && cx < 5 && cy >= 0 && cy < 5 && charge[cy][cx] === 'X') col = chargeColor;
      }
      // Brillo arriba y sombra abajo a la derecha para dar volumen.
      if (y === 0 || x === 0) col = mix(col, [255, 255, 255], 0.28);
      else if (y >= H - 4 || x >= W - 1) col = mix(col, [0, 0, 0], 0.2);
      px(x, y, col);
    }
  }
  // Contorno oscuro de 1 px.
  for (let y = -1; y <= H; y++) {
    for (let x = -1; x <= W; x++) {
      if (inside(x, y)) continue;
      if (inside(x - 1, y) || inside(x + 1, y) || inside(x, y - 1) || inside(x, y + 1)) px(x, y, [14, 16, 24]);
    }
  }
  ctx.putImageData(img, 0, 0);
  return { canvas: c, url: c.toDataURL() };
}

export function emblemCanvas(id: number): HTMLCanvasElement {
  let e = cache.get(id);
  if (!e) {
    e = generate(id);
    cache.set(id, e);
  }
  return e.canvas;
}

/** Etiqueta `<img>` del escudo; `scale` entero para que los píxeles queden nítidos. */
export function emblem(id: number, scale = 1): string {
  let e = cache.get(id);
  if (!e) {
    e = generate(id);
    cache.set(id, e);
  }
  return `<img class="emb" src="${e.url}" alt="" style="width:${(W + 2) * scale}px;height:${(H + 2) * scale}px">`;
}
