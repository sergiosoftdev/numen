use super::extra::*;
use super::*;

const EV_CONFLICT: u32 = 17;
/// Estrategias: 0 defensiva, 1 frontal (asedio de lo más cercano), 2 ofensiva relámpago, 3 golpe a la capital, 4 guerrilla.
pub(crate) const S_DEFEND: u8 = 0;
pub(crate) const S_FRONT: u8 = 1;
pub(crate) const S_BLITZ: u8 = 2;
pub(crate) const S_CAPITAL: u8 = 3;
pub(crate) const S_RAID: u8 = 4;

impl World {
    fn foes_of(&self, k: u16) -> Vec<u16> {
        self.wars.iter().filter_map(|w| if w.0 == k { Some(w.1) } else if w.1 == k { Some(w.0) } else { None }).collect()
    }

    /// Fracción de la población que se moviliza como soldados en guerra, según estrategia y moral.
    pub(crate) fn war_draft(&self, k: u16) -> f32 {
        let mult = self.extra.dev.get(k as usize).map_or(1.0, |d| d.draft_mult);
        let Some(c) = self.extra.camp.get(k as usize) else { return 0.3 };
        if c.morale < 20.0 {
            return 0.06;
        }
        match c.strat {
            S_DEFEND => 0.34 * mult,
            S_BLITZ | S_CAPITAL => 0.42 * mult,
            S_RAID => 0.2 * mult,
            _ => 0.3 * mult,
        }
    }

    /// Objetivo de la campaña de un reino (o NONE), y su estrategia.
    pub(crate) fn campaign_of(&self, k: u16) -> (u8, u16) {
        self.extra.camp.get(k as usize).map_or((S_FRONT, NONE), |c| (c.strat, c.target))
    }

    /// Cada pocos segundos: cada reino en guerra revisa su estrategia y elige objetivo. Las campañas concentran
    /// los ejércitos sobre un blanco en vez de dispersarlos por la frontera.
    pub(crate) fn strategy_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            let ku = k as u16;
            if !self.kingdoms[k].alive {
                continue;
            }
            let foes = self.foes_of(ku);
            {
                let c = &mut self.extra.camp[k];
                // Un general cauto recompone antes a sus tropas.
                let cauto = self.extra.dev.get(k).map_or(false, |d| !d.general.is_empty() && d.gen_trait == 1);
                c.morale += (50.0 - c.morale) * if cauto { 0.08 } else { 0.04 };
            }
            if foes.is_empty() {
                let c = &mut self.extra.camp[k];
                c.target = NONE;
                c.since = 0;
                c.strat = S_FRONT;
                continue;
            }
            if self.extra.player == Some(ku) {
                continue;
            }
            let enemy_vs: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && foes.contains(&self.villages[i].kingdom)).collect();
            let own_vs: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom == ku).collect();
            if enemy_vs.is_empty() || own_vs.is_empty() {
                continue;
            }
            let c = self.extra.camp[k].clone();
            let tgt_ok = c.target != NONE && self.villages[c.target as usize].alive && {
                let tk = self.villages[c.target as usize].kingdom;
                if c.strat == S_DEFEND { tk == ku } else { foes.contains(&tk) }
            };
            let stale = c.since == 0 || now.wrapping_sub(c.since) > 1600;
            if !stale && (tgt_ok || c.strat == S_FRONT) {
                // La guerrilla quema campos y siembra miedo en su objetivo.
                if c.strat == S_RAID && tgt_ok && self.rng.f32() < 0.6 {
                    let t = c.target as usize;
                    self.villages[t].food *= 0.9;
                    let h = &mut self.extra.vil[t].happiness;
                    *h = (*h - 3.0).max(0.0);
                }
                continue;
            }
            let own_power = self.kingdoms[k].power.max(1.0);
            let foe_power: f32 = foes.iter().map(|&f| self.kingdoms[f as usize].power).sum::<f32>().max(1.0);
            let r = own_power / foe_power;
            let mut w = [1.0f32, 2.0, 2.0, 1.0, 1.0];
            match self.extra.kin[k].character {
                0 | 3 => {
                    w[2] += 2.0;
                    w[3] += 1.0;
                }
                2 => w[0] += 2.0,
                _ => {
                    w[4] += 1.0;
                    w[0] += 1.0;
                }
            }
            match self.extra.kin[k].leader_trait {
                0 => w[2] += 2.0,
                1 => w[3] += 1.0,
                3 => w[0] += 1.0,
                4 => w[2] += 1.0,
                _ => {}
            }
            if r > 1.4 {
                w[2] += 2.0;
                w[3] += 2.0;
                w[0] = 0.2;
            } else if r < 0.7 {
                w[0] += 3.0;
                w[4] += 2.0;
                w[2] = 0.3;
                w[3] = 0.3;
            }
            let total: f32 = w.iter().sum();
            let mut roll = self.rng.f32() * total;
            let mut strat = S_FRONT;
            for (i, &x) in w.iter().enumerate() {
                if roll < x {
                    strat = i as u8;
                    break;
                }
                roll -= x;
            }
            // Distancia de cada pueblo enemigo a nuestras tierras.
            let dmin = |e: usize| -> f32 {
                let ev = &self.villages[e];
                own_vs.iter().map(|&o| ((self.villages[o].x - ev.x).powi(2) + (self.villages[o].y - ev.y).powi(2)).sqrt()).fold(f32::MAX, f32::min)
            };
            let mut target = NONE;
            match strat {
                S_BLITZ => {
                    let mut best = (0.0f32, NONE);
                    for &e in &enemy_vs {
                        let d = dmin(e);
                        if d > 90.0 {
                            continue;
                        }
                        let score = self.villages[e].pop as f32 * (1.0 + self.villages[e].age as f32) / (10.0 + d);
                        if score > best.0 {
                            best = (score, e as u16);
                        }
                    }
                    target = best.1;
                }
                S_CAPITAL => {
                    let mut best = (f32::MAX, NONE);
                    for &f in &foes {
                        let cap = self.kingdoms[f as usize].capital;
                        if cap != NONE && self.villages[cap as usize].alive {
                            let d = dmin(cap as usize);
                            if d < best.0 && d < 150.0 {
                                best = (d, cap);
                            }
                        }
                    }
                    target = best.1;
                }
                S_RAID => {
                    let mut best = (0.0f32, NONE);
                    for &e in &enemy_vs {
                        let d = dmin(e);
                        if d > 70.0 {
                            continue;
                        }
                        let score = (self.villages[e].food + 5.0) / (10.0 + d);
                        if score > best.0 {
                            best = (score, e as u16);
                        }
                    }
                    target = best.1;
                }
                S_DEFEND => {
                    // El pueblo propio más expuesto: el más cercano a una aldea enemiga.
                    let mut best = (f32::MAX, NONE);
                    for &o in &own_vs {
                        let d = enemy_vs.iter().map(|&e| ((self.villages[o].x - self.villages[e].x).powi(2) + (self.villages[o].y - self.villages[e].y).powi(2)).sqrt()).fold(f32::MAX, f32::min);
                        if d < best.0 {
                            best = (d, o as u16);
                        }
                    }
                    target = best.1;
                }
                _ => {}
            }
            if target == NONE && strat != S_FRONT {
                strat = S_FRONT;
            }
            let changed = c.strat != strat;
            {
                let cm = &mut self.extra.camp[k];
                cm.strat = strat;
                cm.target = target;
                cm.since = now.max(1);
            }
            if changed && strat != S_FRONT && now.wrapping_sub(self.extra.camp[k].last_msg) > 1500 {
                self.extra.camp[k].last_msg = now;
                let other = if strat == S_DEFEND || target == NONE { foes[0] } else { self.villages[target as usize].kingdom };
                self.event(EV_CONFLICT, ku as u32, (10 + strat as u32) | (other as u32) << 8);
            }
        }
    }

    /// Una aldea cae: se hunde la moral del perdedor, sube la del vencedor y una batalla grande queda en la crónica.
    pub(crate) fn on_conquest(&mut self, v: usize, old: u16, by: u16, attackers: u32, was_capital: bool) {
        if let Some(c) = self.extra.camp.get_mut(old as usize) {
            c.morale = (c.morale - if was_capital { 40.0 } else { 14.0 }).max(0.0);
        }
        if let Some(c) = self.extra.camp.get_mut(by as usize) {
            c.morale = (c.morale + 8.0).min(100.0);
            // Victoria: la campaña pasa ya a otro objetivo.
            c.since = 0;
        }
        self.general_battle(v, old, by, was_capital);
        if attackers >= 12 || was_capital {
            let (bx, by_) = (self.villages[v].x as u16, self.villages[v].y as u16);
            self.add_ruin(bx.saturating_add(2), by_.saturating_add(2), 1);
        }
        if attackers >= 12 || was_capital {
            let now = self.tick as u32;
            if now.wrapping_sub(self.extra.camp[by as usize].last_msg) > 400 {
                self.extra.camp[by as usize].last_msg = now;
                self.event(EV_CONFLICT, v as u32, 9 | (old as u32) << 8 | (by as u32) << 16 | (was_capital as u32) << 24);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Guerra de un reino: estrategia (0-4), objetivo (-1 ninguno), moral y si está en guerra.
    pub fn kingdom_war(&self, id: u32) -> Vec<f32> {
        let k = id as u16;
        let at_war = self.wars.iter().any(|w| w.0 == k || w.1 == k);
        match self.extra.camp.get(id as usize) {
            Some(c) => vec![c.strat as f32, if c.target == NONE { -1.0 } else { c.target as f32 }, c.morale, if at_war { 1.0 } else { 0.0 }],
            None => Vec::new(),
        }
    }
}
