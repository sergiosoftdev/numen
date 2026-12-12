use super::extra::*;
use super::*;

const EV_CONFLICT: u32 = 17;
/// Puntos de agravio que hacen falta para declarar una guerra.
const WAR_GRIEF: f32 = 100.0;
/// Motivos: 1 embargo, 2 aranceles, 3 atentado, 4 religión, 5 ambición, 6 impago, 7 capitulación, 8 alianza.
pub(crate) const R_EMBARGO: u8 = 1;
pub(crate) const R_TARIFF: u8 = 2;
pub(crate) const R_ATTACK: u8 = 3;
pub(crate) const R_FAITH: u8 = 4;
pub(crate) const R_AMBITION: u8 = 5;
pub(crate) const R_DEFAULT: u8 = 6;

impl World {
    pub(crate) fn grief_of(&self, a: u16, b: u16) -> f32 {
        self.extra.grief.iter().find(|g| g.0 == a && g.1 == b).map_or(0.0, |g| g.2)
    }

    pub(crate) fn add_grief(&mut self, a: u16, b: u16, d: f32, reason: u8) {
        // Un dogma pacifista modera la agresividad por ambición y fe.
        let d = if d > 0.0 && matches!(reason, R_AMBITION | R_FAITH) && self.dogma_of(a) == 0 { d * 0.7 } else { d };
        if let Some(g) = self.extra.grief.iter_mut().find(|g| g.0 == a && g.1 == b) {
            g.2 = (g.2 + d).clamp(0.0, 250.0);
            if d >= 1.5 || reason == R_ATTACK {
                g.3 = reason;
            }
        } else if d > 0.0 {
            self.extra.grief.push((a, b, d, reason));
        }
    }

    /// Una guerra solo acaba cuando uno de los bandos queda aplastado (todo o nada) o tras un larguísimo empate.
    pub(crate) fn war_end_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let mut ended: Vec<(usize, Option<(u16, u16)>)> = Vec::new();
        for (idx, &(a, b, start)) in self.wars.iter().enumerate() {
            if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive {
                ended.push((idx, None));
                continue;
            }
            let dur = now.wrapping_sub(start);
            let (a0, b0) = self.extra.war_info.iter().find(|w| w.0 == a && w.1 == b).map_or((self.kingdoms[a as usize].villages as u16, self.kingdoms[b as usize].villages as u16), |w| (w.2, w.3));
            let lost = |k: u16, v0: u16| -> bool {
                let cur = self.kingdoms[k as usize].villages as f32;
                let fell = self.extra.cap_fell.get(k as usize).map_or(false, |&t| t >= start && t != 0);
                dur > 300 && (cur <= (v0 as f32 * 0.55).floor() || fell || self.extra.camp.get(k as usize).map_or(false, |c| c.morale < 6.0) || (dur > 600 && self.soldiers_of(k) == 0))
            };
            let (la, lb) = (lost(a, a0), lost(b, b0));
            if la != lb {
                let (win, lose) = if lb { (a, b) } else { (b, a) };
                ended.push((idx, Some((win, lose))));
            } else if dur > 9_000 || (la && lb) {
                ended.push((idx, None));
            } else if dur > 2_500 && !self.can_wage(a, b) && !self.can_wage(b, a) {
                // Sin frente posible (otro continente y sin flota ni aviación): se firma el armisticio.
                ended.push((idx, None));
            }
        }
        for (idx, res) in ended.into_iter().rev() {
            let (wa, wb, wstart) = self.wars[idx];
            self.end_war(idx);
            self.chron_war_end(res, wa, wb, wstart);
            if let Some((win, lose)) = res {
                self.capitulate(win, lose);
            }
        }
    }

    /// El perdedor capitula: pierde parte de sus pueblos fronterizos, queda humillado y su pueblo se agita.
    fn capitulate(&mut self, win: u16, lose: u16) {
        let now = self.tick as u32;
        self.truces.retain(|t| !((t.0 == win && t.1 == lose) || (t.0 == lose && t.1 == win)));
        self.truces.push((win, lose, now + 6000));
        self.event(EV_CONFLICT, lose as u32, 7 | (win as u32) << 8);
        let cap = self.kingdoms[lose as usize].capital;
        let mut cands: Vec<(usize, f32)> = Vec::new();
        for (i, v) in self.villages.iter().enumerate() {
            if !v.alive || v.kingdom != lose || i as u16 == cap {
                continue;
            }
            // Cuanto más cerca de las tierras del vencedor, antes se pierde.
            let d = self
                .villages
                .iter()
                .filter(|o| o.alive && o.kingdom == win)
                .map(|o| (o.x - v.x).powi(2) + (o.y - v.y).powi(2))
                .fold(f32::MAX, f32::min);
            cands.push((i, d));
        }
        cands.sort_by(|a, b| a.1.total_cmp(&b.1));
        let take = ((cands.len() as f32) * 0.3).ceil() as usize;
        for &(i, _) in cands.iter().take(take) {
            self.villages[i].kingdom = win;
            self.villages[i].capture_cd = 2400;
            self.extra.vil[i].conquered = now.max(1);
            self.extra.vil[i].happiness = (self.extra.vil[i].happiness - 6.0).max(0.0);
        }
        for i in 0..self.villages.len() {
            if self.villages[i].alive && self.villages[i].kingdom == lose {
                self.extra.vil[i].happiness = (self.extra.vil[i].happiness - 6.0).max(0.0);
            }
        }
        let e = &mut self.extra.kin[lose as usize];
        e.legit = (e.legit - 30.0).max(0.0);
        e.uprising = (e.uprising + 10.0).min(99.0);
        self.update_kingdoms();
        self.rebuild_buffers();
    }

    /// Una guerra declarada arrastra a los aliados de cada bando: así nacen las guerras grandes.
    fn call_allies(&mut self, a: u16, b: u16) {
        let now = self.tick as u32;
        let n = self.kingdoms.len() as u16;
        let mut joined = 0;
        for c in 0..n {
            if c == a || c == b || !self.kingdoms[c as usize].alive || joined >= 6 {
                continue;
            }
            // Alianza militar (6): defensa mutua casi segura; unión aduanera (2): probable; libre comercio (1): a veces.
            let ally_a = self.has_treaty(6, c, a, false) || self.has_treaty(2, c, a, false) || (self.has_treaty(1, c, a, false) && self.rng.f32() < 0.35);
            let ally_b = self.has_treaty(6, c, b, false) || self.has_treaty(2, c, b, false) || (self.has_treaty(1, c, b, false) && self.rng.f32() < 0.35);
            let (side, foe) = match (ally_a, ally_b) {
                (true, false) => (a, b),
                (false, true) => (b, a),
                _ => continue,
            };
            let bound = self.has_treaty(6, c, side, false);
            if self.at_war(c, foe) || self.in_truce(c, foe, now) || (!bound && self.rng.f32() > 0.8) || self.kingdoms[c as usize].power < 30.0 {
                continue;
            }
            let _ = side;
            if !self.can_wage(c, foe) {
                continue;
            }
            self.declare_plain(c, foe);
            self.event(EV_CONFLICT, c as u32, 8 | (foe as u32) << 8);
            joined += 1;
        }
    }

    /// ¿Hay frente entre dos reinos? Comparten continente, o el atacante puede llegar por mar o por aire.
    pub(crate) fn can_wage(&self, a: u16, b: u16) -> bool {
        let conts: std::collections::HashSet<u8> = self.villages.iter().filter(|v| v.alive && v.kingdom == a).map(|v| self.cont_at(v.x, v.y)).collect();
        if self.villages.iter().any(|v| v.alive && v.kingdom == b && (self.cont_at(v.x, v.y) == 0 || conts.contains(&self.cont_at(v.x, v.y)))) {
            return true;
        }
        self.tech_lvl(a, 5) >= 1 || (self.tech_lvl(a, 2) >= 2 && self.extra.dev.get(a as usize).map_or(false, |d| d.fleet > 3.0))
    }

    /// Declaración sin arrastrar aliados (la usan quienes ya se unen a una guerra).
    fn declare_plain(&mut self, a: u16, b: u16) {
        self.declare(a, b);
    }

    /// Agravios: embargos, aranceles, ofensas y rivalidad los alimentan; al llegar a 100 estalla la guerra.
    pub(crate) fn conflict_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let pairs = self.contacts.clone();
        for (x, y) in pairs {
            for (a, b) in [(x, y), (y, x)] {
                if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive || self.at_war(a, b) {
                    continue;
                }
                // Lo que b le hace a a.
                if self.extra.treaties.iter().any(|t| t.kind == 3 && t.a == b && t.b == a) {
                    self.add_grief(a, b, 5.0, R_EMBARGO);
                }
                if self.extra.treaties.iter().any(|t| t.kind == 4 && t.a == b && t.b == a) {
                    self.add_grief(a, b, 2.0, R_TARIFF);
                }
                if self.extra.kin[a as usize].religion != self.extra.kin[b as usize].religion {
                    self.add_grief(a, b, if self.dogma_of(a) == 1 { 0.7 } else { 0.4 }, R_FAITH);
                }
                // Ambición: el fuerte mira con hambre al débil.
                let (pa, pb) = (self.kingdoms[a as usize].power, self.kingdoms[b as usize].power);
                if pa > pb * 1.4 && pa > 60.0 {
                    let greed = match self.extra.kin[a as usize].character {
                        0 | 3 => 1.4,
                        1 => 0.4,
                        _ => 0.7,
                    };
                    self.add_grief(a, b, greed, R_AMBITION);
                }
            }
        }
        // Atentados: un incidente sangriento en la frontera que se atribuye al vecino.
        let pairs = self.contacts.clone();
        for (x, y) in pairs {
            let (victim, culprit) = if self.rng.f32() < 0.5 { (x, y) } else { (y, x) };
            if !self.kingdoms[victim as usize].alive || !self.kingdoms[culprit as usize].alive || self.at_war(victim, culprit) || self.in_truce(victim, culprit, now) {
                continue;
            }
            let tension = (self.grief_of(victim, culprit) / 60.0).min(2.0);
            if self.rng.f32() < 0.0006 * (1.0 + tension) {
                // Pueblo de la víctima más cercano al agresor.
                let cp = self.villages.iter().filter(|v| v.alive && v.kingdom == culprit).map(|v| (v.x, v.y)).next();
                let Some((cx, cy)) = cp else { continue };
                let mut best: Option<(usize, f32)> = None;
                for (i, v) in self.villages.iter().enumerate() {
                    if v.alive && v.kingdom == victim {
                        let d = (v.x - cx).powi(2) + (v.y - cy).powi(2);
                        if best.map_or(true, |(_, b)| d < b) {
                            best = Some((i, d));
                        }
                    }
                }
                if let Some((v, _)) = best {
                    self.demolish_house(v);
                    self.demolish_house(v);
                    self.extra.vil[v].happiness = (self.extra.vil[v].happiness - 15.0).max(0.0);
                    self.villages[v].food *= 0.6;
                    self.add_grief(victim, culprit, 85.0, R_ATTACK);
                    self.add_trust(victim, culprit, -35.0);
                    self.event(EV_CONFLICT, victim as u32, 3 | (culprit as u32) << 8);
                }
            }
        }
        // Se enfría el rencor con el tiempo.
        for g in self.extra.grief.iter_mut() {
            g.2 *= 0.985;
        }
        self.extra.grief.retain(|g| g.2 >= 1.0);
        // ¿Estalla alguna guerra? Hace falta motivo, que no haya tregua y un hueco entre guerras.
        let active = self.wars.len();
        let alive = self.kingdoms.iter().filter(|k| k.alive).count();
        if active >= (alive / 3).max(1) || now.wrapping_sub(self.extra.last_war) < 1200 {
            return;
        }
        let mut best: Option<(u16, u16, f32, u8)> = None;
        for &(a, b, g, r) in &self.extra.grief {
            if self.extra.player == Some(a) {
                continue;
            }
            if g < WAR_GRIEF * (2.0 - self.leader_war_mult(a as usize).min(1.6)) * 0.85 || self.at_war(a, b) || self.in_truce(a, b, now) {
                continue;
            }
            if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive {
                continue;
            }
            // Sin camino por tierra ni medios navales o aéreos, la guerra no tendría frente.
            if !self.can_wage(a, b) {
                continue;
            }
            // Nadie ataca a un gigante sin una causa muy fuerte.
            if self.kingdoms[b as usize].power > self.kingdoms[a as usize].power * 2.5 && r != R_ATTACK {
                continue;
            }
            // Un pacto de no agresión solo lo rompen los belicistas y tiranos con un rencor enorme.
            if self.has_treaty(5, a, b, false) {
                let ruthless = self.extra.kin[a as usize].character == 0 || self.extra.kin[a as usize].leader_trait == 4;
                if !(ruthless && g >= 140.0) {
                    continue;
                }
            }
            if best.map_or(true, |x| g > x.2) {
                best = Some((a, b, g, r));
            }
        }
        if let Some((a, b, _, r)) = best {
            self.extra.grief.retain(|g| !(g.0 == a && g.1 == b));
            if self.has_treaty(5, a, b, false) {
                self.break_pact(a, b);
            }
            self.name_war(a, b, r);
            self.declare(a, b);
            self.event(EV_CONFLICT, a as u32, r as u32 | (b as u32) << 8);
            self.call_allies(a, b);
        }
    }

    /// Movimientos de independencia: nacionalismos en reinos grandes y pueblos conquistados que se levantan.
    pub(crate) fn separatism_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.kingdoms[k].villages < 5 {
                continue;
            }
            let legit = self.extra.kin[k].legit;
            let size = (self.kingdoms[k].villages as f32 / 6.0).min(4.0);
            let p = 0.0012 * size * (1.3 - legit / 100.0).clamp(0.2, 1.3);
            if self.rng.f32() >= p {
                continue;
            }
            let cap = self.kingdoms[k].capital;
            let Some((cx, cy)) = (cap != NONE).then(|| (self.villages[cap as usize].x, self.villages[cap as usize].y)) else { continue };
            // La provincia más descontenta y lejana.
            let mut best: Option<(usize, f32)> = None;
            for (i, v) in self.villages.iter().enumerate() {
                if !v.alive || v.kingdom as usize != k || i as u16 == cap {
                    continue;
                }
                let h = self.extra.vil[i].happiness;
                let d = ((v.x - cx).powi(2) + (v.y - cy).powi(2)).sqrt();
                let score = (70.0 - h) + d * 0.3;
                if h < 58.0 && v.jobs[3] < 8 && best.map_or(true, |(_, s)| score > s) {
                    best = Some((i, score));
                }
            }
            if let Some((v, _)) = best {
                self.secede(v);
                return;
            }
        }
        // Pueblos conquistados hace poco que se rebelan contra el conquistador.
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let ex = &self.extra.vil[v];
            let since = now.wrapping_sub(ex.conquered);
            let k = self.villages[v].kingdom as usize;
            let foreign = self.culture_friction(v);
            if foreign > 0.5 && ex.happiness < 46.0 && self.kingdoms[k].villages >= 4 && self.kingdoms[k].capital as usize != v && self.villages[v].jobs[3] < 8 && self.rng.f32() < 0.0006 {
                self.secede(v);
                return;
            }
            let ex = &self.extra.vil[v];
            if ex.conquered != 0 && since > 200 && since < 6000 && ex.happiness < 38.0 && self.kingdoms[k].villages >= 3 && self.kingdoms[k].capital as usize != v && self.rng.f32() < 0.0005 {
                self.secede(v);
                return;
            }
        }
    }
}
