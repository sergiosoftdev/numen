use super::extra::*;
use super::*;

const EV_CONFLICT: u32 = 17;
/// Motivos nuevos del aviso de conflicto.
pub(crate) const R_NAVAL: u8 = 16;
pub(crate) const R_LANDING: u8 = 17;
pub(crate) const R_BLOCKADE: u8 = 18;

impl World {
    /// Cambia una aldea de manos por las armas: la guarnición cae y la moral y la técnica se mueven.
    pub(crate) fn conquer(&mut self, v: usize, by: u16, attackers: u32) {
        let old = self.villages[v].kingdom;
        if old == by {
            return;
        }
        self.villages[v].kingdom = by;
        self.villages[v].capture_cd = 2400;
        self.event(EV_CONQUEST, v as u32, by as u32);
        self.ensure_extra();
        let now = (self.tick as u32).max(1);
        self.extra.vil[v].conquered = now;
        // La aldea conserva su cultura: hay que contar de qué era antes de cambiarla de reino.
        if self.extra.vdev[v].culture == NO_CULT {
            let c = self.kcult(old);
            self.extra.vdev[v].culture = c;
        }
        self.extra.vdev[v].assim = 0.0;
        self.extra.vdev[v].walls = self.extra.vdev[v].walls.saturating_sub(1);
        let was_capital = self.kingdoms[old as usize].capital == v as u16;
        if was_capital {
            self.extra.cap_fell[old as usize] = now;
        }
        // La toma de una aldea la destruye en parte: más cuanto más artillería y blindados llevan los asaltantes.
        let gun = self.tech_lvl(by, 3) as f32;
        let armor = self.tech_lvl(by, 1).min(self.tech_lvl(by, 3)) >= 3;
        let frac = (0.12 + 0.06 * gun + if armor { 0.12 } else { 0.0 } + (attackers as f32 / 80.0).min(0.2)).min(0.7);
        let houses = self.villages[v].houses;
        for _ in 0..((houses as f32 * frac).ceil() as u32) {
            self.demolish_in_war(v);
        }
        let civil = ((self.villages[v].pop as f32) * (0.02 + 0.015 * gun)).ceil() as u32;
        self.kill_humans(v, civil, false);
        self.tech_loot(by, old);
        self.on_conquest(v, old, by, attackers, was_capital);
    }

    /// Cada 100 ticks: las aldeas ricas levantan murallas, más y mejores con metalurgia y bajo amenaza.
    pub(crate) fn fort_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        for v in 0..self.villages.len() {
            let vil = &self.villages[v];
            if !vil.alive || !vil.hall || vil.pop < 40 {
                continue;
            }
            let k = vil.kingdom;
            let metal = self.tech_lvl(k, 1);
            let war = self.wars.iter().any(|w| w.0 == k || w.1 == k);
            let w = self.extra.vdev[v].walls;
            let want = (1 + (vil.pop >= 90 && metal >= 1) as u8 + (vil.pop >= 140 && metal >= 2) as u8 + (vil.age >= 3 && metal >= 3) as u8).min(4);
            let want = if war { want } else { want.min(2) };
            if w < want && now.wrapping_sub(self.extra.vdev[v].last_wall) > 600 && self.extra.vil[v].wealth >= 14.0 * (w + 1) as f32 {
                self.extra.vil[v].wealth -= 14.0 * (w + 1) as f32;
                self.extra.vdev[v].walls = w + 1;
                self.extra.vdev[v].last_wall = now;
            }
        }
    }

    /// Murallas que de verdad frenan al asaltante: la pólvora derriba un nivel por cada nivel de artillería.
    pub(crate) fn wall_factor(&self, v: usize, by: u16) -> f32 {
        let w = self.extra.vdev.get(v).map_or(0, |d| d.walls) as i32;
        let eff = (w - self.tech_lvl(by, 3) as i32).max(0);
        1.0 + 0.45 * eff as f32
    }

    /// Cada 100 ticks: flotas, batallas navales, bloqueos y desembarcos.
    pub(crate) fn naval_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let nk = self.kingdoms.len();
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let nav = self.tech_lvl(k as u16, 2) as f32;
            let mut target = 0.0f32;
            for (i, v) in self.villages.iter().enumerate() {
                if v.alive && v.kingdom as usize == k && self.extra.vil[i].dock != u32::MAX {
                    target += (v.pop as f32).sqrt() * (0.25 + 0.4 * nav);
                }
            }
            if self.extra.kin[k].bankrupt_until > now {
                target *= 0.3;
            }
            let f = &mut self.extra.dev[k].fleet;
            *f += (target - *f) * 0.08;
        }
        let wars = self.wars.clone();
        for (a, b, _) in wars {
            let (fa, fb) = (self.extra.dev[a as usize].fleet, self.extra.dev[b as usize].fleet);
            // Las flotas chocan.
            if fa > 2.0 && fb > 2.0 && self.rng.f32() < 0.18 {
                let (win, lose) = if fa * (0.7 + 0.6 * self.rng.f32()) > fb * (0.7 + 0.6 * self.rng.f32()) { (a, b) } else { (b, a) };
                let loss = 0.3 + 0.25 * self.rng.f32();
                self.extra.dev[lose as usize].fleet *= 1.0 - loss;
                self.extra.dev[win as usize].fleet *= 1.0 - loss * 0.4;
                self.extra.camp[lose as usize].morale = (self.extra.camp[lose as usize].morale - 8.0).max(0.0);
                self.extra.camp[win as usize].morale = (self.extra.camp[win as usize].morale + 5.0).min(100.0);
                self.event(EV_CONFLICT, win as u32, R_NAVAL as u32 | (lose as u32) << 8);
            }
            let (fa, fb) = (self.extra.dev[a as usize].fleet, self.extra.dev[b as usize].fleet);
            for (s, o, fs, fo) in [(a, b, fa, fb), (b, a, fb, fa)] {
                if fs < 3.0 || fs < fo * 1.5 {
                    continue;
                }
                // Bloqueo de los puertos enemigos.
                let blocked = self.extra.dev[o as usize].blockade_until > now;
                self.extra.dev[o as usize].blockade_until = now + 300;
                if !blocked && now.wrapping_sub(self.extra.dev[s as usize].last_naval) > 3000 {
                    self.extra.dev[s as usize].last_naval = now;
                    self.event(EV_CONFLICT, s as u32, R_BLOCKADE as u32 | (o as u32) << 8);
                }
                // Desembarco: un golpe por mar contra un pueblo costero con poca guarnición.
                if self.tech_lvl(s, 2) >= 2 && fs > fo * 2.5 + 2.0 && now.wrapping_sub(self.extra.dev[s as usize].last_naval) > 1200 && self.rng.f32() < 0.3 {
                    let ports: Vec<(f32, f32)> = self.villages.iter().enumerate().filter(|(i, v)| v.alive && v.kingdom == s && self.extra.vil[*i].dock != u32::MAX).map(|(_, v)| (v.x, v.y)).collect();
                    let mut best: Option<(usize, f32)> = None;
                    for (i, v) in self.villages.iter().enumerate() {
                        if !v.alive || v.kingdom != o || self.extra.vil[i].dock == u32::MAX || self.kingdoms[o as usize].capital as usize == i {
                            continue;
                        }
                        if v.jobs[3] as f32 > fs * 1.6 {
                            continue;
                        }
                        let d = ports.iter().map(|p| ((p.0 - v.x).powi(2) + (p.1 - v.y).powi(2)).sqrt()).fold(f32::MAX, f32::min);
                        let score = d + self.extra.vdev[i].walls as f32 * 8.0;
                        if d < 150.0 && best.map_or(true, |(_, s)| score < s) {
                            best = Some((i, score));
                        }
                    }
                    if let Some((v, _)) = best {
                        self.extra.dev[s as usize].last_naval = now;
                        self.extra.dev[s as usize].fleet *= 0.85;
                        self.conquer(v, s, fs as u32);
                        self.event(EV_CONFLICT, s as u32, R_LANDING as u32 | (o as u32) << 8);
                    }
                }
            }
        }
    }

    /// Los puertos de un reino bloqueado no comercian por mar.
    pub(crate) fn blockaded(&self, k: u16) -> bool {
        self.extra.dev.get(k as usize).map_or(false, |d| d.blockade_until > self.tick as u32)
    }

    pub(crate) fn quarantined(&self, k: u16) -> bool {
        self.extra.dev.get(k as usize).map_or(false, |d| d.quarantine_until > self.tick as u32)
    }
}
