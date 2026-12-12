import { kingdomCss, kingdomRgb } from './colors';
import { emblemCanvas } from './emblem';
import {
  hallSprite,
  houseSprite,
  humanSprite,
  mineSprite,
  pebbleSprite,
  rockSprite,
  saplingSprite,
  soldierSprite,
  stumpSprite,
  toolSprite,
  treeSprite,
} from './sprites';
import { boulderDetail, cartDetail, hallDetail, landmarkDetail, portDetail, shipDetail, houseDetail, humanDetail, mineDetail, peakDetail, toolDetail, treeDetail } from './art';
import { KS, MAP, Tile, VS, kingdomName, state, views, villageName } from './state';

/** Tinte por bioma sobre hierba/bosque/arena: [r, g, b, fuerza]. 0 templado, 1 desierto, 2 tundra, 3 nieve, 4 selva. */
const BIOME_TINT: Record<number, [number, number, number, number]> = {
  1: [226, 190, 112, 0.8],
  2: [150, 160, 126, 0.65],
  3: [238, 244, 250, 0.9],
  4: [22, 128, 70, 0.45],
};
const RIVER_RGB: [number, number, number] = [58, 128, 206];

const TILE_RGB: Record<number, [number, number, number]> = {
  [Tile.DeepWater]: [18, 52, 102],
  [Tile.Water]: [34, 92, 150],
  [Tile.Sand]: [222, 204, 148],
  [Tile.Grass]: [96, 160, 72],
  [Tile.Forest]: [52, 112, 56],
  [Tile.Mountain]: [122, 122, 128],
};

/** Menas visibles sobre la montaña: cobre, hierro, carbón (índices de recurso 3, 4, 5). */
const ORE_RGB: Record<number, [number, number, number]> = {
  3: [236, 134, 62],
  4: [214, 222, 232],
  5: [34, 34, 44],
};
const ORE_MAX: Record<number, number> = { 3: 24, 4: 20, 5: 24 };

export interface Flash {
  x: number;
  y: number;
  r: number;
  life: number;
}

/** Nombres de aldeas y reinos en el mapa: fuente nítida, que se lee mejor que la de píxel a tamaños pequeños. */
const FONT = 'ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';
/** Por encima de estos píxeles por tile se dibujan sprites; por debajo, puntos y cuadrados. */
/** Lado en tiles de cada tipo de edificio: casa, ayuntamiento, puerto, coliseo, templo, estatua, fuente, biblioteca. */
const FOOT = [2, 3, 2, 4, 3, 1, 2, 3, 2, 3, 2, 1, 2, 2, 3, 3, 2, 2];
/** Figuras visibles por aldea: base + raíz de la población (1.000 hab. → ~150; 10.000 → ~290). */
const VISIBLE_BASE = 40;
const VISIBLE_SQRT = 2.5;
let visFrac = new Float32Array(1024);
const styleCache = new Map<number, number>();
/** Estilo arquitectónico del reino (según su país); se pide una vez por reino. */
const kingdomStyle = (k: number) => {
  let s = styleCache.get(k);
  if (s === undefined) {
    s = state.world.kingdom_style(k);
    styleCache.set(k, s);
  }
  return s;
};
const SPRITE_MIN_PX = 5;
/** Desde aquí se usan los sprites detallados de personas, edificios y naturaleza. */
const DETAIL_MIN_PX = 12;

type Puff = { a: number; o: number; s: number; k: number };

/** Generador pseudoaleatorio barato y repetible para los detalles de cada explosión. */
function mulberry(seed: number) {
  let t = seed >>> 0;
  return () => {
    t += 0x6d2b79f5;
    let r = Math.imul(t ^ (t >>> 15), 1 | t);
    r ^= r + Math.imul(r ^ (r >>> 7), 61 | r);
    return ((r ^ (r >>> 14)) >>> 0) / 4294967296;
  };
}

export interface Fx {
  kind: 'plane' | 'blast';
  kingdom?: number;
  bombed?: boolean;
  puffs?: Puff[];
  lobes?: { a: number; r: number; s: number; k: number }[];
  sparks?: { a: number; v: number; l: number; k: number }[];
  rays?: { a: number; l: number }[];
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  t0: number;
  dur: number;
  big?: boolean;
}

export class Renderer {
  readonly flashes: Flash[] = [];
  /** Efectos animados: aviones, explosiones. Los misiles en vuelo salen directamente del simulador. */
  readonly fx: Fx[] = [];
  private readonly ctx: CanvasRenderingContext2D;
  private readonly mctx: CanvasRenderingContext2D;
  private readonly tileCanvas = document.createElement('canvas');
  private readonly tctx: CanvasRenderingContext2D;
  private readonly tileImg: ImageData;
  private readonly terrCanvas = document.createElement('canvas');
  private readonly terrCtx: CanvasRenderingContext2D;
  private readonly terrImg: ImageData;
  private readonly roadCanvas = document.createElement('canvas');
  private readonly roadCtx: CanvasRenderingContext2D;
  private readonly roadImg: ImageData;
  private seaInfo = new Float32Array(0);
  private seaAt = -1000;
  private readonly seaPaths = new Map<number, Uint32Array>();
  private linkInfo = new Float32Array(0);
  private goodsAt = -1000;
  private goodsOf = new Map<number, string>();
  private cosmosAt = -1000;
  private expPaths = new Map<number, { at: number; pts: Float32Array }>();
  private expeds = new Float32Array(0);
  private passes = new Float32Array(0);
  private passesAt = -1000;
  private linkAt = -1000;
  private readonly linkPaths = new Map<number, Uint32Array>();
  private roadVersion = -1;
  private roadAt = -1000;
  private tilesVersion = -1;
  private tilesAt = -1000;
  private readonly oreCanvas = document.createElement('canvas');
  private readonly oreCtx: CanvasRenderingContext2D;
  private readonly oreImg: ImageData;
  private terrVersion = -1;
  private terrAt = 0;
  private oreAt = -1000;
  pointer = { x: 0, y: 0 };

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly minimap: HTMLCanvasElement,
  ) {
    this.ctx = canvas.getContext('2d')!;
    this.mctx = minimap.getContext('2d')!;
    for (const c of [this.tileCanvas, this.terrCanvas, this.oreCanvas, this.roadCanvas]) {
      c.width = MAP;
      c.height = MAP;
    }
    this.tctx = this.tileCanvas.getContext('2d')!;
    this.terrCtx = this.terrCanvas.getContext('2d')!;
    this.oreCtx = this.oreCanvas.getContext('2d')!;
    this.roadCtx = this.roadCanvas.getContext('2d')!;
    this.roadImg = this.roadCtx.createImageData(MAP, MAP);
    this.tileImg = this.tctx.createImageData(MAP, MAP);
    this.terrImg = this.terrCtx.createImageData(MAP, MAP);
    this.oreImg = this.oreCtx.createImageData(MAP, MAP);
  }

  /** Repinta el terreno de un rectángulo de tiles. */
  recolor(x0: number, y0: number, x1: number, y1: number) {
    x0 = Math.max(0, Math.floor(x0));
    y0 = Math.max(0, Math.floor(y0));
    x1 = Math.min(MAP - 1, Math.ceil(x1));
    y1 = Math.min(MAP - 1, Math.ceil(y1));
    const tiles = views.tiles();
    const fall = state.world.fallout_len() > 0 ? views.fallout() : null;
    const bio = views.biome();
    const riv = views.river();
    const flood = this.floodMask;
    const data = this.tileImg.data;
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const t = tiles[y * MAP + x];
        let c = TILE_RGB[t];
        const b = bio[y * MAP + x];
        if (b && (t === Tile.Grass || t === Tile.Forest || t === Tile.Sand)) {
          const k = BIOME_TINT[b];
          // El bosque conserva algo de su verde oscuro; la arena de desierto casi no cambia.
          const f = t === Tile.Forest ? k[3] * 0.55 : t === Tile.Sand && b === 1 ? 0.2 : k[3];
          c = [c[0] * (1 - f) + k[0] * f, c[1] * (1 - f) + k[1] * f, c[2] * (1 - f) + k[2] * f];
        } else if (b === 3 && t === Tile.Mountain) {
          c = [c[0] * 0.5 + 125, c[1] * 0.5 + 126, c[2] * 0.5 + 128];
        }
        if (riv[y * MAP + x] && t !== Tile.Water && t !== Tile.DeepWater) c = RIVER_RGB;
        else if (flood && flood[y * MAP + x]) c = [c[0] * 0.45 + 40, c[1] * 0.45 + 78, c[2] * 0.45 + 130];
        const jitter = (((x * 73856093) ^ (y * 19349663)) & 15) - 8;
        const o = (y * MAP + x) * 4;
        const f = fall ? fall[y * MAP + x] : 0;
        if (f > 0) {
          // Tierra quemada y radiactiva: gris ceniza con un matiz verdoso que se apaga al decaer.
          const t = 0.3 + (0.55 * f) / 255;
          data[o] = c[0] * (1 - t) + 74 * t + jitter;
          data[o + 1] = c[1] * (1 - t) + 82 * t + jitter;
          data[o + 2] = c[2] * (1 - t) + 54 * t + jitter;
        } else {
          data[o] = c[0] + jitter;
          data[o + 1] = c[1] + jitter;
          data[o + 2] = c[2] + jitter;
        }
        data[o + 3] = 255;
      }
    }
    this.tctx.putImageData(this.tileImg, 0, 0, x0, y0, x1 - x0 + 1, y1 - y0 + 1);
    this.oreAt = -1000;
  }

  recolorAll() {
    // Crecida de los ríos: máscara de tiles anegados mientras dura.
    if (state.world.flood_active()) {
      const m = new Uint8Array(MAP * MAP);
      for (const i of state.world.flood_tiles()) m[i] = 1;
      this.floodMask = m;
    } else this.floodMask = null;
    this.recolor(0, 0, MAP - 1, MAP - 1);
    this.terrVersion = -1;
  }

  /** Caminos de lejos: una línea de color por tile (tierra, grava, piedra, empedrado). */
  private refreshRoads(now: number) {
    if (this.roadRow < 0) {
      const version = state.world.road_version();
      if (version === this.roadVersion || now - this.roadAt < 250) return;
      this.roadVersion = version;
      this.roadAt = now;
      this.roadRow = 0;
    }
    const road = views.road();
    const d = this.roadImg.data;
    const cols: Record<number, [number, number, number]> = { 1: [190, 154, 100], 2: [172, 168, 158], 3: [142, 144, 154], 4: [112, 118, 134] };
    const y0 = this.roadRow;
    const y1 = Math.min(MAP, y0 + this.bandRows);
    for (let i = y0 * MAP; i < y1 * MAP; i++) {
      const o = i * 4;
      const c = cols[road[i]];
      if (!c) {
        d[o + 3] = 0;
        continue;
      }
      d[o] = c[0];
      d[o + 1] = c[1];
      d[o + 2] = c[2];
      d[o + 3] = 235;
    }
    this.roadCtx.putImageData(this.roadImg, 0, 0, 0, y0, MAP, y1 - y0);
    this.roadRow = y1 >= MAP ? -1 : y1;
  }

  /** Caminos de cerca: losetas con textura y borde donde se acaba el camino. */
  private drawRoads(ox: number, oy: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const road = views.road();
    const z = cam.zoom;
    const x0 = Math.max(0, Math.floor(-ox / z) - 1);
    const y0 = Math.max(0, Math.floor(-oy / z) - 1);
    const x1 = Math.min(MAP - 1, Math.ceil((canvas.width - ox) / z));
    const y1 = Math.min(MAP - 1, Math.ceil((canvas.height - oy) / z));
    const base: Record<number, [string, string, string]> = {
      1: ['#b99a64', '#a08350', '#d2b782'],
      2: ['#aaa597', '#8e8a7d', '#cbc7ba'],
      3: ['#8f929d', '#767a86', '#b4b8c2'],
      4: ['#737a8e', '#5c6376', '#98a0b4'],
    };
    const edge = Math.max(1, Math.round(z / 8));
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const i = y * MAP + x;
        const lv = road[i];
        if (!lv) continue;
        const [m, dk, lt] = base[lv] ?? base[1];
        const px = ox + x * z;
        const py = oy + y * z;
        ctx.fillStyle = m;
        ctx.fillRect(px, py, z + 0.5, z + 0.5);
        const h = ((x * 73856093) ^ (y * 19349663)) >>> 0;
        ctx.fillStyle = dk;
        if (lv === 1) {
          for (let k = 0; k < 3; k++) ctx.fillRect(px + (((h >>> (k * 5)) & 7) / 8) * z, py + (((h >>> (k * 5 + 2)) & 7) / 8) * z, edge, edge);
        } else if (lv === 2) {
          for (let k = 0; k < 5; k++) {
            ctx.fillStyle = k % 2 ? dk : lt;
            ctx.fillRect(px + (((h >>> (k * 4)) & 7) / 8) * z, py + (((h >>> (k * 4 + 1)) & 7) / 8) * z, edge, edge);
          }
        } else {
          ctx.fillRect(px, py + z * 0.5, z, edge);
          ctx.fillRect(px + (((h & 1) + 1) / 3) * z, py, edge, z * 0.5);
          ctx.fillRect(px + (((h >>> 1 & 1) + 1) / 3) * z, py + z * 0.5, edge, z * 0.5);
          ctx.fillStyle = lt;
          ctx.fillRect(px, py, z, edge);
        }
        // Borde oscuro donde el camino termina contra la hierba.
        ctx.fillStyle = dk;
        if (x === 0 || !road[i - 1]) ctx.fillRect(px, py, edge, z);
        if (x === MAP - 1 || !road[i + 1]) ctx.fillRect(px + z - edge, py, edge, z);
        if (y === 0 || !road[i - MAP]) ctx.fillRect(px, py, z, edge);
        if (y === MAP - 1 || !road[i + MAP]) ctx.fillRect(px, py + z - edge, z, edge);
      }
    }
  }

  /** Barcos de mercaderes navegando entre puertos por las rutas marítimas. */
  private wallCache: Uint8Array = new Uint8Array(0);
  private wallAt = -9999;
  private ruinCache: Float32Array = new Float32Array(0);

  /** Vida visible en el mapa: murallas dibujadas, ruinas y campos de batalla, humo de chimeneas. */
  private drawWorldLife(ox: number, oy: number, now: number, villages: Float32Array, houses: Uint16Array) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const z = cam.zoom;
    const cw = canvas.width;
    const ch = canvas.height;
    const dpr = devicePixelRatio;
    // Niveles de muralla y ruinas se piden a Rust como mucho una vez por segundo.
    if (now - this.wallAt > 1000) {
      this.wallAt = now;
      const n = villages.length / VS;
      if (this.wallCache.length < n) this.wallCache = new Uint8Array(n + 64);
      for (let v = 0; v < n; v++) this.wallCache[v] = villages[v * VS + 5] === 1 ? (state.world.village_dev(v)[2] ?? 0) : 0;
      this.ruinCache = state.world.ruins_info();
      this.burnCache = state.world.burning_info();
    }
    // Murallas: anillo de piedra con torres y una puerta al sur.
    const n = villages.length / VS;
    for (let v = 0; v < n; v++) {
      const lvl = this.wallCache[v] ?? 0;
      if (!lvl || villages[v * VS + 5] !== 1) continue;
      const cx = ox + villages[v * VS] * z;
      const cy = oy + villages[v * VS + 1] * z;
      const R = Math.min(15, 4.5 + Math.sqrt(villages[v * VS + 3]) * 0.5) * z;
      if (cx < -R || cy < -R || cx > cw + R || cy > ch + R) continue;
      const stone = lvl >= 2;
      ctx.lineWidth = Math.max(2, z * (0.22 + lvl * 0.06));
      ctx.strokeStyle = stone ? '#8d8a80' : '#7a5530';
      ctx.beginPath();
      ctx.arc(cx, cy, R, Math.PI * 0.62, Math.PI * 2.38);
      ctx.stroke();
      ctx.lineWidth = Math.max(1, z * 0.08);
      ctx.strokeStyle = stone ? '#c3bfb2' : '#a67c4e';
      ctx.beginPath();
      ctx.arc(cx, cy, R - z * 0.12, Math.PI * 0.62, Math.PI * 2.38);
      ctx.stroke();
      ctx.fillStyle = stone ? '#a9a699' : '#8a6238';
      const t = Math.max(3, z * 0.6);
      for (let k = 0; k < 8; k++) {
        const a = Math.PI * 0.62 + (k / 7) * Math.PI * 1.76;
        ctx.fillRect(cx + Math.cos(a) * R - t / 2, cy + Math.sin(a) * R - t / 2, t, t);
      }
    }
    // Ruinas (0) y campos de batalla con cementerio (1).
    const r = this.ruinCache;
    for (let i = 0; i + 3 < r.length; i += 4) {
      const sx = ox + r[i] * z;
      const sy = oy + r[i + 1] * z;
      if (sx < -40 || sy < -40 || sx > cw + 40 || sy > ch + 40) continue;
      const q = Math.max(2, z * 0.18);
      const hh = (Math.imul(r[i] * 31 + r[i + 1], 2654435761) >>> 0) & 255;
      if (r[i + 2] === 3) {
        // Tierra chamuscada por el impacto: mancha suave de hollín y cascotes, sin agujero.
        const rad = Math.max(3, z * (0.35 + (hh & 7) * 0.06));
        ctx.fillStyle = 'rgba(28, 20, 15, 0.38)';
        ctx.beginPath();
        ctx.ellipse(sx, sy, rad * 1.4, rad, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = 'rgba(70, 60, 52, 0.7)';
        for (let k = 0; k < 4; k++) ctx.fillRect(sx + (((hh >> (k * 2)) & 3) - 1.5) * rad * 0.8, sy + (((hh >> (k * 2 + 1)) & 3) - 1.5) * rad * 0.5, Math.max(2, z * 0.14), Math.max(2, z * 0.1));
        continue;
      }
      if (r[i + 2] === 2) {
        // Escombros de un edificio derribado: montón de piedra y madera quemada; humea y arde mientras es reciente.
        const q2 = Math.max(2, z * 0.3);
        ctx.fillStyle = '#4c443e';
        ctx.fillRect(sx - q2 * 2, sy - q2 * 0.5, q2 * 4, q2 * 1.6);
        ctx.fillStyle = '#7a756c';
        for (let k = 0; k < 4; k++) ctx.fillRect(sx + (((hh >> (k * 2)) & 3) - 1.5) * q2 * 1.2, sy - q2 * (0.4 + (k & 1)), q2 * 1.2, q2 * 0.9);
        ctx.fillStyle = '#2d2723';
        ctx.fillRect(sx - q2 * 1.4, sy - q2 * 1.4, q2 * 0.7, q2 * 1.6);
        if (r[i + 3] < 4000) {
          const fresh = 1 - r[i + 3] / 4000;
          for (let k = 0; k < 3; k++) {
            const ph = ((now / 420 + k * 0.33 + hh / 255) % 1);
            ctx.fillStyle = `rgba(${255}, ${120 + Math.floor(ph * 120)}, 40, ${0.85 * fresh * (1 - ph)})`;
            ctx.fillRect(sx + (k - 1) * q2 * 0.9, sy - q2 * (1.2 + ph * 1.8), q2 * (1 - ph * 0.5), q2 * (1.1 - ph * 0.4));
          }
          ctx.fillStyle = `rgba(70, 66, 66, ${0.4 * fresh})`;
          for (let k = 0; k < 3; k++) {
            const ph = ((now / 900 + k / 3 + hh / 255) % 1);
            ctx.beginPath();
            ctx.arc(sx + Math.sin(ph * 5 + k) * q2, sy - q2 * (2 + ph * 4), q2 * (0.7 + ph), 0, Math.PI * 2);
            ctx.fill();
          }
        }
        continue;
      }
      if (r[i + 2] === 0) {
        ctx.fillStyle = '#7d7a72';
        for (let k = 0; k < 5; k++) {
          const bx = ((hh >> (k * 2)) & 3) - 1.5;
          const by = ((hh >> (k * 2 + 1)) & 3) - 1.5;
          ctx.fillRect(sx + bx * q * 2.2, sy + by * q * 1.6, q * (1 + (k & 1)), q * (1 + ((k >> 1) & 1)));
        }
        ctx.fillStyle = '#5f8a4a';
        ctx.fillRect(sx - q, sy + q * 1.2, q * 2, q);
      } else {
        ctx.fillStyle = '#4a3a2c';
        ctx.fillRect(sx - q * 3, sy + q * 0.6, q * 6, q * 1.4);
        ctx.fillStyle = '#d9dce3';
        for (let k = 0; k < 3; k++) {
          const cxk = sx + (k - 1) * q * 2.4;
          ctx.fillRect(cxk - q * 0.25, sy - q * 1.6, q * 0.5, q * 2.2);
          ctx.fillRect(cxk - q * 0.9, sy - q * 1.0, q * 1.8, q * 0.5);
        }
      }
    }
    // Edificios en llamas: hollín sobre el edificio, tejado quebrado, llamas que lamen las ventanas y columnas de humo.
    const bn = this.burnCache;
    for (let i = 0; i + 2 < bn.length; i += 3) {
      const bx = ox + bn[i] * z;
      const by = oy + bn[i + 1] * z;
      if (bx < -4 * z || by < -5 * z || bx > cw + 4 * z || by > ch + 4 * z) continue;
      const age = Math.min(1, bn[i + 2] / 600);
      const w2 = 2.3 * z;
      const top = by + 2 * z - 3.1 * z;
      // Hollín: el edificio se ennegrece según avanza el incendio.
      ctx.fillStyle = `rgba(18, 12, 9, ${0.3 + 0.4 * age})`;
      ctx.fillRect(bx - 0.15 * z, top + 0.5 * z, w2, 2.6 * z);
      // Tejado hundido: mellas negras en lo alto.
      ctx.fillStyle = '#120d0a';
      const hh = (Math.imul(bn[i] * 31 + bn[i + 1], 2654435761) >>> 0) & 255;
      for (let k = 0; k < 3; k++) {
        const nx = bx + ((hh >> (k * 2)) % 8) * z * 0.22;
        ctx.beginPath();
        ctx.moveTo(nx, top + 0.5 * z);
        ctx.lineTo(nx + z * 0.5, top + 0.5 * z + z * (0.5 + 0.7 * age));
        ctx.lineTo(nx + z * 0.9, top + 0.5 * z);
        ctx.fill();
      }
      // Llamas.
      for (let k = 0; k < 7; k++) {
        const ph = (now / (260 + k * 40) + k * 0.37 + hh / 255) % 1;
        const fx = bx + (k / 6) * (w2 - 0.5 * z) + 0.1 * z;
        const fy = by + 2 * z - (0.4 + (k % 3) * 0.9) * z;
        const hgt = z * (0.5 + 0.9 * (1 - ph)) * (0.7 + 0.5 * age);
        ctx.fillStyle = `rgba(255, ${70 + Math.floor(120 * (1 - ph))}, 20, ${0.95 * (1 - ph * 0.4)})`;
        ctx.beginPath();
        ctx.moveTo(fx - z * 0.28, fy);
        ctx.quadraticCurveTo(fx - z * 0.1, fy - hgt * 0.6, fx + Math.sin(now / 90 + k) * z * 0.12, fy - hgt);
        ctx.quadraticCurveTo(fx + z * 0.2, fy - hgt * 0.5, fx + z * 0.28, fy);
        ctx.fill();
        ctx.fillStyle = `rgba(255, 230, 120, ${0.8 * (1 - ph)})`;
        ctx.fillRect(fx - z * 0.08, fy - hgt * 0.45, z * 0.16, hgt * 0.4);
      }
      // Humo.
      for (let k = 0; k < 4; k++) {
        const ph = (now / 1300 + k * 0.25 + hh / 255) % 1;
        ctx.fillStyle = `rgba(60, 56, 56, ${0.5 * (1 - ph)})`;
        ctx.beginPath();
        ctx.arc(bx + w2 / 2 + Math.sin(ph * 5 + k) * z * 0.4, top - ph * z * 3.2, z * (0.4 + ph * 0.9), 0, Math.PI * 2);
        ctx.fill();
      }
    }
    // Humo de chimenea: partículas grises que suben y se deshacen (solo casas con edad y a la vista).
    if (z / dpr >= 10) {
      let drawn = 0;
      ctx.fillStyle = 'rgba(205, 205, 210, 1)';
      for (let i = 0; i < houses.length && drawn < 260; i += 4) {
        if (houses[i + 3] !== 0) continue;
        const v = houses[i + 2];
        if (v * VS + 6 >= villages.length || villages[v * VS + 6] < 1) continue;
        const hx = ox + (houses[i] + 1.6) * z;
        const hy = oy + houses[i + 1] * z;
        if (hx < -20 || hy < -60 || hx > cw + 20 || hy > ch + 20) continue;
        const h = Math.imul(houses[i] * 73 + houses[i + 1], 2654435761) >>> 0;
        if (h % 3 !== 0) continue;
        drawn++;
        for (let k = 0; k < 3; k++) {
          const ph = ((now / 1700 + (h & 255) / 255 + k / 3) % 1);
          ctx.globalAlpha = 0.5 * (1 - ph);
          const s = z * (0.1 + ph * 0.22);
          ctx.fillRect(hx + Math.sin(ph * 6 + k) * z * 0.15, hy - ph * z * 1.4, s, s);
        }
      }
      ctx.globalAlpha = 1;
    }
  }


  // ---------------------------------------------------------------- Naturaleza, comercio, espacio y niebla
  private fogGrid = new Uint8Array(0);
  private fogDim = 0;
  private fogAtMs = -9999;
  private fogCanvas: HTMLCanvasElement | null = null;

  /** Casillas visibles con los ojos de un reino: alrededor de sus aldeas y, con satélites, de las de sus enemigos. */
  private refreshFog(now: number) {
    if (state.fogAs === null) return;
    if (now - this.fogAtMs < 600) return;
    this.fogAtMs = now;
    const cell = 8;
    const dim = Math.ceil(MAP / cell);
    if (this.fogDim !== dim) {
      this.fogDim = dim;
      this.fogGrid = new Uint8Array(dim * dim);
      this.fogCanvas = document.createElement('canvas');
      this.fogCanvas.width = dim;
      this.fogCanvas.height = dim;
    }
    const grid = this.fogGrid;
    grid.fill(0);
    const me = state.fogAs;
    const villages = views.villages();
    const mark = (x: number, y: number, r: number) => {
      const cx = Math.floor(x / cell);
      const cy = Math.floor(y / cell);
      const rc = Math.ceil(r / cell);
      for (let dy = -rc; dy <= rc; dy++) {
        for (let dx = -rc; dx <= rc; dx++) {
          if (dx * dx + dy * dy > rc * rc + 1) continue;
          const gx = cx + dx;
          const gy = cy + dy;
          if (gx >= 0 && gy >= 0 && gx < dim && gy < dim) grid[gy * dim + gx] = 1;
        }
      }
    };
    const space = state.world.kingdom_space(me);
    const recon = space.length ? space[1] : 0;
    const wars = Array.from(state.world.wars_info());
    const enemies = new Set<number>();
    for (let i = 0; i + 2 < wars.length; i += 3) {
      if (wars[i] === me) enemies.add(wars[i + 1]);
      else if (wars[i + 1] === me) enemies.add(wars[i]);
    }
    for (let v = 0; v < villages.length / VS; v++) {
      if (villages[v * VS + 5] !== 1) continue;
      const k = villages[v * VS + 2];
      const x = villages[v * VS];
      const y = villages[v * VS + 1];
      if (k === me) mark(x, y, 18 + 5 * villages[v * VS + 6]);
      else if (recon >= 1 && enemies.has(k)) mark(x, y, 14);
      else if (recon >= 2) mark(x, y, 7);
    }
    const ctx = this.fogCanvas!.getContext('2d')!;
    const img = ctx.createImageData(dim, dim);
    for (let i = 0; i < grid.length; i++) {
      const o = i * 4;
      img.data[o] = 6;
      img.data[o + 1] = 10;
      img.data[o + 2] = 22;
      img.data[o + 3] = grid[i] ? 0 : 170;
    }
    ctx.putImageData(img, 0, 0);
  }

  /** ¿Se ve ese punto con los ojos del reino activo? (siempre sí si no hay niebla) */
  private fogVisible(x: number, y: number) {
    if (state.fogAs === null || !this.fogDim) return true;
    const gx = Math.floor(x / 8);
    const gy = Math.floor(y / 8);
    if (gx < 0 || gy < 0 || gx >= this.fogDim || gy >= this.fogDim) return true;
    return this.fogGrid[gy * this.fogDim + gx] === 1;
  }

  private drawFog(ox: number, oy: number) {
    if (state.fogAs === null || !this.fogCanvas) return;
    const { ctx } = this;
    ctx.save();
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(this.fogCanvas, ox, oy, MAP * state.cam.zoom, MAP * state.cam.zoom);
    ctx.restore();
  }

  /** Satélites en órbita: cruzan la pantalla siguiendo órbitas inclinadas; cada tipo tiene su aspecto. */
  private ruinAt = -9999;
  private floodMask: Uint8Array | null = null;
  private burnCache: Float32Array = new Float32Array(0);

  /** De lejos: manchas oscuras de tierra quemada y brasas donde cayeron las bombas o se derribaron edificios. */
  private drawDamageOverview(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const z = state.cam.zoom;
    const dpr = devicePixelRatio;
    if (now - this.ruinAt > 1000) {
      this.ruinAt = now;
      this.ruinCache = state.world.ruins_info();
      this.burnCache = state.world.burning_info();
    }
    const bn = this.burnCache;
    for (let i = 0; i + 2 < bn.length; i += 3) {
      const sx = ox + (bn[i] + 1) * z;
      const sy = oy + (bn[i + 1] + 1) * z;
      if (sx < -20 || sy < -20 || sx > canvas.width + 20 || sy > canvas.height + 20) continue;
      const rad = Math.max(3 * dpr, z * 1.6);
      const g = ctx.createRadialGradient(sx, sy, 0, sx, sy, rad * 1.8);
      g.addColorStop(0, `rgba(255,${150 + Math.floor(70 * Math.sin(now / 130 + i))},40,0.85)`);
      g.addColorStop(1, 'rgba(255,80,20,0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(sx, sy, rad * 1.8, 0, Math.PI * 2);
      ctx.fill();
    }
    const r = this.ruinCache;
    for (let i = 0; i + 3 < r.length; i += 4) {
      if (r[i + 2] < 2) continue;
      const sx = ox + r[i] * z;
      const sy = oy + r[i + 1] * z;
      if (sx < -20 || sy < -20 || sx > canvas.width + 20 || sy > canvas.height + 20) continue;
      const rad = Math.max(2.2 * dpr, z * (r[i + 2] === 3 ? 1.1 : 0.8));
      ctx.fillStyle = 'rgba(24, 18, 14, 0.55)';
      ctx.beginPath();
      ctx.arc(sx, sy, rad, 0, Math.PI * 2);
      ctx.fill();
      if (r[i + 3] < 3000) {
        const fresh = 1 - r[i + 3] / 3000;
        ctx.fillStyle = `rgba(255, ${110 + Math.floor(60 * Math.sin(now / 200 + i))}, 40, ${0.7 * fresh})`;
        ctx.fillRect(sx - rad * 0.3, sy - rad * 0.5, rad * 0.6, rad * 0.6);
      }
    }
  }

  private satHost = new Map<number, number[]>();
  private satHostAt = -9999;

  private drawSatellites(ox: number, oy: number, now: number) {
    const info = state.world.satellites_info();
    if (!info.length) return;
    const { ctx } = this;
    const dpr = devicePixelRatio;
    const z = state.cam.zoom;
    const cw = this.canvas.width;
    const ch = this.canvas.height;
    // Qué cuerpos tienen colonias de cada reino: sus satélites también orbitan la Luna o Marte.
    if (now - this.satHostAt > 2000) {
      this.satHostAt = now;
      this.satHost.clear();
    }
    ctx.save();
    const n = Math.min(info.length / 3, 160);
    for (let s = 0; s < n; s++) {
      const [k, t, i] = [info[s * 3], info[s * 3 + 1], info[s * 3 + 2]];
      const dirn = k % 2 ? 1 : -1;
      // Cada satélite orbita en el mundo: alrededor del mapa (la Tierra), de la Luna o de Marte.
      let cxw: number, cyw: number, rxw: number, ryw: number;
      cxw = MAP / 2;
      cyw = MAP / 2;
      rxw = MAP * (0.53 + 0.02 * ((k + i) % 3));
      ryw = MAP * (0.3 + 0.05 * ((k * 3 + i * 5 + t) % 5));
      const th0 = (now / (17000 + t * 4200)) * dirn + i * 2.4 + k * 0.9;
      const incl = ((k * 0.7 + t * 0.45 + i * 0.3) % 1.3) - 0.65;
      const rx = rxw * z;
      const ry = ryw * z;
      const pos = (th: number): [number, number] => [
        ox + cxw * z + rx * Math.cos(th) * Math.cos(incl) - ry * Math.sin(th) * Math.sin(incl),
        oy + cyw * z + rx * Math.cos(th) * Math.sin(incl) + ry * Math.sin(th) * Math.cos(incl),
      ];
      // Estela de la órbita.
      for (let j = 8; j >= 1; j--) {
        const [tx, ty] = pos(th0 - j * 0.035 * dirn);
        ctx.fillStyle = `rgba(190, 215, 255, ${0.28 * (1 - j / 9)})`;
        ctx.fillRect(tx, ty, 2 * dpr, 2 * dpr);
      }
      const [x, y] = pos(th0);
      if (x < -60 || y < -60 || x > cw + 60 || y > ch + 60) continue;
      const [nx, ny] = pos(th0 + 0.02 * dirn);
      const ang = Math.atan2(ny - y, nx - x);
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(ang);
      const u = Math.max(dpr * 1.2, Math.min(z * 0.12, dpr * 3));
      // Paneles solares, cuerpo y marca del reino.
      ctx.fillStyle = '#2f6fd1';
      ctx.fillRect(-9 * u, -6 * u, 5 * u, 2.4 * u);
      ctx.fillRect(4 * u, -6 * u, 5 * u, 2.4 * u);
      ctx.fillRect(-9 * u, 3.6 * u, 5 * u, 2.4 * u);
      ctx.fillRect(4 * u, 3.6 * u, 5 * u, 2.4 * u);
      ctx.fillStyle = '#9aa3b2';
      ctx.fillRect(-4 * u, -2.6 * u, 8 * u, 5.2 * u);
      ctx.fillStyle = '#d9dfea';
      ctx.fillRect(-4 * u, -2.6 * u, 8 * u, 1 * u);
      ctx.fillStyle = kingdomCss(k, 1);
      ctx.fillRect(-1.5 * u, -0.8 * u, 3 * u, 1.6 * u);
      if (t === 0) {
        // Reconocimiento: lente y haz de escaneo que late.
        ctx.fillStyle = '#9fe0ff';
        ctx.fillRect(4 * u, -1 * u, 2 * u, 2 * u);
        ctx.strokeStyle = `rgba(120, 220, 255, ${0.25 + 0.2 * Math.sin(now / 200 + s)})`;
        ctx.lineWidth = dpr;
        ctx.beginPath();
        ctx.arc(0, 0, (14 + 4 * Math.sin(now / 300 + s)) * u * 0.5, 0, Math.PI * 2);
        ctx.stroke();
      } else if (t === 1) {
        // Alerta temprana: luz roja intermitente.
        ctx.fillStyle = Math.floor(now / 350 + s) % 2 ? '#ff4d4d' : '#6b2222';
        ctx.fillRect(-0.8 * u, -4 * u, 1.6 * u, 1.6 * u);
      } else {
        // Comunicaciones: antena parabólica.
        ctx.strokeStyle = '#e4e9f2';
        ctx.lineWidth = Math.max(1, 1.1 * dpr);
        ctx.beginPath();
        ctx.arc(0, -5 * u, 3 * u, Math.PI, 0);
        ctx.stroke();
      }
      ctx.restore();
    }
    ctx.restore();
  }

  private fauna: Float32Array = new Float32Array(0);
  private faunaAt = -9999;

  /** Fauna salvaje a distancias de detalle: ciervos, lobos, jabalíes, aves y bancos de peces que saltan. */
  private drawFauna(ox: number, oy: number, now: number) {
    const { cam } = state;
    const z = cam.zoom;
    if (z / devicePixelRatio < 4) return;
    if (now - this.faunaAt > 250) {
      this.faunaAt = now;
      this.fauna = state.world.fauna_info();
    }
    const f = this.fauna;
    const { ctx, canvas } = this;
    const dpr = devicePixelRatio;
    const u = Math.max(1, z * 0.1);
    for (let i = 0; i + 3 < f.length; i += 4) {
      const x = ox + f[i] * z;
      const y = oy + f[i + 1] * z;
      if (x < -30 || y < -30 || x > canvas.width + 30 || y > canvas.height + 30) continue;
      if (state.fogAs !== null && !this.fogVisible(f[i], f[i + 1])) continue;
      const kind = f[i + 2];
      const right = Math.cos(f[i + 3]) >= 0 ? 1 : -1;
      const step = Math.floor(now / 260 + i) % 2;
      ctx.save();
      ctx.translate(x, y);
      ctx.scale(right, 1);
      if (kind === 0) {
        // Ciervo: cuerpo pardo, patas, cuello con cabeza y cuernos.
        ctx.fillStyle = 'rgba(0,0,0,0.22)';
        ctx.fillRect(-4 * u, 2 * u, 9 * u, 1.2 * u);
        ctx.fillStyle = '#9c6b3f';
        ctx.fillRect(-4 * u, -2 * u, 8 * u, 3.4 * u);
        ctx.fillStyle = '#c48e5a';
        ctx.fillRect(-4 * u, -2 * u, 8 * u, 1 * u);
        ctx.fillRect(3 * u, -4.4 * u, 2 * u, 3 * u);
        ctx.fillStyle = '#7a5130';
        ctx.fillRect(-3.4 * u, 1.4 * u, 1.1 * u, (2 + step) * u);
        ctx.fillRect(2.4 * u, 1.4 * u, 1.1 * u, (3 - step) * u);
        ctx.fillRect(4 * u, -5.6 * u, 2.2 * u, 1.8 * u);
        ctx.fillStyle = '#d9c9a0';
        ctx.fillRect(4.2 * u, -7 * u, 0.7 * u, 1.6 * u);
        ctx.fillRect(5.4 * u, -6.6 * u, 0.7 * u, 1.4 * u);
      } else if (kind === 1) {
        // Lobo gris con hocico y cola.
        ctx.fillStyle = 'rgba(0,0,0,0.22)';
        ctx.fillRect(-4 * u, 1.8 * u, 9 * u, 1 * u);
        ctx.fillStyle = '#7f8691';
        ctx.fillRect(-4 * u, -1.6 * u, 8 * u, 3 * u);
        ctx.fillStyle = '#a7aeb9';
        ctx.fillRect(-4 * u, -1.6 * u, 8 * u, 0.9 * u);
        ctx.fillRect(3.6 * u, -2.6 * u, 2.6 * u, 2 * u);
        ctx.fillStyle = '#5a606a';
        ctx.fillRect(-6 * u, -1.8 * u, 2.4 * u, 1 * u);
        ctx.fillRect(-3.2 * u, 1.2 * u, 1 * u, (1.8 + step) * u);
        ctx.fillRect(2.4 * u, 1.2 * u, 1 * u, (2.8 - step) * u);
      } else if (kind === 2) {
        // Jabalí: macizo, oscuro, con colmillo.
        ctx.fillStyle = 'rgba(0,0,0,0.22)';
        ctx.fillRect(-4 * u, 1.8 * u, 9 * u, 1 * u);
        ctx.fillStyle = '#5b4332';
        ctx.fillRect(-4 * u, -2 * u, 8.6 * u, 3.6 * u);
        ctx.fillStyle = '#74573f';
        ctx.fillRect(-4 * u, -2 * u, 8.6 * u, 1 * u);
        ctx.fillRect(4 * u, -1.6 * u, 2.2 * u, 2.4 * u);
        ctx.fillStyle = '#e8dcc0';
        ctx.fillRect(5.6 * u, 0.2 * u, 0.9 * u, 0.9 * u);
        ctx.fillStyle = '#3d2c20';
        ctx.fillRect(-3.4 * u, 1.4 * u, 1 * u, (1.6 + step) * u);
        ctx.fillRect(3 * u, 1.4 * u, 1 * u, (2.6 - step) * u);
      } else if (kind === 3) {
        // Ave: aleteo de dos fotogramas, volando alto.
        ctx.fillStyle = 'rgba(0,0,0,0.16)';
        ctx.fillRect(-2 * u, 6 * u, 4 * u, 0.8 * u);
        ctx.fillStyle = '#eef1f6';
        ctx.fillRect(-1 * u, -5 * u, 2.4 * u, 1.2 * u);
        ctx.fillStyle = '#b9c0cc';
        if (step) {
          ctx.fillRect(-3.4 * u, -6.4 * u, 2.4 * u, 1 * u);
          ctx.fillRect(1.4 * u, -6.4 * u, 2.4 * u, 1 * u);
        } else {
          ctx.fillRect(-3.4 * u, -3.8 * u, 2.4 * u, 1 * u);
          ctx.fillRect(1.4 * u, -3.8 * u, 2.4 * u, 1 * u);
        }
      } else {
        // Banco de peces: salpicaduras y aletas que asoman.
        const ph = (now / 500 + i) % 3;
        ctx.strokeStyle = `rgba(210, 235, 255, ${ph < 1 ? 0.7 : 0.25})`;
        ctx.lineWidth = Math.max(1, dpr);
        ctx.beginPath();
        ctx.ellipse(0, 0, (1.6 + ph) * u, (0.8 + ph * 0.5) * u * 0.6, 0, 0, Math.PI * 2);
        ctx.stroke();
        if (ph < 1) {
          ctx.fillStyle = '#e8f4ff';
          ctx.fillRect(-1.2 * u, -2.4 * u * Math.sin(ph * Math.PI), 2.4 * u, 1 * u);
        }
      }
      ctx.restore();
    }
  }

  private tradeAt = -9999;
  private trains: { path: Uint32Array; kingdom: number }[] = [];
  private smuggle: { path: Uint32Array }[] = [];
  private blockades: { x: number; y: number; k: number }[] = [];

  /** Trenes de mercancías, contrabando bajo embargo y barcos de guerra en los puertos bloqueados. */
  private drawTrade(ox: number, oy: number, now: number) {
    const { cam } = state;
    const z = cam.zoom;
    const { ctx, canvas } = this;
    const dpr = devicePixelRatio;
    if (now - this.tradeAt > 2500) {
      this.tradeAt = now;
      const info = state.world.links_info();
      const villages = views.villages();
      const emb = new Set<number>();
      const tr = Array.from(state.world.treaties_info());
      for (let i = 0; i + 3 < tr.length; i += 4) if (tr[i] === 3) emb.add(tr[i + 1] * 1024 + tr[i + 2]);
      const cand: { i: number; traffic: number; kingdom: number }[] = [];
      const smug: number[] = [];
      for (let l = 0; l + 4 < info.length; l += 5) {
        const a = info[l];
        const b = info[l + 1];
        if (a * VS + 2 >= villages.length || b * VS + 2 >= villages.length || info[l + 2] < info[l + 3]) continue;
        const ka = villages[a * VS + 2];
        const kb = villages[b * VS + 2];
        if (ka !== kb && (emb.has(ka * 1024 + kb) || emb.has(kb * 1024 + ka))) {
          if (smug.length < 30) smug.push(l / 5);
        } else if (info[l + 4] > 8) cand.push({ i: l / 5, traffic: info[l + 4], kingdom: ka });
      }
      cand.sort((p, q) => q.traffic - p.traffic);
      this.trains = [];
      for (const c of cand.slice(0, 60)) {
        const d = state.world.kingdom_dev(c.kingdom);
        // Hace falta metalurgia avanzada y agricultura desarrollada para tener ferrocarril.
        if (d.length && d[1] >= 3 && d[0] >= 2) this.trains.push({ path: state.world.link_path(c.i), kingdom: c.kingdom });
      }
      this.smuggle = smug.map((i) => ({ path: state.world.link_path(i) }));
      const ports = state.world.ports_info();
      this.blockades = [];
      for (let p = 0; p + 5 < ports.length; p += 6) if (ports[p + 4] === 1) this.blockades.push({ x: ports[p + 1], y: ports[p + 2], k: ports[p + 3] });
    }
    if (z / dpr < 5) return;
    const along = (path: Uint32Array, idx: number): [number, number, number] => {
      const i0 = Math.max(0, Math.min(path.length - 1, Math.floor(idx)));
      const i1 = Math.max(0, Math.min(path.length - 1, i0 + 1));
      const [x0, y0] = [(path[i0] % MAP) + 0.5, Math.floor(path[i0] / MAP) + 0.5];
      const [x1, y1] = [(path[i1] % MAP) + 0.5, Math.floor(path[i1] / MAP) + 0.5];
      return [ox + x0 * z, oy + y0 * z, Math.atan2(y1 - y0, x1 - x0)];
    };
    for (const t of this.trains) {
      const len = t.path.length;
      if (len < 6) continue;
      const head = (now / 90) % (len * 2);
      const h = head < len ? head : len * 2 - head;
      const dirn = head < len ? 1 : -1;
      const [px, py] = along(t.path, h);
      if (px < -80 || py < -80 || px > canvas.width + 80 || py > canvas.height + 80) continue;
      for (let c = 0; c < 5; c++) {
        const [x, y, a] = along(t.path, Math.max(0, Math.min(len - 1, h - dirn * c * 2.2)));
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(dirn > 0 ? a : a + Math.PI);
        const u = Math.max(1, z * 0.1);
        ctx.fillStyle = 'rgba(0,0,0,0.25)';
        ctx.fillRect(-4 * u, 1.6 * u, 8 * u, 1 * u);
        if (c === 0) {
          ctx.fillStyle = '#25272e';
          ctx.fillRect(-4 * u, -2 * u, 8 * u, 3.6 * u);
          ctx.fillStyle = '#4a4f5c';
          ctx.fillRect(-4 * u, -2 * u, 8 * u, 0.9 * u);
          ctx.fillStyle = kingdomCss(t.kingdom, 1);
          ctx.fillRect(-1 * u, -1 * u, 4 * u, 1.2 * u);
          ctx.fillStyle = '#ffe9a0';
          ctx.fillRect(3.6 * u, -0.8 * u, 0.9 * u, 1.2 * u);
          ctx.fillStyle = '#25272e';
          ctx.fillRect(-3 * u, -4 * u, 1.6 * u, 2.2 * u);
          // Humo de la locomotora.
          for (let k = 0; k < 3; k++) {
            const ph = ((now / 700 + k / 3) % 1);
            ctx.fillStyle = `rgba(215, 215, 220, ${0.55 * (1 - ph)})`;
            ctx.beginPath();
            ctx.arc(-2.4 * u - ph * 3 * u, -5 * u - ph * 5 * u, (1 + ph * 2) * u, 0, Math.PI * 2);
            ctx.fill();
          }
        } else {
          ctx.fillStyle = c % 2 ? '#8a5a35' : '#5a6a80';
          ctx.fillRect(-4 * u, -1.8 * u, 8 * u, 3.2 * u);
          ctx.fillStyle = 'rgba(255,255,255,0.15)';
          ctx.fillRect(-4 * u, -1.8 * u, 8 * u, 0.8 * u);
          ctx.fillStyle = '#1a1d24';
          ctx.fillRect(-3.4 * u, 1.4 * u, 1.4 * u, 0.9 * u);
          ctx.fillRect(2 * u, 1.4 * u, 1.4 * u, 0.9 * u);
        }
        ctx.restore();
      }
    }
    // Contrabando: carros oscuros que avanzan despacio por rutas embargadas.
    for (const s of this.smuggle) {
      const len = s.path.length;
      if (len < 4) continue;
      const h = (now / 240) % len;
      const [x, y] = along(s.path, h);
      if (x < -30 || y < -30 || x > canvas.width + 30 || y > canvas.height + 30) continue;
      const u = Math.max(1, z * 0.09);
      ctx.fillStyle = '#2a1f1a';
      ctx.fillRect(x - 3 * u, y - 2 * u, 6 * u, 3 * u);
      ctx.fillStyle = '#7a3b2e';
      ctx.fillRect(x - 3 * u, y - 2 * u, 6 * u, 0.9 * u);
      ctx.fillStyle = '#ffd166';
      ctx.fillRect(x - 0.4 * u, y - 4.2 * u, 0.8 * u, 1.6 * u);
      ctx.fillRect(x - 0.4 * u, y - 2.2 * u, 0.8 * u, 0.7 * u);
    }
    // Puertos bloqueados: tres buques de guerra patrullan en círculo.
    for (const b of this.blockades) {
      const cx = ox + b.x * z;
      const cy = oy + b.y * z;
      if (cx < -120 || cy < -120 || cx > canvas.width + 120 || cy > canvas.height + 120) continue;
      ctx.strokeStyle = `rgba(255, 90, 70, ${0.35 + 0.2 * Math.sin(now / 300)})`;
      ctx.lineWidth = Math.max(1.5, 2 * dpr);
      ctx.setLineDash([10 * dpr, 8 * dpr]);
      ctx.beginPath();
      ctx.arc(cx, cy, 7 * z, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
      for (let k = 0; k < 3; k++) {
        const a = now / 2600 + (k * Math.PI * 2) / 3;
        const sx = cx + Math.cos(a) * 7 * z;
        const sy = cy + Math.sin(a) * 7 * z;
        const u = Math.max(1, z * 0.12);
        ctx.save();
        ctx.translate(sx, sy);
        ctx.rotate(a + Math.PI / 2);
        ctx.fillStyle = 'rgba(255,255,255,0.5)';
        ctx.fillRect(-0.6 * u, 3 * u, 1.2 * u, 6 * u);
        ctx.fillStyle = '#5b6474';
        ctx.fillRect(-1.8 * u, -5 * u, 3.6 * u, 9 * u);
        ctx.fillStyle = '#8791a3';
        ctx.fillRect(-1.8 * u, -5 * u, 3.6 * u, 1.4 * u);
        ctx.fillStyle = '#2a2f3a';
        ctx.fillRect(-1 * u, -2 * u, 2 * u, 2.4 * u);
        ctx.fillRect(-0.3 * u, -4 * u, 0.6 * u, 3 * u);
        ctx.restore();
      }
    }
  }


  private oilCache: Float32Array = new Float32Array(0);
  private oilAt = -9999;
  private fireCache: Float32Array = new Float32Array(0);
  private fireAt = -9999;

  /** Pozos de petróleo con balancín, incendios forestales y huracanes en movimiento. */
  private drawHazards(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const z = cam.zoom;
    const dpr = devicePixelRatio;
    const cw = canvas.width;
    const ch = canvas.height;
    if (now - this.oilAt > 3000) {
      this.oilAt = now;
      this.oilCache = state.world.oil_info();
    }
    if (now - this.fireAt > 400) {
      this.fireAt = now;
      this.fireCache = state.world.fires_info();
    }
    // Pozos: torre con cabeza de caballo que sube y baja y bandera del reino que lo explota.
    const o = this.oilCache;
    for (let i = 0; i + 3 < o.length; i += 4) {
      const x = ox + o[i] * z;
      const y = oy + o[i + 1] * z;
      if (x < -40 || y < -40 || x > cw + 40 || y > ch + 40) continue;
      const alive = o[i + 2] > 0;
      if (z / dpr < 3) {
        ctx.fillStyle = alive ? '#15110e' : '#5a5650';
        ctx.beginPath();
        ctx.arc(x, y, 3 * dpr, 0, Math.PI * 2);
        ctx.fill();
        continue;
      }
      const u = Math.max(1.5, z * 0.14);
      ctx.fillStyle = 'rgba(0,0,0,0.25)';
      ctx.fillRect(x - 4 * u, y + 1 * u, 8 * u, 1.4 * u);
      ctx.fillStyle = alive ? '#2b2a30' : '#6a665e';
      ctx.fillRect(x - 3 * u, y - 0.5 * u, 6 * u, 1.6 * u);
      ctx.fillRect(x - 0.4 * u, y - 5 * u, 0.8 * u, 5 * u);
      ctx.save();
      ctx.translate(x, y - 5 * u);
      ctx.rotate(alive ? Math.sin(now / 700 + i) * 0.22 : 0);
      ctx.fillStyle = alive ? '#d2451f' : '#7a746b';
      ctx.fillRect(-4 * u, -0.5 * u, 8 * u, 1 * u);
      ctx.fillRect(3 * u, -1 * u, 1.6 * u, 2.4 * u);
      ctx.restore();
      if (alive && o[i + 3] >= 0) {
        ctx.fillStyle = kingdomCss(o[i + 3], 1);
        ctx.fillRect(x + 3.4 * u, y - 7 * u, 3 * u, 1.8 * u);
        ctx.fillStyle = '#1b1b22';
        ctx.fillRect(x + 3.4 * u, y - 7 * u, 0.5 * u, 4 * u);
      }
    }
    // Incendios: llamas que parpadean y humo oscuro.
    const f = this.fireCache;
    for (let i = 0; i + 1 < f.length; i += 2) {
      const x = ox + (f[i] + 0.5) * z;
      const y = oy + (f[i + 1] + 0.5) * z;
      if (x < -30 || y < -60 || x > cw + 30 || y > ch + 30) continue;
      const u = Math.max(2, z * 0.5);
      for (let k = 0; k < 3; k++) {
        const ph = ((now / 360 + k * 0.33 + i * 0.07) % 1);
        ctx.fillStyle = `rgba(255, ${100 + Math.floor(ph * 130)}, 30, ${0.9 * (1 - ph)})`;
        ctx.fillRect(x + (k - 1) * u * 0.5 - u * 0.25, y - ph * u * 1.6, u * (0.6 - ph * 0.3), u * (0.9 - ph * 0.4));
      }
      ctx.fillStyle = 'rgba(50, 46, 46, 0.35)';
      for (let k = 0; k < 2; k++) {
        const ph = ((now / 900 + k * 0.5 + i * 0.11) % 1);
        ctx.beginPath();
        ctx.arc(x + Math.sin(ph * 5 + k) * u * 0.5, y - u * (1.5 + ph * 4), u * (0.5 + ph), 0, Math.PI * 2);
        ctx.fill();
      }
    }
    // Huracán: espiral de nubes con ojo despejado, lluvia y etiqueta.
    const st = state.world.storm_info();
    if (st[3] === 1) {
      const x = ox + st[0] * z;
      const y = oy + st[1] * z;
      const R = Math.max(8 * z, 70 * dpr) * (0.7 + 0.3 * st[2]);
      if (x > -R && y > -R && x < cw + R && y < ch + R) {
        ctx.save();
        ctx.translate(x, y);
        for (let arm = 0; arm < 4; arm++) {
          ctx.rotate(Math.PI / 2);
          for (let k = 0; k < 26; k++) {
            const t = k / 26;
            const a = t * 3.2 + now / 900;
            const rr = R * (0.15 + 0.85 * t);
            ctx.fillStyle = `rgba(${210 - t * 60}, ${220 - t * 55}, ${235 - t * 40}, ${0.55 * (1 - t * 0.7)})`;
            ctx.beginPath();
            ctx.arc(Math.cos(a) * rr, Math.sin(a) * rr, R * (0.2 - t * 0.1), 0, Math.PI * 2);
            ctx.fill();
          }
        }
        ctx.fillStyle = 'rgba(30, 50, 80, 0.25)';
        ctx.beginPath();
        ctx.arc(0, 0, R * 0.12, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
        this.warLabel('Huracán', x, y - R * 0.95, '#9ac8ff');
      }
    }
  }

  /** Lanza una explosión animada (grande: nuclear con hongo y temblor; pequeña: bombardeo). */
  addBlast(x: number, y: number, big: boolean) {
    const rnd = mulberry(((x * 73856093) ^ (y * 19349663) ^ (performance.now() | 0)) >>> 0);
    const n = <T,>(k: number, f: (i: number) => T): T[] => Array.from({ length: k }, (_, i) => f(i));
    this.fx.push({
      kind: 'blast',
      x0: x,
      y0: y,
      x1: x,
      y1: y,
      t0: performance.now(),
      dur: big ? 6200 : 2200,
      big,
      puffs: n(big ? 26 : 8, () => ({ a: rnd() * 6.28, o: (rnd() - 0.5) * 2, s: 0.7 + rnd() * 0.6, k: rnd() })),
      lobes: n(big ? 16 : 0, (i) => ({ a: (i / 16) * 6.28 + rnd() * 0.3, r: 0.8 + rnd() * 0.4, s: 0.7 + rnd() * 0.6, k: rnd() })),
      sparks: n(big ? 90 : 26, () => ({ a: rnd() * 6.28, v: 0.5 + rnd() * 1.6, l: 0.4 + rnd() * 0.6, k: rnd() })),
      rays: n(big ? 18 : 0, (i) => ({ a: (i / 18) * 6.28 + rnd() * 0.2, l: 0.6 + rnd() * 0.9 })),
    });
  }

  /** Escuadrilla que cruza el mapa del origen al objetivo y descarga su bombardeo. */
  addPlanes(x0: number, y0: number, x1: number, y1: number, kingdom = 0) {
    this.fx.push({ kind: 'plane', x0, y0, x1, y1, t0: performance.now(), dur: 5200, kingdom });
  }

  private sTick = 0;
  private bombedSeen = new Set<number>();

  /**
   * Escuadrillas reales: salen de su base aérea por una ruta curva, llegan al objetivo, sufren pérdidas, bombardean y
   * vuelven a la base por otra ruta. Un rótulo muestra cuántos aviones quedan de verdad.
   */
  private drawSorties(ox: number, oy: number, now: number) {
    const info = state.world.sorties_info();
    if (!info.length) return;
    const { ctx, canvas } = this;
    const dpr = devicePixelRatio;
    const z = state.cam.zoom;
    const tk = this.sTick;
    const cw = canvas.width;
    const ch = canvas.height;
    const sx = (x: number) => ox + x * z;
    const sy = (y: number) => oy + y * z;
    ctx.save();
    ctx.lineCap = 'round';
    for (let i = 0; i + 11 < info.length; i += 12) {
      const [k, bx, by, tx, ty, n, lost, civil, start, arrive, , bombed] = [info[i], info[i + 1], info[i + 2], info[i + 3], info[i + 4], info[i + 5], info[i + 6], info[i + 7], info[i + 8], info[i + 9], info[i + 10], info[i + 11]];
      const x0 = sx(bx);
      const y0 = sy(by);
      const x1 = sx(tx);
      const y1 = sy(ty);
      if (Math.max(x0, x1) < -80 || Math.min(x0, x1) > cw + 80 || Math.max(y0, y1) < -80 || Math.min(y0, y1) > ch + 80) continue;
      const len = Math.hypot(x1 - x0, y1 - y0) || 1;
      const nx = -(y1 - y0) / len;
      const ny = (x1 - x0) / len;
      const bend = len * 0.13;
      const cxo = (x0 + x1) / 2 + nx * bend;
      const cyo = (y0 + y1) / 2 + ny * bend;
      const cxb = (x0 + x1) / 2 - nx * bend;
      const cyb = (y0 + y1) / 2 - ny * bend;
      const col = kingdomCss(k, 0.9);
      const bez = (ax: number, ay: number, cx: number, cy: number, ex: number, ey: number, u: number): [number, number, number] => {
        const a = 1 - u;
        const px = a * a * ax + 2 * a * u * cx + u * u * ex;
        const py = a * a * ay + 2 * a * u * cy + u * u * ey;
        const dx = 2 * a * (cx - ax) + 2 * u * (ex - cx);
        const dy = 2 * a * (cy - ay) + 2 * u * (ey - cy);
        return [px, py, Math.atan2(dy, dx)];
      };
      // Rutas: ida marcada, vuelta más tenue; el recorrido ya hecho se apaga.
      const out = tk < arrive;
      ctx.setLineDash([10 * dpr, 8 * dpr]);
      ctx.lineWidth = 2 * dpr;
      ctx.strokeStyle = 'rgba(0,0,0,0.35)';
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.quadraticCurveTo(cxo, cyo, x1, y1);
      ctx.quadraticCurveTo(cxb, cyb, x0, y0);
      ctx.stroke();
      ctx.lineDashOffset = -(now / 45) * dpr;
      ctx.strokeStyle = col;
      ctx.globalAlpha = out ? 0.85 : 0.35;
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.quadraticCurveTo(cxo, cyo, x1, y1);
      ctx.stroke();
      ctx.globalAlpha = out ? 0.3 : 0.85;
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.quadraticCurveTo(cxb, cyb, x0, y0);
      ctx.stroke();
      ctx.globalAlpha = 1;
      ctx.setLineDash([]);
      // Base aérea: pista con marcas y rótulo.
      ctx.fillStyle = '#1b1f2a';
      ctx.fillRect(x0 - 16 * dpr, y0 - 4 * dpr, 32 * dpr, 8 * dpr);
      ctx.fillStyle = '#e4e9f2';
      for (let m = -3; m <= 3; m++) ctx.fillRect(x0 + m * 4.4 * dpr - 1 * dpr, y0 - 0.5 * dpr, 2.4 * dpr, 1.2 * dpr);
      this.warLabel('Base aérea', x0, y0 + 16 * dpr, col);
      // Objetivo marcado hasta que cae la primera bomba.
      if (!bombed) {
        ctx.strokeStyle = `rgba(255, 80, 60, ${0.55 + 0.35 * Math.sin(now / 150)})`;
        ctx.lineWidth = 2 * dpr;
        ctx.beginPath();
        ctx.arc(x1, y1, 15 * dpr, 0, Math.PI * 2);
        ctx.moveTo(x1 - 22 * dpr, y1);
        ctx.lineTo(x1 + 22 * dpr, y1);
        ctx.moveTo(x1, y1 - 22 * dpr);
        ctx.lineTo(x1, y1 + 22 * dpr);
        ctx.stroke();
      }
      // Cada avión vuela por su cuenta: su propio retraso al despegar, velocidad, rumbo con vaivén, punto de
      // lanzamiento y ruta de regreso; los derribados caen en llamas y no vuelven.
      const total = Math.min(Math.round(n), 14);
      const lostShown = Math.min(total - 1, Math.round((lost * total) / Math.max(1, n)));
      const order = Array.from({ length: total }, (_, j) => j).sort((p, q) => mulberry(start * 31 + p * 7)() - mulberry(start * 31 + q * 7)());
      const casualty = new Set(order.slice(0, tk >= arrive - 20 ? lostShown : 0));
      const [spr, shadow] = this.planeSprites(k);
      const sc = Math.min(1.3, Math.max(0.8, 0.75 + (z / dpr) * 0.04)) * dpr;
      const leg = Math.max(1, arrive - start);
      const rawT = (tk - start) / leg;
      let leaderU = 0;
      let leadX = 0;
      let leadY = 0;
      for (let j = 0; j < total; j++) {
        const rnd = mulberry(start * 977 + j * 131);
        const spd = 0.97 + rnd() * 0.06;
        const delay = rnd() * 0.04;
        const lane = (rnd() - 0.5) * 2;
        const wobPh = rnd() * 6.28;
        const wobAmp = (4 + rnd() * 8) * dpr;
        const jx = (rnd() - 0.5) * 5;
        const jy = (rnd() - 0.5) * 5;
        const retBend = (rnd() - 0.5) * 0.5;
        const ex = sx(tx + jx);
        const ey = sy(ty + jy);
        const fx0 = x0 + (rnd() - 0.5) * 18 * dpr;
        const fy0 = y0 + (rnd() - 0.5) * 6 * dpr;
        const downed = casualty.has(j);
        const t = rawT * spd - delay;
        // Rutas propias: la ida con un abanico lateral, la vuelta con una curva distinta para cada avión.
        const lat = lane * 30 * dpr;
        const cOutX = (fx0 + ex) / 2 + nx * (bend + lat);
        const cOutY = (fy0 + ey) / 2 + ny * (bend + lat);
        const cBackX = (fx0 + ex) / 2 - nx * (bend * (0.6 + 0.8 * Math.abs(retBend) * 2) + lat * 0.6) + nx * retBend * len * 0.2;
        const cBackY = (fy0 + ey) / 2 - ny * (bend * (0.6 + 0.8 * Math.abs(retBend) * 2) + lat * 0.6) + ny * retBend * len * 0.2;
        let px: number;
        let py: number;
        let ang: number;
        let phase = 0;
        let u = 0;
        if (t < 0) continue;
        if (t < 1) {
          u = t;
          [px, py, ang] = bez(fx0, fy0, cOutX, cOutY, ex, ey, u);
        } else if (downed) {
          continue;
        } else {
          phase = 1;
          u = Math.max(0, Math.min(1, (t - 1.03) / 1.0));
          if (t < 1.03) {
            // Viraje sobre el objetivo.
            [px, py, ang] = bez(fx0, fy0, cOutX, cOutY, ex, ey, 1);
          } else [px, py, ang] = bez(ex, ey, cBackX, cBackY, fx0, fy0, u);
          if (u >= 1) continue;
        }
        const wob = Math.sin(now / 420 + wobPh + (phase ? 2 : 0)) * wobAmp * (phase === 0 ? 1 - u * 0.6 : 0.6);
        px += -Math.sin(ang) * wob;
        py += Math.cos(ang) * wob;
        const heading = ang + Math.cos(now / 420 + wobPh) * 0.05;
        const landing = phase === 1 && u > 0.88 ? (u - 0.88) / 0.12 : 0;
        // Derribados: pierden altura entre el 82 % y el 100 % del trayecto, humean y giran hasta estrellarse.
        const dying = downed && phase === 0 && u > 0.78 ? (u - 0.78) / 0.22 : 0;
        const scale = sc * (1 - 0.3 * landing) * (1 - 0.35 * dying);
        if (dying > 0) {
          ctx.fillStyle = `rgba(30, 28, 30, ${0.6 * (1 - dying * 0.3)})`;
          for (let q = 0; q < 8; q++) {
            const back = q * 7 * dpr;
            ctx.beginPath();
            ctx.arc(px - Math.cos(ang) * back + Math.sin(q + now / 90) * 2 * dpr, py - Math.sin(ang) * back - q * 1.5 * dpr, (3 + q * 0.7) * dpr, 0, Math.PI * 2);
            ctx.fill();
          }
          ctx.fillStyle = `rgba(255, 150, 50, ${0.8 * (1 - dying)})`;
          ctx.beginPath();
          ctx.arc(px - Math.cos(ang) * 6 * dpr, py - Math.sin(ang) * 6 * dpr, 5 * dpr * (1 + Math.sin(now / 60) * 0.25), 0, Math.PI * 2);
          ctx.fill();
        } else {
          // Estela de vapor propia.
          ctx.strokeStyle = 'rgba(255,255,255,0.4)';
          ctx.lineWidth = 1.2 * dpr;
          ctx.beginPath();
          ctx.moveTo(px - Math.cos(heading) * 8 * dpr, py - Math.sin(heading) * 8 * dpr);
          ctx.lineTo(px - Math.cos(heading) * 36 * dpr, py - Math.sin(heading) * 36 * dpr);
          ctx.stroke();
        }
        ctx.save();
        ctx.translate(px + 7 * dpr, py + (10 + dying * 6) * dpr);
        ctx.rotate(heading + dying * 3);
        ctx.globalAlpha = 0.25 * (1 - landing);
        ctx.drawImage(shadow, (-shadow.width * scale) / 2, (-shadow.height * scale) / 2, shadow.width * scale, shadow.height * scale);
        ctx.restore();
        ctx.save();
        ctx.translate(px, py);
        ctx.rotate(heading + dying * 3 + (dying > 0 ? Math.sin(now / 70) * 0.4 : 0));
        ctx.globalAlpha = 1 - 0.6 * landing;
        ctx.drawImage(spr, (-spr.width * scale) / 2, (-spr.height * scale) / 2, spr.width * scale, spr.height * scale);
        ctx.restore();
        ctx.globalAlpha = 1;
        if (phase === 0 && u > leaderU) {
          leaderU = u;
          leadX = px;
          leadY = py;
        }
        if (phase === 1 && leaderU < 1) {
          leaderU = 1 + u;
          leadX = px;
          leadY = py;
        }
        // Cada avión suelta su propia carga sobre su blanco, o se estrella si lo han derribado.
        const key = start * 100 + j;
        if (phase === 0 && u > 0.97 && !this.bombedSeen.has(key)) {
          this.bombedSeen.add(key);
          const wx = tx + jx;
          const wy = ty + jy;
          if (downed) setTimeout(() => this.addBlast(wx - 1.5, wy - 1.5, false), 0);
          else {
            for (let b = 0; b < 2; b++) setTimeout(() => this.addBlast(wx + (b - 0.5) * 1.6, wy + Math.sin(j + b) * 1.4, false), b * 130);
          }
        }
        // Bombas cayendo justo antes del blanco.
        if (phase === 0 && !downed && u > 0.93 && u <= 0.99) {
          const fall = (u - 0.93) / 0.06;
          ctx.fillStyle = '#20232d';
          ctx.fillRect(px + Math.cos(heading) * 10 * dpr, py + Math.sin(heading) * 10 * dpr + fall * 16 * dpr, 2 * dpr, 4 * dpr);
        }
      }
      if (leaderU > 0) {
        const alive = Math.max(1, n - (tk >= arrive ? lost : 0));
        this.warLabel(`${alive} ${alive === 1 ? 'avión' : 'aviones'}${leaderU >= 1 ? ' · regresan' : ''}`, leadX, leadY - 26 * dpr, col);
        if (lost > 0 && tk >= arrive && tk < arrive + 120) this.warLabel(`−${lost} derribados`, leadX, leadY - 46 * dpr, '#ff6b5b');
      }
      if (civil && bombed && tk < arrive + 100) this.warLabel('Bombardeo de civiles', x1, y1 - 40 * dpr, '#ff6b5b');
    }
    if (this.bombedSeen.size > 200) this.bombedSeen.clear();
    ctx.restore();
  }

  private tankCache = new Map<number, HTMLCanvasElement>();

  /** Tanque visto de lado, mirando a la derecha: orugas con ruedas, casco con franja del reino, torreta y cañón. */
  private tankSprite(kingdom: number): HTMLCanvasElement {
    let c = this.tankCache.get(kingdom);
    if (c) return c;
    const W = 30;
    const H = 15;
    c = document.createElement('canvas');
    c.width = W + 2;
    c.height = H + 2;
    const g = c.getContext('2d')!;
    const px = (x: number, y: number, w: number, h: number, col: string) => {
      g.fillStyle = col;
      g.fillRect(x + 1, y + 1, w, h);
    };
    const [r, gg, b] = kingdomRgb(kingdom);
    const kc = `rgb(${r}, ${gg}, ${b})`;
    // Orugas y ruedas.
    px(2, 10, 22, 5, '#2b2e36');
    px(1, 11, 24, 3, '#2b2e36');
    for (let x = 3; x < 24; x += 4) px(x, 11, 3, 3, '#5a6070');
    px(2, 10, 22, 1, '#4a4f5c');
    // Casco: acero verdoso con franja del reino y faros.
    px(3, 6, 20, 5, '#6c7858');
    px(3, 6, 20, 1, '#8a966f');
    px(3, 10, 20, 1, '#4d573d');
    px(4, 8, 18, 1, kc);
    px(23, 7, 2, 2, '#e8d98a');
    px(1, 7, 2, 3, '#4d573d');
    // Torreta y cañón.
    px(8, 2, 11, 5, '#7b8766');
    px(8, 2, 11, 1, '#9aa682');
    px(8, 6, 11, 1, '#4d573d');
    px(12, 0, 3, 2, '#566048');
    px(18, 3, 11, 2, '#3b3f47');
    px(18, 3, 11, 1, '#5b616c');
    px(28, 2, 2, 4, '#2a2d33');
    // Contorno oscuro.
    const img = g.getImageData(0, 0, W + 2, H + 2);
    const out = new Uint8ClampedArray(img.data);
    const WW = W + 2;
    for (let y = 0; y < H + 2; y++) {
      for (let x = 0; x < WW; x++) {
        const i = (y * WW + x) * 4;
        if (img.data[i + 3] > 0) continue;
        const near = (x > 0 && img.data[i - 4 + 3] > 0) || (x < WW - 1 && img.data[i + 4 + 3] > 0) || (y > 0 && img.data[i - WW * 4 + 3] > 0) || (y < H + 1 && img.data[i + WW * 4 + 3] > 0);
        if (near) {
          out[i] = 14;
          out[i + 1] = 16;
          out[i + 2] = 22;
          out[i + 3] = 255;
        }
      }
    }
    g.putImageData(new ImageData(out, WW, H + 2), 0, 0);
    this.tankCache.set(kingdom, c);
    return c;
  }

  /** Tanque en el mapa: sombra, polvo si avanza, destello y humo del cañón si dispara. */
  private drawTank(sx: number, sy: number, kingdom: number, f: number, now: number, sc: number, i: number) {
    const { ctx } = this;
    const spr = this.tankSprite(kingdom);
    const ts = Math.max(1, sc * 0.6);
    const w = spr.width * ts;
    const h = spr.height * ts;
    const right = (f & 1) !== 0;
    const dir = right ? 1 : -1;
    const baseY = sy + h * 0.1;
    // Sombra.
    ctx.fillStyle = 'rgba(0,0,0,0.28)';
    ctx.beginPath();
    ctx.ellipse(sx, baseY, w * 0.46, h * 0.16, 0, 0, Math.PI * 2);
    ctx.fill();
    // Polvo de las orugas al avanzar.
    if ((f & 2) !== 0) {
      for (let k = 0; k < 4; k++) {
        const ph = ((now / 600 + k / 4 + i * 0.13) % 1);
        ctx.fillStyle = `rgba(176, 150, 112, ${0.5 * (1 - ph)})`;
        ctx.beginPath();
        ctx.arc(sx - dir * (w * 0.4 + ph * w * 0.5), baseY - ph * h * 0.45, (2 + ph * 5) * ts, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    ctx.save();
    ctx.translate(sx, baseY - h * 0.5);
    ctx.scale(dir, 1);
    // Retroceso del cañón al disparar.
    const firing = (f & 8) !== 0 && ((Math.floor(now / 140) + i) & 1) === 0;
    ctx.drawImage(spr, -w / 2 - (firing ? 2 * ts : 0), -h / 2, w, h);
    if (firing) {
      const mx = w * 0.5 + 1 * ts;
      const my = -h * 0.28;
      const g = ctx.createRadialGradient(mx, my, 0, mx, my, 9 * ts);
      g.addColorStop(0, 'rgba(255, 250, 200, 0.95)');
      g.addColorStop(0.5, 'rgba(255, 170, 60, 0.7)');
      g.addColorStop(1, 'rgba(255, 90, 30, 0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(mx, my, 9 * ts, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  private planeCache = new Map<number, [HTMLCanvasElement, HTMLCanvasElement]>();

  /** Bombardero visto desde arriba, dibujado a mano píxel a píxel: fuselaje, alas en flecha, motores y cola. */
  private planeSprites(kingdom: number): [HTMLCanvasElement, HTMLCanvasElement] {
    let s = this.planeCache.get(kingdom);
    if (s) return s;
    const W = 34;
    const H = 30;
    const c = document.createElement('canvas');
    c.width = W + 2;
    c.height = H + 2;
    const g = c.getContext('2d')!;
    const px = (x: number, y: number, w: number, h: number, col: string) => {
      g.fillStyle = col;
      g.fillRect(x + 1, y + 1, w, h);
    };
    const [r, gg, b] = kingdomRgb(kingdom);
    const kc = `rgb(${r}, ${gg}, ${b})`;
    const cy = 15;
    // Alas en flecha (arriba y abajo): borde de ataque claro, cara superior gris y borde de salida oscuro.
    for (let side = -1; side <= 1; side += 2) {
      for (let i = 0; i < 14; i++) {
        const y = cy + side * (2 + i);
        const x0 = Math.round(15 - i * 0.95 + (i > 11 ? 1 : 0));
        const len = Math.round(11 - i * 0.55);
        if (len < 2) continue;
        px(x0, side < 0 ? y : y, len, 1, '#aeb7c8');
        px(x0 + len - 1, y, 1, 1, '#7e889b');
        px(x0 + Math.round(len * 0.55), y, Math.max(1, Math.round(len * 0.3)), 1, '#c6cedc');
      }
      // Marca del reino en el ala y motores con tobera encendida.
      px(15 - 6, cy + side * 7, 3, 2, kc);
      px(18, cy + side * 5, 4, 2, '#4b5365');
      px(17, cy + side * 5, 1, 2, '#ffb347');
      px(18, cy + side * 9, 3, 2, '#4b5365');
      px(17, cy + side * 9, 1, 2, '#ff8a3c');
      // Estabilizadores de cola.
      for (let i = 0; i < 5; i++) px(3 + i, cy + side * (2 + i), 4, 1, i === 4 ? '#7e889b' : '#aeb7c8');
    }
    // Fuselaje: cuerpo largo, morro afilado, luz superior y sombra inferior.
    px(2, cy - 2, 28, 4, '#d9dfea');
    px(2, cy - 2, 28, 1, '#f4f7fb');
    px(2, cy + 1, 28, 1, '#9aa4b7');
    px(30, cy - 1, 2, 2, '#c3cad8');
    px(32, cy, 1, 1, '#8791a3');
    px(1, cy - 1, 1, 2, '#8791a3');
    // Cabina acristalada y banda del color del reino.
    px(24, cy - 1, 3, 2, '#6fb9ea');
    px(25, cy - 1, 1, 1, '#d6efff');
    px(10, cy - 2, 2, 4, kc);
    // Contorno oscuro de 1 px.
    const img = g.getImageData(0, 0, W + 2, H + 2);
    const out = new Uint8ClampedArray(img.data);
    const WW = W + 2;
    const sil = new Uint8ClampedArray(img.data.length);
    for (let y = 0; y < H + 2; y++) {
      for (let x = 0; x < WW; x++) {
        const i = (y * WW + x) * 4;
        if (img.data[i + 3] > 0) {
          sil[i + 3] = 255;
          continue;
        }
        const near = (x > 0 && img.data[i - 4 + 3] > 0) || (x < WW - 1 && img.data[i + 4 + 3] > 0) || (y > 0 && img.data[i - WW * 4 + 3] > 0) || (y < H + 1 && img.data[i + WW * 4 + 3] > 0);
        if (near) {
          out[i] = 16;
          out[i + 1] = 18;
          out[i + 2] = 26;
          out[i + 3] = 255;
          sil[i + 3] = 255;
        }
      }
    }
    g.putImageData(new ImageData(out, WW, H + 2), 0, 0);
    const shadow = document.createElement('canvas');
    shadow.width = WW;
    shadow.height = H + 2;
    shadow.getContext('2d')!.putImageData(new ImageData(sil, WW, H + 2), 0, 0);
    const sg = shadow.getContext('2d')!;
    sg.globalCompositeOperation = 'source-in';
    sg.fillStyle = '#000';
    sg.fillRect(0, 0, WW, H + 2);
    s = [c, shadow];
    this.planeCache.set(kingdom, s);
    return s;
  }

  private missileSprite: HTMLCanvasElement | null = null;

  /** Misil balístico: cuerpo blanco con bandas, ojiva roja y aletas. Apunta a la derecha. */
  private missileArt(): HTMLCanvasElement {
    if (this.missileSprite) return this.missileSprite;
    const c = document.createElement('canvas');
    c.width = 34;
    c.height = 14;
    const g = c.getContext('2d')!;
    const px = (x: number, y: number, w: number, h: number, col: string) => {
      g.fillStyle = col;
      g.fillRect(x + 1, y + 1, w, h);
    };
    px(6, 4, 18, 4, '#e8ecf3');
    px(6, 4, 18, 1, '#ffffff');
    px(6, 7, 18, 1, '#aab3c4');
    px(11, 4, 2, 4, '#2c3040');
    px(17, 4, 2, 4, '#c9302c');
    px(24, 4, 4, 4, '#d93a32');
    px(24, 4, 4, 1, '#ff7a6b');
    px(28, 5, 2, 2, '#b8261f');
    px(30, 5, 1, 2, '#7d1a15');
    px(3, 4, 3, 4, '#5a6275');
    // Aletas.
    px(4, 1, 5, 3, '#7e889b');
    px(4, 8, 5, 3, '#7e889b');
    px(3, 0, 2, 1, '#566074');
    px(3, 11, 2, 1, '#566074');
    const img = g.getImageData(0, 0, 34, 14);
    const out = new Uint8ClampedArray(img.data);
    for (let y = 0; y < 14; y++) {
      for (let x = 0; x < 34; x++) {
        const i = (y * 34 + x) * 4;
        if (img.data[i + 3] > 0) continue;
        const near = (x > 0 && img.data[i - 4 + 3] > 0) || (x < 33 && img.data[i + 4 + 3] > 0) || (y > 0 && img.data[i - 34 * 4 + 3] > 0) || (y < 13 && img.data[i + 34 * 4 + 3] > 0);
        if (near) {
          out[i] = 16;
          out[i + 1] = 18;
          out[i + 2] = 26;
          out[i + 3] = 255;
        }
      }
    }
    g.putImageData(new ImageData(out, 34, 14), 0, 0);
    this.missileSprite = c;
    return c;
  }

  /** Nube de humo con volumen: círculos superpuestos con sombra abajo y luz arriba. */
  private smokePuff(x: number, y: number, r: number, light: number, alpha: number) {
    const { ctx } = this;
    const g = ctx.createRadialGradient(x - r * 0.3, y - r * 0.35, r * 0.1, x, y, r);
    g.addColorStop(0, `rgba(${Math.round(150 + light * 70)}, ${Math.round(130 + light * 55)}, ${Math.round(118 + light * 40)}, ${alpha})`);
    g.addColorStop(0.7, `rgba(${Math.round(92 + light * 40)}, ${Math.round(80 + light * 34)}, ${Math.round(74 + light * 28)}, ${alpha * 0.9})`);
    g.addColorStop(1, `rgba(52, 46, 44, 0)`);
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  }

  /** Bola de fuego: núcleo blanco, capas amarilla, naranja y roja, bordes humeantes. */
  private fireball(x: number, y: number, r: number, alpha: number, rnd: { a: number; o: number; s: number; k: number }[]) {
    const { ctx } = this;
    for (const p of rnd) {
      const px = x + Math.cos(p.a) * r * 0.45 * p.s;
      const py = y + Math.sin(p.a) * r * 0.32 * p.s;
      const pr = r * (0.55 + p.k * 0.3);
      const g = ctx.createRadialGradient(px, py, 0, px, py, pr);
      g.addColorStop(0, `rgba(255, 246, 205, ${alpha})`);
      g.addColorStop(0.35, `rgba(255, 178, 60, ${alpha * 0.9})`);
      g.addColorStop(0.75, `rgba(214, 70, 22, ${alpha * 0.6})`);
      g.addColorStop(1, 'rgba(90, 20, 8, 0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(px, py, pr, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  private campaigns: { k: number; strat: number; sx: number; sy: number; tx: number; ty: number; morale: number }[] = [];
  private campaignsAt = -9999;

  /** Campañas activas: de dónde parte cada ejército, a qué objetivo marcha y con qué estrategia. */
  private refreshCampaigns(now: number) {
    if (now - this.campaignsAt < 400) return;
    this.campaignsAt = now;
    this.campaigns = [];
    const wars = state.world.wars_info();
    const seen = new Set<number>();
    for (let i = 0; i + 2 < wars.length; i += 3) {
      seen.add(wars[i]);
      seen.add(wars[i + 1]);
    }
    const villages = views.villages();
    for (const k of seen) {
      const w = state.world.kingdom_war(k);
      if (!w.length || w[3] !== 1 || w[1] < 0) continue;
      const t = w[1];
      if (t * VS + 5 >= villages.length || villages[t * VS + 5] !== 1) continue;
      const tx = villages[t * VS];
      const ty = villages[t * VS + 1];
      // Origen: la aldea propia más cercana al objetivo (el frente del que parte el ejército).
      let best = -1;
      let bd = Infinity;
      for (let v = 0; v < villages.length / VS; v++) {
        if (villages[v * VS + 5] !== 1 || villages[v * VS + 2] !== k || v === t) continue;
        const d = (villages[v * VS] - tx) ** 2 + (villages[v * VS + 1] - ty) ** 2;
        if (d < bd) {
          bd = d;
          best = v;
        }
      }
      if (w[0] === 0 || best < 0) this.campaigns.push({ k, strat: 0, sx: tx, sy: ty, tx, ty, morale: w[2] });
      else this.campaigns.push({ k, strat: w[0], sx: villages[best * VS], sy: villages[best * VS + 1], tx, ty, morale: w[2] });
    }
  }

  /** Flechas de campaña sobre el mapa: cada estrategia con su propio trazo y su rótulo. */
  private drawCampaigns(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const dpr = devicePixelRatio;
    const z = cam.zoom;
    const names = ['Defensiva', 'Ofensiva frontal', 'Ofensiva relámpago', 'Golpe a la capital', 'Guerrilla'];
    ctx.save();
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    for (const c of this.campaigns) {
      const x0 = ox + c.sx * z;
      const y0 = oy + c.sy * z;
      const x1 = ox + c.tx * z;
      const y1 = oy + c.ty * z;
      if (Math.max(x0, x1) < -50 || Math.min(x0, x1) > canvas.width + 50 || Math.max(y0, y1) < -50 || Math.min(y0, y1) > canvas.height + 50) continue;
      const col = kingdomCss(c.k, 0.95);
      const label = `${names[c.strat] ?? ''} · moral ${Math.round(c.morale)}%`;
      if (c.strat === 0) {
        // Defensiva: anillo pulsando alrededor del pueblo que se protege.
        const pulse = 1 + Math.sin(now / 260) * 0.12;
        ctx.strokeStyle = 'rgba(0,0,0,0.5)';
        ctx.lineWidth = 6 * dpr;
        ctx.setLineDash([]);
        ctx.beginPath();
        ctx.arc(x1, y1, 22 * dpr * pulse, 0, Math.PI * 2);
        ctx.stroke();
        ctx.strokeStyle = col;
        ctx.lineWidth = 3 * dpr;
        ctx.setLineDash([9 * dpr, 6 * dpr]);
        ctx.lineDashOffset = (now / 60) * dpr;
        ctx.beginPath();
        ctx.arc(x1, y1, 22 * dpr * pulse, 0, Math.PI * 2);
        ctx.stroke();
        this.warLabel(label, x1, y1 - 30 * dpr, col);
        continue;
      }
      const len = Math.hypot(x1 - x0, y1 - y0);
      if (len < 4) continue;
      const nx = -(y1 - y0) / len;
      const ny = (x1 - x0) / len;
      const bend = len * (c.strat === 4 ? 0.28 : 0.14);
      const cx = (x0 + x1) / 2 + nx * bend;
      const cy = (y0 + y1) / 2 + ny * bend;
      const width = (c.strat === 2 ? 6 : c.strat === 3 ? 5 : c.strat === 4 ? 2.5 : 4.5) * dpr;
      const stroke = (w: number, color: string, dashed: boolean, off = 0) => {
        ctx.strokeStyle = color;
        ctx.lineWidth = w;
        ctx.setLineDash(dashed ? [(c.strat === 4 ? 5 : 16) * dpr, (c.strat === 4 ? 8 : 9) * dpr] : []);
        ctx.lineDashOffset = -(now / 38) * dpr;
        ctx.beginPath();
        ctx.moveTo(x0 + nx * off, y0 + ny * off);
        ctx.quadraticCurveTo(cx + nx * off, cy + ny * off, x1 + nx * off, y1 + ny * off);
        ctx.stroke();
      };
      const gold = c.strat === 3 ? '#ffd166' : c.strat === 4 ? '#ffa23d' : col;
      stroke(width + 4 * dpr, 'rgba(0,0,0,0.45)', false);
      if (c.strat === 2) {
        // Relámpago: dos trazos paralelos y veloces.
        stroke(width * 0.55, gold, true, -4 * dpr);
        stroke(width * 0.55, gold, true, 4 * dpr);
      } else stroke(width, gold, true);
      // Punta de flecha al final de la curva.
      const tx = x1 - cx;
      const ty = y1 - cy;
      const tl = Math.hypot(tx, ty) || 1;
      const ux = tx / tl;
      const uy = ty / tl;
      const hs = (c.strat === 2 ? 20 : 15) * dpr;
      ctx.setLineDash([]);
      ctx.fillStyle = 'rgba(0,0,0,0.55)';
      ctx.beginPath();
      ctx.moveTo(x1 + ux * 3 * dpr, y1 + uy * 3 * dpr);
      ctx.lineTo(x1 - ux * hs + -uy * hs * 0.62, y1 - uy * hs + ux * hs * 0.62);
      ctx.lineTo(x1 - ux * hs + uy * hs * 0.62, y1 - uy * hs - ux * hs * 0.62);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = gold;
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x1 - ux * hs * 0.92 + -uy * hs * 0.5, y1 - uy * hs * 0.92 + ux * hs * 0.5);
      ctx.lineTo(x1 - ux * hs * 0.92 + uy * hs * 0.5, y1 - uy * hs * 0.92 - ux * hs * 0.5);
      ctx.closePath();
      ctx.fill();
      // Origen marcado con un punto y objetivo con una mira.
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.arc(x0, y0, 5 * dpr, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = gold;
      ctx.lineWidth = 2 * dpr;
      ctx.beginPath();
      ctx.arc(x1, y1, 13 * dpr + Math.sin(now / 200) * 2 * dpr, 0, Math.PI * 2);
      ctx.stroke();
      this.warLabel(label, cx, cy - 10 * dpr, gold);
    }
    ctx.restore();
  }

  /** Rótulo con fondo oscuro para que se lea sobre cualquier terreno. */
  private warLabel(text: string, x: number, y: number, color: string) {
    const { ctx } = this;
    const dpr = devicePixelRatio;
    ctx.save();
    ctx.setLineDash([]);
    ctx.font = `600 ${Math.round(12 * dpr)}px ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    const w = ctx.measureText(text).width + 14 * dpr;
    const h = 18 * dpr;
    ctx.fillStyle = 'rgba(8, 12, 20, 0.82)';
    ctx.beginPath();
    ctx.roundRect(x - w / 2, y - h / 2, w, h, 6 * dpr);
    ctx.fill();
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.5 * dpr;
    ctx.stroke();
    ctx.fillStyle = '#f5f0e3';
    ctx.fillText(text, x, y + dpr);
    ctx.restore();
  }

  /** Misiles nucleares en vuelo, aviones y explosiones. */
  private frontsCache: Float32Array = new Float32Array(0);
  private frontsAt = -9999;

  /** Líneas del frente: une las aldeas enfrentadas; un círculo de asedio marca las que están cercadas. */
  private drawFronts(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const z = state.cam.zoom;
    const dpr = devicePixelRatio;
    if (now - this.frontsAt > 1000) {
      this.frontsAt = now;
      this.frontsCache = state.world.fronts_info();
    }
    const f = this.frontsCache;
    if (!f.length) return;
    ctx.save();
    ctx.lineCap = 'round';
    for (let i = 0; i + 6 < f.length; i += 7) {
      const x0 = ox + f[i + 2] * z, y0 = oy + f[i + 3] * z, x1 = ox + f[i + 4] * z, y1 = oy + f[i + 5] * z;
      if ((x0 < 0 && x1 < 0) || (y0 < 0 && y1 < 0) || (x0 > canvas.width && x1 > canvas.width) || (y0 > canvas.height && y1 > canvas.height)) continue;
      const g = ctx.createLinearGradient(x0, y0, x1, y1);
      g.addColorStop(0, kingdomCss(f[i], 0.85));
      g.addColorStop(1, kingdomCss(f[i + 1], 0.85));
      ctx.strokeStyle = 'rgba(0,0,0,0.45)';
      ctx.lineWidth = Math.max(4 * dpr, z * 0.5);
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      ctx.stroke();
      ctx.strokeStyle = g;
      ctx.lineWidth = Math.max(2.4 * dpr, z * 0.3);
      ctx.setLineDash([9 * dpr, 6 * dpr]);
      ctx.lineDashOffset = -now / 60;
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      ctx.stroke();
      ctx.setLineDash([]);
      if (f[i + 6]) {
        ctx.strokeStyle = `rgba(255,120,60,${0.6 + 0.3 * Math.sin(now / 200)})`;
        ctx.lineWidth = 2.5 * dpr;
        for (const [sx, sy] of [[x0, y0], [x1, y1]]) {
          ctx.beginPath();
          ctx.arc(sx, sy, Math.max(9 * dpr, z * 2.2), 0, Math.PI * 2);
          ctx.stroke();
        }
      }
    }
    ctx.restore();
  }

  private drawWarEffects(ox: number, oy: number, now: number) {
    if (state.cam.zoom / devicePixelRatio >= 0.6) this.drawFronts(ox, oy, now);
    if (state.showWar) {
      this.refreshCampaigns(now);
      this.drawCampaigns(ox, oy, now);
    }
    const { ctx, canvas } = this;
    const { cam } = state;
    const z = cam.zoom;
    const dpr = devicePixelRatio;
    const cw = canvas.width;
    const ch = canvas.height;
    const sx = (x: number) => ox + x * z;
    const sy = (y: number) => oy + y * z;
    ctx.imageSmoothingEnabled = false;
    // El reloj del simulador avanza a saltos: se suaviza para que misiles y aviones se muevan con fluidez.
    const tk = state.world.tick_count();
    if (this.sTick === 0 || Math.abs(tk - this.sTick) > 40) this.sTick = tk;
    else this.sTick += (tk - this.sTick) * 0.18;
    const lag = tk - this.sTick;
    this.drawSorties(ox, oy, now);

    // Misiles: trayectoria punteada, estela de humo turbulenta, llama y zona de impacto latiendo.
    const m = state.world.missiles_info();
    for (let i = 0; i + 6 < m.length; i += 7) {
      const [fx, fy, tx, ty] = [m[i], m[i + 1], m[i + 2], m[i + 3]];
      const icbm = m[i + 6] === 1;
      const p = Math.max(0, Math.min(1, m[i + 5] - lag / 160));
      const dist = Math.hypot(tx - fx, ty - fy);
      // Los intercontinentales suben mucho más alto: su arco cruza medio mapa.
      const arc = icbm ? Math.min(dist * 0.5, 220) : Math.min(dist * 0.3, 60);
      const at = (u: number): [number, number] => [sx(fx + (tx - fx) * u), sy(fy + (ty - fy) * u) - Math.sin(Math.PI * u) * arc * z];
      ctx.save();
      ctx.lineWidth = Math.max(1, 1.2 * dpr);
      ctx.strokeStyle = 'rgba(255, 90, 70, 0.5)';
      ctx.setLineDash([8 * dpr, 7 * dpr]);
      ctx.beginPath();
      for (let k = 0; k <= 40; k++) {
        const [x, y] = at(k / 40);
        if (k === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      // Estela: bocanadas de humo que se ensanchan y se aclaran con la distancia.
      for (let k = 22; k >= 0; k--) {
        const u = Math.max(0, p - k * 0.0085);
        const [x, y] = at(u);
        const wob = Math.sin(k * 1.7 + now / 140) * (1 + k * 0.28) * dpr;
        const a = 0.6 * (1 - k / 23);
        const rr = (3.2 + k * 0.5) * dpr;
        ctx.fillStyle = k < 4 ? `rgba(255, ${190 - k * 20}, 90, ${a})` : `rgba(${196 - k * 2}, ${196 - k * 2}, ${202 - k * 2}, ${a})`;
        ctx.beginPath();
        ctx.arc(x + wob * 0.4, y + wob, rr, 0, Math.PI * 2);
        ctx.fill();
      }
      const [hx, hy] = at(p);
      const [bx, by] = at(Math.max(0, p - 0.01));
      const ang = Math.atan2(hy - by, hx - bx);
      ctx.translate(hx, hy);
      ctx.rotate(ang);
      // Llama del motor con parpadeo.
      const fl = 1 + Math.sin(now / 45) * 0.18;
      const fg = ctx.createLinearGradient(-8 * dpr, 0, -34 * dpr * fl, 0);
      fg.addColorStop(0, 'rgba(255, 240, 170, 0.95)');
      fg.addColorStop(0.5, 'rgba(255, 140, 40, 0.8)');
      fg.addColorStop(1, 'rgba(255, 60, 20, 0)');
      ctx.fillStyle = fg;
      ctx.beginPath();
      ctx.moveTo(-8 * dpr, -4 * dpr);
      ctx.lineTo(-34 * dpr * fl, 0);
      ctx.lineTo(-8 * dpr, 4 * dpr);
      ctx.closePath();
      ctx.fill();
      const spr = this.missileArt();
      const sc = (icbm ? 1.5 : 1.15) * dpr;
      ctx.drawImage(spr, -spr.width * sc * 0.55, -spr.height * sc * 0.5, spr.width * sc, spr.height * sc);
      ctx.restore();
      // Zona de impacto.
      const pulse = 0.5 + 0.5 * Math.sin(now / 120);
      const cx = sx(tx);
      const cy = sy(ty);
      const mg = 46 * dpr;
      if (cx < mg || cy < mg || cx > cw - mg || cy > ch - mg) {
        const ex = Math.max(mg, Math.min(cw - mg, cx));
        const ey = Math.max(mg, Math.min(ch - mg, cy));
        const a = Math.atan2(cy - ey, cx - ex);
        ctx.save();
        ctx.translate(ex, ey);
        ctx.rotate(a);
        ctx.fillStyle = `rgba(255, 70, 55, ${0.75 + 0.25 * pulse})`;
        ctx.strokeStyle = '#2a0a06';
        ctx.lineWidth = 3 * dpr;
        ctx.beginPath();
        ctx.moveTo(22 * dpr, 0);
        ctx.lineTo(-14 * dpr, -16 * dpr);
        ctx.lineTo(-6 * dpr, 0);
        ctx.lineTo(-14 * dpr, 16 * dpr);
        ctx.closePath();
        ctx.stroke();
        ctx.fill();
        ctx.restore();
        this.warLabel('IMPACTO', ex - Math.cos(a) * 44 * dpr, ey - Math.sin(a) * 44 * dpr, '#ff6b5b');
      }
      ctx.save();
      ctx.strokeStyle = `rgba(255, 60, 50, ${0.45 + 0.4 * pulse})`;
      ctx.lineWidth = Math.max(2, 2.5 * dpr);
      ctx.setLineDash([12 * dpr, 8 * dpr]);
      ctx.beginPath();
      ctx.arc(cx, cy, 9.5 * z, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = `rgba(255, 50, 40, ${0.05 + 0.1 * pulse})`;
      ctx.fill();
      ctx.lineWidth = Math.max(1, 1.5 * dpr);
      ctx.beginPath();
      ctx.moveTo(cx - 14 * dpr, cy);
      ctx.lineTo(cx + 14 * dpr, cy);
      ctx.moveTo(cx, cy - 14 * dpr);
      ctx.lineTo(cx, cy + 14 * dpr);
      ctx.stroke();
      ctx.restore();
    }

    for (let i = this.fx.length - 1; i >= 0; i--) {
      const f = this.fx[i];
      const t = (now - f.t0) / f.dur;
      if (t > 1) {
        this.fx.splice(i, 1);
        continue;
      }
      if (t < 0) continue;
      if (f.kind === 'plane') {
        // Escuadrilla de tres bombarderos en formación en V, con estelas, sombra en el suelo y bombas.
        const dx = f.x1 - f.x0;
        const dy = f.y1 - f.y0;
        const ang = Math.atan2(dy, dx);
        const [spr, shadow] = this.planeSprites(f.kingdom ?? 0);
        const sc = Math.min(1.5, Math.max(0.9, 0.8 + (z / dpr) * 0.05)) * dpr;
        const nx = Math.cos(ang + Math.PI / 2);
        const ny = Math.sin(ang + Math.PI / 2);
        for (let k = 0; k < 3; k++) {
          const u = Math.min(1, Math.max(0, t * 1.12 - (k === 0 ? 0 : 0.035)));
          if (u >= 1) continue;
          const wing = k === 0 ? 0 : k === 1 ? -1 : 1;
          const px = sx(f.x0 + dx * u) + nx * wing * 22 * dpr;
          const py = sy(f.y0 + dy * u) + ny * wing * 22 * dpr;
          const tailX = sx(f.x0 + dx * Math.max(0, u - 0.1)) + nx * wing * 22 * dpr;
          const tailY = sy(f.y0 + dy * Math.max(0, u - 0.1)) + ny * wing * 22 * dpr;
          // Dos estelas finas de vapor, una por cada banda de motores.
          for (const e of [-5, 5]) {
            const ex = nx * e * dpr;
            const ey = ny * e * dpr;
            const tg = ctx.createLinearGradient(px, py, tailX, tailY);
            tg.addColorStop(0, 'rgba(255,255,255,0.7)');
            tg.addColorStop(1, 'rgba(255,255,255,0)');
            ctx.strokeStyle = tg;
            ctx.lineWidth = 1.5 * dpr;
            ctx.beginPath();
            ctx.moveTo(px + ex, py + ey);
            ctx.lineTo(tailX + ex, tailY + ey);
            ctx.stroke();
          }
          // Sombra desplazada en el suelo y avión encima.
          ctx.save();
          ctx.translate(px + 9 * dpr, py + 12 * dpr);
          ctx.rotate(ang);
          ctx.globalAlpha = 0.28;
          ctx.drawImage(shadow, (-shadow.width * sc) / 2, (-shadow.height * sc) / 2, shadow.width * sc, shadow.height * sc);
          ctx.restore();
          ctx.save();
          ctx.translate(px, py);
          ctx.rotate(ang);
          ctx.drawImage(spr, (-spr.width * sc) / 2, (-spr.height * sc) / 2, spr.width * sc, spr.height * sc);
          ctx.restore();
          // Bombas pequeñas al acercarse al objetivo.
          if (u > 0.84) {
            const fall = (u - 0.84) / 0.16;
            ctx.fillStyle = '#20232d';
            for (let b = 0; b < 3; b++) {
              ctx.fillRect(px + (b - 1) * 5 * dpr, py + (fall * 20 + b * 6) * dpr, 2 * dpr, 4 * dpr);
            }
          }
        }
        // Al llegar sueltan la carga: una ristra de explosiones de verdad (bola de fuego, humo y chispas)
        // repartidas por el objetivo, que siguen ardiendo después de que se vayan los aviones.
        if (t > 0.74 && !f.bombed) {
          f.bombed = true;
          for (let b = 0; b < 6; b++) {
            const bx = f.x1 + Math.sin(b * 2.3 + f.t0) * 3.2;
            const by = f.y1 + Math.cos(b * 1.7 + f.t0) * 2.4;
            setTimeout(() => this.addBlast(bx, by, false), b * 170);
          }
        }
        continue;
      }
      // ---- Explosión ----
      const cx = sx(f.x0);
      const cy = sy(f.y0);
      const u = Math.max(cam.zoom, (f.big ? 10 : 11) * dpr);
      const ease = (k: number) => 1 - Math.pow(1 - Math.min(1, Math.max(0, k)), 3);
      const fade = t < 0.62 ? 1 : 1 - (t - 0.62) / 0.38;
      ctx.save();
      if (f.big) {
        // Quemadura en el suelo y aura radiactiva.
        const scorch = Math.min(1, t * 5);
        const gz = ctx.createRadialGradient(cx, cy, 0, cx, cy, 9.5 * z);
        gz.addColorStop(0, `rgba(20, 14, 10, ${0.55 * scorch * fade})`);
        gz.addColorStop(0.7, `rgba(40, 34, 20, ${0.35 * scorch * fade})`);
        gz.addColorStop(1, `rgba(182, 242, 107, ${0.12 * scorch * fade})`);
        ctx.fillStyle = gz;
        ctx.beginPath();
        ctx.arc(cx, cy, 9.5 * z, 0, Math.PI * 2);
        ctx.fill();
        // Onda de choque: anillo luminoso y falda de polvo.
        const sw = ease(t / 0.5);
        const Rs = 17 * u * sw;
        if (t < 0.5) {
          const dust = ctx.createRadialGradient(cx, cy, Rs * 0.7, cx, cy, Rs);
          dust.addColorStop(0, 'rgba(210, 180, 140, 0)');
          dust.addColorStop(0.8, `rgba(210, 180, 140, ${0.32 * (1 - t / 0.5)})`);
          dust.addColorStop(1, 'rgba(210, 180, 140, 0)');
          ctx.fillStyle = dust;
          ctx.beginPath();
          ctx.arc(cx, cy, Rs, 0, Math.PI * 2);
          ctx.fill();
          ctx.strokeStyle = `rgba(255, 244, 214, ${0.9 * (1 - t / 0.5)})`;
          ctx.lineWidth = Math.max(2, 6 * dpr * (1 - t / 0.5));
          ctx.beginPath();
          ctx.arc(cx, cy, Rs, 0, Math.PI * 2);
          ctx.stroke();
          ctx.strokeStyle = `rgba(255, 170, 90, ${0.5 * (1 - t / 0.5)})`;
          ctx.lineWidth = Math.max(1, 3 * dpr * (1 - t / 0.5));
          ctx.beginPath();
          ctx.arc(cx, cy, Rs * 0.82, 0, Math.PI * 2);
          ctx.stroke();
        }
        // Rayos de luz que salen del epicentro.
        if (t < 0.22) {
          const k = 1 - t / 0.22;
          ctx.strokeStyle = `rgba(255, 238, 190, ${0.7 * k})`;
          ctx.lineWidth = 2.5 * dpr;
          ctx.beginPath();
          for (const r of f.rays ?? []) {
            ctx.moveTo(cx + Math.cos(r.a) * 2 * u, cy + Math.sin(r.a) * 1.4 * u);
            ctx.lineTo(cx + Math.cos(r.a) * (6 + 12 * r.l * ease(t / 0.22)) * u, cy + Math.sin(r.a) * (4.2 + 8.4 * r.l * ease(t / 0.22)) * u);
          }
          ctx.stroke();
        }
      }
      // Bola de fuego.
      const fb = ease(t / (f.big ? 0.34 : 0.4));
      const fireA = t < 0.3 ? 1 : Math.max(0, 1 - (t - 0.3) / (f.big ? 0.3 : 0.35));
      if (fireA > 0) this.fireball(cx, cy, (f.big ? 6.5 : 3.2) * u * (0.3 + 0.7 * fb), fireA, f.puffs ?? []);
      if (f.big) {
        // Tallo: columna de humo con fuego en la base, más ancha abajo.
        const rise = ease(t / 0.6);
        const H = 13 * u * rise;
        const puffs = f.puffs ?? [];
        for (let i = 0; i < puffs.length; i++) {
          const p = puffs[i];
          const frac = (i + 1) / puffs.length;
          const yy = cy - H * frac * 0.98;
          const w = (1.5 - frac * 0.55) * u * p.s;
          const xx = cx + Math.sin(frac * 7 + p.a + now / 900) * u * 0.5 * (0.4 + frac) + p.o * u * 0.25;
          const hot = Math.max(0, 1 - frac * 2.2) * Math.max(0, 1 - t * 1.4);
          this.smokePuff(xx, yy, w, 0.2 + frac * 0.6, 0.85 * fade);
          if (hot > 0) {
            const g = ctx.createRadialGradient(xx, yy, 0, xx, yy, w * 0.9);
            g.addColorStop(0, `rgba(255, 190, 80, ${0.8 * hot})`);
            g.addColorStop(1, 'rgba(255, 90, 20, 0)');
            ctx.fillStyle = g;
            ctx.beginPath();
            ctx.arc(xx, yy, w * 0.9, 0, Math.PI * 2);
            ctx.fill();
          }
        }
        // Copa: rodillo de lóbulos oscuros arriba, vientre incandescente abajo y anillo de vórtice.
        const capR = 6.4 * u * ease(t / 0.62);
        const capY = cy - H;
        if (capR > 4) {
          const glow = ctx.createRadialGradient(cx, capY + capR * 0.35, 0, cx, capY + capR * 0.35, capR * 1.2);
          glow.addColorStop(0, `rgba(255, 150, 60, ${0.7 * fade})`);
          glow.addColorStop(1, 'rgba(255, 80, 20, 0)');
          ctx.fillStyle = glow;
          ctx.beginPath();
          ctx.ellipse(cx, capY + capR * 0.35, capR * 1.2, capR * 0.6, 0, 0, Math.PI * 2);
          ctx.fill();
          for (const l of f.lobes ?? []) {
            const lx = cx + Math.cos(l.a) * capR * l.r * 0.85;
            const ly = capY + Math.sin(l.a) * capR * 0.34 * l.r - Math.max(0, -Math.sin(l.a)) * capR * 0.12;
            this.smokePuff(lx, ly, capR * 0.34 * l.s, 0.35 + (1 - (Math.sin(l.a) + 1) / 2) * 0.55, 0.9 * fade);
          }
          this.smokePuff(cx, capY - capR * 0.12, capR * 0.62, 0.8, 0.9 * fade);
          ctx.strokeStyle = `rgba(222, 196, 170, ${0.5 * fade})`;
          ctx.lineWidth = Math.max(1.5, 2.5 * dpr);
          ctx.beginPath();
          ctx.ellipse(cx, capY + capR * 0.05, capR * 1.0, capR * 0.36, 0, 0, Math.PI * 2);
          ctx.stroke();
        }
      } else {
        // Bombardeo: columna de humo corta.
        const rise = ease(t / 0.7);
        for (let i = 0; i < (f.puffs?.length ?? 0); i++) {
          const p = f.puffs![i];
          const frac = (i + 1) / f.puffs!.length;
          this.smokePuff(cx + p.o * u * 0.6, cy - frac * 5 * u * rise, (1.1 - frac * 0.4) * u * p.s, 0.3 + frac * 0.4, 0.8 * fade);
        }
      }
      // Chispas y escombros lanzados con gravedad.
      const sparkT = f.big ? t / 0.7 : t / 0.8;
      for (const s of f.sparks ?? []) {
        const tt = sparkT / s.l;
        if (tt > 1 || tt < 0) continue;
        const dist = s.v * u * (f.big ? 7 : 3) * ease(tt);
        const px = cx + Math.cos(s.a) * dist;
        const py = cy + Math.sin(s.a) * dist * 0.5 + tt * tt * u * (f.big ? 5 : 2) - Math.sin(s.a + 1.57) * dist * 0.15 - (f.big ? 3 : 1) * u * Math.sin(tt * 3.1);
        ctx.fillStyle = s.k > 0.5 ? `rgba(255, ${170 + s.k * 70}, 60, ${1 - tt})` : `rgba(70, 58, 50, ${1 - tt})`;
        const sz = (s.k > 0.5 ? 2.5 : 3.5) * dpr;
        ctx.fillRect(px, py, sz, sz);
      }
      ctx.restore();
      // Fogonazo inicial: viñeta blanca que se apaga enseguida (sin tapar todo el mapa más de un instante).
      if (f.big && t < 0.14) {
        const k = 1 - t / 0.14;
        const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, Math.max(cw, ch) * 0.9);
        g.addColorStop(0, `rgba(255, 253, 240, ${k})`);
        g.addColorStop(0.5, `rgba(255, 240, 200, ${k * 0.55})`);
        g.addColorStop(1, 'rgba(255, 220, 160, 0)');
        ctx.fillStyle = g;
        ctx.fillRect(0, 0, cw, ch);
      }
    }
  }

  private drawShips(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    if (now - this.seaAt > 800) {
      this.seaInfo = new Float32Array(state.world.sea_links_info());
      this.seaAt = now;
    }
    const info = this.seaInfo;
    const villages = views.villages();
    const z = cam.zoom;
    for (let li = 0; li < info.length / 4; li++) {
      const traffic = info[li * 4 + 3];
      const len = info[li * 4 + 2];
      if (traffic < 0.4 || len < 2) continue;
      let path = this.seaPaths.get(li);
      if (!path) {
        path = state.world.sea_path(li);
        this.seaPaths.set(li, path);
      }
      if (path.length < 2) continue;
      const kingdom = villages[info[li * 4] * VS + 2];
      const n = Math.min(3, Math.ceil(traffic / 10));
      const spr = shipDetail(kingdom);
      const w = Math.max(z * 2.2, 14);
      const h = (spr.height / spr.width) * w;
      for (let k = 0; k < n; k++) {
        const phase = ((now / (len * 330) + (k + li * 0.41) / n) % 1) * 2;
        const t = phase > 1 ? 2 - phase : phase;
        const idx = path[Math.min(path.length - 1, Math.floor(t * (path.length - 1)))];
        const bob = Math.sin(now / 420 + li + k) * z * 0.08;
        const sx = ox + ((idx % MAP) + 0.5) * z;
        const sy = oy + (Math.floor(idx / MAP) + 0.8) * z + bob;
        if (sx < -w || sy < -h || sx > canvas.width + w || sy > canvas.height + h) continue;
        ctx.drawImage(spr, Math.round(sx - w / 2), Math.round(sy - h), w, h);
        ctx.fillStyle = this.goodsColor(kingdom, now);
        ctx.fillRect(Math.round(sx - w * 0.12), Math.round(sy - h * 0.55), Math.round(w * 0.24), Math.round(w * 0.16));
      }
    }
  }

  /** Carros de mercaderes yendo y viniendo por las rutas con tráfico. */
  private drawCarts(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    if (now - this.linkAt > 600) {
      this.linkInfo = new Float32Array(state.world.links_info());
      this.linkAt = now;
    }
    const info = this.linkInfo;
    const villages = views.villages();
    const z = cam.zoom;
    for (let li = 0; li < info.length / 5; li++) {
      const traffic = info[li * 5 + 4];
      const len = info[li * 5 + 3];
      if (traffic < 0.6 || info[li * 5 + 2] < len) continue;
      let path = this.linkPaths.get(li);
      if (!path) {
        path = state.world.link_path(li);
        this.linkPaths.set(li, path);
      }
      if (path.length < 2) continue;
      const a = info[li * 5];
      const kingdom = villages[a * VS + 2];
      const n = Math.min(3, Math.ceil(traffic / 8));
      const spr = cartDetail(kingdom);
      const w = Math.max(z * 1.5, 12);
      const h = (spr.height / spr.width) * w;
      const goods = this.goodsColor(kingdom, now);
      for (let k = 0; k < n; k++) {
        const phase = ((now / (len * 260) + (k + li * 0.37) / n) % 1) * 2;
        const t = phase > 1 ? 2 - phase : phase;
        const idx = path[Math.min(path.length - 1, Math.floor(t * (path.length - 1)))];
        const sx = ox + ((idx % MAP) + 0.5) * z;
        const sy = oy + (Math.floor(idx / MAP) + 0.8) * z;
        if (sx < -w || sy < -h || sx > canvas.width + w || sy > canvas.height + h) continue;
        ctx.drawImage(spr, Math.round(sx - w / 2), Math.round(sy - h), w, h);
        // La carga: un fardo del color de la mercancía principal del reino.
        ctx.fillStyle = goods;
        ctx.fillRect(Math.round(sx - w * 0.22), Math.round(sy - h - w * 0.2), Math.round(w * 0.44), Math.round(w * 0.26));
      }
    }
  }

  /** Mercancía principal que exporta un reino: sal, vino, seda, especias o grano. */
  private goodsColor(kingdom: number, now: number): string {
    if (now - this.goodsAt > 4000) {
      this.goodsOf.clear();
      this.goodsAt = now;
    }
    let c = this.goodsOf.get(kingdom);
    if (c === undefined) {
      const l = state.world.kingdom_luxury(kingdom);
      let best = -1;
      let bv = 4;
      for (let g = 0; g < 4; g++) if (l[4 + g] > bv) { bv = l[4 + g]; best = g; }
      c = ['#f1f5f9', '#9d2467', '#14b8a6', '#f97316'][best] ?? '#d9b45a';
      this.goodsOf.set(kingdom, c);
    }
    return c;
  }

  /** Menas: el color se apaga según se agota la veta y vuelve al regenerarse. */
  private refreshOres(now: number) {
    if (this.oreRow < 0) {
      if (now - this.oreAt < 500) return;
      this.oreAt = now;
      this.oreRow = 0;
    }
    const kind = views.resKind();
    const amt = views.resAmt();
    const tiles = views.tiles();
    const d = this.oreImg.data;
    const y0 = this.oreRow;
    const y1 = Math.min(MAP, y0 + this.bandRows);
    for (let i = y0 * MAP; i < y1 * MAP; i++) {
      const k = kind[i];
      const o = i * 4;
      const ore = ORE_RGB[k];
      if (!ore || tiles[i] !== Tile.Mountain) {
        d[o + 3] = 0;
        continue;
      }
      const f = Math.min(1, amt[i] / ORE_MAX[k]);
      d[o] = ore[0];
      d[o + 1] = ore[1];
      d[o + 2] = ore[2];
      d[o + 3] = 70 + 185 * f;
    }
    this.oreCtx.putImageData(this.oreImg, 0, 0, 0, y0, MAP, y1 - y0);
    this.oreRow = y1 >= MAP ? -1 : y1;
  }

  /** Capa de territorio: relleno suave por reino y línea marcada en la frontera. */
  private terrRow = -1;
  private oreRow = -1;
  private roadRow = -1;
  /** Filas que se repintan por fotograma: el mapa entero se refresca en unos 16 fotogramas, sin tirones. */
  private get bandRows() {
    return Math.max(32, Math.ceil(MAP / 16));
  }

  private refreshTerritory(now: number) {
    if (this.terrRow < 0) {
      const version = state.world.territory_version();
      if (version === this.terrVersion || now - this.terrAt < 150) return;
      this.terrVersion = version;
      this.terrAt = now;
      this.terrRow = 0;
    }
    const t = views.territory();
    const d = this.terrImg.data;
    const y0 = this.terrRow;
    const y1 = Math.min(MAP, y0 + this.bandRows);
    for (let y = y0; y < y1; y++) {
      for (let x = 0; x < MAP; x++) {
        const idx = y * MAP + x;
        const k = t[idx];
        const o = idx * 4;
        if (k === 0) {
          d[o + 3] = 0;
          continue;
        }
        const [r, g, b] = kingdomRgb(k - 1);
        const border = (x > 0 && t[idx - 1] !== k) || (x < MAP - 1 && t[idx + 1] !== k) || (y > 0 && t[idx - MAP] !== k) || (y < MAP - 1 && t[idx + MAP] !== k);
        d[o] = r;
        d[o + 1] = g;
        d[o + 2] = b;
        d[o + 3] = border ? 215 : 58;
      }
    }
    this.terrCtx.putImageData(this.terrImg, 0, 0, 0, y0, MAP, y1 - y0);
    this.terrRow = y1 >= MAP ? -1 : y1;
  }

  /** Barcos de expedición: siguen su ruta por agua hasta tierras nuevas. */
  private drawCosmos(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const z = cam.zoom;
    const dpr = devicePixelRatio;
    if (now - this.cosmosAt > 500) {
      this.cosmosAt = now;
      this.expeds = new Float32Array(state.world.expeditions_info());
    }
    // Expediciones marítimas: ruta por agua en puntos y un barco que la sigue.
    for (let i = 0, n = 0; i < this.expeds.length; i += 9, n++) {
      const e = this.expeds;
      const kingdom = e[i + 5];
      let path = this.expPaths.get(n);
      if (!path || now - path.at > 4000) {
        path = { at: now, pts: state.world.expedition_path(n) };
        this.expPaths.set(n, path);
      }
      ctx.save();
      ctx.setLineDash([6 * dpr, 8 * dpr]);
      ctx.strokeStyle = e[i + 6] === 1 ? 'rgba(255,209,102,0.55)' : 'rgba(180,220,255,0.5)';
      ctx.lineWidth = 1.5 * dpr;
      ctx.beginPath();
      for (let p = 0; p < path.pts.length; p += 2) {
        const px = ox + path.pts[p] * z, py = oy + path.pts[p + 1] * z;
        if (p === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.stroke();
      ctx.restore();
      const spr = shipDetail(kingdom);
      const w = Math.max(z * 3, 22 * dpr);
      const h = (spr.height / spr.width) * w;
      const sx = ox + e[i + 7] * z;
      const sy = oy + e[i + 8] * z + Math.sin(now / 400 + i) * dpr * 2;
      if (sx > -w && sy > -h && sx < canvas.width + w && sy < canvas.height + h) ctx.drawImage(spr, Math.round(sx - w / 2), Math.round(sy - h), w, h);
    }
  }

  /** Pasos estratégicos: torre con la bandera de quien los controla; con muralla si están fortificados. */
  private drawPasses(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const z = state.cam.zoom;
    const dpr = devicePixelRatio;
    if (now - this.passesAt > 1500) {
      this.passesAt = now;
      this.passes = new Float32Array(state.world.passes_info());
    }
    const p = this.passes;
    for (let i = 0; i < p.length; i += 5) {
      const sx = ox + p[i] * z, sy = oy + p[i + 1] * z;
      if (sx < -40 || sy < -40 || sx > canvas.width + 40 || sy > canvas.height + 40) continue;
      const s = Math.max(6 * dpr, z * 1.6);
      const own = p[i + 3] >= 0 ? kingdomCss(p[i + 3], 1) : '#9aa3b5';
      ctx.fillStyle = 'rgba(0,0,0,0.4)';
      ctx.fillRect(sx - s * 0.6, sy + s * 0.1, s * 1.2, s * 0.25);
      ctx.fillStyle = p[i + 4] ? '#b9b2a2' : '#8d8778';
      ctx.fillRect(sx - s * 0.45, sy - s * 0.7, s * 0.9, s * 0.9);
      if (p[i + 4]) {
        for (let m = 0; m < 3; m++) ctx.fillRect(sx - s * 0.45 + m * s * 0.36, sy - s * 0.9, s * 0.18, s * 0.2);
      }
      ctx.fillStyle = '#2a2a30';
      ctx.fillRect(sx - s * 0.12, sy - s * 0.25, s * 0.24, s * 0.45);
      ctx.fillStyle = own;
      ctx.fillRect(sx + s * 0.45, sy - s * 1.1, s * 0.5, s * 0.3);
      ctx.fillStyle = '#ddd';
      ctx.fillRect(sx + s * 0.42, sy - s * 1.1, Math.max(1, dpr), s * 0.9);
      if (z / dpr >= 3) {
        ctx.fillStyle = '#fff';
        ctx.font = `600 ${11 * dpr}px system-ui, sans-serif`;
        ctx.textAlign = 'center';
        ctx.fillText(p[i + 2] ? 'Puerto de montaña' : 'Istmo', sx, sy + s * 0.9 + 10 * dpr);
        ctx.textAlign = 'start';
      }
    }
  }

  toWorld(sx: number, sy: number) {
    const { cam } = state;
    return {
      x: (sx - this.canvas.width / 2) / cam.zoom + cam.x,
      y: (sy - this.canvas.height / 2) / cam.zoom + cam.y,
    };
  }

  draw(now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const dpr = devicePixelRatio;
    const cw = canvas.width;
    const ch = canvas.height;
    this.refreshTerritory(now);
    this.refreshRoads(now);
    const tv = state.world.tiles_version();
    if (tv !== this.tilesVersion && now - this.tilesAt > 1000) {
      this.tilesVersion = tv;
      this.tilesAt = now;
      this.recolorAll();
    }
    if (state.showResources) this.refreshOres(now);

    ctx.fillStyle = '#0a101d';
    ctx.fillRect(0, 0, cw, ch);
    ctx.imageSmoothingEnabled = false;

    // Temblor de pantalla durante las explosiones.
    let shx = 0;
    let shy = 0;
    for (const f of this.fx) {
      if (f.kind === 'blast' && f.big) {
        const t = (now - f.t0) / 1000;
        if (t >= 0 && t < 1.1) {
          const a = (1 - t / 1.1) * 10 * dpr;
          shx += (Math.random() - 0.5) * a;
          shy += (Math.random() - 0.5) * a;
        }
      }
    }
    const ox = cw / 2 - cam.x * cam.zoom + shx;
    const oy = ch / 2 - cam.y * cam.zoom + shy;
    const mapPx = MAP * cam.zoom;
    ctx.drawImage(this.tileCanvas, ox, oy, mapPx, mapPx);
    this.drawCosmos(ox, oy, now);
    if (cam.zoom / dpr >= 1.4) this.drawPasses(ox, oy, now);
    const detailed = cam.zoom / dpr >= 7;
    if (detailed) this.drawRoads(ox, oy);
    if (cam.zoom / dpr >= 9) this.drawCarts(ox, oy, now);
    if (cam.zoom / dpr >= 4) this.drawShips(ox, oy, now);
    else ctx.drawImage(this.roadCanvas, ox, oy, mapPx, mapPx);
    if (state.showResources && !detailed) ctx.drawImage(this.oreCanvas, ox, oy, mapPx, mapPx);
    if (state.showResources && detailed) this.drawResources(ox, oy, now);
    if (state.showTerritory) ctx.drawImage(this.terrCanvas, ox, oy, mapPx, mapPx);

    const villages = views.villages();
    const kingdoms = views.kingdoms();
    const pxPerTile = cam.zoom / dpr;
    const sprites = pxPerTile >= SPRITE_MIN_PX;
    const detail = pxPerTile >= DETAIL_MIN_PX;

    // Edificios con huella real en el mapa: casa de 2×2 tiles, ayuntamiento de 3×3.
    const houses = views.houses();
    let lastKingdom = -2;
    for (let i = 0; i < houses.length; i += 4) {
      const v = houses[i + 2];
      if (v * VS + VS > villages.length) continue;
      const bk = houses[i + 3];
      const hall = bk === 1;
      const port = bk === 2;
      const foot = FOOT[bk] ?? 2;
      const kingdom = villages[v * VS + 2];
      if (state.fogAs !== null && kingdom !== state.fogAs && !this.fogVisible(houses[i], houses[i + 1])) continue;
      if (sprites) {
        const hAge = villages[v * VS + 6];
        const spr = bk >= 3
          ? landmarkDetail(bk, kingdom, hAge, kingdomStyle(kingdom))
          : detail
          ? hall
            ? hallDetail(kingdom, hAge, kingdomStyle(kingdom))
            : port
              ? portDetail(kingdom)
              : houseDetail(kingdom, hAge, kingdomStyle(kingdom))
          : hall
            ? hallSprite(kingdom, hAge)
            : houseSprite(kingdom, hAge, kingdomStyle(kingdom));
        const w = foot * cam.zoom * (detail ? 1.2 : 1.12);
        const h = (spr.height / spr.width) * w;
        const sx = ox + (houses[i] + foot / 2) * cam.zoom - w / 2;
        const sy = oy + (houses[i + 1] + foot) * cam.zoom - h + cam.zoom * 0.12;
        if (sx < -w || sy < -h || sx > cw || sy > ch) continue;
        ctx.drawImage(spr, sx, sy, w, h);
      } else {
        const size = Math.max(foot * cam.zoom, 2 * dpr);
        const sx = ox + houses[i] * cam.zoom;
        const sy = oy + houses[i + 1] * cam.zoom;
        if (sx < -size || sy < -size || sx > cw || sy > ch) continue;
        if (kingdom !== lastKingdom) {
          ctx.fillStyle = kingdomCss(kingdom, 1);
          lastKingdom = kingdom;
        }
        ctx.fillRect(sx, sy, size, size);
        if (hall) {
          ctx.strokeStyle = '#fbbf24';
          ctx.lineWidth = Math.max(1, dpr);
          ctx.strokeRect(sx, sy, size, size);
        }
      }
    }

    // Murallas, ruinas, cementerios y humo de chimenea: solo de cerca.
    if (detail) this.drawWorldLife(ox, oy, now, villages, houses);
    else if (pxPerTile >= 0.9) this.drawDamageOverview(ox, oy, now);

    // Personas: pixel art con túnica del reino, o puntos desde lejos. Se leen directo de WASM.
    // Límite de visibles: una ciudad de 10.000 habitantes no dibuja 10.000 figuras, sino una muestra
    // estable (la misma gente cada fotograma) que crece despacio con la población.
    const pos = views.pos();
    const homeAll = views.home();
    const vcount = villages.length / VS;
    if (visFrac.length < vcount) visFrac = new Float32Array(vcount + 64);
    for (let v = 0; v < vcount; v++) {
      const pop = villages[v * VS + 3];
      const cap = VISIBLE_BASE + VISIBLE_SQRT * Math.sqrt(pop);
      visFrac[v] = pop <= cap ? 1 : cap / pop;
    }
    const shown = (i: number) => {
      const v = homeAll[i];
      if (v === 0xffff) return true;
      return ((Math.imul(i, 2654435761) >>> 0) / 4294967296) < visFrac[v];
    };
    if (sprites) {
      const home = views.home();
      const flags = views.flags();
      const job = views.job();
      const sc = detail ? Math.max(1, Math.round((cam.zoom * 0.95) / 16)) : Math.max(1, Math.round((cam.zoom * 1.0) / 11));
      const t = Math.floor(now / 170);
      for (let i = 0; i < flags.length; i++) {
        const sx = ox + pos[2 * i] * cam.zoom;
        const sy = oy + pos[2 * i + 1] * cam.zoom;
        if (sx < -40 || sy < -40 || sx > cw + 40 || sy > ch + 40) continue;
        if (!shown(i)) continue;
        const f = flags[i];
        const v = home[i];
        const kingdom = v === 0xffff ? -1 : villages[v * VS + 2];
        if (state.fogAs !== null && kingdom !== state.fogAs && !this.fogVisible(pos[2 * i], pos[2 * i + 1])) continue;
        const moving = (f & 2) !== 0;
        const frame = moving ? (t + i) & 1 : 0;
        const jb = job[i];
        // Los blindados se dibujan como tanques, no como soldados a pie.
        if (jb === 4 && state.world.unit_of_human(i) === 4) {
          this.drawTank(sx, sy, kingdom, f, now, sc, i);
          continue;
        }
        const vAge = v === 0xffff ? 0 : villages[v * VS + 6];
        const spr = detail
          ? humanDetail(kingdom, jb, vAge, (f >> 4) & 15, frame, f & 1)
          : jb === 4
            ? soldierSprite(kingdom, frame, f & 1, vAge)
            : humanSprite(kingdom, frame, f & 1);
        const w = spr.width * sc;
        const h = spr.height * sc;
        const top = Math.round(sy - h + sc * 2 - (frame && moving ? sc : 0));
        ctx.drawImage(spr, Math.round(sx - w / 2), top, w, h);
        if (jb === 4) {
          // Armas: caballo bajo el jinete, arco en la mano o cañón con ruedas; y un estandarte cada pocos soldados.
          const u = detail ? state.world.unit_of_human(i) : 255;
          const q = Math.max(1, sc);
          const dir = f & 1 ? 1 : -1;
          if (u === 2) {
            ctx.fillStyle = '#6b4a2a';
            ctx.fillRect(Math.round(sx - 6 * q), top + h - 4 * q, 12 * q, 4 * q);
            ctx.fillRect(Math.round(sx + dir * 6 * q - q), top + h - 7 * q, 2 * q, 4 * q);
            ctx.fillStyle = '#3b2a18';
            ctx.fillRect(Math.round(sx - 5 * q), top + h, q, 3 * q);
            ctx.fillRect(Math.round(sx + 4 * q), top + h, q, 3 * q);
          } else if (u === 1) {
            ctx.strokeStyle = '#7a5530';
            ctx.lineWidth = Math.max(1, q * 0.8);
            ctx.beginPath();
            ctx.arc(Math.round(sx + dir * 5 * q), top + h * 0.55, 4 * q, -Math.PI / 2, Math.PI / 2, dir < 0);
            ctx.stroke();
          } else if (u === 3) {
            ctx.fillStyle = '#4a4f58';
            ctx.fillRect(Math.round(sx + dir * 3 * q - q), top + h - 4 * q, 8 * q * dir > 0 ? 8 * q : -8 * q, 2 * q);
            ctx.fillStyle = '#7a5530';
            ctx.fillRect(Math.round(sx + dir * 5 * q), top + h - 3 * q, 3 * q, 3 * q);
          }
          if (i % 6 === 0) {
            ctx.fillStyle = '#2a2a33';
            ctx.fillRect(Math.round(sx + 3 * q), top - 7 * q, q, 8 * q);
            ctx.fillStyle = kingdomCss(kingdom, 1);
            ctx.fillRect(Math.round(sx + 4 * q), top - 7 * q, 4 * q, 3 * q);
          }
        }
        if ((f & 8) !== 0 && ((Math.floor(now / 110) + i) & 1) === 0) {
          ctx.fillStyle = '#ff4d4d';
          ctx.fillRect(Math.round(sx - sc), top - sc * 2, sc * 2, sc * 2);
        }
        const j = job[i];
        if (j !== 0) {
          // Herramienta en la mano; si trabaja, golpea y salen virutas.
          const working = (f & 12) !== 0;
          const swing = working ? (Math.floor(now / 190) + i) & 1 : 0;
          const age = v === 0xffff ? 0 : villages[v * VS + 6];
          const tool = detail ? toolDetail(j, swing, age, f & 1) : toolSprite(j, swing, age, f & 1);
          const dir = f & 1 ? 1 : -1;
          const tw = tool.width * sc;
          const th = tool.height * sc;
          ctx.drawImage(tool, Math.round(sx + dir * (detail ? 6.2 : 4.5) * sc - tw / 2), Math.round(top + h * (detail ? 0.5 : 0.38) - (swing ? 0 : th * 0.25)), tw, th);
          if (working && swing) {
            ctx.fillStyle = j === 1 ? '#c79862' : j === 2 ? '#d9dce3' : j === 4 ? '#ffe27a' : '#7a5230';
            const px = sx + dir * (cam.zoom * 0.55 + sc * 3);
            const py = sy - cam.zoom * 0.1;
            const q = Math.max(1, sc);
            ctx.fillRect(px + dir * q * ((i * 3) % 4), py - q * ((i * 5) % 5), q, q);
            ctx.fillRect(px + dir * q * ((i * 7) % 5), py + q * ((i * 2) % 3), q, q);
          }
        }
      }
    } else {
      const size = Math.max(1.3 * dpr, cam.zoom * 0.36);
      const half = size / 2;
      // Todos los puntos en un único trazo: una sola llamada de dibujo en vez de decenas de miles.
      ctx.fillStyle = '#fff4d6';
      ctx.beginPath();
      for (let i = 0; i < pos.length; i += 2) {
        const sx = ox + pos[i] * cam.zoom;
        const sy = oy + pos[i + 1] * cam.zoom;
        if (sx < -size || sy < -size || sx > cw || sy > ch) continue;
        if (!shown(i >> 1)) continue;
        ctx.rect(sx - half, sy - half, size, size);
      }
      ctx.fill();
    }

    // Marcas de capital y ciudades.
    const markSize = Math.min(Math.max(cam.zoom * 1.4, 7 * dpr), 16 * dpr);
    const capitals = new Set<number>();
    for (let k = 0; k < kingdoms.length / KS; k++) {
      if (kingdoms[k * KS] === 1 && kingdoms[k * KS + 3] >= 0) capitals.add(kingdoms[k * KS + 3]);
    }
    for (let v = 0; v < villages.length / VS; v++) {
      if (villages[v * VS + 5] !== 1) continue;
      const level = villages[v * VS + 4];
      const isCapital = capitals.has(v);
      if (level < 2 && !isCapital) continue;
      const sx = ox + villages[v * VS] * cam.zoom;
      const sy = oy + villages[v * VS + 1] * cam.zoom;
      if (sx < -40 || sy < -40 || sx > cw + 40 || sy > ch + 40) continue;
      if (isCapital) this.flag(sx, sy, markSize, villages[v * VS + 2]);
      else this.ring(sx, sy, markSize * 0.55, kingdomCss(villages[v * VS + 2], 1));
    }

    // Nombres.
    if (state.showNames) {
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      let drawn = 0;
      if (pxPerTile < 7) {
        const size = Math.min(15 * dpr, Math.max(10 * dpr, cam.zoom * 3.2));
        for (let k = 0; k < kingdoms.length / KS; k++) {
          if (kingdoms[k * KS] !== 1) continue;
          const cap = kingdoms[k * KS + 3];
          if (cap < 0) continue;
          const sx = ox + villages[cap * VS] * cam.zoom;
          const sy = oy + villages[cap * VS + 1] * cam.zoom - markSize * 2.5 - size * 0.5;
          if (sx < -120 || sy < -40 || sx > cw + 120 || sy > ch + 40) continue;
          this.label(kingdomName(k), sx, sy, size, 600);
        }
      }
      if (pxPerTile >= 2.6) {
        const size = Math.min(12 * dpr, Math.max(9 * dpr, cam.zoom * 1.6));
        for (let v = 0; v < villages.length / VS && drawn < 160; v++) {
          if (villages[v * VS + 5] !== 1) continue;
          const level = villages[v * VS + 4];
          if (pxPerTile < 5 && level < 1) continue;
          const sx = ox + villages[v * VS] * cam.zoom;
          const sy = oy + villages[v * VS + 1] * cam.zoom + markSize + size * 0.4;
          if (sx < -100 || sy < -30 || sx > cw + 100 || sy > ch + 30) continue;
          this.label(villageName(v), sx, sy, size, 500);
          drawn++;
        }
      }
    }

    // Rayos.
    for (let i = this.flashes.length - 1; i >= 0; i--) {
      const f = this.flashes[i];
      f.life -= 0.07;
      if (f.life <= 0) {
        this.flashes.splice(i, 1);
        continue;
      }
      const sx = ox + f.x * cam.zoom;
      const sy = oy + f.y * cam.zoom;
      const g = ctx.createRadialGradient(sx, sy, 0, sx, sy, f.r * cam.zoom);
      g.addColorStop(0, `rgba(255, 245, 190, ${f.life * 0.9})`);
      g.addColorStop(1, `rgba(251, 191, 36, 0)`);
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(sx, sy, f.r * cam.zoom, 0, Math.PI * 2);
      ctx.fill();
    }

    this.refreshFog(now);
    this.drawFauna(ox, oy, now);
    this.drawHazards(ox, oy, now);
    this.drawTrade(ox, oy, now);
    this.drawFog(ox, oy);
    this.drawWarEffects(ox, oy, now);
    this.drawSatellites(ox, oy, now);

    // Selección.
    const sel = state.selection;
    if (sel) {
      let vid = -1;
      if (sel.kind === 'village') vid = sel.id;
      else if (sel.id * KS + 3 < kingdoms.length) vid = kingdoms[sel.id * KS + 3];
      if (vid >= 0 && vid * VS + 5 < villages.length) {
        const sx = ox + villages[vid * VS] * cam.zoom;
        const sy = oy + villages[vid * VS + 1] * cam.zoom;
        const pulse = 1 + Math.sin(now / 220) * 0.12;
        ctx.strokeStyle = '#fbbf24';
        ctx.lineWidth = 2 * dpr;
        ctx.beginPath();
        ctx.arc(sx, sy, Math.max(14 * dpr, cam.zoom * 4) * pulse, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // Cursor del pincel.
    const tool = state.tool;
    if (tool.kind === 'paint' || tool.kind === 'smite') {
      const p = this.toWorld(this.pointer.x, this.pointer.y);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.75)';
      ctx.lineWidth = dpr;
      ctx.beginPath();
      ctx.arc(ox + p.x * cam.zoom, oy + p.y * cam.zoom, state.brush * cam.zoom, 0, Math.PI * 2);
      ctx.stroke();
    }

    this.drawWeather(now);
    this.drawMinimap(villages, kingdoms);
  }

  /** De cerca: árboles que se talan hasta tocón, montañas con sus pepitas de mena, rocas sueltas. */
  private drawResources(ox: number, oy: number, now: number) {
    const { ctx, canvas } = this;
    const { cam } = state;
    const kind = views.resKind();
    const amt = views.resAmt();
    const tiles = views.tiles();
    const fields = views.field();
    const x0 = Math.max(0, Math.floor(-ox / cam.zoom) - 1);
    const y0 = Math.max(0, Math.floor(-oy / cam.zoom) - 1);
    const x1 = Math.min(MAP - 1, Math.ceil((canvas.width - ox) / cam.zoom));
    const y1 = Math.min(MAP - 1, Math.ceil((canvas.height - oy) / cam.zoom + 2));
    const treeSc = Math.max(1, Math.round((cam.zoom * 1.5) / 11));
    const rockSc = Math.max(1, Math.round((cam.zoom * 1.25) / 11));
    const nug = Math.max(2, Math.round(cam.zoom / 6));
    const cell = cam.zoom / 4;
    const fine = cam.zoom / devicePixelRatio >= DETAIL_MIN_PX;
    const season = this.weather[0];
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const i = y * MAP + x;
        const t = tiles[i];
        const k = kind[i];
        const cx = ox + (x + 0.5) * cam.zoom;
        const by = oy + (y + 1) * cam.zoom;
        if (t === Tile.Forest) {
          const a = amt[i];
          const spr =
            a === 0
              ? stumpSprite()
              : a <= 2
                ? saplingSprite()
                : treeSprite(((x * 7 + y * 13) >> 1) & 1);
          const sc = a === 0 || a <= 2 ? Math.max(1, treeSc - (a === 0 ? 0 : 0)) : treeSc;
          if (fine && a > 2) {
            const big = treeDetail(season, ((x * 7 + y * 13) >> 1) & 1);
            const bw = cam.zoom * 1.7;
            const bh = (big.height / big.width) * bw;
            ctx.drawImage(big, Math.round(cx - bw / 2), Math.round(by - bh + cam.zoom * 0.12), bw, bh);
            continue;
          }
          const w = spr.width * sc;
          const h = spr.height * sc;
          ctx.drawImage(spr, Math.round(cx - w / 2), Math.round(by - h), w, h);
        } else if (t === Tile.Mountain) {
          // Ladera: de vez en cuando un pico o un peñasco, siempre en sitios y tamaños distintos.
          const hsh = Math.imul((((x * 73856093) ^ (y * 19349663)) >>> 0) ^ 0x9e3779b9, 2246822519) >>> 0;
          const roll = (hsh & 255) / 255;
          const jx = (((hsh >>> 8) & 15) / 15 - 0.5) * cam.zoom * 0.6;
          const jy = (((hsh >>> 12) & 15) / 15 - 0.5) * cam.zoom * 0.4;
          if (roll < 0.12) {
            const spr = fine ? peakDetail(hsh & 7) : rockSprite();
            const w = fine ? cam.zoom * 2.4 : spr.width * rockSc * 1.5;
            const h = fine ? (spr.height / spr.width) * w : spr.height * rockSc * 1.5;
            ctx.drawImage(spr, Math.round(cx - w / 2 + jx), Math.round(by - h + jy), w, h);
          } else if (roll < 0.19) {
            const spr = fine ? boulderDetail(hsh & 3) : pebbleSprite();
            const sc2 = Math.max(1, Math.round((cam.zoom * 0.8) / 6));
            const w = fine ? cam.zoom * 0.95 : spr.width * sc2;
            const h = fine ? (spr.height / spr.width) * w : spr.height * sc2;
            ctx.drawImage(spr, Math.round(cx - w / 2 + jx), Math.round(by - h * 1.3 + jy), w, h);
          }
          // Mina en activa: la entrada aparece mientras se explota la veta.
          if (k >= 2 && amt[i] < (k === 2 ? 30 : ORE_MAX[k]) * 0.92) {
            const m = fine ? mineDetail() : mineSprite();
            const mw = cam.zoom * (fine ? 1.3 : 1.05);
            const mh = (m.height / m.width) * mw;
            ctx.drawImage(m, Math.round(cx - mw / 2), Math.round(by - mh), mw, mh);
          }
          const ore = ORE_RGB[k];
          if (ore) {
            const f = Math.min(1, amt[i] / ORE_MAX[k]);
            const count = 1 + Math.round(f * 4);
            ctx.fillStyle = `rgb(${ore[0]}, ${ore[1]}, ${ore[2]})`;
            let hh = hsh;
            const tx = ox + x * cam.zoom;
            const ty = oy + y * cam.zoom;
            for (let j = 0; j < count; j++) {
              hh = Math.imul(hh ^ (hh >>> 15), 2246822519) ^ j;
              ctx.fillRect(tx + cam.zoom * (0.1 + ((hh >>> 3) & 3) * 0.21), ty + cam.zoom * (0.1 + ((hh >>> 7) & 3) * 0.21), nug, nug);
            }
          }
        } else if (t === Tile.Grass && fields[i]) {
          this.drawCrop(ox + x * cam.zoom, oy + y * cam.zoom, cam.zoom, fields[i], now, x, y);
        } else if (k === 2 && amt[i] > 0) {
          const hsh = Math.imul((((x * 73856093) ^ (y * 19349663)) >>> 0) ^ 0x51ed270b, 2246822519) >>> 0;
          const spr = fine ? boulderDetail(hsh & 3) : pebbleSprite();
          const sc = Math.max(1, Math.round((cam.zoom * (0.55 + ((hsh >>> 4) & 7) * 0.05)) / 6));
          const w = fine ? cam.zoom * (0.65 + ((hsh >>> 4) & 7) * 0.04) : spr.width * sc;
          const h = fine ? (spr.height / spr.width) * w : spr.height * sc;
          const jx = (((hsh >>> 8) & 15) / 15 - 0.5) * cam.zoom * 0.5;
          const jy = (((hsh >>> 12) & 15) / 15 - 0.5) * cam.zoom * 0.4;
          ctx.drawImage(spr, Math.round(cx - w / 2 + jx), Math.round(oy + (y + 0.85) * cam.zoom - h + jy), w, h);
        }
      }
    }
    void cell;
  }

  /** Cultivo por etapas: semilla, brote, verde, trigo dorado que se mece, rastrojo y marchito. */
  private drawCrop(fx: number, fy: number, z: number, stage: number, now: number, x: number, y: number) {
    const { ctx } = this;
    ctx.fillStyle = stage === 6 ? '#6a4c2c' : '#76512d';
    ctx.fillRect(fx, fy, z, z);
    ctx.fillStyle = '#5d3f22';
    for (let r = 0; r < 3; r++) ctx.fillRect(fx, fy + z * (0.2 + r * 0.28), z, Math.max(1, z * 0.07));
    const pw = Math.max(1, Math.round(z * 0.09));
    for (let r = 0; r < 3; r++) {
      for (let c = 0; c < 4; c++) {
        const px = fx + z * (0.1 + c * 0.24);
        const base = fy + z * (0.3 + r * 0.28);
        const jitter = (((x * 31 + y * 17 + c * 7 + r * 13) & 7) / 7) * z * 0.02;
        switch (stage) {
          case 1:
            ctx.fillStyle = '#3b2814';
            ctx.fillRect(px, base - pw, pw, pw);
            break;
          case 2:
            ctx.fillStyle = '#86e05a';
            ctx.fillRect(px, base - z * 0.13 - jitter, pw, z * 0.13 + jitter);
            break;
          case 3:
            ctx.fillStyle = '#4fbf3c';
            ctx.fillRect(px, base - z * 0.27 - jitter, pw, z * 0.27 + jitter);
            ctx.fillStyle = '#7bdc55';
            ctx.fillRect(px - pw, base - z * 0.2, pw, pw);
            break;
          case 4: {
            const sway = Math.sin(now / 320 + x * 1.3 + c * 0.9 + r) * z * 0.035;
            const h = z * 0.34 + jitter;
            ctx.fillStyle = '#d9a82a';
            ctx.fillRect(px + sway * 0.4, base - h, pw, h);
            ctx.fillStyle = '#ffe27a';
            ctx.fillRect(px + sway - pw * 0.5, base - h - pw * 1.6, pw * 2, pw * 2.2);
            break;
          }
          case 5:
            ctx.fillStyle = '#d8c58a';
            ctx.fillRect(px, base - z * 0.07, pw, z * 0.07);
            break;
          default:
            ctx.fillStyle = '#8a6a36';
            ctx.fillRect(px, base - z * 0.09, pw, z * 0.09);
            ctx.fillRect(px - pw, base - pw, pw * 3, pw);
        }
      }
    }
  }

  private weather: [number, number, number] = [0, 1, 0];
  private weatherAt = -1000;

  /** Tinte de la estación, sequía amarillenta, lluvia que cae y nieve en invierno. */
  private drawWeather(now: number) {
    const { ctx, canvas } = this;
    if (now - this.weatherAt > 250) {
      const w = state.world.weather_info();
      this.weather = [w[0], w[1], w[2]];
      this.weatherAt = now;
    }
    const [season, rain, drought] = this.weather;
    const cw = canvas.width;
    const ch = canvas.height;
    const dpr = devicePixelRatio;
    // Sin filtros de color por estación ni por sequía: el mapa conserva siempre sus colores.
    if (!drought && rain > 1.0 && season < 3) {
      const n = Math.min(300, Math.floor((rain - 0.95) * 520));
      ctx.strokeStyle = 'rgba(190,215,255,0.55)';
      ctx.lineWidth = dpr;
      ctx.beginPath();
      for (let k = 0; k < n; k++) {
        const sx = (k * 7919) % cw;
        const sy = (k * 104729 + now * 0.95) % ch;
        ctx.moveTo(sx, sy);
        ctx.lineTo(sx - 6 * dpr, sy + 14 * dpr);
      }
      ctx.stroke();
    }
    if (season === 3) {
      ctx.fillStyle = 'rgba(255,255,255,0.85)';
      for (let k = 0; k < 150; k++) {
        const sx = (k * 7919 + Math.sin(now / 700 + k) * 22 * dpr + cw) % cw;
        const sy = (k * 104729 + now * 0.06) % ch;
        ctx.fillRect(sx, sy, 2 * dpr, 2 * dpr);
      }
    }
  }

  private label(text: string, x: number, y: number, size: number, weight: number) {
    const { ctx } = this;
    ctx.font = `${weight} ${size}px ${FONT}`;
    ctx.lineJoin = 'round';
    ctx.lineWidth = Math.max(2.5, size / 4);
    ctx.strokeStyle = 'rgba(8, 12, 24, 0.9)';
    ctx.strokeText(text, x, y);
    ctx.fillStyle = '#ffffff';
    ctx.fillText(text, x, y);
  }

  /** Bandera del reino sobre su capital: asta y escudo propio. */
  private flag(x: number, y: number, size: number, kingdom: number) {
    const { ctx } = this;
    const e = emblemCanvas(kingdom);
    const h = size * 2.2;
    const w = (h * e.width) / e.height;
    ctx.fillStyle = '#0e1015';
    ctx.fillRect(x - Math.max(1, devicePixelRatio), y - h * 1.12, Math.max(2, devicePixelRatio * 1.6), h * 1.12);
    ctx.drawImage(e, x - w / 2, y - h * 1.12, w, h);
  }

  private ring(x: number, y: number, r: number, color: string) {
    const { ctx } = this;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(255, 255, 255, 0.9)';
    ctx.strokeStyle = color;
    ctx.lineWidth = Math.max(2, devicePixelRatio * 1.6);
    ctx.fill();
    ctx.stroke();
  }

  private drawMinimap(villages: Float32Array, kingdoms: Float32Array) {
    const m = this.minimap;
    const ctx = this.mctx;
    const s = m.width;
    const scale = s / MAP;
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, s, s);
    ctx.drawImage(this.tileCanvas, 0, 0, s, s);
    if (state.showResources) ctx.drawImage(this.oreCanvas, 0, 0, s, s);
    if (state.showTerritory) ctx.drawImage(this.terrCanvas, 0, 0, s, s);
    const dot = Math.max(2, devicePixelRatio * 1.6);
    for (let k = 0; k < kingdoms.length / KS; k++) {
      const cap = kingdoms[k * KS + 3];
      if (kingdoms[k * KS] !== 1 || cap < 0) continue;
      ctx.fillStyle = '#fbbf24';
      ctx.fillRect(villages[cap * VS] * scale - dot, villages[cap * VS + 1] * scale - dot, dot * 2, dot * 2);
    }
    // Rectángulo de la cámara.
    const { cam } = state;
    const vw = this.canvas.width / cam.zoom;
    const vh = this.canvas.height / cam.zoom;
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.95)';
    ctx.lineWidth = Math.max(1, devicePixelRatio);
    ctx.strokeRect((cam.x - vw / 2) * scale, (cam.y - vh / 2) * scale, vw * scale, vh * scale);
  }
}
