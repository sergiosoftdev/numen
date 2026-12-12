/**
 * Sonidos de interfaz generados al vuelo con Web Audio: nada que descargar. Suenan bajitos y solo después
 * del primer gesto del jugador (los navegadores no dejan sonar antes). Se pueden silenciar desde el menú.
 */
let ctx: AudioContext | null = null;
let enabled = true;
let lastHover = 0;
let unlocked = false;
// Los navegadores solo dejan sonar tras un gesto del jugador: hasta entonces no se crea el contexto de audio.
addEventListener('pointerdown', () => (unlocked = true), { capture: true, once: true });

try {
  enabled = localStorage.getItem('numen.sfx') !== '0';
} catch {
  // sin almacenamiento: el sonido queda activado para esta sesión
}

function audio(): AudioContext | null {
  if (!enabled || !unlocked) return null;
  if (!ctx) {
    try {
      ctx = new AudioContext();
    } catch {
      return null;
    }
  }
  if (ctx.state === 'suspended') void ctx.resume();
  return ctx;
}

/** Un pitido corto con caída o subida de tono y envolvente suave. */
function blip(freq: number, dur: number, vol: number, type: OscillatorType = 'square', to = freq, delay = 0) {
  const a = audio();
  if (!a) return;
  const t = a.currentTime + delay;
  const o = a.createOscillator();
  const g = a.createGain();
  o.type = type;
  o.frequency.setValueAtTime(freq, t);
  o.frequency.exponentialRampToValueAtTime(Math.max(30, to), t + dur);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(vol, t + 0.01);
  g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
  o.connect(g).connect(a.destination);
  o.start(t);
  o.stop(t + dur + 0.02);
}

export const sfx = {
  get enabled() {
    return enabled;
  },
  set(on: boolean) {
    enabled = on;
    try {
      localStorage.setItem('numen.sfx', on ? '1' : '0');
    } catch {
      // sin almacenamiento
    }
    if (on) blip(660, 0.12, 0.05, 'square', 990);
  },
  hover() {
    const now = performance.now();
    if (now - lastHover < 55) return;
    lastHover = now;
    blip(1250, 0.035, 0.012, 'triangle', 1500);
  },
  click() {
    blip(520, 0.07, 0.04, 'square', 300);
  },
  tool() {
    blip(440, 0.06, 0.035, 'square', 660);
    blip(660, 0.08, 0.03, 'square', 880, 0.05);
  },
  open() {
    blip(300, 0.13, 0.035, 'triangle', 720);
  },
  close() {
    blip(620, 0.11, 0.03, 'triangle', 240);
  },
  error() {
    blip(190, 0.14, 0.05, 'sawtooth', 120);
  },
  notice() {
    blip(880, 0.07, 0.025, 'triangle', 1100);
    blip(1320, 0.09, 0.02, 'triangle', 1320, 0.07);
  },
};
