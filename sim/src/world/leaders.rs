use super::*;

const EV_LEADER: u32 = 14;
const TRAITS: [&str; 6] = ["el Bravo", "el Sabio", "el Próspero", "el Piadoso", "el Cruel", "el Justo"];

impl World {
    /// Modificador del carácter del gobernante sobre la probabilidad de declarar guerras.
    pub(crate) fn leader_war_mult(&self, k: usize) -> f32 {
        match self.extra.kin.get(k).map(|e| e.leader_trait) {
            Some(0) => 1.6,
            Some(4) => 1.25,
            Some(5) => 0.5,
            _ => 1.0,
        }
    }

    /// Gobernantes: reinan, envejecen y mueren; la sucesión puede ser tranquila o provocar una crisis,
    /// y un gobernante sin apoyo puede ser derrocado (muy raro).
    pub(crate) fn leader_tick(&mut self) {
        self.ensure_extra();
        let tick = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            // Apoyo: la legitimidad tiende al contento medio del reino.
            let hs: Vec<f32> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).map(|i| self.extra.vil[i].happiness).collect();
            let avg = if hs.is_empty() { 70.0 } else { hs.iter().sum::<f32>() / hs.len() as f32 };
            let e = &mut self.extra.kin[k];
            e.legit += (avg - e.legit) * 0.01;
            let age_ticks = tick.wrapping_sub(e.leader_born);
            let dies = age_ticks > e.leader_life;
            let coup = avg < 28.0 && e.legit < 45.0 && self.rng.f32() < 0.0025;
            // Malestar popular: crece mientras el pueblo esté muy descontento y se enfría si no.
            let e = &mut self.extra.kin[k];
            if avg < 30.0 {
                e.uprising = (e.uprising + (30.0 - avg) * 0.12).min(100.0);
            } else {
                e.uprising = (e.uprising - 0.5).max(0.0);
            }
            let up = e.uprising;
            if up >= 45.0 && tick.wrapping_sub(e.last_protest) > 2500 {
                e.last_protest = tick;
                self.event(EV_LEADER, k as u32, 3);
            }
            if up >= 100.0 {
                self.uprising(k);
                if self.tech_lvl(k as u16, 4) >= 2 && self.rng.f32() < 0.5 {
                    self.make_republic(k);
                }
                continue;
            }
            if !dies && !coup {
                continue;
            }
            // Nuevo gobernante.
            let mut female = self.rng.f32() < 0.5;
            let mut trait_ = (self.rng.range(6)) as u8;
            let seed = self.rng.next_u64() as u32;
            let mut name = crate::names::person(seed, female);
            let mut crisis = coup || self.extra.kin[k].legit < 35.0 || self.rng.f32() < 0.1;
            // Con heredero designado la sucesión es ordenada (salvo golpe de Estado).
            self.record_reign(k);
            if let Some((hn, ht, hf)) = self.take_heir(k) {
                name = hn;
                trait_ = ht;
                female = hf;
                crisis = coup || self.extra.kin[k].legit < 22.0;
            }
            let life = 12_000 + self.rng.range(16_000);
            let e = &mut self.extra.kin[k];
            e.leader = name;
            e.leader_trait = trait_;
            e.leader_female = female;
            e.leader_born = tick.wrapping_sub(self.rng.range(4000));
            e.leader_life = life + 4000;
            e.leader_since = tick;
            e.reigns += 1;
            e.legit = if coup { 40.0 } else { 70.0 };
            if crisis {
                // Crisis de sucesión o golpe: las aldeas cercanas a la capital se agitan.
                let cap = self.kingdoms[k].capital;
                let (cx, cy) = if cap == NONE { (0.0, 0.0) } else { (self.villages[cap as usize].x, self.villages[cap as usize].y) };
                for i in 0..self.villages.len() {
                    let v = &self.villages[i];
                    if v.alive && v.kingdom as usize == k && ((v.x - cx).powi(2) + (v.y - cy).powi(2)).sqrt() < 35.0 {
                        let h = &mut self.extra.vil[i];
                        h.happiness = (h.happiness - if coup { 10.0 } else { 14.0 }).max(0.0);
                    }
                }
            }
            self.event(EV_LEADER, k as u32, if coup { 1 } else if crisis { 2 } else { 0 });
        }
    }

    /// "Rey Aelar el Sabio".
    pub(crate) fn leader_title(&self, k: usize) -> String {
        match self.extra.kin.get(k) {
            Some(e) if !e.leader.is_empty() => format!("{} {} {}", if e.leader_female { "Reina" } else { "Rey" }, e.leader, TRAITS[e.leader_trait as usize % 6]),
            _ => String::new(),
        }
    }
}

#[wasm_bindgen]
impl World {
    pub fn kingdom_leader(&self, id: u32) -> String {
        self.leader_title(id as usize)
    }

    /// Rasgo, año en que empezó a reinar, edad en años, cuántos gobernantes ha habido y legitimidad.
    pub fn kingdom_leader_info(&self, id: u32) -> Vec<f32> {
        match self.extra.kin.get(id as usize) {
            Some(e) => vec![
                e.leader_trait as f32,
                (e.leader_since / YEAR) as f32,
                ((self.tick as u32).wrapping_sub(e.leader_born) / YEAR) as f32 + 25.0,
                e.reigns as f32,
                e.legit,
            ],
            None => Vec::new(),
        }
    }
}

impl World {
    /// Estalla la revuelta: según la fuerza del ejército y la crueldad del gobernante, el pueblo derroca al líder,
    /// el gobierno la reprime o las provincias rebeldes se separan en guerra civil.
    pub(crate) fn uprising(&mut self, k: usize) {
        let tick = self.tick as u32;
        let (soldiers, pop): (f32, f32) = self.villages.iter().filter(|v| v.alive && v.kingdom as usize == k).fold((0.0, 0.0), |a, v| (a.0 + v.jobs[3] as f32, a.1 + v.pop as f32));
        let tyrant = self.extra.kin[k].leader_trait == 4;
        let strong_army = soldiers > pop * 0.12;
        let roll = self.rng.f32();
        let repress = if strong_army && tyrant { roll < 0.55 } else { roll < 0.2 };
        if repress {
            self.repress(k);
            let e = &mut self.extra.kin[k];
            e.leader_trait = 4;
            e.legit = (e.legit - 20.0).max(0.0);
            e.uprising = 40.0;
            self.event(EV_LEADER, k as u32, 5);
        } else if self.rng.f32() < 0.55 {
            // El pueblo derroca al líder: gobierno nuevo con reformas.
            let female = self.rng.f32() < 0.5;
            let trait_ = [1u8, 3, 5, 2][self.rng.range(4) as usize];
            let seed = self.rng.next_u64() as u32;
            let name = crate::names::person(seed, female);
            let life = 14_000 + self.rng.range(14_000);
            let e = &mut self.extra.kin[k];
            e.leader = name;
            e.leader_trait = trait_;
            e.leader_female = female;
            e.leader_born = tick;
            e.leader_life = life;
            e.leader_since = tick;
            e.reigns += 1;
            e.legit = 65.0;
            e.uprising = 0.0;
            e.tax = (e.tax * 0.6).max(0.03);
            for i in 0..self.villages.len() {
                if self.villages[i].alive && self.villages[i].kingdom as usize == k {
                    let h = &mut self.extra.vil[i];
                    h.happiness = (h.happiness + 22.0).min(100.0);
                    h.unrest = 0;
                }
            }
            self.event(EV_LEADER, k as u32, 4);
        } else {
            // Guerra civil: las provincias más descontentas y lejos de la capital se separan.
            let cap = self.kingdoms[k].capital;
            let mut rebels: Vec<usize> = (0..self.villages.len())
                .filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k && i as u16 != cap && self.kingdoms[k].villages > 2)
                .collect();
            rebels.sort_by(|&a, &b| self.extra.vil[a].happiness.total_cmp(&self.extra.vil[b].happiness));
            if let Some(&v) = rebels.first() {
                self.secede(v);
            }
            self.extra.kin[k].uprising = 30.0;
            self.event(EV_LEADER, k as u32, 6);
        }
    }

    /// El ejército reprime: muere parte de la población de las aldeas más descontentas.
    fn repress(&mut self, k: usize) {
        let mut i = self.wait.len();
        while i > 0 {
            i -= 1;
            let v = self.home[i];
            if v == NONE || self.villages[v as usize].kingdom as usize != k {
                continue;
            }
            if self.extra.vil[v as usize].happiness < 35.0 && self.rng.f32() < 0.12 {
                self.remove(i);
            }
        }
        for v in 0..self.villages.len() {
            if self.villages[v].alive && self.villages[v].kingdom as usize == k {
                let h = &mut self.extra.vil[v];
                h.happiness = (h.happiness - 8.0).max(0.0);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Malestar popular, si está en bancarrota (1/0), bancarrotas sufridas y periodos de insolvencia.
    pub fn kingdom_unrest(&self, id: u32) -> Vec<f32> {
        match self.extra.kin.get(id as usize) {
            Some(e) => vec![e.uprising, if e.bankrupt_until > self.tick as u32 { 1.0 } else { 0.0 }, e.bankruptcies as f32, e.insolvent as f32],
            None => Vec::new(),
        }
    }
}
