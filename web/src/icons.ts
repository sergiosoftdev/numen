const PATHS: Record<string, string> = {
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
  water: '<path d="M12 2.5S5 10 5 15a7 7 0 0 0 14 0c0-5-7-12.5-7-12.5z"/>',
  sand: '<path d="M2 19c4-9 8-9 10-4 2-5 6-5 10 4z"/>',
  grass: '<path d="M6 20c0-6 1-9 3-12M12 20V6M18 20c0-6-1-9-3-12"/>',
  forest: '<path d="M12 21v-4M12 3l6 8h-3.5l4.5 6H5l4.5-6H6z"/>',
  mountain: '<path d="M2 20 9 7l4 6 2.5-4L22 20z"/>',
  human: '<circle cx="12" cy="7" r="3.5"/><path d="M5 21c0-4 3-7 7-7s7 3 7 7"/>',
  bolt: '<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>',
  pause: '<path d="M8 5v14M16 5v14"/>',
  play: '<path d="M7 4l13 8-13 8z"/>',
  layers: '<path d="M12 3 2 8l10 5 10-5z"/><path d="m2 13 10 5 10-5"/>',
  tag: '<path d="M3 12V4h8l10 10-8 8z"/><circle cx="7.5" cy="8.5" r="1"/>',
  crown: '<path d="M3 18 2 7l6 5 4-7 4 7 6-5-1 11z"/>',
  scroll: '<path d="M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z"/><path d="M9 9h6M9 13h6"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>',
  map: '<path d="M9 4 3 6v14l6-2 6 2 6-2V4l-6 2z"/><path d="M9 4v14M15 6v14"/>',
  home: '<path d="M3 11 12 3l9 8"/><path d="M5 10v10h14V10"/>',
  users: '<circle cx="9" cy="8" r="3.5"/><path d="M2 20c0-4 3-6 7-6s7 2 7 6"/><path d="M16 4.5a3.5 3.5 0 0 1 0 7M18 14c2.5.5 4 2.5 4 6"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  gem: '<path d="M6 3h12l4 6-10 12L2 9z"/><path d="M2 9h20M9 3l3 6 3-6M12 9v12"/>',
  pencil: '<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>',
  book: '<path d="M4 5a2 2 0 0 1 2-2h12v16H6a2 2 0 0 0-2 2z"/><path d="M4 21V5M9 7h6"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2"/>',
  sword: '<path d="M20 4 9 15M14 4h6v6M6 12l6 6M8 16l-4 4"/>',
  save: '<path d="M4 4h13l3 3v13H4z"/><path d="M8 4v6h8V4M8 20v-6h8v6"/>',
  folder: '<path d="M3 6h7l2 2h9v11H3z"/>',
  sprout: '<path d="M12 21v-9"/><path d="M12 12c0-4 3-6 7-6 0 4-3 6-7 6zM12 15c0-3-2-5-6-5 0 3 2 5 6 5z"/>',
  leaf: '<path d="M5 19c0-9 5-14 15-14 0 10-5 15-14 15zM5 19l8-8"/>',
  snow: '<path d="M12 2v20M3.3 7l17.4 10M3.3 17 20.7 7"/>',
  menu: '<path d="M4 6h16M4 12h16M4 18h16"/>',
  trophy: '<path d="M7 4h10v5a5 5 0 0 1-10 0z"/><path d="M7 6H3v2a4 4 0 0 0 4 4M17 6h4v2a4 4 0 0 1-4 4M12 14v4M8 20h8"/>',
  coin: '<circle cx="12" cy="12" r="8"/><path d="M9 12h6M12 9v6"/>',
  chart: '<path d="M4 20V5M4 20h16M7 15l4-5 3 3 5-7"/>',
  cloud: '<path d="M7 18a4 4 0 0 1-.5-8 5 5 0 0 1 9.6-1A4.5 4.5 0 0 1 17 18z"/>',
  star: '<path d="M12 3l2.6 5.6 6.1.7-4.5 4.2 1.2 6L12 16.6 6.6 19.5l1.2-6L3.3 9.3l6.1-.7z"/>',
  skull: '<circle cx="12" cy="10" r="6"/><path d="M9 20v-4M15 20v-4M12 16v4"/><path d="M9.5 9.5v1M14.5 9.5v1"/>',
  target: '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/>',
};

const URLS = new Map<string, string>();

/**
 * Convierte los iconos vectoriales en pixel art de 16×16: se rasterizan, se duro-umbraliza la
 * transparencia y se usan como máscara con `image-rendering: pixelated`. Hay que esperar a esto
 * antes de crear la interfaz.
 */
export async function preloadIcons(): Promise<void> {
  await Promise.all(
    Object.keys(PATHS).map(async (name) => {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.7" stroke-linecap="square" stroke-linejoin="miter">${PATHS[name]}</svg>`;
      const img = new Image();
      img.src = 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
      await img.decode();
      const c = document.createElement('canvas');
      c.width = c.height = 16;
      const ctx = c.getContext('2d')!;
      ctx.drawImage(img, 0, 0, 16, 16);
      const d = ctx.getImageData(0, 0, 16, 16);
      for (let i = 0; i < d.data.length; i += 4) {
        d.data[i] = d.data[i + 1] = d.data[i + 2] = 255;
        d.data[i + 3] = d.data[i + 3] > 105 ? 255 : 0;
      }
      ctx.putImageData(d, 0, 0);
      URLS.set(name, c.toDataURL());
    }),
  );
  const style = document.createElement('style');
  style.textContent = [...URLS]
    .map(([n, u]) => `.pxi[data-i="${n}"]{-webkit-mask-image:url(${u});mask-image:url(${u});}`)
    .join('\n');
  document.head.append(style);
}

/** Tamaños en múltiplos exactos del icono de 16 px: 16 o 32. */
export function icon(name: string, size = 16): string {
  const s = size >= 19 ? 32 : 16;
  return `<i class="pxi" data-i="${name}" style="--s:${s}px"></i>`;
}
