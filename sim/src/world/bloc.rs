use super::extra::*;
use super::*;

const EV_TREATY: u32 = 13;
/// Eventos del consejo mundial (kind 32): b = resolución (0 sanciones, 1 paz obligatoria, 2 desarme) | síes << 8 | noes << 16.
const EV_COUNCIL: u32 = 32;

impl World {
    /// Componentes conexas del grafo de alianzas: bloque de cada reino (el menor índice del bloque).
    pub(crate) fn blocs(&self) -> Vec<u16> {
        let n = self.kingdoms.len();
        let mut p: Vec<usize> = (0..n).collect();
        fn find(p: &mut Vec<usize>, x: usize) -> usize {
            let mut r = x;
            while p[r] != r {
                r = p[r];
            }
            let mut c = x;
            while p[c] != r {
                let nx = p[c];
                p[c] = r;
                c = nx;
            }
            r
        }
        for t in self.extra.treaties.iter().filter(|t| t.kind == 6) {
            let (a, b) = (find(&mut p, t.a as usize), find(&mut p, t.b as usize));
            if a != b {
                p[a.max(b)] = a.min(b);
            }
        }
        (0..n).map(|i| find(&mut p, i) as u16).collect()
    }

    /// Cada 100 ticks: alianzas entre vecinos que se fían, consejo mundial y venta de armas a los países en guerra.
    pub(crate) fn bloc_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        // Alianzas militares.
        for (a, b) in self.contacts.clone() {
            if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive || self.at_war(a, b) || self.extra.player == Some(a) || self.extra.player == Some(b) || self.has_treaty(6, a, b, false) {
                continue;
            }
            let (ca, cb) = (self.extra.kin[a as usize].character, self.extra.kin[b as usize].character);
            if self.trust_of(a, b) > 35.0 && ca != 2 && cb != 2 && self.rng.f32() < 0.006 {
                self.extra.treaties.push(Treaty { a, b, kind: 6, since: now });
                self.event(EV_TREATY, a as u32 | (b as u32) << 16, 6);
                let text = format!("{} y {} sellan una alianza militar", self.kingdoms[a as usize].name, self.kingdoms[b as usize].name);
                self.chron(7, text);
            }
        }
        self.arms_trade();
        if now.wrapping_sub(self.extra.council_last) > 3200 {
            self.extra.council_last = now.max(1);
            self.council();
        }
    }

    /// Los reinos con industria venden armas a sus socios en guerra.
    fn arms_trade(&mut self) {
        for (a, b, _) in self.wars.clone() {
            for s in [a, b] {
                let su = s as usize;
                if !self.kingdoms[su].alive {
                    continue;
                }
                for c in 0..self.kingdoms.len() as u16 {
                    if c == s || !self.kingdoms[c as usize].alive || self.at_war(c, s) || self.tech_lvl(c, 1) < 1 {
                        continue;
                    }
                    let partner = self.has_treaty(6, c, s, false) || self.has_treaty(2, c, s, false) || self.has_treaty(1, c, s, false);
                    if !partner || self.rng.f32() > 0.15 {
                        continue;
                    }
                    let value = ((self.kingdoms[c as usize].pop as f32).sqrt() * 0.4).min(self.extra.kin[su].treasury.max(0.0) * 0.1);
                    if value < 1.0 {
                        continue;
                    }
                    self.extra.kin[su].treasury -= value;
                    self.extra.kin[c as usize].treasury += value * 0.9;
                    self.extra.kin[c as usize].exports += value;
                    let d = &mut self.extra.dev[su];
                    d.supply = (d.supply + 3.0).min(100.0);
                    if let Some(cm) = self.extra.camp.get_mut(su) {
                        cm.morale = (cm.morale + 2.0).min(100.0);
                    }
                    if self.extra.dev[su].infamy > 40.0 {
                        self.add_infamy_pub(c as usize, 1.0);
                    }
                    if self.rng.f32() < 0.05 {
                        let text = format!("{} vende armas a {} en plena guerra", self.kingdoms[c as usize].name, self.kingdoms[su].name);
                        self.chron(5, text);
                    }
                }
            }
        }
    }

    /// Consejo mundial: cada pocos años los reinos votan una resolución (sanciones, paz obligatoria o desarme).
    fn council(&mut self) {
        let members: Vec<u16> = (0..self.kingdoms.len() as u16).filter(|&k| self.kingdoms[k as usize].alive && self.kingdoms[k as usize].pop >= 100).collect();
        if members.len() < 4 {
            return;
        }
        let kind = self.rng.range(3);
        let vote = |w: &mut World, k: u16, base: f32| -> bool {
            let tr = w.extra.kin[k as usize].leader_trait;
            let bias = match tr {
                5 | 3 => 0.25,
                4 => -0.25,
                _ => 0.0,
            };
            w.rng.f32() < (base + bias).clamp(0.05, 0.95)
        };
        match kind {
            0 => {
                // Sanciones contra el reino con peor fama.
                let Some(&target) = members.iter().filter(|&&k| self.extra.dev[k as usize].infamy >= 35.0).max_by(|&&a, &&b| self.extra.dev[a as usize].infamy.total_cmp(&self.extra.dev[b as usize].infamy)) else { return };
                let (mut yes, mut no) = (Vec::new(), 0u32);
                for &k in &members {
                    if k == target {
                        continue;
                    }
                    let allied = self.has_treaty(6, k, target, false);
                    if !allied && vote(self, k, 0.65) {
                        yes.push(k);
                    } else {
                        no += 1;
                    }
                }
                if yes.len() as u32 > no {
                    for &k in &yes {
                        if !self.has_treaty(3, k, target, true) {
                            self.extra.treaties.push(Treaty { a: k, b: target, kind: 3, since: self.tick as u32 });
                        }
                    }
                    let e = &mut self.extra.kin[target as usize];
                    e.legit = (e.legit - 6.0).max(0.0);
                    self.event(EV_COUNCIL, target as u32, (yes.len() as u32) << 8 | no << 16);
                    let text = format!("El consejo mundial sanciona a {} ({} votos a favor, {} en contra)", self.kingdoms[target as usize].name, yes.len(), no);
                    self.chron(7, text);
                }
            }
            1 => {
                // Paz obligatoria para la guerra más larga.
                let now = self.tick as u32;
                let Some((idx, &(a, b, start))) = self.wars.iter().enumerate().filter(|(_, w)| now.wrapping_sub(w.2) > 4000).min_by_key(|(_, w)| w.2) else { return };
                let (mut yes, mut no) = (0u32, 0u32);
                for &k in &members {
                    if k == a || k == b {
                        continue;
                    }
                    if vote(self, k, 0.6) {
                        yes += 1;
                    } else {
                        no += 1;
                    }
                }
                let _ = start;
                if yes > no {
                    self.end_war(idx);
                    self.event(EV_COUNCIL, a as u32 | (b as u32) << 16, 1 | yes << 8 | no << 16);
                    let text = format!("El consejo mundial impone la paz entre {} y {}", self.kingdoms[a as usize].name, self.kingdoms[b as usize].name);
                    self.chron(5, text);
                }
            }
            _ => {
                // Desarme: las potencias nucleares reducen sus arsenales.
                let nuclear: Vec<u16> = members.iter().copied().filter(|&k| self.extra.dev[k as usize].nukes >= 1).collect();
                if nuclear.len() < 2 {
                    return;
                }
                let (mut yes, mut no) = (0u32, 0u32);
                for &k in &members {
                    if vote(self, k, 0.55) {
                        yes += 1;
                    } else {
                        no += 1;
                    }
                }
                if yes > no {
                    let mut dismantled = 0u32;
                    for &k in &nuclear {
                        let d = &mut self.extra.dev[k as usize];
                        let cut = (d.nukes as u32 + 1) / 2;
                        d.nukes -= cut as u8;
                        dismantled += cut;
                    }
                    self.event(EV_COUNCIL, 0, 2 | yes << 8 | no << 16);
                    let text = format!("Tratado de desarme del consejo mundial: se desmantelan {dismantled} bombas atómicas");
                    self.chron(7, text);
                }
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Bloque de cada reino vivo: [reino, bloque] por reino que tiene alguna alianza.
    pub fn blocs_info(&self) -> Vec<f32> {
        let b = self.blocs();
        let mut out = Vec::new();
        for k in 0..self.kingdoms.len() {
            if self.kingdoms[k].alive && self.extra.treaties.iter().any(|t| t.kind == 6 && (t.a as usize == k || t.b as usize == k)) {
                out.extend_from_slice(&[k as f32, b[k] as f32]);
            }
        }
        out
    }

    /// Nombre del bloque: el del reino más poblado que lo forma.
    pub fn bloc_name(&self, id: u32) -> String {
        let b = self.blocs();
        let lead = (0..self.kingdoms.len()).filter(|&k| self.kingdoms[k].alive && b[k] as u32 == id).max_by_key(|&k| self.kingdoms[k].pop);
        lead.map_or(String::new(), |k| format!("Bloque de {}", self.kingdoms[k].name))
    }
}
