use super::ext2::Quest;
use super::*;

/// Evento de misiones (kind 37): a = reino, b = estado (1 cumplida, 2 fallida) | índice << 8.
const EV_QUEST: u32 = 37;
const MAX_ACTIVE: usize = 3;

impl World {
    fn starving_villages(&self, k: u16) -> usize {
        self.villages.iter().filter(|v| v.alive && v.kingdom == k && v.starving).count()
    }

    fn at_war_any(&self, k: u16) -> Option<u16> {
        self.wars.iter().find_map(|w| if w.0 == k { Some(w.1) } else if w.1 == k { Some(w.0) } else { None })
    }

    /// Cada 100 ticks: se comprueban las misiones activas y se proponen nuevas desafíos al dios.
    pub(crate) fn quest_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        // Evaluación.
        for i in 0..self.extra.x2.quest.quests.len() {
            let q = self.extra.x2.quest.quests[i].clone();
            if q.state != 0 {
                continue;
            }
            let (a, b) = (q.a, q.b);
            let alive = self.kingdoms.get(a as usize).map_or(false, |k| k.alive);
            let (mut done, mut fail) = (false, now > q.deadline || !alive);
            match q.kind {
                0 => {
                    // Hambruna: sin aldeas famélicas durante un rato seguido.
                    if alive && self.starving_villages(a) == 0 {
                        let h = self.extra.x2.quest.quests[i].hold + 100;
                        self.extra.x2.quest.quests[i].hold = h;
                        done = h >= 400;
                    } else {
                        self.extra.x2.quest.quests[i].hold = 0;
                    }
                }
                1 => {
                    // Sobrevivir a una guerra: llegar al plazo con el reino en pie y sin perder la capital.
                    let cap_ok = alive && self.kingdoms[a as usize].capital != NONE && self.villages[self.kingdoms[a as usize].capital as usize].kingdom == a;
                    fail = !cap_ok;
                    done = cap_ok && now > q.deadline.saturating_sub(100);
                }
                2 => {
                    done = alive && !self.at_war(a, b);
                    fail = fail && !done;
                }
                _ => {
                    if alive {
                        done = self.kingdoms[a as usize].pop >= q.b as u32 * 10;
                    }
                }
            }
            if done || fail {
                let st = if done { 1 } else { 2 };
                self.extra.x2.quest.quests[i].state = st;
                if done {
                    self.extra.faith = (self.extra.faith + q.reward as f32).min(999.0);
                    self.extra.x2.quest.done += 1;
                } else {
                    self.extra.x2.quest.failed += 1;
                }
                self.event(EV_QUEST, a as u32, st as u32 | (i as u32) << 8);
            }
        }
        // Se conservan solo las últimas misiones.
        if self.extra.x2.quest.quests.len() > 40 {
            let drop = self.extra.x2.quest.quests.iter().position(|q| q.state != 0);
            if let Some(d) = drop {
                self.extra.x2.quest.quests.remove(d);
            }
        }
        // Propuesta de nuevas misiones.
        let active = self.extra.x2.quest.quests.iter().filter(|q| q.state == 0).count();
        if active >= MAX_ACTIVE || now.wrapping_sub(self.extra.x2.quest.last_gen) < 700 {
            return;
        }
        let alive: Vec<usize> = (0..self.kingdoms.len()).filter(|&k| self.kingdoms[k].alive && self.kingdoms[k].pop >= 60).collect();
        if alive.is_empty() {
            return;
        }
        let taken = |s: &Self, kind: u8, a: u16| s.extra.x2.quest.quests.iter().any(|q| q.state == 0 && q.kind == kind && q.a == a);
        let mut cand: Option<Quest> = None;
        let k = alive[self.rng.range(alive.len() as u32) as usize];
        let ku = k as u16;
        let name = self.kingdoms[k].name.clone();
        if self.starving_villages(ku) >= 2 && !taken(self, 0, ku) {
            cand = Some(Quest { kind: 0, a: ku, b: 0, start: now, deadline: now + 6000, state: 0, reward: 80, hold: 0, text: format!("Salva a {name} de la hambruna: que ninguna de sus aldeas pase hambre") });
        } else if let Some(foe) = self.at_war_any(ku) {
            if self.kingdoms[foe as usize].power > self.kingdoms[k].power && !taken(self, 1, ku) {
                let fname = self.kingdoms[foe as usize].name.clone();
                cand = Some(Quest { kind: 1, a: ku, b: foe, start: now, deadline: now + 5000, state: 0, reward: 70, hold: 0, text: format!("{name} es el más débil frente a {fname}: haz que su capital resista") });
            } else if !taken(self, 2, ku) {
                let fname = self.kingdoms[foe as usize].name.clone();
                cand = Some(Quest { kind: 2, a: ku, b: foe, start: now, deadline: now + 6000, state: 0, reward: 90, hold: 0, text: format!("Logra la paz entre {name} y {fname}") });
            }
        }
        if cand.is_none() && !taken(self, 3, ku) {
            let target = ((self.kingdoms[k].pop as f32 * 1.5) as u32 / 10).min(60_000) as u16;
            cand = Some(Quest { kind: 3, a: ku, b: target, start: now, deadline: now + 9000, state: 0, reward: 60, hold: 0, text: format!("Que {name} crezca hasta {} habitantes", target as u32 * 10) });
        }
        if let Some(q) = cand {
            self.extra.x2.quest.quests.push(q);
            self.extra.x2.quest.last_gen = now.max(1);
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Misiones: líneas «estado\tcódigo\treino\tticks que quedan\trecompensa\ttexto» (activas primero).
    pub fn quests_info(&self) -> String {
        let now = self.tick as u32;
        let mut qs: Vec<&Quest> = self.extra.x2.quest.quests.iter().collect();
        qs.sort_by_key(|q| (q.state != 0, std::cmp::Reverse(q.start)));
        qs.iter().take(14).map(|q| format!("{}\t{}\t{}\t{}\t{}\t{}", q.state, q.kind, q.a, q.deadline.saturating_sub(now), q.reward, q.text)).collect::<Vec<_>>().join("\n")
    }

    /// Misiones cumplidas y falladas.
    pub fn quest_record(&self) -> Vec<u32> {
        vec![self.extra.x2.quest.done, self.extra.x2.quest.failed]
    }
}
