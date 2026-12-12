/**
 * Música y ambiente generativos con Web Audio: un colchón de acordes que cambia con la situación del mundo
 * (calma, guerra, bomba atómica) y ruido de viento o de mar. Todo se sintetiza en el momento.
 */
let ctx: AudioContext | null = null;
let master: GainNode | null = null;
let enabled = true;
let unlocked = false;
let started = false;
let mood = 0;
let chordTimer = 0;
const voices: { osc: OscillatorNode; gain: GainNode }[] = [];
let windGain: GainNode | null = null;
let filter: BiquadFilterNode | null = null;

try {
  enabled = localStorage.getItem('numen.music') !== '0';
} catch {
  // sin almacenamiento
}

addEventListener('pointerdown', () => (unlocked = true), { capture: true, once: true });

// Acordes por ánimo: calma (mayor séptima), tensión (menor y disminuido), bomba (cluster grave).
const CHORDS: number[][][] = [
  [[0, 4, 7, 11], [5, 9, 12, 16], [7, 11, 14, 17], [3, 7, 10, 14]],
  [[0, 3, 7, 10], [5, 8, 12, 15], [2, 5, 8, 11], [7, 10, 14, 17]],
  [[0, 1, 6, 7], [0, 2, 6, 8], [-1, 0, 5, 6], [0, 1, 6, 7]],
];

function build() {
  if (started || !unlocked || !enabled) return;
  try {
    ctx = new AudioContext();
  } catch {
    return;
  }
  started = true;
  master = ctx.createGain();
  master.gain.value = 0.0001;
  filter = ctx.createBiquadFilter();
  filter.type = 'lowpass';
  filter.frequency.value = 900;
  filter.connect(master).connect(ctx.destination);
  for (let i = 0; i < 4; i++) {
    const osc = ctx.createOscillator();
    osc.type = i % 2 ? 'triangle' : 'sine';
    const gain = ctx.createGain();
    gain.gain.value = 0.18;
    osc.connect(gain).connect(filter);
    osc.start();
    voices.push({ osc, gain });
  }
  // Viento y mar: ruido filtrado que respira.
  const len = ctx.sampleRate * 2;
  const buf = ctx.createBuffer(1, len, ctx.sampleRate);
  const data = buf.getChannelData(0);
  for (let i = 0; i < len; i++) data[i] = Math.random() * 2 - 1;
  const noise = ctx.createBufferSource();
  noise.buffer = buf;
  noise.loop = true;
  const nf = ctx.createBiquadFilter();
  nf.type = 'bandpass';
  nf.frequency.value = 420;
  nf.Q.value = 0.6;
  windGain = ctx.createGain();
  windGain.gain.value = 0.0;
  noise.connect(nf).connect(windGain).connect(ctx.destination);
  noise.start();
  master.gain.exponentialRampToValueAtTime(0.5, ctx.currentTime + 4);
  nextChord();
  chordTimer = window.setInterval(nextChord, 9000);
}

let chordIx = 0;
function nextChord() {
  if (!ctx) return;
  const set = CHORDS[mood];
  const chord = set[chordIx++ % set.length];
  const root = mood === 2 ? 41 : 55;
  voices.forEach((v, i) => {
    const note = chord[i % chord.length] + (i > 1 ? 12 : 0);
    const f = root * Math.pow(2, note / 12);
    v.osc.frequency.cancelScheduledValues(ctx!.currentTime);
    v.osc.frequency.linearRampToValueAtTime(f, ctx!.currentTime + 3.5);
  });
}

export const ambient = {
  get enabled() {
    return enabled;
  },
  set(on: boolean) {
    enabled = on;
    try {
      localStorage.setItem('numen.music', on ? '1' : '0');
    } catch {
      // sin almacenamiento
    }
    if (!on) {
      if (master && ctx) master.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.4);
      if (windGain && ctx) windGain.gain.setTargetAtTime(0, ctx.currentTime, 0.4);
    } else if (master && ctx) master.gain.setTargetAtTime(0.5, ctx.currentTime, 0.8);
    else build();
  },
  /** Se llama unas veces por segundo con el estado del mundo para cambiar el ánimo y el ambiente. */
  update(s: { wars: number; nuclear: boolean; rain: number; winter: boolean; speed: number }) {
    build();
    if (!ctx || !master || !filter || !enabled) return;
    const m = s.nuclear ? 2 : s.wars > 0 ? 1 : 0;
    if (m !== mood) {
      mood = m;
      chordIx = 0;
      nextChord();
    }
    filter.frequency.setTargetAtTime(mood === 0 ? 900 : mood === 1 ? 650 : 380, ctx.currentTime, 1.2);
    // Más viento en invierno y con lluvia; todo más bajo cuando el tiempo va muy rápido.
    const wind = (s.winter ? 0.05 : 0.02) + Math.min(0.06, Math.max(0, s.rain - 0.9) * 0.1);
    windGain?.gain.setTargetAtTime(wind * (s.speed > 10 ? 0.4 : 1), ctx.currentTime, 1.5);
    master.gain.setTargetAtTime(s.speed > 10 ? 0.25 : 0.5, ctx.currentTime, 1);
  },
};

void chordTimer;
