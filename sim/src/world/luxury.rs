use super::conflict::R_TARIFF;
use super::extra::*;
use super::*;

const EV_FINANCE: u32 = 16;
pub(crate) const LUX_NAMES: [&str; 4] = ["Sal", "Vino", "Seda", "Especias"];
const LUX_PRICE: [f32; 4] = [2.0, 4.0, 9.0, 12.0];
/// Códigos del evento de finanzas: 12 a 15 monopolio de cada lujo, 16 compañía comercial, 17 piratas, 18 contagio.
const COMPANIES: [&str; 6] = ["Compañía de las Indias", "Compañía del Levante", "Hansa del Norte", "Compañía del Báltico", "Casa de Contratación", "Compañía de los Mares del Sur"];

impl World {
    fn ports_of(&self, k: u16) -> usize {
        (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom == k && self.extra.vil[i].dock != u32::MAX).count()
    }

    /// Cada 100 ticks: producción y comercio de lujo, monopolios, compañías, seguros y piratas.
    pub(crate) fn luxury_tick(&mut self) {
        self.ensure_extra();
        let nk = self.kingdoms.len();
        let now = self.tick as u32;
        // Producción por reino: la sal sale de la costa y de la mina, el vino de tierras fértiles con edad,
        // la seda de bosques y la especia de puertos grandes con ultramar.
        let mut prod = vec![[0f32; 4]; nk];
        let mut pop_of = vec![0f32; nk];
        for v in 0..self.villages.len() {
            let vil = &self.villages[v];
            if !vil.alive {
                continue;
            }
            let k = vil.kingdom as usize;
            let pop = vil.pop as f32;
            pop_of[k] += pop;
            let coastal = self.extra.vil[v].dock != u32::MAX;
            let p = &mut prod[k];
            if coastal {
                p[0] += pop * 0.02;
            } else if vil.deposits[1].len() > 10 {
                p[0] += pop * 0.01;
            }
            if vil.age >= 1 && vil.capacity > 30.0 {
                p[1] += pop * 0.015;
            }
            if vil.age >= 2 && vil.deposits[0].len() > 8 {
                p[2] += pop * 0.012;
            }
            if vil.age >= 2 && coastal && pop >= 100.0 {
                p[3] += pop * 0.01;
            }
        }
        let mut total = [0f32; 4];
        for k in 0..nk {
            for g in 0..4 {
                total[g] += prod[k][g];
            }
        }
        self.extra.lux_world = total;
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let d = &mut self.extra.dev[k];
            for g in 0..4 {
                d.lux_prod[g] = prod[k][g];
                // Consumo interno: todos quieren sal, y el resto crece con la riqueza.
                let demand = pop_of[k] * if g == 0 { 0.013 } else { 0.006 };
                d.lux[g] = (d.lux[g] + prod[k][g] * 0.5 - demand * 0.5).clamp(0.0, 4000.0);
            }
        }
        // Comercio: el que le sobra, se vende a los socios a quien le falta.
        let links = self.tech_links_pub();
        for (a, b, trade) in links {
            if !trade || self.at_war(a, b) || self.quarantined(a) || self.quarantined(b) {
                continue;
            }
            for g in 0..4 {
                for (s, d) in [(a as usize, b as usize), (b as usize, a as usize)] {
                    let need = pop_of[d] * 0.006 * 8.0;
                    if self.extra.dev[s].lux[g] > need * 1.5 && self.extra.dev[d].lux[g] < need {
                        let q = (self.extra.dev[s].lux[g] * 0.2).min(need - self.extra.dev[d].lux[g]).max(0.0);
                        let money = q * LUX_PRICE[g] * 0.05;
                        self.extra.dev[s].lux[g] -= q;
                        self.extra.dev[d].lux[g] += q;
                        self.extra.kin[s].treasury += money;
                        self.extra.kin[d].treasury -= money * 0.8;
                        self.extra.kin[s].exports += money;
                        self.extra.kin[d].imports += money;
                    }
                }
            }
        }
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            // Con lujos a mano la gente vive contenta y confía en su gobernante.
            let have = (0..4).filter(|&g| self.extra.dev[k].lux[g] > 5.0).count();
            if have >= 3 {
                let e = &mut self.extra.kin[k];
                e.legit = (e.legit + 0.25).min(100.0);
            }
            // Monopolio: quien produce más de la mitad del mundo fija los precios y cobra de más.
            for g in 0..4 {
                let share = if total[g] > 20.0 { prod[k][g] / total[g] } else { 0.0 };
                let bit = 1u8 << g;
                let had = self.extra.dev[k].monopoly & bit != 0;
                if share >= 0.55 && !had {
                    self.extra.dev[k].monopoly |= bit;
                    if self.kingdoms[k].pop >= 100 {
                        self.event(EV_FINANCE, k as u32, 12 + g as u32);
                    }
                    let text = format!("{} se hace con el monopolio de {}", self.kingdoms[k].name, LUX_NAMES[g].to_lowercase());
                    self.chron(0, text);
                } else if share < 0.4 && had {
                    self.extra.dev[k].monopoly &= !bit;
                }
                if self.extra.dev[k].monopoly & bit != 0 {
                    self.extra.kin[k].treasury += prod[k][g] * LUX_PRICE[g] * 0.02;
                    // Los demás reinos con frontera común lo resienten.
                    let pairs = self.contacts.clone();
                    for (x, y) in pairs {
                        if x as usize == k {
                            self.add_grief(y, x as u16, 0.5, R_TARIFF);
                        } else if y as usize == k {
                            self.add_grief(x, y as u16, 0.5, R_TARIFF);
                        }
                    }
                }
            }
            // Compañía comercial: los reinos mercantes con puertos fundan una.
            let ports = self.ports_of(k as u16);
            let merchant = self.extra.kin[k].character == 1 || self.extra.kin[k].leader_trait == 2;
            if self.extra.dev[k].company.is_empty() && merchant && ports >= 2 && self.extra.kin[k].treasury > 30.0 && self.rng.f32() < 0.1 {
                let name = COMPANIES[self.rng.range(COMPANIES.len() as u32) as usize].to_string();
                let text = format!("{} funda la {name}", self.kingdoms[k].name);
                self.extra.dev[k].company = name;
                if self.kingdoms[k].pop >= 100 {
                    self.event(EV_FINANCE, k as u32, 16);
                }
                self.chron(0, text);
            }
            if !self.extra.dev[k].company.is_empty() {
                let gain = ports as f32 * 0.5 * (1.0 + (self.extra.dev[k].lux[3] > 5.0) as u32 as f32);
                self.extra.kin[k].treasury += gain;
                self.extra.dev[k].company_gain += gain;
            }
            // Seguro: los reinos ricos pagan una prima y se cubren de piratas y catástrofes.
            let rich = self.extra.kin[k].treasury > 80.0;
            self.extra.dev[k].insured = rich && (merchant || !self.extra.dev[k].company.is_empty());
            if self.extra.dev[k].insured {
                self.extra.kin[k].treasury -= 0.2;
            }
        }
        self.piracy_tick(now);
    }

    /// Los piratas asaltan las rutas marítimas con mucho tráfico y poca flota que las proteja.
    fn piracy_tick(&mut self, now: u32) {
        let mut heat = 0.0f32;
        for i in 0..self.extra.seas.len() {
            let (a, b, traffic) = {
                let l = &self.extra.seas[i];
                (l.a as usize, l.b as usize, l.traffic)
            };
            if a >= self.villages.len() || b >= self.villages.len() || traffic < 6.0 {
                continue;
            }
            let k = self.villages[a].kingdom as usize;
            let kb = self.villages[b].kingdom as usize;
            let guard = self.extra.dev[k].fleet.max(self.extra.dev[kb].fleet);
            let p = 0.01 * (1.0 + self.extra.pirate_heat) * if guard > 6.0 { 0.25 } else { 1.0 };
            heat += traffic * 0.01;
            if self.rng.f32() < p {
                self.extra.seas[i].traffic *= 0.3;
                let victim = if self.rng.f32() < 0.5 { k } else { kb };
                let loss = 2.0 + self.extra.kin[victim].treasury.max(0.0) * 0.01;
                let refund = if self.extra.dev[victim].insured { loss * 0.7 } else { 0.0 };
                self.extra.kin[victim].treasury -= loss - refund;
                if now.wrapping_sub(self.extra.fin[victim].last_event) > 1500 && self.kingdoms[victim].pop >= 100 {
                    self.extra.fin[victim].last_event = now;
                    self.event(EV_FINANCE, victim as u32, 17);
                }
            }
        }
        self.extra.pirate_heat = (self.extra.pirate_heat * 0.9 + heat * 0.1).min(2.0);
    }

    /// La quiebra de un reino arrastra a sus socios comerciales: pierden ahorros, se tambalea su hacienda y
    /// revientan burbujas.
    pub(crate) fn financial_contagion(&mut self, k: usize) {
        let links = self.tech_links_pub();
        let mut hit: Vec<usize> = Vec::new();
        for (a, b, trade) in links {
            if !trade {
                continue;
            }
            if a as usize == k {
                hit.push(b as usize);
            } else if b as usize == k {
                hit.push(a as usize);
            }
        }
        hit.sort_unstable();
        hit.dedup();
        for p in hit {
            if !self.kingdoms[p].alive {
                continue;
            }
            let e = &mut self.extra.kin[p];
            e.treasury -= e.treasury.max(0.0) * 0.2;
            e.insolvent += 1;
            if self.kingdoms[p].pop >= 100 {
                self.event(EV_FINANCE, p as u32, 18);
            }
        }
        let g = 2 + self.rng.range(4) as usize;
        self.extra.bubble[g] = -0.3;
        let text = format!("La quiebra de {} arrastra a sus socios comerciales", self.kingdoms[k].name);
        self.chron(0, text);
    }
}

#[wasm_bindgen]
impl World {
    /// Lujo de un reino: existencias (sal, vino, seda, especias), producción de cada uno y monopolio (bits).
    pub fn kingdom_luxury(&self, id: u32) -> Vec<f32> {
        match self.extra.dev.get(id as usize) {
            Some(d) => {
                let mut out = d.lux.to_vec();
                out.extend_from_slice(&d.lux_prod);
                out.push(d.monopoly as f32);
                out.push(d.company_gain);
                out.push(d.insured as u32 as f32);
                out
            }
            None => Vec::new(),
        }
    }

    pub fn kingdom_company(&self, id: u32) -> String {
        self.extra.dev.get(id as usize).map_or(String::new(), |d| d.company.clone())
    }

    pub fn luxury_name(&self, g: u32) -> String {
        LUX_NAMES.get(g as usize).map_or(String::new(), |s| s.to_string())
    }

    /// Amenaza pirata del mundo (0 a 2).
    pub fn pirate_heat(&self) -> f32 {
        self.extra.pirate_heat
    }
}
