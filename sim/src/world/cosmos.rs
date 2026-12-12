use super::*;

/// Eventos del cosmos (kind 35): b = 0 primer alunizaje, 1 primer humano en Marte.
const EV_COSMOS: u32 = 35;
pub(crate) const BODY_NAMES: [&str; 2] = ["la Luna", "Marte"];

impl World {
    /// Poder de un reino en el espacio: técnica, satélites y tesoro.
    pub(crate) fn space_power(&self, k: u16) -> f32 {
        let d = &self.extra.dev[k as usize];
        self.tech_lvl(k, 7) as f32 * 10.0 + d.sats.iter().sum::<f32>() * 2.0 + d.fleet * 0.2 + (self.extra.kin[k as usize].treasury.max(0.0) / 50.0).min(20.0)
    }

    /// Cada 100 ticks: la carrera espacial. La Luna exige técnica espacial 2; Marte, técnica 4, mucho dinero y que
    /// alguien lleve ya tiempo en la Luna. Solo son hitos de la historia: el primero en llegar se lleva la gloria.
    pub(crate) fn cosmos_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let sp = self.tech_lvl(k as u16, 7);
            let rich = self.extra.kin[k].treasury;
            if self.extra.x2.space.moon_first.is_none() && sp >= 2 && rich > 150.0 && self.rng.f32() < 0.08 {
                self.extra.x2.space.moon_first = Some(k as u16);
                self.extra.x2.space.moon_tick = now.max(1);
                self.extra.kin[k].treasury -= 100.0;
                self.extra.kin[k].legit = (self.extra.kin[k].legit + 12.0).min(100.0);
                let text = format!("{} es el primero en pisar la Luna", self.kingdoms[k].name);
                self.chron(1, text);
                self.event(EV_COSMOS, k as u32, 0);
            } else if self.extra.x2.space.mars_first.is_none()
                && self.extra.x2.space.moon_first.is_some()
                && now.wrapping_sub(self.extra.x2.space.moon_tick) > 3000
                && sp >= 4
                && rich > 400.0
                && self.rng.f32() < 0.05
            {
                self.extra.x2.space.mars_first = Some(k as u16);
                self.extra.x2.space.mars_tick = now.max(1);
                self.extra.kin[k].treasury -= 300.0;
                self.extra.kin[k].legit = (self.extra.kin[k].legit + 20.0).min(100.0);
                let text = format!("{} planta su bandera en Marte", self.kingdoms[k].name);
                self.chron(1, text);
                self.event(EV_COSMOS, k as u32, 1);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Atajo de pruebas: todos los reinos vivos alcanzan la técnica espacial máxima y tienen fondos.
    pub fn debug_boost_space(&mut self) {
        self.ensure_extra();
        for k in 0..self.kingdoms.len() {
            if self.kingdoms[k].alive {
                self.extra.dev[k].tech[7] = 4.5;
                self.extra.dev[k].tech[2] = 3.0;
                self.extra.kin[k].treasury = self.extra.kin[k].treasury.max(3000.0);
            }
        }
    }

    /// Hitos del espacio: [reino que pisó la Luna (-1 ninguno), tick, reino que llegó a Marte (-1 ninguno), tick].
    pub fn space_milestones(&self) -> Vec<f32> {
        let s = &self.extra.x2.space;
        vec![s.moon_first.map_or(-1.0, |k| k as f32), s.moon_tick as f32, s.mars_first.map_or(-1.0, |k| k as f32), s.mars_tick as f32]
    }
}
