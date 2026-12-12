use super::extra::*;
use super::*;

const EV_MONEY: u32 = 12;
/// Materiales que se pueden guardar como reserva: piedra, cobre, hierro y carbón.
const RESERVE_GOODS: [usize; 4] = [2, 3, 4, 5];
/// Cada cuántos segundos de simulación actúa el gobierno.
const GOV_PERIOD: u64 = 5;

impl World {
    pub(crate) fn reserve_value(&self, k: usize) -> f32 {
        let e = &self.extra.kin[k];
        RESERVE_GOODS.iter().map(|&g| e.reserve[g] * self.extra.world_price[g]).sum::<f32>() + e.fx
    }

    /// Dinero en circulación: lo que tienen las aldeas del reino más su tesoro.
    pub(crate) fn kingdom_supply(&self, k: usize) -> f32 {
        let mut m = self.extra.kin[k].treasury.max(0.0);
        for (i, v) in self.villages.iter().enumerate() {
            if v.alive && v.kingdom as usize == k {
                m += self.extra.vil[i].wealth.max(0.0);
            }
        }
        m
    }

    /// Valor de la moneda de un reino (para convertir precios y pagos).
    pub(crate) fn coin_value(&self, k: usize) -> f32 {
        self.extra.kin.get(k).map_or(1.0, |e| e.v.max(0.05))
    }

    /// Hacienda de cada reino: impuestos, gasto militar, déficit, emisión y valor de la moneda.
    pub(crate) fn money_tick(&mut self) {
        self.ensure_extra();
        // Precio medio de cada bien en el mundo.
        let mut sum = [0.0f32; GOODS];
        let mut n = 0.0;
        for (v, vil) in self.villages.iter().enumerate() {
            if vil.alive {
                for g in 0..GOODS {
                    sum[g] += self.extra.vil[v].price[g];
                }
                n += 1.0;
            }
        }
        for g in 0..GOODS {
            self.extra.world_price[g] = if n > 0.0 { sum[g] / n } else { BASE_PRICE[g] };
        }
        if (self.tick / ECO_PERIOD) % GOV_PERIOD != 0 {
            return;
        }
        let tick = self.tick as u32;
        self.treaty_tick();
        self.debt_tick();
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let v = self.extra.kin[k].v.max(0.05);
            let at_war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
            let tax = self.extra.kin[k].tax;
            let mut taxed = 0.0f32;
            let mut soldiers = 0u32;
            let mut in_kind = [0.0f32; GOODS];
            for vi in 0..self.villages.len() {
                if !self.villages[vi].alive || self.villages[vi].kingdom as usize != k {
                    continue;
                }
                soldiers += self.villages[vi].jobs[3];
                // Impuesto en dinero: sobre la población y el comercio.
                let ex = &self.extra.vil[vi];
                let mut due = tax * (0.012 * self.villages[vi].pop as f32 + 0.25 * ex.trade_out) / v;
                // Los gremios regatean el impuesto, una huelga lo paraliza y el descontento fomenta la evasión.
                let (guild, striking) = self.extra.fvil.get(vi).map_or((0.0, false), |f| (f.guild, f.strike_until > tick));
                due *= 1.0 - 0.25 * guild;
                if striking {
                    due = 0.0;
                }
                let evade = (((tax - 0.12) * 2.0 + (50.0 - ex.happiness) / 120.0).clamp(0.0, 0.6)) * (1.0 - 0.5 * guild);
                let evaded = due * evade;
                due -= evaded;
                self.extra.fin[k].evaded += evaded * v;
                let paid = due.min(self.extra.vil[vi].wealth.max(0.0));
                self.extra.vil[vi].wealth -= paid;
                taxed += paid;
                // Impuesto en especie: un poco del excedente de materiales va a la reserva.
                for &g in &RESERVE_GOODS {
                    let surplus = self.stock_of(vi, g) - self.target_of(vi, g);
                    if surplus > 1.0 {
                        let take = (surplus * 0.15 * (tax / 0.1)).min(3.0).floor();
                        if take >= 1.0 {
                            self.add_stock(vi, g, -take);
                            in_kind[g] += take;
                        }
                    }
                }
            }
            let e = &mut self.extra.kin[k];
            e.treasury += taxed;
            for g in 0..GOODS {
                e.reserve[g] += in_kind[g];
            }
            // Gasto: paga a los soldados (el dinero vuelve a las aldeas que los mantienen).
            let pay_value = soldiers as f32 * if at_war { 0.008 } else { 0.003 };
            let pay = pay_value / v;
            e.treasury -= pay;
            if pay > 0.0 {
                let holders: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k && self.villages[i].jobs[3] > 0).collect();
                for &i in &holders {
                    self.extra.vil[i].wealth += pay / holders.len() as f32;
                }
            }

            // Acuñación respaldada: el dinero nuevo solo nace contra reservas que lo cubren (no inflaciona).
            let backing_now = self.reserve_value(k);
            let supply_now = self.kingdom_supply(k);
            if !self.extra.kin[k].hist.is_empty() && supply_now < backing_now * 0.92 {
                let mint = (backing_now * 0.97 - supply_now).min(backing_now * 0.25);
                self.extra.kin[k].treasury += mint;
            }
            let treasury = self.extra.kin[k].treasury;

            // El gobierno decide qué hacer con el déficit o el superávit según su carácter.
            let character = self.extra.kin[k].character;
            let roll = self.rng.f32();
            let mut policy = 0u8;
            let player = self.extra.player == Some(k as u16);
            let (player_tax, player_policy) = (self.extra.kin[k].tax, self.extra.kin[k].policy);
            if treasury < 0.0 {
                let need = -treasury;
                policy = match character {
                    0 if at_war => {
                        if roll < 0.7 {
                            1
                        } else {
                            3
                        }
                    }
                    0 => {
                        if roll < 0.4 {
                            2
                        } else if roll < 0.65 {
                            5
                        } else {
                            3
                        }
                    }
                    1 => {
                        if roll < 0.35 {
                            2
                        } else if roll < 0.65 {
                            3
                        } else if roll < 0.9 {
                            5
                        } else {
                            1
                        }
                    }
                    2 => {
                        if roll < 0.45 {
                            4
                        } else if roll < 0.7 {
                            5
                        } else {
                            2
                        }
                    }
                    _ => {
                        if roll < 0.4 {
                            1
                        } else if roll < 0.6 {
                            5
                        } else {
                            2
                        }
                    }
                };
                // Pedir prestado: primero a un vecino rico, luego bonos a la gente; si no, subir impuestos.
                if policy == 5 && !self.try_borrow(k, need) {
                    policy = if self.issue_bonds(k, need) { 6 } else { 2 };
                }
                // Con patrón oro o plata no se puede imprimir dinero.
                if policy == 1 && self.extra.fin[k].standard != 0 {
                    policy = 2;
                }
                match policy {
                    1 => {
                        // Imprime dinero: más unidades con el mismo respaldo, la moneda pierde valor.
                        self.extra.kin[k].treasury += need;
                    }
                    2 => {
                        let e = &mut self.extra.kin[k];
                        e.tax = (e.tax + 0.02).min(0.35);
                    }
                    3 => {
                        // Vende reservas al precio mundial para cubrir el hueco.
                        let mut raised = 0.0;
                        for &g in &RESERVE_GOODS {
                            let amount = self.extra.kin[k].reserve[g] * 0.3;
                            if amount > 0.5 {
                                self.extra.kin[k].reserve[g] -= amount;
                                raised += amount * self.extra.world_price[g] / v;
                            }
                        }
                        self.extra.kin[k].treasury += raised;
                    }
                    5 | 6 => {}
                    _ => {
                        // Austeridad: recorta gasto y suaviza el impuesto.
                        let e = &mut self.extra.kin[k];
                        e.treasury += need * 0.5;
                    }
                }
            } else if treasury > 10.0 {
                // Superávit: baja impuestos, guarda una parte como divisas y gasta el resto en la gente (así circula el dinero).
                let e = &mut self.extra.kin[k];
                e.tax = (e.tax - 0.01).max(0.03);
                let save = (e.treasury - 10.0) * 0.15;
                e.treasury -= save;
                e.fx += save * e.v;
                let spend = (e.treasury - 10.0) * 0.4;
                e.treasury -= spend;
                let people: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).collect();
                let total_pop: f32 = people.iter().map(|&i| self.villages[i].pop as f32).sum::<f32>().max(1.0);
                for &i in &people {
                    self.extra.vil[i].wealth += spend * self.villages[i].pop as f32 / total_pop;
                }
            }
            if player {
                // El jugador fija sus impuestos y su política: la IA no los toca.
                self.extra.kin[k].tax = player_tax;
                policy = player_policy;
            }
            self.extra.kin[k].policy = policy;

            // Valor de la moneda: respaldo entre dinero en circulación, más la prima por balanza comercial.
            let backing_goods = self.reserve_value(k) - self.extra.kin[k].fx;
            let supply = self.kingdom_supply(k);
            if self.extra.kin[k].hist.is_empty() {
                // La moneda nace a la par: el respaldo cubre exactamente el dinero que ya circula.
                self.extra.kin[k].fx = (supply - backing_goods).max(8.0);
            }
            let backing = self.reserve_value(k);
            let e = &mut self.extra.kin[k];
            e.money = supply;
            let bal = e.exports - e.imports;
            e.prem += bal * 0.004 / (1.0 + (e.exports + e.imports) * 0.05);
            e.prem = (e.prem * 0.97).clamp(-0.5, 0.6);
            e.exports = 0.0;
            e.imports = 0.0;
            let fm = self.fin_v_mult(k);
            let e = &mut self.extra.kin[k];
            let target = (backing / supply.max(1.0)) * (1.0 + e.prem) * fm;
            let old = e.v;
            e.v = (old + (target - old) * 0.15).clamp(0.05, 5.0);
            // El dinero que la gente tiene en la mano vale lo que vale la moneda: se ajusta su cantidad nominal.
            let (v_new, v_old) = (e.v, old.max(0.05));
            e.hist.push(v_new);
            if e.hist.len() > 90 {
                e.hist.remove(0);
            }
            let _ = (v_new, v_old);

            // Insolvencia: tesoro hundido o moneda por los suelos con deudas por encima de lo que tiene.
            let debt: f32 = self.extra.debts.iter().filter(|d| d.debtor as usize == k).map(|d| d.value).sum::<f32>() + self.extra.fin[k].bonds;
            let e = &mut self.extra.kin[k];
            let broke = (e.treasury < -(supply * 0.06) - 5.0 && e.v < 0.5) || (e.v < 0.22 && debt > backing * 0.6);
            if broke {
                e.insolvent += 1;
            } else {
                e.insolvent = e.insolvent.saturating_sub(1);
            }
            if e.insolvent >= 6 && tick.wrapping_sub(e.last_event) > 800 {
                self.bankruptcy(k);
                continue;
            }

            // Crisis de la moneda: hiperinflación y recuperación (con aviso, sin repetirse a cada rato).
            let e = &mut self.extra.kin[k];
            let calm = tick.wrapping_sub(e.last_event) > 1500;
            if !e.crisis && e.v < 0.4 && calm {
                e.crisis = true;
                e.last_event = tick;
                self.event(EV_MONEY, k as u32, 0);
            } else if e.crisis && e.v > 0.7 && calm {
                e.crisis = false;
                e.last_event = tick;
                self.event(EV_MONEY, k as u32, 1);
            } else if policy == 1 && at_war && calm && self.extra.kin[k].money > 80.0 {
                self.extra.kin[k].last_event = tick;
                self.event(EV_MONEY, k as u32, 2);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Hacienda de un reino: valor de la moneda, dinero en circulación, respaldo, tesoro, impuesto,
    /// política, carácter, nombre de la moneda, exportaciones, importaciones y divisas.
    pub fn kingdom_money(&self, id: u32) -> Vec<f32> {
        let k = id as usize;
        match self.extra.kin.get(k) {
            Some(e) => vec![
                e.v,
                e.money,
                self.reserve_value(k),
                e.treasury,
                e.tax,
                e.policy as f32,
                e.character as f32,
                e.coin as f32,
                e.exports,
                e.imports,
                e.fx,
            ],
            None => Vec::new(),
        }
    }

    /// Historial del valor de la moneda de un reino.
    pub fn kingdom_money_hist(&self, id: u32) -> Vec<f32> {
        self.extra.kin.get(id as usize).map(|e| e.hist.clone()).unwrap_or_default()
    }

    /// Reservas físicas de un reino por bien.
    pub fn kingdom_reserve(&self, id: u32) -> Vec<f32> {
        self.extra.kin.get(id as usize).map(|e| e.reserve.to_vec()).unwrap_or_default()
    }
}

impl World {
    /// Bancarrota nacional: se anulan las deudas, los ahorros se esfuman al redenominar la moneda, el ejército se
    /// disuelve, el gobierno suele caer y las provincias descontentas pueden separarse.
    pub(crate) fn bankruptcy(&mut self, k: usize) {
        self.ensure_extra();
        let tick = self.tick as u32;
        // Los acreedores pierden lo prestado y desconfían; algunos imponen embargo.
        let creditors: Vec<u16> = self.extra.debts.iter().filter(|d| d.debtor as usize == k).map(|d| d.creditor).collect();
        self.extra.debts.retain(|d| d.debtor as usize != k && d.creditor as usize != k);
        for c in creditors {
            self.add_trust(k as u16, c, -50.0);
            if self.rng.f32() < 0.5 && !self.extra.treaties.iter().any(|t| t.kind == 3 && t.a == c && t.b == k as u16) {
                self.extra.treaties.push(Treaty { a: c, b: k as u16, kind: 3, since: tick });
            }
        }
        // Los ahorros de la gente se esfuman y la moneda se redenomina (nueva moneda a la par).
        for i in 0..self.villages.len() {
            if self.villages[i].alive && self.villages[i].kingdom as usize == k {
                self.extra.vil[i].wealth *= 0.35;
                let h = &mut self.extra.vil[i];
                h.happiness = (h.happiness - 25.0).max(0.0);
            }
        }
        {
            let e = &mut self.extra.kin[k];
            for r in e.reserve.iter_mut() {
                *r *= 0.4;
            }
            e.fx *= 0.4;
            e.treasury = 0.0;
            e.coin = (e.coin + 1) % 10;
            e.v = 1.0;
            e.prem = -0.3;
            e.hist.clear();
            e.tax = 0.18;
            e.insolvent = 0;
            e.crisis = false;
            e.bankruptcies += 1;
            e.bankrupt_until = tick + 4000;
            e.last_event = tick;
            e.uprising = (e.uprising + 35.0).min(99.0);
        }
        self.event(EV_MONEY, k as u32, 3);
        self.fin_bankruptcy(k);
        // El gobierno suele caer; si no, la revuelta se acerca.
        if self.rng.f32() < 0.6 {
            self.extra.kin[k].uprising = 100.0;
        }
        // Las provincias más descontentas se separan en cascada.
        let cap = self.kingdoms[k].capital;
        let mut rebels: Vec<usize> = (0..self.villages.len())
            .filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k && i as u16 != cap && self.extra.vil[i].happiness < 30.0)
            .collect();
        rebels.sort_by(|&a, &b| self.extra.vil[a].happiness.total_cmp(&self.extra.vil[b].happiness));
        let mut broke_away = 0;
        for v in rebels {
            if broke_away >= 2 || self.kingdoms[k].villages < 3 || self.villages[v].kingdom as usize != k || self.rng.f32() > 0.6 {
                continue;
            }
            self.secede(v);
            broke_away += 1;
        }
    }
}
