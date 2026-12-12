import { sfx } from './sfx';
import { state } from './state';

export interface Achievement {
  id: string;
  title: string;
  desc: string;
  test: () => boolean;
}

const w = () => state.world;
const aliveKingdoms = () => {
  let n = 0;
  for (let i = 0; i < w().kingdom_count(); i++) if (w().kingdom_info(i)[0] === 1) n++;
  return n;
};

/** Logros del juego: se evalúan unas veces por segundo y se guardan en el navegador. */
export const ACHIEVEMENTS: Achievement[] = [
  { id: 'first-kingdoms', title: 'Nacen los reinos', desc: 'Aparece el primer reino.', test: () => aliveKingdoms() >= 1 },
  { id: 'pop-10k', title: 'Diez mil almas', desc: 'El mundo supera los 10.000 habitantes.', test: () => w().count() >= 10_000 },
  { id: 'pop-100k', title: 'Cien mil almas', desc: 'El mundo supera los 100.000 habitantes.', test: () => w().count() >= 100_000 },
  { id: 'big-war', title: 'Mundo en llamas', desc: 'Tres guerras a la vez.', test: () => w().wars_info().length >= 9 },
  { id: 'atomic-era', title: 'Era atómica', desc: 'El mundo entra en la Era Atómica.', test: () => w().era_info()[0] >= 6 },
  { id: 'space-era', title: 'Mirada al cielo', desc: 'El mundo entra en la Era Espacial.', test: () => w().era_info()[0] >= 7 },
  { id: 'first-bomb', title: 'Nunca más', desc: 'Estalla la primera bomba nuclear de la partida.', test: () => w().climate_change_info()[3] >= 1 },
  { id: 'alliance', title: 'Bloques', desc: 'Se forma una alianza militar.', test: () => w().blocs_info().length >= 2 },
  { id: 'sea-rise', title: 'El mar sube', desc: 'El calentamiento anega la costa.', test: () => w().climate_change_info()[2] > 0 },
  { id: 'governor', title: 'Jefe de Estado', desc: 'Gobiernas un reino.', test: () => w().player_kingdom() >= 0 },
  { id: 'goal-4', title: 'Reino modelo', desc: 'Cumples cuatro objetivos de tu reino.', test: () => w().player_goals().filter((_, i) => i % 2 === 1 && _ === 1).length >= 4 },
  { id: 'discover', title: 'Más allá del horizonte', desc: 'Un reino descubre un continente por mar.', test: () => w().continents_info().length > 0 && Array.from({ length: w().kingdom_count() }, (_, k) => w().kingdom_explored(k).length).some((n) => n >= 2) },
  { id: 'moon', title: 'Un pequeño paso', desc: 'Un reino pisa la Luna.', test: () => w().space_milestones()[0] >= 0 },
  { id: 'mars', title: 'El planeta rojo', desc: 'Logro complejo: un reino llega a Marte tras la carrera espacial.', test: () => w().space_milestones()[2] >= 0 },
  { id: 'storm', title: 'Ojo del huracán', desc: 'Presencias un huracán.', test: () => w().storm_info()[3] === 1 },
];

let unlocked = new Set<string>();
try {
  unlocked = new Set<string>(JSON.parse(localStorage.getItem('numen.ach') ?? '[]') as string[]);
} catch {
  // sin almacenamiento
}

export const isUnlocked = (id: string) => unlocked.has(id);

/** Evalúa los logros pendientes; devuelve los que se acaban de conseguir. */
export function checkAchievements(): Achievement[] {
  const got: Achievement[] = [];
  for (const a of ACHIEVEMENTS) {
    if (unlocked.has(a.id)) continue;
    let ok = false;
    try {
      ok = a.test();
    } catch {
      ok = false;
    }
    if (ok) {
      unlocked.add(a.id);
      got.push(a);
    }
  }
  if (got.length) {
    try {
      localStorage.setItem('numen.ach', JSON.stringify([...unlocked]));
    } catch {
      // sin almacenamiento
    }
    sfx.notice();
  }
  return got;
}
