use super::extra::NO_CULT;
use super::*;

const EV_INDEPENDENCE: u32 = 11;
/// Contadores de depuración: por qué se separan los pueblos (nacionalismo, liberación, bancarrota, descontento, revuelta).

impl World {
    /// Contento de cada aldea: sube con comida, paz y prosperidad; baja con hambre, guerra,
    /// conquista reciente y lejanía de la capital. La rebelión es lenta y rara a propósito.
    pub(crate) fn politics_tick(&mut self) {
        self.ensure_extra();
        let n = self.villages.len();
        let tick = self.tick as u32;
        for v in 0..n {
            if !self.villages[v].alive {
                continue;
            }
            let vil = &self.villages[v];
            let k = vil.kingdom as usize;
            let capital = self.kingdoms[k].capital;
            let dist = if capital == NONE || capital as usize == v {
                0.0
            } else {
                let c = &self.villages[capital as usize];
                ((c.x - vil.x).powi(2) + (c.y - vil.y).powi(2)).sqrt()
            };
            let at_war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
            let mut target = 70.0f32;
            if vil.starving {
                target -= 28.0;
            } else if vil.food < vil.capacity * 0.3 {
                target -= 8.0;
            }
            if vil.pop as f32 > vil.capacity * 1.15 {
                target -= 10.0;
            }
            let since = tick.wrapping_sub(self.extra.vil[v].conquered);
            if self.extra.vil[v].conquered != 0 && since < 4000 {
                target -= 22.0 * (1.0 - since as f32 / 4000.0);
            }
            if at_war {
                target -= 7.0;
                if vil.jobs[3] as f32 > vil.pop as f32 * 0.28 {
                    target -= 4.0;
                }
            }
            target -= ((dist - 25.0) * 0.25).clamp(0.0, 14.0);
            // Misma religión que la del reino: cohesión; distinta: fricción (sobre todo tras una conquista).
            let rel = self.extra.vil[v].rel;
            if rel != 255 {
                target += if rel == self.extra.kin[k].religion { 3.0 } else { -6.0 };
            }
            // Cultura ajena sin asimilar: fricción; bloqueo naval: carestía.
            target -= 8.0 * self.culture_friction(v);
            if self.blockaded(k as u16) && self.extra.vil[v].dock != u32::MAX {
                target -= 6.0;
            }
            // Estadio y hospital alegran la vida; un dogma fatalista resigna; la crisis energética agria.
            if let Some(d) = self.extra.vdev.get(v) {
                target += if d.stadium { 3.0 } else { 0.0 } + if d.hospital { 2.0 } else { 0.0 };
            }
            if self.dogma_of(k as u16) == 7 {
                target += 2.0;
            }
            if self.extra.dev.get(k).map_or(false, |d| d.crisis_until > tick) {
                target -= 6.0;
            }
            // El carácter del gobernante: el cruel oprime, el justo y el piadoso calman.
            match self.extra.kin[k].leader_trait {
                4 => target -= 6.0,
                5 => target += 4.0,
                3 => target += 2.0,
                _ => {}
            }
            // Comida a precio tasado: la gente lo agradece (salvo que haya hambre de verdad).
            if !vil.starving && self.extra.fin.get(k).map_or(false, |f| f.cap) {
                target += 3.0;
            }
            // Paro alto: descontento.
            let labour = 0.38 * vil.pop as f32;
            if labour > 10.0 {
                let unemp = 1.0 - vil.jobs.iter().map(|&j| j as f32).sum::<f32>() / labour;
                target -= ((unemp - 0.2) * 20.0).clamp(0.0, 6.0);
            }
            // Una moneda hundida arruina a la gente: la inflación enfada.
            let coin = self.extra.kin.get(k).map_or(1.0, |e| e.v);
            if coin < 0.6 {
                target -= ((0.6 - coin) * 30.0).min(18.0);
            }
            if self.kingdoms[k].villages > 30 {
                target -= 6.0;
            }
            target += match vil.level {
                2 => 6.0,
                1 => 3.0,
                _ => 0.0,
            };
            if vil.jobs[3] > 5 {
                target += 3.0;
            }
            let ex = &mut self.extra.vil[v];
            ex.happiness = (ex.happiness + (target - ex.happiness) * 0.05).clamp(0.0, 100.0);
            if ex.happiness < 15.0 {
                ex.unrest += 1;
            } else {
                ex.unrest = ex.unrest.saturating_sub(2);
            }
        }

        // Independencia: hace falta descontento extremo y sostenido, sin guarnición y lejos de la capital.
        for v in 0..n {
            let vil = &self.villages[v];
            if !vil.alive || self.extra.vil[v].unrest < 70 {
                continue;
            }
            let k = vil.kingdom as usize;
            if self.kingdoms[k].villages < 3 || self.kingdoms[k].capital as usize == v || vil.jobs[3] >= 6 {
                continue;
            }
            if self.rng.f32() < 0.007 {
                self.secede(v);
                break;
            }
        }
    }

    /// La aldea y sus vecinas descontentas se separan y fundan un reino nuevo, en guerra con el antiguo.
    pub(crate) fn secede(&mut self, v: usize) {
        self.ensure_extra();
        let old = self.villages[v].kingdom;
        let old_capital = self.kingdoms[old as usize].capital;
        let nk = self.new_kingdom(Some(old));
        self.kingdoms[nk as usize].capital = v as u16;
        let (vx, vy) = (self.villages[v].x, self.villages[v].y);
        let mut joined = vec![v];
        for u in 0..self.villages.len() {
            let o = &self.villages[u];
            if u == v || !o.alive || o.kingdom != old || u as u16 == old_capital {
                continue;
            }
            let d = ((o.x - vx).powi(2) + (o.y - vy).powi(2)).sqrt();
            if d < 30.0 && self.extra.vil[u].happiness < 55.0 && joined.len() < 12 {
                joined.push(u);
            }
        }
        let tick = self.tick as u32;
        for &u in &joined {
            self.villages[u].kingdom = nk;
            let ex = &mut self.extra.vil[u];
            ex.happiness = 58.0;
            ex.unrest = 0;
            ex.conquered = tick.max(1);
        }
        self.ensure_extra();
        let c = self.extra.vdev[v].culture;
        if c != NO_CULT {
            self.extra.dev[nk as usize].culture = c;
        }
        let text = format!("{} se independiza de {}", self.kingdoms[nk as usize].name, self.kingdoms[old as usize].name);
        self.chron(7, text);
        self.event(EV_INDEPENDENCE, v as u32, old as u32);
        self.declare(nk, old);
        self.update_kingdoms();
        self.rebuild_buffers();
    }
}
