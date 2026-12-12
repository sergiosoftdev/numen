use super::extra::*;
use super::*;

/// Eventos de sociedad (kind 31): b = 0 elecciones (partido ganador << 8), 1 huelga general, 2 refugiados (n << 8, a = aldea de origen), 3 república.
const EV_SOC: u32 = 31;
pub(crate) const PARTY_NAMES: [&str; 3] = ["Conservador", "Liberal", "Nacionalista"];

impl World {
    /// Convierte un reino en república (tras una revolución o una larga crisis de legitimidad).
    pub(crate) fn make_republic(&mut self, k: usize) {
        if self.extra.dev[k].regime == 1 {
            return;
        }
        self.extra.dev[k].regime = 1;
        self.extra.dev[k].last_election = self.tick as u32;
        self.extra.dev[k].heir.clear();
        self.event(EV_SOC, k as u32, 3);
        // Una revolución se ve: arden edificios de la capital.
        let cap = self.kingdoms[k].capital;
        if cap != NONE && self.villages[cap as usize].alive {
            for _ in 0..(self.villages[cap as usize].houses / 8).min(10) {
                self.damage_house(cap as usize);
            }
        }
        let text = format!("{} se proclama república", self.kingdoms[k].name);
        self.chron(7, text);
    }

    /// Cada 100 ticks: repúblicas con elecciones y partidos; huelgas generales en reinos industriales descontentos.
    pub(crate) fn politics2_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let ku = k as u16;
            let print = self.tech_lvl(ku, 4);
            let (avg_happy, villages): (f32, f32) = {
                let hs: Vec<f32> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).map(|i| self.extra.vil[i].happiness).collect();
                (if hs.is_empty() { 70.0 } else { hs.iter().sum::<f32>() / hs.len() as f32 }, hs.len() as f32)
            };
            if villages < 1.0 {
                continue;
            }
            let war = self.wars.iter().any(|w| w.0 == ku || w.1 == ku);
            // Una monarquía sin legitimidad en un reino ilustrado puede acabar en república.
            if self.extra.dev[k].regime == 0 && print >= 3 && self.extra.kin[k].legit < 30.0 && self.rng.f32() < 0.004 {
                self.make_republic(k);
            }
            // Elecciones cada tres años.
            if self.extra.dev[k].regime == 1 && now.wrapping_sub(self.extra.dev[k].last_election) > 2400 {
                let legit = self.extra.kin[k].legit;
                let trade = self.extra.treaties.iter().filter(|t| (t.kind == 1 || t.kind == 2) && (t.a == ku || t.b == ku)).count() as f32;
                let unemp = self.extra.fin.get(k).map_or(0.0, |f| f.unemployment);
                let noise = |r: &mut crate::rng::Rng| r.f32() * 0.25;
                let s = [
                    0.5 * legit / 100.0 + if war { 0.0 } else { 0.3 } + noise(&mut self.rng),
                    (trade * 0.12).min(0.5) + avg_happy / 200.0 + noise(&mut self.rng),
                    if war { 0.55 } else { 0.1 } + unemp * 0.8 + noise(&mut self.rng),
                ];
                self.extra.dev[k].parties = s;
                let winner = (0..3).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap_or(0);
                self.record_reign(k);
                let seed = self.rng.next_u64() as u32;
                let female = self.rng.f32() < 0.5;
                let (traits, character): ([u8; 2], u8) = match winner {
                    0 => ([3, 5], 2),
                    1 => ([2, 1], 1),
                    _ => ([0, 4], 0),
                };
                let tr = traits[self.rng.range(2) as usize];
                let name = crate::names::person(seed, female);
                let e = &mut self.extra.kin[k];
                e.leader = name;
                e.leader_trait = tr;
                e.leader_female = female;
                e.leader_since = now;
                e.leader_born = now.wrapping_sub(self.rng.range(4000));
                e.leader_life = 14_000 + self.rng.range(8000);
                e.reigns += 1;
                e.legit = 72.0;
                e.character = character;
                self.extra.dev[k].last_election = now;
                self.event(EV_SOC, k as u32, (winner as u32) << 8);
                let text = format!("Elecciones en {}: gana el partido {}", self.kingdoms[k].name, PARTY_NAMES[winner].to_lowercase());
                self.chron(7, text);
            }
            // Huelga general: paro alto y descontento en reinos con industria.
            let unemp = self.extra.fin.get(k).map_or(0.0, |f| f.unemployment);
            let industrial = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k && self.villages[i].age >= 2).count();
            if industrial >= 2 && unemp > 0.28 && avg_happy < 42.0 && now.wrapping_sub(self.extra.dev[k].last_gstrike) > 4000 && self.rng.f32() < 0.15 {
                self.extra.dev[k].last_gstrike = now.max(1);
                for i in 0..self.villages.len() {
                    if self.villages[i].alive && self.villages[i].kingdom as usize == k && self.villages[i].age >= 2 {
                        self.extra.fvil[i].strike_until = now + 800;
                        self.extra.fvil[i].last_strike = now;
                    }
                }
                self.event(EV_SOC, k as u32, 1);
                let text = format!("Huelga general en {}: la industria se paraliza", self.kingdoms[k].name);
                self.chron(7, text);
            }
        }
    }

    /// Los refugiados de una zona radiactiva o arrasada son un evento: se avisa de los grandes éxodos.
    pub(crate) fn refugee_event(&mut self, v: usize, n: u32) {
        if n >= 20 {
            self.event(EV_SOC, v as u32, 2 | n.min(255) << 8);
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Política de un reino: [régimen (0 monarquía, 1 república), apoyo conservador, liberal, nacionalista, años desde las elecciones].
    pub fn kingdom_politics(&self, id: u32) -> Vec<f32> {
        match self.extra.dev.get(id as usize) {
            Some(d) => vec![d.regime as f32, d.parties[0], d.parties[1], d.parties[2], (self.tick as u32).wrapping_sub(d.last_election) as f32 / YEAR as f32],
            None => Vec::new(),
        }
    }

    pub fn party_name(&self, i: u32) -> String {
        PARTY_NAMES.get(i as usize).map_or(String::new(), |s| s.to_string())
    }
}
