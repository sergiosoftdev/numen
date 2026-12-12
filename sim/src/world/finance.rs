use super::extra::*;
use super::*;

const EV_FIN: u32 = 16;
const GOV_PERIOD: u64 = 5;
/// Bienes que pueden hincharse en una burbuja: piedra, cobre, hierro y carbón.
const BUBBLE_GOODS: [usize; 4] = [2, 3, 4, 5];

impl World {
    /// Soldados extra que una aldea aporta por los mercenarios de su reino.
    pub(crate) fn merc_quota(&self, v: usize) -> u32 {
        self.extra.fvil.get(v).map_or(0, |f| f.merc)
    }

    /// Multiplicador del valor objetivo de la moneda: tipos altos y patrón metálico la refuerzan.
    pub(crate) fn fin_v_mult(&self, k: usize) -> f32 {
        self.extra.fin.get(k).map_or(1.0, |f| (1.0 + (f.rate - 0.04) * 0.8) * if f.standard != 0 { 1.04 } else { 1.0 })
    }

    pub(crate) fn fin_rate(&self, k: usize) -> f32 {
        self.extra.fin.get(k).map_or(0.04, |f| f.rate)
    }

    /// El Estado emite bonos que compran las aldeas ricas del reino. Falla si el mercado no se fía.
    pub(crate) fn issue_bonds(&mut self, k: usize, need: f32) -> bool {
        if self.extra.kin[k].bankrupt_until > self.tick as u32 || self.extra.fin[k].bond_yield > 0.35 {
            return false;
        }
        let vs: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).collect();
        let cap: f32 = vs.iter().map(|&i| self.extra.vil[i].wealth.max(0.0) * 0.4).sum();
        let amount = need.min(cap);
        if amount < need * 0.5 || amount < 0.5 {
            return false;
        }
        for &i in &vs {
            let w = self.extra.vil[i].wealth.max(0.0) * 0.4;
            self.extra.vil[i].wealth -= w * amount / cap;
        }
        self.extra.kin[k].treasury += amount;
        self.extra.fin[k].bonds += amount;
        true
    }

    fn pay_villages(&mut self, k: usize, amount: f32) {
        let vs: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).collect();
        let total: f32 = vs.iter().map(|&i| self.villages[i].pop as f32).sum::<f32>().max(1.0);
        for &i in &vs {
            self.extra.vil[i].wealth += amount * self.villages[i].pop as f32 / total;
        }
    }

    /// Finanzas ampliadas: metales, burbujas, banco central, bonos, subsidios, mercenarios, gremios y estadísticas.
    pub(crate) fn fin_tick(&mut self) {
        if (self.tick / ECO_PERIOD) % GOV_PERIOD != 0 {
            return;
        }
        self.ensure_extra();
        let tick = self.tick as u32;

        // Precio mundial de los metales: deriva con ruido, y la guerra los encarece (refugio).
        let wars = self.wars.len() as f32;
        for m in 0..2 {
            let base = if m == 0 { 30.0 } else { 8.0 };
            let target = base * (1.0 + 0.03 * wars.min(10.0));
            let noise = (self.rng.f32() - 0.5) * 0.12;
            let p = &mut self.extra.metals[m];
            *p = (*p + (target - *p) * 0.06 + *p * noise).clamp(base * 0.5, base * 2.2);
        }

        // Burbujas especulativas: suben solas hasta que revientan y dejan un hundimiento.
        for &g in &BUBBLE_GOODS {
            if self.extra.bubble_up[g] {
                let old = self.extra.bubble[g];
                let new = old + 0.05 + 0.05 * self.rng.f32();
                self.extra.bubble[g] = new;
                if old < 0.3 && new >= 0.3 {
                    self.event(EV_FIN, g as u32, 1);
                }
                if new > 0.45 && self.rng.f32() < 0.12 + (new - 0.45) {
                    self.extra.bubble_up[g] = false;
                    self.extra.bubble[g] = -0.45;
                    self.event(EV_FIN, g as u32, 0);
                    for i in 0..self.villages.len() {
                        if self.villages[i].alive {
                            let expo = (self.stock_of(i, g) / self.target_of(i, g).max(1.0)).min(2.0);
                            self.extra.vil[i].wealth *= 1.0 - 0.06 * expo;
                        }
                    }
                }
            } else if self.extra.bubble[g] != 0.0 {
                self.extra.bubble[g] *= 0.8;
                if self.extra.bubble[g].abs() < 0.02 {
                    self.extra.bubble[g] = 0.0;
                }
            } else if self.rng.f32() < 0.01 {
                self.extra.bubble_up[g] = true;
                self.extra.bubble[g] = 0.05;
            }
        }

        // Gremios y huelgas, por aldea.
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let (level, pop, happy) = (self.villages[v].level, self.villages[v].pop, self.extra.vil[v].happiness);
            let k = self.villages[v].kingdom as usize;
            let f = &mut self.extra.fvil[v];
            if level >= 1 && pop >= 50 {
                f.guild = (f.guild + 0.03).min(1.0);
            } else {
                f.guild = (f.guild - 0.02).max(0.0);
            }
            if f.strike_until != 0 && f.strike_until <= tick {
                // Fin de la huelga: el gobierno suele ceder algo.
                f.strike_until = 0;
                self.extra.kin[k].tax = (self.extra.kin[k].tax - 0.02).max(0.03);
                self.extra.vil[v].happiness = (self.extra.vil[v].happiness + 6.0).min(100.0);
            } else if f.guild > 0.3 && happy < 35.0 && f.strike_until == 0 && tick.wrapping_sub(f.last_strike) > 2000 && self.rng.f32() < 0.15 {
                f.strike_until = tick + 600;
                f.last_strike = tick;
                // Solo se avisa de huelgas en ciudades y sin repetir por reino; el resto se nota en la economía.
                if pop >= 100 && tick.wrapping_sub(self.extra.fin[k].last_event) > 1500 {
                    self.extra.fin[k].last_event = tick;
                    self.event(EV_FIN, v as u32, 2);
                }
            }
        }

        let tick_now = tick;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let vs: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).collect();
            if vs.is_empty() {
                continue;
            }
            let at_war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
            let v = self.coin_value(k);
            self.extra.fin[k].black *= 0.75;
            self.extra.fin[k].evaded *= 0.75;

            // Minería de metales preciosos: los mineros de pueblos con bronce o más sacan algo de oro y plata.
            let miners: f32 = vs.iter().filter(|&&i| self.villages[i].age >= 1).map(|&i| self.villages[i].jobs[1] as f32).sum();
            {
                let f = &mut self.extra.fin[k];
                f.gold += miners * 0.0035;
                f.silver += miners * 0.011;
            }

            // Estadísticas: PIB, paro, desigualdad, inflación.
            let (mut employed, mut labour, mut out) = (0.0f32, 0.0f32, 0.0f32);
            let mut per_cap: Vec<f32> = Vec::new();
            let mut hsum = 0.0;
            for &i in &vs {
                let vil = &self.villages[i];
                let emp: f32 = vil.jobs.iter().map(|&j| j as f32).sum();
                employed += emp;
                labour += 0.38 * vil.pop as f32;
                out += emp * 0.03 * (1.0 + 0.5 * vil.age as f32) + 0.4 * self.extra.vil[i].trade_out;
                per_cap.push(self.extra.vil[i].wealth.max(0.0) / (vil.pop as f32).max(1.0));
                hsum += self.extra.vil[i].happiness;
            }
            let avg_h = hsum / vs.len() as f32;
            per_cap.sort_by(|a, b| a.total_cmp(b));
            let n = per_cap.len() as f32;
            let total: f32 = per_cap.iter().sum();
            let gini = if n >= 2.0 && total > 0.0 {
                let w: f32 = per_cap.iter().enumerate().map(|(i, x)| (2.0 * (i as f32 + 1.0) - n - 1.0) * x).sum();
                (w / (n * total)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let infl_now = {
                let h = &self.extra.kin[k].hist;
                if h.len() >= 2 {
                    let (a, b) = (h[h.len() - 2], h[h.len() - 1]);
                    ((a - b) / a.max(0.05)).clamp(-0.5, 0.5)
                } else {
                    0.0
                }
            };
            {
                let f = &mut self.extra.fin[k];
                f.gdp_prev = f.gdp;
                f.gdp = if f.gdp == 0.0 { out } else { f.gdp * 0.7 + out * 0.3 };
                f.unemployment = (1.0 - employed / labour.max(1.0)).clamp(0.0, 1.0);
                f.gini = gini;
                f.inflation = f.inflation * 0.7 + infl_now * 0.3;
            }
            {
                let f = &mut self.extra.fin[k];
                let vals = [f.gdp, f.rate, f.unemployment, f.gini];
                for (s, v) in f.series.iter_mut().zip(vals) {
                    s.push(v);
                    if s.len() > 80 {
                        s.remove(0);
                    }
                }
            }
            // La desigualdad extrema alimenta el malestar.
            if gini > 0.6 {
                let e = &mut self.extra.kin[k];
                e.uprising = (e.uprising + (gini - 0.6) * 2.0).min(99.0);
            }

            // Banco central: sube tipos contra la inflación y los baja contra el paro.
            {
                let f = &mut self.extra.fin[k];
                let war_push = if at_war { 0.02 } else { 0.0 };
                let target = (0.03 + 4.0 * f.inflation.max(0.0) - 0.8 * (f.unemployment - 0.15).max(0.0) - war_push).clamp(0.0, 0.25);
                f.rate += (target - f.rate) * 0.3;
                if (f.rate - f.rate_pub).abs() >= 0.05 && tick_now.wrapping_sub(f.last_event) > 1600 {
                    let up = f.rate > f.rate_pub;
                    f.rate_pub = f.rate;
                    f.last_event = tick_now;
                    self.event(EV_FIN, k as u32, if up { 6 } else { 10 });
                }
            }

            // Metales: se funden para pagar si el tesoro está en números rojos; el patrón sigue lo que haya.
            let (pg, ps) = (self.extra.metals[0], self.extra.metals[1]);
            if self.extra.kin[k].treasury < -3.0 {
                let f = &mut self.extra.fin[k];
                let value = (f.gold * pg + f.silver * ps) * 0.4;
                if value > 0.5 {
                    f.gold *= 0.6;
                    f.silver *= 0.6;
                    self.extra.kin[k].treasury += value / v;
                }
            }
            {
                let backing = self.reserve_value(k).max(1.0);
                let f = &mut self.extra.fin[k];
                let old = f.standard;
                f.standard = if f.gold * pg > 0.3 * backing {
                    1
                } else if f.silver * ps > 0.3 * backing {
                    2
                } else {
                    0
                };
                if old == 0 && f.standard != 0 && tick_now.wrapping_sub(f.last_event) > 800 {
                    f.last_event = tick_now;
                    let code = if f.standard == 1 { 5 } else { 11 };
                    self.event(EV_FIN, k as u32, code);
                }
            }

            // Bonos: cupón, amortización y rendimiento exigido por el mercado.
            {
                let debt: f32 = self.extra.debts.iter().filter(|d| d.debtor as usize == k).map(|d| d.value).sum();
                let backing = self.reserve_value(k).max(1.0);
                let f = &mut self.extra.fin[k];
                let risk = (debt + f.bonds) / backing * 0.1 + (0.8 - v).max(0.0) * 0.3;
                f.bond_yield = (f.rate + 0.01 + risk).clamp(0.01, 0.6);
                let coupon = f.bonds * f.bond_yield / 4.0;
                let bonds = f.bonds;
                if bonds > 0.0 {
                    self.extra.kin[k].treasury -= coupon;
                    self.pay_villages(k, coupon);
                    if self.extra.kin[k].treasury > 30.0 {
                        let r = bonds * 0.25;
                        self.extra.kin[k].treasury -= r;
                        self.extra.fin[k].bonds -= r;
                        self.pay_villages(k, r);
                    }
                }
            }

            // Subsidio a la comida: el Estado compra alimento para las aldeas con hambre.
            let stressed: Vec<usize> = vs.iter().copied().filter(|&i| self.villages[i].starving || self.villages[i].food < self.villages[i].capacity * 0.2).collect();
            if !stressed.is_empty() && self.extra.kin[k].treasury > 10.0 {
                let mut spent = 0.0;
                for &i in &stressed {
                    let vil = &self.villages[i];
                    let q = (vil.capacity * 0.25 - vil.food).clamp(0.0, 6.0);
                    let cost = q * BASE_PRICE[0] / v;
                    if q > 0.5 && self.extra.kin[k].treasury - spent > cost {
                        self.add_stock(i, 0, q);
                        spent += cost;
                    }
                }
                self.extra.kin[k].treasury -= spent;
                let was = self.extra.fin[k].subsidy;
                self.extra.fin[k].subsidy = spent > 0.0;
                if !was && spent > 0.0 && tick_now.wrapping_sub(self.extra.fin[k].last_event) > 800 {
                    self.extra.fin[k].last_event = tick_now;
                    self.event(EV_FIN, k as u32, 9);
                }
            } else {
                self.extra.fin[k].subsidy = false;
            }

            // Precio máximo de la comida: popular, pero seca el mercado.
            {
                let maxfood = vs.iter().map(|&i| self.extra.vil[i].price[0]).fold(0.0f32, f32::max);
                let f = &mut self.extra.fin[k];
                if !f.cap && avg_h < 42.0 && maxfood > BASE_PRICE[0] * 1.6 && tick_now.wrapping_sub(f.last_event) > 800 {
                    f.cap = true;
                    f.last_event = tick_now;
                    self.event(EV_FIN, k as u32, 7);
                } else if f.cap && avg_h > 62.0 {
                    f.cap = false;
                    f.last_event = tick_now;
                    self.event(EV_FIN, k as u32, 8);
                }
            }

            // Mercenarios: en guerra y con caja, se contratan; hay que pagarles o se amotinan.
            {
                let treasury = self.extra.kin[k].treasury;
                let mercs = self.extra.fin[k].mercs;
                if !at_war && mercs > 0 {
                    self.extra.fin[k].mercs = 0;
                    self.extra.fin[k].merc_unpaid = 0;
                } else if at_war && mercs == 0 && treasury > 25.0 && self.extra.kin[k].bankrupt_until <= tick_now && self.rng.f32() < 0.5 {
                    self.extra.fin[k].mercs = ((treasury / 1.2) as u32).clamp(4, 24);
                    self.event(EV_FIN, k as u32, 3);
                } else if mercs > 0 {
                    let cost = mercs as f32 * 0.02 / v;
                    if self.extra.kin[k].treasury >= cost {
                        self.extra.kin[k].treasury -= cost;
                        self.extra.fin[k].merc_unpaid = 0;
                        let holders: Vec<usize> = vs.iter().copied().filter(|&i| self.villages[i].jobs[3] > 0).collect();
                        if !holders.is_empty() {
                            for &i in &holders {
                                self.extra.vil[i].wealth += cost / holders.len() as f32;
                            }
                        }
                    } else {
                        self.extra.fin[k].merc_unpaid += 1;
                        if self.extra.fin[k].merc_unpaid >= 2 {
                            // Motín: saquean la aldea más rica y se van.
                            self.extra.fin[k].mercs = 0;
                            self.extra.fin[k].merc_unpaid = 0;
                            if let Some(&r) = vs.iter().max_by(|&&a, &&b| self.extra.vil[a].wealth.total_cmp(&self.extra.vil[b].wealth)) {
                                self.extra.vil[r].wealth *= 0.7;
                                self.extra.vil[r].happiness = (self.extra.vil[r].happiness - 10.0).max(0.0);
                            }
                            self.event(EV_FIN, k as u32, 4);
                        }
                    }
                }
                let total: f32 = vs.iter().filter(|&&i| self.villages[i].pop >= 12).map(|&i| self.villages[i].pop as f32).sum::<f32>().max(1.0);
                let mercs = self.extra.fin[k].mercs as f32;
                for &i in &vs {
                    let pop = self.villages[i].pop;
                    self.extra.fvil[i].merc = if pop >= 12 && mercs > 0.0 { (mercs * pop as f32 / total).ceil() as u32 } else { 0 };
                }
            }
        }
    }

    /// Reinicio financiero tras una bancarrota.
    pub(crate) fn fin_bankruptcy(&mut self, k: usize) {
        self.financial_contagion(k);
        if let Some(f) = self.extra.fin.get_mut(k) {
            f.bonds = 0.0;
            f.mercs = 0;
            f.merc_unpaid = 0;
            f.gold *= 0.4;
            f.silver *= 0.4;
            f.rate = 0.12;
            f.rate_pub = 0.12;
            f.subsidy = false;
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Finanzas de un reino: tipo de interés, oro, plata, patrón, mercado negro, evasión, PIB, crecimiento,
    /// paro, desigualdad, bonos, rendimiento, mercenarios, subsidio, precio máximo, gremios, huelgas, inflación.
    pub fn kingdom_fin(&self, id: u32) -> Vec<f32> {
        let k = id as usize;
        let Some(f) = self.extra.fin.get(k) else { return Vec::new() };
        let tick = self.tick as u32;
        let (mut guilds, mut strikes) = (0.0f32, 0.0f32);
        for (i, v) in self.villages.iter().enumerate() {
            if v.alive && v.kingdom as usize == k {
                if let Some(g) = self.extra.fvil.get(i) {
                    if g.guild > 0.3 {
                        guilds += 1.0;
                    }
                    if g.strike_until > tick {
                        strikes += 1.0;
                    }
                }
            }
        }
        let growth = if f.gdp_prev > 0.0 { f.gdp / f.gdp_prev - 1.0 } else { 0.0 };
        vec![
            f.rate,
            f.gold,
            f.silver,
            f.standard as f32,
            f.black,
            f.evaded,
            f.gdp,
            growth,
            f.unemployment,
            f.gini,
            f.bonds,
            f.bond_yield,
            f.mercs as f32,
            if f.subsidy { 1.0 } else { 0.0 },
            if f.cap { 1.0 } else { 0.0 },
            guilds,
            strikes,
            f.inflation,
        ]
    }

    /// Mundo: precio del oro, de la plata y burbuja de cada bien.
    pub fn world_fin(&self) -> Vec<f32> {
        let mut v = vec![self.extra.metals[0], self.extra.metals[1]];
        v.extend_from_slice(&self.extra.bubble);
        v.extend_from_slice(&self.extra.world_price);
        v
    }

    /// Serie histórica de un reino: 0 PIB, 1 tipo de interés, 2 paro, 3 desigualdad.
    pub fn kingdom_fin_series(&self, id: u32, which: u32) -> Vec<f32> {
        self.extra.fin.get(id as usize).and_then(|f| f.series.get(which as usize)).cloned().unwrap_or_default()
    }

    /// Gremio de una aldea: influencia y si está en huelga.
    pub fn village_fin(&self, id: u32) -> Vec<f32> {
        match self.extra.fvil.get(id as usize) {
            Some(g) => vec![g.guild, if g.strike_until > self.tick as u32 { 1.0 } else { 0.0 }, g.merc as f32],
            None => Vec::new(),
        }
    }
}
