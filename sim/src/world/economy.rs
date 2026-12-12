use super::extra::*;
use super::*;

/// Reino al que pertenece una aldea.
fn ks_k(w: &World, v: usize) -> usize {
    w.villages[v].kingdom as usize
}

impl World {
    pub(crate) fn stock_of(&self, v: usize, g: usize) -> f32 {
        match g {
            0 => self.villages[v].food,
            1..=5 => self.villages[v].stock[g - 1] as f32,
            _ => self.extra.vil.get(v).map_or(0.0, |e| e.goods[g - 6]),
        }
    }

    pub(crate) fn add_stock(&mut self, v: usize, g: usize, delta: f32) {
        match g {
            0 => {
                let cap = self.villages[v].capacity * 3.0 + 20.0;
                self.villages[v].food = (self.villages[v].food + delta).clamp(0.0, cap);
            }
            1..=5 => {
                let s = &mut self.villages[v].stock[g - 1];
                *s = ((*s as f32 + delta).max(0.0).round() as u32).min(400);
            }
            _ => {
                let e = &mut self.extra.vil[v];
                e.goods[g - 6] = (e.goods[g - 6] + delta).max(0.0);
            }
        }
    }

    /// Cuánto querría tener la aldea de cada bien: de ahí sale cuánto vale.
    pub(crate) fn target_of(&self, v: usize, g: usize) -> f32 {
        let vil = &self.villages[v];
        let pop = vil.pop as f32;
        let age = vil.age as usize;
        match g {
            0 => vil.capacity * 1.0 + 10.0,
            1 => 30.0 + pop * 0.6,
            2 => 15.0 + pop * 0.25 + if age >= 1 { pop * 0.2 } else { 0.0 },
            3 => 25.0 + if age == 0 { 30.0 } else { 0.0 },
            4 => 25.0 + if age <= 1 { 30.0 } else { 0.0 },
            5 => 20.0 + if age >= 1 { 25.0 } else { 0.0 },
            6 => 2.0 + pop * 0.12,
            _ => 1.0 + vil.jobs[3] as f32 * 1.2,
        }
    }

    /// Precios locales (oferta y demanda) y fabricación de herramientas y armas.
    pub(crate) fn econ_tick(&mut self) {
        self.ensure_extra();
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            for g in 0..GOODS {
                let stock = self.stock_of(v, g);
                let target = self.target_of(v, g);
                let mut raw = BASE_PRICE[g] * (target / (stock + 1.0)).powf(0.6).clamp(0.3, 4.0);
                // Burbujas especulativas y monopolio de los gremios sobre herramientas y armas.
                raw *= (1.0 + self.extra.bubble[g]).max(0.3);
                if g >= 6 {
                    raw *= 1.0 + 0.15 * self.extra.fvil.get(v).map_or(0.0, |f| f.guild);
                }
                let capped = g == 0 && self.extra.fin.get(self.villages[v].kingdom as usize).map_or(false, |f| f.cap);
                let p = &mut self.extra.vil[v].price[g];
                *p += (raw - *p) * 0.2;
                if capped {
                    *p = p.min(BASE_PRICE[0] * 1.5);
                }
            }
            let (level, pop) = (self.villages[v].level, self.villages[v].pop);
            if level < 1 || pop < 30 {
                continue;
            }
            let (guild, striking) = self.extra.fvil.get(v).map_or((0.0, false), |f| (f.guild, f.strike_until > self.tick as u32));
            if striking {
                continue;
            }
            // Taller de herramientas: madera y metal.
            if self.extra.vil[v].goods[0] < self.target_of(v, 6) && self.villages[v].stock[0] >= 2 {
                let metal = if self.villages[v].stock[3] >= 1 { Some(3) } else if self.villages[v].stock[2] >= 1 { Some(2) } else { None };
                if let Some(m) = metal {
                    self.villages[v].stock[0] -= 1;
                    self.villages[v].stock[m] -= 1;
                    self.extra.vil[v].goods[0] += 0.6 * (1.0 + 0.5 * guild);
                }
            }
            // Herrería: hierro y carbón para armas (solo si hay hierro, o sea desde la edad del hierro).
            if self.villages[v].age >= 2 && self.extra.vil[v].goods[1] < self.target_of(v, 7) && self.villages[v].stock[3] >= 1 && self.villages[v].stock[4] >= 1 {
                self.villages[v].stock[3] -= 1;
                self.villages[v].stock[4] -= 1;
                self.extra.vil[v].goods[1] += 0.5 * (1.0 + 0.5 * guild);
            }
            let e = &mut self.extra.vil[v];
            e.trade_in *= 0.9;
            e.trade_out *= 0.9;
        }
        for l in self.extra.links.iter_mut().chain(self.extra.seas.iter_mut()) {
            l.traffic *= 0.9;
        }
    }

    /// Los mercaderes llevan lo que sobra donde falta, por carretera y por mar.
    pub(crate) fn trade_tick(&mut self) {
        // (aldea a, aldea b, longitud, es mar, índice)
        let mut routes: Vec<(usize, usize, usize, bool, usize)> = Vec::new();
        for (i, l) in self.extra.links.iter().enumerate() {
            if l.built as usize >= l.path.len() {
                routes.push((l.a as usize, l.b as usize, l.path.len(), false, i));
            }
        }
        for (i, l) in self.extra.seas.iter().enumerate() {
            routes.push((l.a as usize, l.b as usize, l.path.len(), true, i));
        }
        for (ri, &(a, b, len, sea, li)) in routes.iter().enumerate() {
            if (self.tick / ECO_PERIOD + ri as u64) % 3 != 0 || !self.villages[a].alive || !self.villages[b].alive {
                continue;
            }
            let (ka, kb) = (self.villages[a].kingdom, self.villages[b].kingdom);
            let (ok_ab, tariff_ab, mult) = self.trade_terms(ka, kb);
            let (ok_ba, tariff_ba, _) = self.trade_terms(kb, ka);
            let war = self.at_war(ka, kb);
            if war {
                continue;
            }
            // Cuarentena sanitaria entre reinos y bloqueo naval de los puertos.
            if ka != kb && (self.quarantined(ka) || self.quarantined(kb)) {
                continue;
            }
            if sea && (self.blockaded(ka) || self.blockaded(kb)) {
                continue;
            }
            // Un barco carga mucho más que un carro.
            let merchant = |k: u16| -> f32 { (if self.extra.kin.get(k as usize).map_or(false, |e| e.leader_trait == 2) { 1.25 } else { 1.0 }) * if self.dogma_of(k) == 2 { 1.1 } else { 1.0 } };
            let rate_mult = (1.3 - (self.fin_rate(ka as usize) + self.fin_rate(kb as usize)) * 1.5).clamp(0.5, 1.3);
            let cap = 2.5 * rate_mult * mult * merchant(ka).max(merchant(kb)) * (if sea { 3.0 * (1.0 + 0.2 * self.tech_lvl(ka, 2).max(self.tech_lvl(kb, 2)) as f32) } else { 1.0 }) * (1.0 + 0.5 * (self.villages[a].age.max(self.villages[b].age)) as f32);
            let route_cost = len as f32 * if sea { 0.0007 } else { 0.0015 };
            for dir in 0..2 {
                let (s, d) = if dir == 0 { (a, b) } else { (b, a) };
                // El arancel lo cobra el reino comprador sobre lo que le vende el otro.
                let (allowed, tariff) = if dir == 0 { (ok_ab, tariff_ab) } else { (ok_ba, tariff_ba) };
                // Con embargo todavía hay contrabando: poco volumen, sobreprecio y ningún arancel para el Estado.
                let smuggle = !allowed;
                let (tariff, cap) = if smuggle { (0.0, cap * 0.3) } else { (tariff, cap) };
                for g in 0..GOODS {
                    let (ps, pd) = (self.extra.vil[s].price[g], self.extra.vil[d].price[g]);
                    if pd <= ps * (1.15 + route_cost) {
                        continue;
                    }
                    let surplus = self.stock_of(s, g) - self.target_of(s, g) * 0.7;
                    let need = self.target_of(d, g) - self.stock_of(d, g);
                    let mut q = surplus.min(need).min(cap);
                    if q < 0.5 {
                        continue;
                    }
                    let price = (ps + pd) / 2.0 * if smuggle { 1.4 } else { 1.0 };
                    let (vs_, vd_) = (self.coin_value(ks_k(self, s)), self.coin_value(ks_k(self, d)));
                    // El comprador paga en su moneda; el valor real es el mismo, las unidades no.
                    let affordable = (self.extra.vil[d].wealth * vd_ / (price * (1.0 + tariff))).max(0.0);
                    q = q.min(affordable);
                    if q < 0.5 {
                        continue;
                    }
                    q = q.floor();
                    self.add_stock(s, g, -q);
                    self.add_stock(d, g, q);
                    let pay = q * price;
                    self.extra.vil[d].wealth -= pay * (1.0 + tariff) / vd_;
                    self.extra.vil[s].wealth += pay * if smuggle { 1.1 } else { 0.9 } / vs_;
                    if tariff > 0.0 {
                        let kbuy = self.villages[d].kingdom as usize;
                        self.extra.kin[kbuy].treasury += pay * tariff / vd_;
                    }
                    let (ksel, kbuy) = (self.villages[s].kingdom as usize, self.villages[d].kingdom as usize);
                    if smuggle {
                        self.extra.fin[kbuy].black += pay;
                        self.extra.fin[ksel].black += pay;
                    }
                    if ksel != kbuy {
                        self.extra.kin[ksel].exports += pay;
                        self.extra.kin[kbuy].imports += pay;
                    }
                    self.extra.vil[s].trade_out += q;
                    self.extra.vil[d].trade_in += q;
                    if sea {
                        self.extra.seas[li].traffic += q;
                    } else {
                        self.extra.links[li].traffic += q;
                    }
                }
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Rutas: [aldea a, aldea b, tiles hechos, tiles totales, tráfico] por ruta.
    pub fn links_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.extra.links.len() * 5);
        for l in &self.extra.links {
            out.extend_from_slice(&[l.a as f32, l.b as f32, l.built as f32, l.path.len() as f32, l.traffic]);
        }
        out
    }

    /// Tiles (índice) por los que pasa una ruta.
    pub fn link_path(&self, i: u32) -> Vec<u32> {
        self.extra.links.get(i as usize).map(|l| l.path.clone()).unwrap_or_default()
    }

    /// Economía de una aldea: riqueza, herramientas, armas, mercancía comprada y vendida.
    pub fn village_econ(&self, id: u32) -> Vec<f32> {
        match self.extra.vil.get(id as usize) {
            Some(e) => vec![e.wealth, e.goods[0], e.goods[1], e.trade_in, e.trade_out],
            None => Vec::new(),
        }
    }

    /// Precio local de cada bien en una aldea.
    pub fn village_prices(&self, id: u32) -> Vec<f32> {
        self.extra.vil.get(id as usize).map(|e| e.price.to_vec()).unwrap_or_default()
    }
}
