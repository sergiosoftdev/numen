export type Rgb = [number, number, number];

export function hslToRgb(h: number, s: number, l: number): Rgb {
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return [Math.round(f(0) * 255), Math.round(f(8) * 255), Math.round(f(4) * 255)];
}

const cache: Rgb[] = [];

/** Color estable por reino: reparte el matiz con el ángulo áureo. */
export function kingdomRgb(id: number): Rgb {
  let c = cache[id];
  if (!c) {
    c = hslToRgb((id * 137.508 + 20) % 360, 0.72, 0.56);
    cache[id] = c;
  }
  return c;
}

const cssCache = new Map<number, string>();

export function kingdomCss(id: number, alpha = 1): string {
  // Se llama miles de veces por fotograma con alpha 1: la cadena se guarda para no recrearla.
  const key = alpha === 1 ? id : id * 1000 + Math.round(alpha * 100) + 0.5;
  let css = cssCache.get(key);
  if (css === undefined) {
    const [r, g, b] = kingdomRgb(id);
    css = `rgba(${r}, ${g}, ${b}, ${alpha})`;
    cssCache.set(key, css);
  }
  return css;
}

export function rgbToHsl([r, g, b]: Rgb): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}

export const luminance = ([r, g, b]: Rgb) => (0.299 * r + 0.587 * g + 0.114 * b) / 255;
