use super::*;

const EV_DISASTER: u32 = 15;
pub(crate) const EPI_NAMES: [&str; 5] = ["Peste negra", "Cólera", "Viruela", "Gripe", "Tifus"];

impl World {
    fn random_village(&mut self, min_pop: u32) -> Option<usize> {
        let cands: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].pop >= min_pop).collect();
        if cands.is_empty() {
            None
        } else {
            Some(cands[self.rng.range(cands.len() as u32) as usize])
        }
    }

    /// Sucesos externos: peste que viaja por las rutas, terremotos, vetas nuevas, langostas y cosechas excelentes.
    pub(crate) fn disasters_tick(&mut self) {
        self.ensure_extra();
        let tick = self.tick as u32;

        // Cada año (a mitad) se tiran los dados de los sucesos.
        if self.tick % (YEAR as u64) == 200 {
            if self.rng.f32() < 0.09 {
                if let Some(v) = self.random_village(40) {
                    if self.extra.vil[v].immune_until < tick && self.extra.vil[v].plague_until < tick {
                        self.infect(v, 0);
                    }
                }
            }
            if self.rng.f32() < 0.03 {
                if let Some(v) = self.random_village(60) {
                    self.earthquake(v);
                }
            }
            if self.rng.f32() < 0.08 {
                self.discover_vein();
            }
            if self.rng.f32() < 0.05 {
                if let Some(v) = self.random_village(30) {
                    self.locusts(v);
                }
            }
            if self.rng.f32() < 0.06 {
                if let Some(v) = self.random_village(30) {
                    self.bumper_harvest(v);
                }
            }
        }

        // Evolución de la epidemia: se contagia por carreteras y rutas marítimas y entre vecinos; las cuarentenas la frenan.
        let n = self.villages.len();
        let sick: Vec<usize> = (0..n).filter(|&i| self.villages[i].alive && self.extra.vil[i].plague_until > tick).collect();
        let sev = self.extra.epi_sev.max(0.5);
        // Aeropuertos: las epidemias saltan por avión entre ciudades de reinos con aviación.
        let airports: Vec<usize> = if sick.is_empty() { Vec::new() } else { self.houses.chunks_exact(4).filter(|c| c[3] == 9).map(|c| c[2] as usize).collect() };
        if !sick.is_empty() {
            for &s in &sick {
                let ks = self.villages[s].kingdom;
                let mut targets: Vec<(usize, bool)> = Vec::new();
                for l in self.extra.links.iter().chain(self.extra.seas.iter()) {
                    if l.a as usize == s {
                        targets.push((l.b as usize, true));
                    } else if l.b as usize == s {
                        targets.push((l.a as usize, true));
                    }
                }
                if !airports.is_empty() && self.villages[s].pop >= 150 && self.tech_lvl(ks, 5) >= 1 && self.rng.f32() < 0.03 * sev {
                    let u = airports[self.rng.range(airports.len() as u32) as usize];
                    if u != s && self.villages[u].alive && !self.quarantined(self.villages[u].kingdom) && !self.quarantined(ks) {
                        targets.push((u, true));
                    }
                }
                for u in 0..n {
                    if u != s && self.villages[u].alive && ((self.villages[u].x - self.villages[s].x).powi(2) + (self.villages[u].y - self.villages[s].y).powi(2)).sqrt() < 10.0 {
                        targets.push((u, false));
                    }
                }
                for (u, route) in targets {
                    if !(self.villages[u].alive && self.extra.vil[u].plague_until < tick && self.extra.vil[u].immune_until < tick) {
                        continue;
                    }
                    let ku = self.villages[u].kingdom;
                    let mut p = 0.03 * (0.6 + sev * 0.8);
                    if ku != ks && (self.quarantined(ks) || self.quarantined(ku)) {
                        p *= if route { 0.06 } else { 0.35 };
                    }
                    if self.rng.f32() < p {
                        self.infect(u, 1);
                    }
                }
                // La gente enferma está de mal humor.
                let ex = &mut self.extra.vil[s];
                ex.happiness = (ex.happiness - 0.8).max(0.0);
            }
        }
        self.quarantine_check(tick);
        self.vaccine_check(tick);
        // Cuando se acaban los enfermos, termina la epidemia y la gente queda inmune un tiempo.
        for i in 0..n {
            let ex = &mut self.extra.vil[i];
            if ex.plague_until != 0 && ex.plague_until <= tick {
                ex.plague_until = 0;
                ex.immune_until = tick + 12000;
            }
        }
        let any = (0..n).any(|i| self.villages[i].alive && self.extra.vil[i].plague_until > tick);
        if self.extra.plague_active && !any {
            self.extra.plague_active = false;
            self.event(EV_DISASTER, 0, 1 | (self.extra.epi_kind as u32) << 8);
            let years = tick.wrapping_sub(self.extra.epi_since) / YEAR;
            let yr = if years == 1 { "año" } else { "años" };
            let text = format!("Termina la {} tras {years} {yr} y {} pueblos contagiados", EPI_NAMES[self.extra.epi_kind as usize % 5].to_lowercase(), self.extra.epi_hit);
            self.chron(6, text);
            self.extra.epi_mort = 0.0;
        }
    }

    /// Vacunas: los reinos con hospitales desarrollan una durante la epidemia; al lograrla, inmunizan a todo el reino.
    fn vaccine_check(&mut self, tick: u32) {
        if !self.extra.plague_active {
            for d in self.extra.dev.iter_mut() {
                d.vaccine = 0.0;
            }
            return;
        }
        let nk = self.kingdoms.len();
        let mut hosp = vec![0u32; nk];
        for (i, v) in self.villages.iter().enumerate() {
            if v.alive && self.extra.vdev.get(i).map_or(false, |d| d.hospital) {
                hosp[v.kingdom as usize] += 1;
            }
        }
        for k in 0..nk {
            if !self.kingdoms[k].alive || hosp[k] < 2 {
                continue;
            }
            self.extra.dev[k].vaccine += 0.03;
            if self.extra.dev[k].vaccine >= 1.0 {
                self.extra.dev[k].vaccine = 0.0;
                for i in 0..self.villages.len() {
                    if self.villages[i].alive && self.villages[i].kingdom as usize == k {
                        self.extra.vil[i].plague_until = 0;
                        self.extra.vil[i].immune_until = tick + 30_000;
                    }
                }
                self.event(EV_DISASTER, k as u32, 8);
                let text = format!("{} desarrolla una vacuna: su población queda inmunizada", self.kingdoms[k].name);
                self.chron(6, text);
            }
        }
    }

    /// Cuarentenas y embargos sanitarios: cada reino cierra fronteras si la epidemia lo ahoga o llega por sus socios.
    fn quarantine_check(&mut self, tick: u32) {
        let nk = self.kingdoms.len();
        let (mut sick, mut tot) = (vec![0u32; nk], vec![0u32; nk]);
        for v in 0..self.villages.len() {
            if self.villages[v].alive {
                let k = self.villages[v].kingdom as usize;
                tot[k] += 1;
                if self.extra.vil[v].plague_until > tick {
                    sick[k] += 1;
                }
            }
        }
        let frac: Vec<f32> = (0..nk).map(|k| if tot[k] > 0 { sick[k] as f32 / tot[k] as f32 } else { 0.0 }).collect();
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let was = self.extra.dev[k].quarantine_until > tick;
            if self.extra.dev[k].quarantine_until != 0 && !was {
                self.extra.dev[k].quarantine_until = 0;
                if self.kingdoms[k].pop >= 100 {
                    self.event(EV_DISASTER, k as u32, 7);
                }
            }
            let own = sick[k] >= 1 && frac[k] >= 0.12;
            let partner = self.contacts.iter().any(|&(a, b)| (a as usize == k && frac[b as usize] >= 0.25) || (b as usize == k && frac[a as usize] >= 0.25));
            if own || partner {
                self.extra.dev[k].quarantine_until = tick + 1500;
                if !was && self.kingdoms[k].pop >= 100 {
                    self.event(EV_DISASTER, k as u32, 6);
                }
            }
            // Una epidemia que arrasa el reino hunde la confianza en el gobernante.
            if frac[k] > 0.4 {
                let e = &mut self.extra.kin[k];
                e.legit = (e.legit - 0.4).max(0.0);
                e.uprising = (e.uprising + 0.5).min(99.0);
            }
        }
    }

    /// Mode 0: foco inicial (se avisa); 1: contagio (en silencio).
    pub(crate) fn infect(&mut self, v: usize, mode: u8) {
        self.extra.vil[v].plague_until = self.tick as u32 + 500 + self.rng.range(500);
        self.extra.epi_hit += 1;
        if mode == 0 || !self.extra.plague_active {
            // 0 peste negra, 1 cólera, 2 viruela, 3 gripe, 4 tifus.
            let kind = self.rng.range(5) as u8;
            let sev = 0.6 + self.rng.f32() * 0.9;
            const MORT: [f32; 5] = [1.7, 1.1, 1.2, 0.6, 0.9];
            self.extra.epi_kind = kind;
            self.extra.epi_sev = sev;
            self.extra.epi_mort = MORT[kind as usize] * sev;
            self.extra.epi_since = self.tick as u32;
            self.extra.epi_hit = 1;
            self.extra.plague_active = true;
            self.event(EV_DISASTER, v as u32, (kind as u32) << 8);
            let text = format!("Brote de {} en {}", EPI_NAMES[kind as usize].to_lowercase(), self.villages[v].name);
            self.chron(6, text);
        }
    }

    pub(crate) fn earthquake(&mut self, v: usize) {
        let (x, y) = (self.villages[v].x, self.villages[v].y);
        let houses = self.villages[v].houses;
        for _ in 0..(houses * 2 / 5).max(1) {
            self.demolish_house(v);
        }
        self.smite(x, y, 3.5);
        self.extra.vil[v].happiness = (self.extra.vil[v].happiness - 20.0).max(0.0);
        self.event(EV_DISASTER, v as u32, 2);
    }

    /// Aparece un filón nuevo de metal en una montaña.
    pub(crate) fn discover_vein(&mut self) {
        let n = self.tiles.len() as u32;
        for _ in 0..200 {
            let idx = self.rng.range(n) as usize;
            if self.tiles[idx] != MOUNTAIN || self.res_kind[idx] >= R_COPPER {
                continue;
            }
            let (kind, max) = match self.rng.range(3) {
                0 => (R_COPPER, 24u8),
                1 => (R_IRON, 20),
                _ => (R_COAL, 24),
            };
            let w = self.w as i32;
            let (x, y) = (idx as i32 % w, idx as i32 / w);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= self.h as i32 {
                        continue;
                    }
                    let ni = (ny * w + nx) as usize;
                    if self.tiles[ni] == MOUNTAIN && self.rng.f32() < 0.7 {
                        self.res_kind[ni] = kind;
                        self.res_max[ni] = max;
                        self.res_amt[ni] = max;
                    }
                }
            }
            if let Some((v, d2)) = self.nearest_village(x as f32, y as f32) {
                if d2 < 45.0 * 45.0 {
                    self.event(EV_DISASTER, v as u32, 3 | (kind as u32) << 8);
                }
            }
            return;
        }
    }

    pub(crate) fn locusts(&mut self, v: usize) {
        let (x, y) = (self.villages[v].x as i32, self.villages[v].y as i32);
        let w = self.w as i32;
        for dy in -12..=12 {
            for dx in -12..=12 {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < w && ny < self.h as i32 && dx * dx + dy * dy <= 144 {
                    self.field[(ny * w + nx) as usize] = 0;
                }
            }
        }
        let k = self.villages[v].kingdom;
        for i in 0..self.villages.len() {
            let o = &self.villages[i];
            if o.alive && o.kingdom == k && ((o.x - self.villages[v].x).powi(2) + (o.y - self.villages[v].y).powi(2)).sqrt() < 25.0 {
                self.villages[i].food *= 0.4;
            }
        }
        self.event(EV_DISASTER, v as u32, 4);
    }

    pub(crate) fn bumper_harvest(&mut self, v: usize) {
        let k = self.villages[v].kingdom;
        for i in 0..self.villages.len() {
            if self.villages[i].alive && self.villages[i].kingdom == k {
                let cap = self.villages[i].capacity;
                self.villages[i].food = (self.villages[i].food + cap * 1.2).min(cap * 3.0 + 20.0);
                let h = &mut self.extra.vil[i];
                h.happiness = (h.happiness + 8.0).min(100.0);
            }
        }
        self.event(EV_DISASTER, v as u32, 5);
    }
}
