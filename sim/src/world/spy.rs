use super::conflict::R_ATTACK;
use super::extra::*;
use super::*;

const EV_CONFLICT: u32 = 17;
/// Motivos nuevos del aviso de conflicto.
pub(crate) const R_SPY_CAUGHT: u8 = 15;
pub(crate) const R_FALSE_FLAG: u8 = 20;
pub(crate) const R_SABOTAGE: u8 = 21;

impl World {
    /// Aldea de `k` más cercana a un punto.
    fn village_of_near(&self, k: u16, x: f32, y: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, v) in self.villages.iter().enumerate() {
            if v.alive && v.kingdom == k {
                let d = (v.x - x).powi(2) + (v.y - y).powi(2);
                if best.map_or(true, |(_, b)| d < b) {
                    best = Some((i, d));
                }
            }
        }
        best.map(|b| b.0)
    }

    /// Cada 100 ticks: las redes de espías crecen y actúan contra los rivales; los atentados de falsa bandera acaban descubriéndose.
    pub(crate) fn spy_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let mult = match self.extra.kin[k].character {
                1 => 1.3,
                0 => 1.15,
                2 => 0.7,
                _ => 1.0,
            } * if self.extra.kin[k].leader_trait == 1 { 1.2 } else { 1.0 };
            let pop = self.kingdoms[k].pop as f32;
            let s = &mut self.extra.dev[k].spies;
            *s = (*s + pop.sqrt() * 0.012 * mult - *s * 0.012).clamp(0.0, 100.0);
        }
        // Operaciones: cada reino contra sus vecinos, más si hay rencor o guerra.
        let pairs = self.contacts.clone();
        for (x, y) in pairs {
            for (a, b) in [(x, y), (y, x)] {
                if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive {
                    continue;
                }
                let sa = self.extra.dev[a as usize].spies;
                if sa < 8.0 || now.wrapping_sub(self.extra.dev[a as usize].last_spy) < 500 {
                    continue;
                }
                let war = self.at_war(a, b);
                let g = self.grief_of(a, b);
                let p = 0.005 * (sa / 20.0) * (1.0 + g / 50.0) * if war { 2.5 } else { 1.0 } * if self.in_truce(a, b, now) { 0.3 } else { 1.0 };
                if self.rng.f32() >= p {
                    continue;
                }
                self.extra.dev[a as usize].last_spy = now;
                self.covert_op(a, b, war);
            }
        }
        // Falsas banderas: con el tiempo se descubre quién fue de verdad.
        self.extra.covert.retain(|c| now.wrapping_sub(c.tick) <= 5000);
        let mut revealed: Vec<Covert> = Vec::new();
        for i in 0..self.extra.covert.len() {
            let c = self.extra.covert[i].clone();
            if now.wrapping_sub(c.tick) < 400 || !self.kingdoms[c.victim as usize].alive {
                continue;
            }
            let sv = self.extra.dev[c.victim as usize].spies;
            let sa = self.extra.dev[c.author as usize].spies;
            let p = 0.1 * sv / (sv + sa + 15.0);
            if self.rng.f32() < p {
                revealed.push(c);
            }
        }
        for c in revealed {
            self.extra.covert.retain(|o| !(o.victim == c.victim && o.tick == c.tick));
            // El acusado queda exculpado y el rencor cae sobre el verdadero autor.
            if let Some(g) = self.extra.grief.iter_mut().find(|g| g.0 == c.victim && g.1 == c.accused) {
                g.2 *= 0.2;
            }
            self.add_grief(c.victim, c.author, 70.0, R_ATTACK);
            self.add_trust(c.victim, c.author, -30.0);
            self.add_trust(c.victim, c.accused, 15.0);
            self.event(EV_CONFLICT, c.victim as u32, R_FALSE_FLAG as u32 | (c.accused as u32) << 8 | (c.author as u32) << 16);
            let text = format!(
                "Se descubre que el atentado contra {} lo planeó {}, no {}",
                self.kingdoms[c.victim as usize].name, self.kingdoms[c.author as usize].name, self.kingdoms[c.accused as usize].name
            );
            self.chron(3, text);
        }
    }

    /// Una operación de `a` contra `b`: sabotaje, soborno, robo de técnica o atentado de falsa bandera.
    fn covert_op(&mut self, a: u16, b: u16, war: bool) {
        let now = self.tick as u32;
        let (sa, sb) = (self.extra.dev[a as usize].spies, self.extra.dev[b as usize].spies);
        let Some(av) = self.villages.iter().find(|v| v.alive && v.kingdom == a).map(|v| (v.x, v.y)) else { return };
        let Some(target) = self.village_of_near(b, av.0, av.1) else { return };
        let roll = self.rng.f32();
        let mut done = false;
        if roll < 0.35 {
            // Sabotaje: casas y comida.
            self.demolish_house(target);
            self.villages[target].food *= 0.8;
            done = true;
        } else if roll < 0.6 {
            // Soborno y propaganda: el pueblo se agita y el gobernante pierde crédito.
            let h = &mut self.extra.vil[target].happiness;
            *h = (*h - 14.0).max(0.0);
            let e = &mut self.extra.kin[b as usize];
            e.legit = (e.legit - 5.0).max(0.0);
            e.uprising = (e.uprising + 4.0).min(99.0);
            done = true;
        } else if roll < 0.88 {
            // Robo de secretos: copia parte de lo que el otro sabe de más.
            let mut best = (0.0f32, 0usize);
            for t in 0..TECHS {
                let gap = self.extra.dev[b as usize].tech[t] - self.extra.dev[a as usize].tech[t];
                if gap > best.0 {
                    best = (gap, t);
                }
            }
            if best.0 > 0.3 {
                self.extra.dev[a as usize].tech[best.1] += best.0 * 0.3;
                done = true;
            }
        } else if !war {
            // Falsa bandera: un atentado que se atribuye a un tercero vecino de la víctima.
            let thirds: Vec<u16> = self.contacts.iter().filter_map(|&(p, q)| if p == b && q != a { Some(q) } else if q == b && p != a { Some(p) } else { None }).collect();
            if !thirds.is_empty() {
                let c = thirds[self.rng.range(thirds.len() as u32) as usize];
                if self.kingdoms[c as usize].alive && !self.at_war(b, c) && !self.in_truce(b, c, now) {
                    self.demolish_house(target);
                    self.demolish_house(target);
                    self.extra.vil[target].happiness = (self.extra.vil[target].happiness - 15.0).max(0.0);
                    self.villages[target].food *= 0.6;
                    self.add_grief(b, c, 85.0, R_ATTACK);
                    self.add_trust(b, c, -35.0);
                    self.extra.covert.push(Covert { victim: b, accused: c, author: a, tick: now });
                    self.event(EV_CONFLICT, b as u32, 3 | (c as u32) << 8);
                    return;
                }
            }
        }
        if !done {
            return;
        }
        // ¿La descubren? Más cuanto mejor es el contraespionaje.
        let pdet = (sb / (sa + sb + 20.0)) * 0.9;
        if self.rng.f32() < pdet {
            self.add_grief(b, a, 22.0, R_SABOTAGE);
            self.add_trust(b, a, -18.0);
            self.event(EV_CONFLICT, b as u32, R_SPY_CAUGHT as u32 | (a as u32) << 8);
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Operaciones encubiertas aún sin descubrir.
    pub fn covert_count(&self) -> u32 {
        self.extra.covert.len() as u32
    }
}
