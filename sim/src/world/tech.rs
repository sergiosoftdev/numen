use super::extra::*;
use super::*;

const EV_TECH: u32 = 18;
const EV_CULTURE: u32 = 20;
pub(crate) const TECH_NAMES: [&str; TECHS] = ["Agricultura", "Metalurgia", "Navegación", "Pólvora", "Imprenta", "Aviación", "Energía atómica", "Espacial"];

impl World {
    pub(crate) fn tech_lvl(&self, k: u16, t: usize) -> u8 {
        self.extra.dev.get(k as usize).map_or(0, |d| d.tech[t].floor().clamp(0.0, 5.0) as u8)
    }

    /// Pares de reinos que se tocan (frontera o ruta comercial) y si comercian de verdad.
    fn tech_links(&self) -> Vec<(u16, u16, bool)> {
        let mut out: Vec<(u16, u16, bool)> = Vec::new();
        for &(a, b) in &self.contacts {
            let trade = self.has_treaty(1, a, b, false) || self.has_treaty(2, a, b, false);
            out.push((a, b, trade));
        }
        let cross = |a: usize, b: usize, out: &mut Vec<(u16, u16, bool)>| {
            let (ka, kb) = (self.villages[a].kingdom, self.villages[b].kingdom);
            if ka != kb && !self.at_war(ka, kb) && !out.iter().any(|o| (o.0 == ka && o.1 == kb) || (o.0 == kb && o.1 == ka)) {
                out.push((ka, kb, true));
            }
        };
        for l in self.extra.seas.iter() {
            cross(l.a as usize, l.b as usize, &mut out);
        }
        for l in self.extra.links.iter() {
            cross(l.a as usize, l.b as usize, &mut out);
        }
        out
    }

    pub(crate) fn tech_links_pub(&self) -> Vec<(u16, u16, bool)> {
        self.tech_links()
    }

    /// Cada 100 ticks: los reinos investigan según su tamaño y carácter; la técnica se contagia por comercio y frontera.
    pub(crate) fn tech_tick(&mut self) {
        self.ensure_extra();
        let nk = self.kingdoms.len();
        let before: Vec<[u8; TECHS]> = (0..nk).map(|k| core::array::from_fn(|t| self.tech_lvl(k as u16, t))).collect();
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let pop = self.kingdoms[k].pop as f32;
            let mut rate = pop.sqrt() * 0.0026;
            if self.extra.kin[k].leader_trait == 1 {
                rate *= 1.35;
            }
            let print = self.tech_lvl(k as u16, 4) as f32;
            rate *= 1.0 + 0.18 * print;
            if self.dogma_of(k as u16) == 4 {
                rate *= 1.1;
            }
            if self.extra.dev[k].crisis_until > self.tick as u32 {
                rate *= 0.8;
            }
            // Las universidades (bibliotecas) aceleran el saber.
            rate *= 1.0 + 0.06 * self.libraries_of(k as u16).min(6) as f32;
            // En guerra se invierte en armas y no en ciencia; en bancarrota casi nada.
            if self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k) {
                rate *= 0.85;
            }
            if self.extra.kin[k].bankrupt_until > self.tick as u32 {
                rate *= 0.4;
            }
            let mut w = [1.0f32; TECHS];
            match self.extra.kin[k].character {
                0 => {
                    w[1] += 1.0;
                    w[3] += 1.5;
                    w[5] += 1.0;
                    w[6] += 0.5;
                }
                1 => {
                    w[2] += 1.0;
                    w[4] += 1.0;
                }
                2 => w[0] += 1.5,
                _ => {
                    w[2] += 1.0;
                    w[1] += 0.5;
                    w[5] += 0.5;
                }
            }
            // Prerrequisitos: sin hierro no hay pólvora y sin tierra fértil no hay imprenta.
            if self.tech_lvl(k as u16, 1) < 2 {
                w[3] = 0.0;
            }
            if self.tech_lvl(k as u16, 0) < 1 {
                w[4] = 0.0;
            }
            // Aviación: hace falta artillería y acero; la energía atómica exige aviación y mucha ciencia.
            if self.tech_lvl(k as u16, 3) < 3 || self.tech_lvl(k as u16, 1) < 3 {
                w[5] = 0.0;
            }
            if self.tech_lvl(k as u16, 5) < 2 || self.tech_lvl(k as u16, 4) < 3 {
                w[6] = 0.0;
            }
            if self.tech_lvl(k as u16, 6) < 2 || self.tech_lvl(k as u16, 5) < 3 {
                w[7] = 0.0;
            }
            // Foco de investigación elegido por el jugador.
            let focus = self.extra.dev[k].focus as usize;
            if focus < TECHS && w[focus] > 0.0 {
                w[focus] *= 4.0;
            }
            let sum: f32 = w.iter().sum();
            for t in 0..TECHS {
                let lvl = self.extra.dev[k].tech[t];
                let dt = rate * w[t] / sum / (1.0 + 1.2 * lvl.floor());
                self.extra.dev[k].tech[t] = (lvl + dt).min(5.0);
            }
        }
        // Difusión: lo que sabe el vecino adelantado se aprende, más deprisa con comercio y con imprenta.
        let links = self.tech_links();
        for (a, b, trade) in links {
            for (x, y) in [(a as usize, b as usize), (b as usize, a as usize)] {
                if !self.kingdoms[x].alive || !self.kingdoms[y].alive {
                    continue;
                }
                let k = if trade { 0.035 } else { 0.01 } * (1.0 + 0.2 * self.tech_lvl(x as u16, 4) as f32);
                for t in 0..TECHS {
                    let gap = self.extra.dev[y].tech[t] - self.extra.dev[x].tech[t];
                    if gap > 0.25 {
                        // La pólvora no se aprende sin metalurgia.
                        if (t == 3 && self.tech_lvl(x as u16, 1) < 2) || (t == 5 && (self.tech_lvl(x as u16, 3) < 3 || self.tech_lvl(x as u16, 1) < 3)) || (t == 6 && (self.tech_lvl(x as u16, 5) < 2 || self.tech_lvl(x as u16, 4) < 3)) || (t == 7 && (self.tech_lvl(x as u16, 6) < 2 || self.tech_lvl(x as u16, 5) < 3)) {
                            continue;
                        }
                        self.extra.dev[x].tech[t] += gap * k;
                    }
                }
            }
        }
        // Avisos de nivel nuevo y primeros del mundo.
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            for t in 0..TECHS {
                let now = self.tech_lvl(k as u16, t);
                if now > before[k][t] {
                    let first = now > self.extra.tech_best[t];
                    if first {
                        self.extra.tech_best[t] = now;
                        let text = format!("{} es el primer reino en alcanzar {} nivel {now}", self.kingdoms[k].name, TECH_NAMES[t].to_lowercase());
                        self.chron(1, text);
                    }
                    if first || now >= 2 {
                        self.event(EV_TECH, k as u32, t as u32 | (now as u32) << 4 | (first as u32) << 8);
                    }
                }
            }
        }
        self.era_tick();
    }

    /// Una conquista enseña al vencedor lo que sabía el vencido.
    pub(crate) fn tech_loot(&mut self, by: u16, old: u16) {
        let (b, o) = (by as usize, old as usize);
        if b >= self.extra.dev.len() || o >= self.extra.dev.len() {
            return;
        }
        for t in 0..TECHS {
            let gap = self.extra.dev[o].tech[t] - self.extra.dev[b].tech[t];
            if gap > 0.0 {
                self.extra.dev[b].tech[t] += gap * 0.12;
            }
        }
    }

    /// Cultura de un reino: se crea al ver el reino por primera vez o hereda la de su capital si se independizó.
    pub(crate) fn kcult(&mut self, k: u16) -> u16 {
        let ku = k as usize;
        if ku >= self.extra.dev.len() {
            return NO_CULT;
        }
        let c = self.extra.dev[ku].culture;
        if c != NO_CULT {
            return c;
        }
        let cap = self.kingdoms[ku].capital;
        let inherited = if cap != NONE { self.extra.vdev.get(cap as usize).map_or(NO_CULT, |d| d.culture) } else { NO_CULT };
        let c = if inherited != NO_CULT {
            inherited
        } else {
            self.extra.cultures.push(Culture { name: self.kingdoms[ku].name.clone(), born: self.tick as u32 });
            (self.extra.cultures.len() - 1) as u16
        };
        self.extra.dev[ku].culture = c;
        c
    }

    /// Asimilación, resistencia y fusión de culturas.
    pub(crate) fn culture_tick(&mut self) {
        self.ensure_extra();
        let tick = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if self.kingdoms[k].alive {
                self.kcult(k as u16);
            }
        }
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let k = self.villages[v].kingdom;
            let kc = self.kcult(k);
            if self.extra.vdev[v].culture == NO_CULT {
                self.extra.vdev[v].culture = kc;
                continue;
            }
            if self.extra.vdev[v].culture == kc {
                self.extra.vdev[v].assim = 0.0;
                continue;
            }
            let print = self.tech_lvl(k, 4) as f32;
            let h = self.extra.vil[v].happiness;
            let rate = 0.010 * (1.0 + 0.15 * print) * (h / 70.0).clamp(0.2, 1.5);
            let d = &mut self.extra.vdev[v];
            d.assim += rate;
            if d.assim >= 1.0 {
                d.culture = kc;
                d.assim = 0.0;
            }
        }
        // Fusión: si un reino tiene muchas aldeas de otra cultura durante un tiempo, nace una cultura mixta.
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.kingdoms[k].villages < 6 {
                continue;
            }
            let kc = self.extra.dev[k].culture;
            let mut count: Vec<(u16, u32)> = Vec::new();
            let mut total = 0u32;
            for v in 0..self.villages.len() {
                if !self.villages[v].alive || self.villages[v].kingdom as usize != k {
                    continue;
                }
                total += 1;
                let c = self.extra.vdev[v].culture;
                if c != kc && c != NO_CULT {
                    match count.iter_mut().find(|x| x.0 == c) {
                        Some(x) => x.1 += 1,
                        None => count.push((c, 1)),
                    }
                }
            }
            let Some(&(c2, n2)) = count.iter().max_by_key(|x| x.1) else {
                self.extra.dev[k].mix_since = 0;
                continue;
            };
            if (n2 as f32) < total as f32 * 0.35 {
                self.extra.dev[k].mix_since = 0;
                continue;
            }
            if self.extra.dev[k].mix_since == 0 {
                self.extra.dev[k].mix_since = tick.max(1);
            }
            if tick.wrapping_sub(self.extra.dev[k].mix_since) < 3000 || self.extra.cultures.len() > 400 {
                continue;
            }
            let first = |s: &str| s.split('-').next().unwrap_or(s).to_string();
            let name = format!("{}-{}", first(&self.extra.cultures[kc as usize].name), first(&self.extra.cultures[c2 as usize].name));
            let nc = match self.extra.cultures.iter().position(|c| c.name == name) {
                Some(i) => i as u16,
                None => {
                    self.extra.cultures.push(Culture { name: name.clone(), born: tick });
                    (self.extra.cultures.len() - 1) as u16
                }
            };
            for v in 0..self.villages.len() {
                if self.villages[v].alive && self.villages[v].kingdom as usize == k {
                    let c = self.extra.vdev[v].culture;
                    if c == kc || c == c2 {
                        self.extra.vdev[v].culture = nc;
                        self.extra.vdev[v].assim = 0.0;
                    }
                }
            }
            self.extra.dev[k].culture = nc;
            self.extra.dev[k].mix_since = 0;
            self.event(EV_CULTURE, k as u32, nc as u32);
            self.chron(2, format!("En {} nace una cultura mestiza: {name}", self.kingdoms[k].name));
        }
    }

    /// Fricción cultural de una aldea (0 si comparte cultura con su reino, hasta 1 si es ajena y nada asimilada).
    pub(crate) fn culture_friction(&self, v: usize) -> f32 {
        let Some(d) = self.extra.vdev.get(v) else { return 0.0 };
        let kc = self.extra.dev.get(self.villages[v].kingdom as usize).map_or(NO_CULT, |k| k.culture);
        if d.culture == NO_CULT || kc == NO_CULT || d.culture == kc {
            0.0
        } else {
            1.0 - d.assim.min(1.0)
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Técnicas del reino (5 niveles con decimales), espías, flota, cultura (-1 sin asignar), cuarentena y bloqueo (0/1).
    pub fn kingdom_dev(&self, id: u32) -> Vec<f32> {
        let now = self.tick as u32;
        match self.extra.dev.get(id as usize) {
            Some(d) => {
                let mut out: Vec<f32> = d.tech.to_vec();
                out.extend_from_slice(&[
                    d.spies,
                    d.fleet,
                    if d.culture == NO_CULT { -1.0 } else { d.culture as f32 },
                    (d.quarantine_until > now) as u32 as f32,
                    (d.blockade_until > now) as u32 as f32,
                ]);
                out
            }
            None => Vec::new(),
        }
    }

    pub fn tech_name(&self, t: u32) -> String {
        TECH_NAMES.get(t as usize).map_or(String::new(), |s| s.to_string())
    }

    pub fn culture_name(&self, id: u32) -> String {
        self.extra.cultures.get(id as usize).map_or(String::new(), |c| c.name.clone())
    }

    /// Cultura de una aldea (-1 sin asignar), asimilación (0 a 1) y nivel de murallas.
    pub fn village_dev(&self, id: u32) -> Vec<f32> {
        match self.extra.vdev.get(id as usize) {
            Some(d) => vec![if d.culture == NO_CULT { -1.0 } else { d.culture as f32 }, d.assim, d.walls as f32, d.fish, d.game],
            None => Vec::new(),
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Estilo de construcción del reino (0 mediterráneo, 1 nórdico, 2 eslavo, 3 atlántico), según su país.
    pub fn kingdom_style(&self, id: u32) -> u32 {
        self.kingdoms.get(id as usize).map_or(3, |k| crate::names::style_of(&k.name) as u32)
    }
}
