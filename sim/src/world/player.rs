use super::extra::*;
use super::*;

const EV_TREATY: u32 = 13;
const GOAL_NAMES: [&str; 8] = ["Gran nación: 20.000 habitantes", "Imperio: 30 poblados", "Sabios: 12 niveles de técnica", "Reino en paz", "Potencia nuclear", "Conquistador del espacio", "Tesoro lleno: 500 monedas", "Diplomático: 2 alianzas"];

impl World {
    /// Progreso (0 a 1) de cada objetivo del reino del jugador.
    pub(crate) fn goal_progress(&self, k: usize) -> [f32; 8] {
        let kg = &self.kingdoms[k];
        let techs: f32 = self.extra.dev[k].tech.iter().map(|t| t.floor()).sum();
        let at_war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
        let sats: f32 = self.extra.dev[k].sats.iter().sum();
        let allies = self.extra.treaties.iter().filter(|t| t.kind == 6 && (t.a as usize == k || t.b as usize == k)).count() as f32;
        [
            (kg.pop as f32 / 20_000.0).min(1.0),
            (kg.villages as f32 / 30.0).min(1.0),
            (techs / 12.0).min(1.0),
            if at_war { 0.0 } else { 1.0 },
            if self.extra.dev[k].nukes >= 1 { 1.0 } else { (self.tech_lvl(k as u16, 6) as f32 / 1.0).min(0.9) },
            (sats / 1.0).min(1.0),
            (self.extra.kin[k].treasury / 500.0).clamp(0.0, 1.0),
            (allies / 2.0).min(1.0),
        ]
    }

    /// Cada 100 ticks: anota los objetivos que el jugador va cumpliendo.
    pub(crate) fn player_goals_tick(&mut self) {
        let Some(p) = self.extra.player else { return };
        let k = p as usize;
        if k >= self.kingdoms.len() || !self.kingdoms[k].alive {
            return;
        }
        let g = self.goal_progress(k);
        for i in 0..8 {
            if g[i] >= 1.0 && self.extra.goals_done & (1 << i) == 0 {
                self.extra.goals_done |= 1 << i;
                let text = format!("Objetivo cumplido por {}: {}", self.kingdoms[k].name, GOAL_NAMES[i]);
                self.chron(0, text);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// El jugador pasa a gobernar un reino (-1: vuelve a ser un dios sin reino).
    pub fn set_player(&mut self, k: i32) {
        self.ensure_extra();
        self.extra.player = if k >= 0 && (k as usize) < self.kingdoms.len() && self.kingdoms[k as usize].alive { Some(k as u16) } else { None };
        self.extra.goals_done = 0;
    }

    pub fn player_kingdom(&self) -> i32 {
        self.extra.player.map_or(-1, |p| p as i32)
    }

    /// Estado de los mandos del reino del jugador: [impuesto, política, foco (-1 ninguno), reclutamiento, tesoro].
    pub fn player_info(&self) -> Vec<f32> {
        let Some(p) = self.extra.player else { return Vec::new() };
        let k = p as usize;
        let (e, d) = (&self.extra.kin[k], &self.extra.dev[k]);
        vec![e.tax, e.policy as f32, if d.focus == 255 { -1.0 } else { d.focus as f32 }, d.draft_mult, e.treasury]
    }

    pub fn player_set_tax(&mut self, t: f32) {
        if let Some(p) = self.extra.player {
            self.extra.kin[p as usize].tax = t.clamp(0.03, 0.35);
        }
    }

    pub fn player_set_policy(&mut self, pol: u32) {
        if let Some(p) = self.extra.player {
            let k = p as usize;
            self.extra.kin[k].policy = if pol == 1 && self.extra.fin[k].standard != 0 { 0 } else { pol.min(6) as u8 };
        }
    }

    pub fn player_set_focus(&mut self, t: i32) {
        if let Some(p) = self.extra.player {
            self.extra.dev[p as usize].focus = if t >= 0 && (t as usize) < TECHS { t as u8 } else { 255 };
        }
    }

    pub fn player_set_draft(&mut self, m: f32) {
        if let Some(p) = self.extra.player {
            self.extra.dev[p as usize].draft_mult = m.clamp(0.4, 1.6);
        }
    }

    /// Ordena una campaña: estrategia (0 a 4) contra una aldea enemiga.
    pub fn player_campaign(&mut self, strat: u32, target: u32) -> bool {
        let Some(p) = self.extra.player else { return false };
        let t = target as usize;
        if t >= self.villages.len() || !self.villages[t].alive {
            return false;
        }
        let k = self.villages[t].kingdom;
        if k == p || !self.at_war(p, k) {
            return false;
        }
        let c = &mut self.extra.camp[p as usize];
        c.strat = strat.min(4) as u8;
        c.target = t as u16;
        c.since = (self.tick as u32).max(1);
        true
    }

    /// Propone un tratado: 0 aceptado, 1 rechazado, 2 no válido. Embargos y aranceles son unilaterales.
    pub fn player_propose(&mut self, kind: u32, other: u32) -> u32 {
        let Some(p) = self.extra.player else { return 2 };
        let o = other as u16;
        if o == p || (o as usize) >= self.kingdoms.len() || !self.kingdoms[o as usize].alive || self.at_war(p, o) {
            return 2;
        }
        let kind = kind as u8;
        let trust = self.trust_of(p, o);
        let ruthless = self.extra.kin[o as usize].character == 0;
        let (ok, bilateral) = match kind {
            1 => (trust > -10.0, true),
            2 => (self.has_treaty(1, p, o, false) && trust > 10.0, true),
            5 => (trust > 10.0 + if ruthless { 10.0 } else { 0.0 }, true),
            6 => (trust > 35.0 && !ruthless, true),
            3 | 4 => (true, false),
            _ => return 2,
        };
        if (bilateral && self.has_treaty(kind, p, o, false)) || (!bilateral && self.has_treaty(kind, p, o, true)) {
            return 2;
        }
        if !ok {
            self.add_trust(p, o, -2.0);
            return 1;
        }
        self.extra.treaties.push(Treaty { a: p, b: o, kind, since: self.tick as u32 });
        self.event(EV_TREATY, p as u32 | (o as u32) << 16, kind as u32);
        self.add_trust(p, o, if bilateral { 8.0 } else { -12.0 });
        0
    }

    /// Rompe un tratado vigente del jugador con otro reino.
    pub fn player_cancel_treaty(&mut self, kind: u32, other: u32) {
        let Some(p) = self.extra.player else { return };
        let o = other as u16;
        let kind = kind as u8;
        if kind == 5 && self.has_treaty(5, p, o, false) {
            self.break_pact(p, o);
            return;
        }
        self.extra.treaties.retain(|t| !(t.kind == kind && ((t.a == p && t.b == o) || (t.a == o && t.b == p))));
        self.add_trust(p, o, -10.0);
    }

    /// Objetivos del reino del jugador: [progreso 0 a 1, cumplido 0/1] por objetivo.
    pub fn player_goals(&self) -> Vec<f32> {
        let Some(p) = self.extra.player else { return Vec::new() };
        let g = self.goal_progress(p as usize);
        let mut out = Vec::new();
        for i in 0..8 {
            out.extend_from_slice(&[g[i], (self.extra.goals_done & (1 << i) != 0) as u32 as f32]);
        }
        out
    }

    pub fn goal_name(&self, i: u32) -> String {
        GOAL_NAMES.get(i as usize).map_or(String::new(), |s| s.to_string())
    }
}
