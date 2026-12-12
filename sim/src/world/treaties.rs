use super::extra::*;
use super::*;

const EV_TREATY: u32 = 13;

impl World {
    pub(crate) fn trust_of(&self, a: u16, b: u16) -> f32 {
        self.extra.trust.iter().find(|t| (t.0 == a && t.1 == b) || (t.0 == b && t.1 == a)).map_or(0.0, |t| t.2)
    }

    pub(crate) fn add_trust(&mut self, a: u16, b: u16, d: f32) {
        if let Some(t) = self.extra.trust.iter_mut().find(|t| (t.0 == a && t.1 == b) || (t.0 == b && t.1 == a)) {
            t.2 = (t.2 + d).clamp(-100.0, 100.0);
        } else {
            self.extra.trust.push((a.min(b), a.max(b), d.clamp(-100.0, 100.0)));
        }
    }

    pub(crate) fn has_treaty(&self, kind: u8, a: u16, b: u16, directed: bool) -> bool {
        self.extra.treaties.iter().any(|t| t.kind == kind && if directed { t.a == a && t.b == b } else { (t.a == a && t.b == b) || (t.a == b && t.b == a) })
    }

    /// Condiciones del comercio entre dos reinos: ¿se permite?, arancel y multiplicador de volumen.
    pub(crate) fn trade_terms(&self, seller: u16, buyer: u16) -> (bool, f32, f32) {
        if seller == buyer {
            return (true, 0.0, 1.0);
        }
        if self.at_war(seller, buyer) || self.has_treaty(3, seller, buyer, false) {
            return (false, 0.0, 1.0);
        }
        let tariff = if self.has_treaty(4, buyer, seller, true) { 0.22 } else { 0.0 };
        let mult = if self.has_treaty(2, seller, buyer, false) {
            2.0
        } else if self.has_treaty(1, seller, buyer, false) {
            1.5
        } else {
            1.0
        };
        (true, tariff, mult)
    }

    fn sign(&mut self, kind: u8, a: u16, b: u16) {
        self.extra.treaties.push(Treaty { a, b, kind, since: self.tick as u32 });
        self.event(EV_TREATY, a as u32 | (b as u32) << 16, kind as u32);
    }

    /// Diplomacia económica: tratados, aranceles y embargos que deciden los gobiernos según su carácter.
    pub(crate) fn treaty_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        // Se levantan aranceles y embargos viejos; hay que haber pasado tiempo y no estar en guerra.
        let mut lifted = Vec::new();
        for (i, t) in self.extra.treaties.iter().enumerate() {
            let age = now.wrapping_sub(t.since);
            if (t.kind == 3 || t.kind == 4) && age > 4000 && self.rng.f32() < 0.02 {
                lifted.push(i);
            }
            if !self.kingdoms[t.a as usize].alive || !self.kingdoms[t.b as usize].alive {
                lifted.push(i);
            }
        }
        lifted.sort_unstable();
        lifted.dedup();
        for i in lifted.into_iter().rev() {
            self.extra.treaties.remove(i);
        }

        for (a, b) in self.contacts.clone() {
            if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive || self.at_war(a, b) || self.extra.player == Some(a) || self.extra.player == Some(b) {
                continue;
            }
            let (ca, cb) = (self.extra.kin[a as usize].character, self.extra.kin[b as usize].character);
            let trust = self.trust_of(a, b);
            let roll = self.rng.f32();
            let has_free = self.has_treaty(1, a, b, false) || self.has_treaty(2, a, b, false);
            let (ea, eb) = (&self.extra.kin[a as usize], &self.extra.kin[b as usize]);
            // Quién tiene déficit comercial y quiere protegerse con aranceles.
            let a_deficit = ea.imports > ea.exports * 1.6 + 1.0;
            let b_deficit = eb.imports > eb.exports * 1.6 + 1.0;
            if !has_free && trust >= 0.0 && (((ca == 1 || cb == 1) && roll < 0.08) || roll < 0.02) {
                self.sign(1, a, b);
                self.add_trust(a, b, 8.0);
            } else if has_free && !self.has_treaty(2, a, b, false) && ca == 1 && cb == 1 && trust > 15.0 && roll < 0.02 {
                self.sign(2, a, b);
                self.add_trust(a, b, 10.0);
            } else if !has_free && a_deficit && ca != 1 && trust < 10.0 && !self.has_treaty(4, a, b, true) && roll < 0.025 {
                self.sign(4, a, b);
                self.add_trust(a, b, -10.0);
            } else if !has_free && b_deficit && cb != 1 && trust < 10.0 && !self.has_treaty(4, b, a, true) && roll < 0.025 {
                self.sign(4, b, a);
                self.add_trust(a, b, -10.0);
            } else if !has_free && trust < -25.0 && (ca == 0 || cb == 0) && roll < 0.04 {
                // Los belicistas bloquean a quien no se fía.
                let (x, y) = if ca == 0 { (a, b) } else { (b, a) };
                if !self.has_treaty(3, x, y, false) {
                    self.sign(3, x, y);
                    self.add_trust(a, b, -12.0);
                }
            } else if self.has_treaty(4, a, b, true) && !self.has_treaty(4, b, a, true) && roll < 0.1 {
                // Represalia: arancel con arancel.
                self.sign(4, b, a);
                self.add_trust(a, b, -6.0);
            }
            // El comercio sostenido sube la confianza; el choque de intereses la baja.
            let t: f32 = self.extra.links.iter().filter(|l| {
                let (ka, kb) = (self.villages[l.a as usize].kingdom, self.villages[l.b as usize].kingdom);
                (ka == a && kb == b) || (ka == b && kb == a)
            }).map(|l| l.traffic).sum();
            self.add_trust(a, b, (t * 0.02).min(2.0) - 0.15);
        }
    }

    /// Pide prestado al vecino más solvente. Devuelve si lo ha conseguido.
    pub(crate) fn try_borrow(&mut self, k: usize, need: f32) -> bool {
        if self.extra.kin[k].bankrupt_until > self.tick as u32 {
            return false;
        }
        let v = self.coin_value(k);
        let mut best: Option<(usize, f32)> = None;
        for c in 0..self.kingdoms.len() {
            if c == k || !self.kingdoms[c].alive || self.at_war(k as u16, c as u16) {
                continue;
            }
            let (vc, tc) = (self.coin_value(c), self.extra.kin[c].treasury);
            let (b1, b2) = (k as u16, c as u16);
            if tc * vc > need * v * 1.0 && self.trust_of(b1, b2) > -20.0 && best.map_or(true, |(_, w)| tc * vc > w) {
                best = Some((c, tc * vc));
            }
        }
        let Some((c, _)) = best else { return false };
        let vc = self.coin_value(c);
        self.extra.kin[c].treasury -= need * v / vc;
        self.extra.kin[k].treasury += need;
        self.extra.debts.push(Debt { creditor: c as u16, debtor: k as u16, value: need * v, since: self.tick as u32 });
        self.add_trust(k as u16, c as u16, 3.0);
        true
    }

    /// Intereses, devoluciones e impagos.
    pub(crate) fn debt_tick(&mut self) {
        let mut i = 0;
        while i < self.extra.debts.len() {
            let d = self.extra.debts[i].clone();
            let (kd, kc) = (d.debtor as usize, d.creditor as usize);
            if !self.kingdoms[kd].alive || !self.kingdoms[kc].alive {
                self.extra.debts.remove(i);
                continue;
            }
            self.extra.debts[i].value *= 1.0005 + 0.15 * self.fin_rate(kc);
            let value = self.extra.debts[i].value;
            let (vd, vc) = (self.coin_value(kd), self.coin_value(kc));
            let backing = self.reserve_value(kd);
            // Impago: la moneda del deudor se hunde o la deuda supera lo que tiene.
            if vd < 0.3 || value > backing * 1.3 {
                self.extra.debts.remove(i);
                self.add_trust(d.debtor, d.creditor, -60.0);
                self.add_grief(d.creditor, d.debtor, 60.0, 6);
                self.extra.kin[kd].prem = (self.extra.kin[kd].prem - 0.2).max(-0.5);
                if !self.has_treaty(3, d.creditor, d.debtor, false) && self.rng.f32() < 0.6 {
                    self.sign(3, d.creditor, d.debtor);
                }
                self.event(EV_TREATY, d.debtor as u32 | (d.creditor as u32) << 16, 9);
                continue;
            }
            // Devuelve parte cuando el tesoro va sobrado.
            let treasury = self.extra.kin[kd].treasury;
            if treasury > 60.0 {
                let pay_v = (treasury * 0.3 * vd).min(value);
                self.extra.kin[kd].treasury -= pay_v / vd;
                self.extra.kin[kc].treasury += pay_v / vc;
                self.extra.debts[i].value -= pay_v;
                if self.extra.debts[i].value < 0.5 {
                    self.extra.debts.remove(i);
                    self.add_trust(d.debtor, d.creditor, 5.0);
                    continue;
                }
            }
            i += 1;
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Tratados de un reino: [tipo, otro reino, quién lo impone (1 yo, 0 el otro), año] por tratado.
    pub fn kingdom_treaties(&self, id: u32) -> Vec<f32> {
        let id = id as u16;
        let mut out = Vec::new();
        for t in &self.extra.treaties {
            if t.a != id && t.b != id {
                continue;
            }
            let other = if t.a == id { t.b } else { t.a };
            out.extend_from_slice(&[t.kind as f32, other as f32, if t.a == id { 1.0 } else { 0.0 }, (t.since / YEAR) as f32]);
        }
        out
    }

    /// Deudas de un reino: [debo (1) o me deben (0), otro reino, valor].
    pub fn kingdom_debts(&self, id: u32) -> Vec<f32> {
        let id = id as u16;
        let mut out = Vec::new();
        for d in &self.extra.debts {
            if d.debtor == id {
                out.extend_from_slice(&[1.0, d.creditor as f32, d.value]);
            } else if d.creditor == id {
                out.extend_from_slice(&[0.0, d.debtor as f32, d.value]);
            }
        }
        out
    }
}
