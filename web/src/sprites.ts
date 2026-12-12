import { kingdomRgb } from './colors';

/**
 * Pixel art dibujado a mano. Cada carácter es un píxel:
 *   R / r  color del reino (claro / oscuro)      H pelo       S piel
 *   T / t  túnica del reino (clara / oscura)     L piernas    D puerta
 *   W / w  madera (clara / oscura)               G ventana    S piedra(*) / s sombra
 * (*) en las casas, S es piedra; en la persona, piel. No se mezclan: paletas separadas.
 */

type Palette = Record<string, string>;

const HUMAN_FRAMES = [
  ['..HH..', '.HHHH.', '.PPPP.', '.PPPP.', '.TTTT.', 'tTTTTt', '.TTTT.', '.L..L.', '.L..L.'],
  ['..HH..', '.HHHH.', '.PPPP.', '.PPPP.', '.TTTT.', 'tTTTTt', '.TTTT.', '..LL..', '..LL..'],
];

const HOUSES = [
  // Tienda de pieles
  ['....R....', '...RRR...', '..RRRRR..', '.RRRrRRR.', 'RRRRrRRRR', 'RRRDDDRRR', 'RRRDDDRRR', 'rrrrrrrrr'],
  // Casa de madera
  ['...RRR...', '..RRRRR..', '.RRRrRRR.', 'RRRRrRRRR', '.WWWWWWW.', '.WGWWWGW.', '.WWWDWWW.', '.WwWDWwW.', '.wwwwwww.'],
  // Edificio de pisos: tres plantas con tejado del reino
  ['...RRR...', '..RRRRR..', '.RRrRrRR.', 'RRRRRRRRR', '.WWWWWWW.', '.WGWWWGW.', '.WWWWWWW.', '.WGWWWGW.', '.WWWWWWW.', '.WGWWWGW.', '.SSSDSSS.', '.SsSDSsS.', '.sssssss.'],
  // Bloque alto de piedra: cinco plantas, balcones y pendón
  ['....R....', '...RRR...', '..RRRRR..', '.RRrRrRR.', 'RRRRRRRRR', '.SSSSSSS.', '.SGSSSGS.', '.SSSSSSS.', '.SGSSSGS.', '.SsSsSsS.', '.SGSSSGS.', '.SSSSSSS.', '.SGSSSGS.', '.SSSDSSS.', '.SGSDSGS.', '.sssssss.'],
];

const OUTLINE = '#1a1410';

function shade(rgb: [number, number, number], f: number): string {
  return `rgb(${Math.round(rgb[0] * f)}, ${Math.round(rgb[1] * f)}, ${Math.round(rgb[2] * f)})`;
}

function css(rgb: [number, number, number]): string {
  return shade(rgb, 1);
}

/** Pinta las filas en un canvas con 1 px de contorno oscuro alrededor. */
function build(rows: string[], palette: Palette, mirror: boolean): HTMLCanvasElement {
  const w = rows[0].length;
  const h = rows.length;
  const c = document.createElement('canvas');
  c.width = w + 2;
  c.height = h + 2;
  const ctx = c.getContext('2d')!;
  const filled = new Set<number>();
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const ch = rows[y][mirror ? w - 1 - x : x];
      const color = palette[ch];
      if (!color) continue;
      ctx.fillStyle = color;
      ctx.fillRect(x + 1, y + 1, 1, 1);
      filled.add((y + 1) * (w + 2) + x + 1);
    }
  }
  ctx.fillStyle = OUTLINE;
  for (let y = 0; y < h + 2; y++) {
    for (let x = 0; x < w + 2; x++) {
      if (filled.has(y * (w + 2) + x)) continue;
      const near =
        filled.has(y * (w + 2) + x - 1) ||
        filled.has(y * (w + 2) + x + 1) ||
        filled.has((y - 1) * (w + 2) + x) ||
        filled.has((y + 1) * (w + 2) + x);
      if (near) ctx.fillRect(x, y, 1, 1);
    }
  }
  return c;
}

/** Materiales por estilo cultural (mediterráneo, nórdico, eslavo, atlántico) para las casas de lejos. */
const STYLE_PAL = [
  { roof: [196, 100, 62], mix: 0.62, wood: ['#e3cfa2', '#b9a273'], stone: ['#e0cfa6', '#b8a47c'] },
  { roof: [84, 104, 66], mix: 0.55, wood: ['#6f4a2e', '#4a3220'], stone: ['#8b949c', '#6a737b'] },
  { roof: [150, 60, 48], mix: 0.3, wood: ['#c0884f', '#8f5f30'], stone: ['#c98f7a', '#a06c58'] },
  { roof: [0, 0, 0], mix: 0, wood: ['#c69a62', '#94703f'], stone: ['#bcc0c8', '#8a8f99'] },
];

const humanCache = new Map<number, HTMLCanvasElement>();
const houseCache = new Map<number, HTMLCanvasElement>();

/** Persona: `facing` 0 izquierda, 1 derecha; `frame` 0 o 1. Sin reino (-1): túnica gris. */
export function humanSprite(kingdom: number, frame: number, facing: number): HTMLCanvasElement {
  const key = (kingdom + 1) * 4 + frame * 2 + facing;
  let s = humanCache.get(key);
  if (!s) {
    const base: [number, number, number] = kingdom >= 0 ? kingdomRgb(kingdom) : [150, 150, 150];
    s = build(
      HUMAN_FRAMES[frame],
      { H: '#4a3224', P: '#efc29a', T: css(base), t: shade(base, 0.7), L: '#3b2e27' },
      facing === 0,
    );
    humanCache.set(key, s);
  }
  return s;
}

export function houseSprite(kingdom: number, rawAge: number, style = 3): HTMLCanvasElement {
  const age = Number.isFinite(rawAge) ? Math.max(0, Math.min(3, Math.floor(rawAge))) : 0;
  const key = ((kingdom + 1) * 4 + age) * 4 + style;
  let s = houseCache.get(key);
  if (!s) {
    const sp = STYLE_PAL[Math.max(0, Math.min(3, style))];
    const base = sp.mix > 0 ? ([0, 1, 2].map((i) => kingdomRgb(kingdom)[i] * (1 - sp.mix) + sp.roof[i] * sp.mix) as [number, number, number]) : kingdomRgb(kingdom);
    s = build(
      HOUSES[Math.min(age, HOUSES.length - 1)],
      {
        R: css(base),
        r: shade(base, 0.7),
        W: sp.wood[0],
        w: sp.wood[1],
        S: sp.stone[0],
        s: sp.stone[1],
        G: '#f4d98a',
        D: '#4b3320',
      },
      false,
    );
    houseCache.set(key, s);
  }
  return s;
}

// ---- Recursos del suelo ----

const TREE = [
  '...GGG...',
  '..GGGGG..',
  '.GGgGGGG.',
  '.GGGGgGG.',
  'GGGgGGGGG',
  'GGGGGGgGG',
  '.GGGGGGG.',
  '..GgGGG..',
  '....T....',
  '....T....',
  '...TT....',
];
const SAPLING = ['..G..', '.GGG.', '..G..', '..T..', '..T..'];
const STUMP = ['.TTT.', 'TttTT', 'TTTTT', '.TTT.'];
const ROCK = [
  '....w....',
  '...www...',
  '..wWWWw..',
  '.wWWWWWw.',
  'wWWWmWWWw',
  'WWWmWWWWW',
  'WWWWWmWWW',
  'WWWWWWWWW',
];
const PEBBLE = ['.www.', 'wWWWw', 'WWmWW', '.WWW.'];

const resCache = new Map<string, HTMLCanvasElement>();

function cached(key: string, rows: string[], palette: Palette): HTMLCanvasElement {
  let s = resCache.get(key);
  if (!s) {
    s = build(rows, palette, false);
    resCache.set(key, s);
  }
  return s;
}

export function treeSprite(variant: number): HTMLCanvasElement {
  const light = variant === 1;
  return cached(`tree${variant}`, TREE, {
    G: light ? '#5cb85c' : '#3f9a4a',
    g: light ? '#3f9a4a' : '#2d7a3a',
    T: '#7a5230',
  });
}

export const saplingSprite = () => cached('sapling', SAPLING, { G: '#6fc26a', T: '#7a5230' });
export const stumpSprite = () => cached('stump', STUMP, { T: '#9a6b3e', t: '#c79862' });
export const rockSprite = () => cached('rock', ROCK, { W: '#8b8e98', w: '#cfd2da', m: '#686b76' });
export const pebbleSprite = () => cached('pebble', PEBBLE, { W: '#9a9da6', w: '#cfd2da', m: '#757883' });

// ---- Herramientas (en alto / golpeando), con el metal de la edad de su aldea ----

const TOOL_ROWS: Record<number, [string[], string[]]> = {
  // hacha
  1: [
    ['.MM..', '.MW..', '..W..', '..W..', '..W..'],
    ['.....', '.....', 'WWWMM', '....M', '.....'],
  ],
  // pico
  2: [
    ['MMMMM', '..W..', '..W..', '..W..', '..W..'],
    ['.....', '....M', 'WWWWM', '....M', '.....'],
  ],
  // espada
  4: [
    ['..M..', '..M..', '..M..', '.WWW.', '..W..'],
    ['.....', '.....', 'WWMMM', '.....', '.....'],
  ],
  // azada
  3: [
    ['..W..', '..W..', '..W..', '..W..', '.MM..'],
    ['.....', '.....', 'WWWW.', '...MM', '.....'],
  ],
};
const METALS = ['#8a8f99', '#e0803a', '#d3d8e0', '#67e8f9'];
const toolCache = new Map<number, HTMLCanvasElement>();

export function toolSprite(job: number, swing: number, age: number, facing: number): HTMLCanvasElement {
  const key = ((job * 2 + swing) * 4 + Math.min(age, 3)) * 2 + facing;
  let s = toolCache.get(key);
  if (!s) {
    s = build(TOOL_ROWS[job][swing], { W: '#8d6a3f', M: METALS[Math.min(age, 3)] }, facing === 0);
    toolCache.set(key, s);
  }
  return s;
}

// ---- Ayuntamiento, mina y soldados ----

const HALL = [
  '.......R.......',
  '.......RRR.....',
  '.......S.......',
  '...RRRRRRRRR...',
  '..RRRRrRRrRRR..',
  '.RRRRRRRRRRRRR.',
  'RRRRRRRRRRRRRRR',
  '.SSSSSSSSSSSSS.',
  '.SGSSSDDDSSSGS.',
  '.SGSSSDDDSSSGS.',
  '.SsSSSDDDSSSsS.',
  '.sssssssssssss.',
];

const MINE = ['.WWWWWWW.', 'WW.....WW', 'W.DDDDD.W', 'W.DDDDD.W', 'W.DDDDD.W', 'WWWWWWWWW'];

const SOLDIER_FRAMES = [
  ['..MM..', '.MMMM.', '.PPPP.', '.PPPP.', '.TTTT.', 'tTTTTt', '.TTTT.', '.L..L.', '.L..L.'],
  ['..MM..', '.MMMM.', '.PPPP.', '.PPPP.', '.TTTT.', 'tTTTTt', '.TTTT.', '..LL..', '..LL..'],
];

const hallCache = new Map<number, HTMLCanvasElement>();
const soldierCache = new Map<number, HTMLCanvasElement>();

/** Ayuntamiento: de madera hasta la edad del bronce, de piedra después. Techo del color del reino. */
export function hallSprite(kingdom: number, rawAge: number): HTMLCanvasElement {
  const stone = Number.isFinite(rawAge) && rawAge >= 2;
  const key = (kingdom + 1) * 2 + (stone ? 1 : 0);
  let s = hallCache.get(key);
  if (!s) {
    const base = kingdomRgb(kingdom);
    const wall = stone ? '#bcc0c8' : '#c69a62';
    const shade = stone ? '#8a8f99' : '#94703f';
    s = build(HALL, { R: css(base), r: shade_(base), S: wall, s: shade, G: '#f4d98a', D: '#4b3320' }, false);
    hallCache.set(key, s);
  }
  return s;
}

function shade_(rgb: [number, number, number]): string {
  return shade(rgb, 0.7);
}

export const mineSprite = () => cached('mine', MINE, { W: '#8d6a3f', D: '#17121c' });

export function soldierSprite(kingdom: number, frame: number, facing: number, age: number): HTMLCanvasElement {
  const key = (((kingdom + 1) * 2 + frame) * 2 + facing) * 4 + Math.min(age, 3);
  let s = soldierCache.get(key);
  if (!s) {
    const base: [number, number, number] = kingdom >= 0 ? kingdomRgb(kingdom) : [150, 150, 150];
    s = build(
      SOLDIER_FRAMES[frame],
      { M: METALS[Math.min(age, 3)], P: '#efc29a', T: css(base), t: shade(base, 0.7), L: '#3b2e27' },
      facing === 0,
    );
    soldierCache.set(key, s);
  }
  return s;
}
