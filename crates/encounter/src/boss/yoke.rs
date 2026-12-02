//! Bosses of more than one hull: the twin's consort rides yoked to her lead, the
//! train's barges follow the engine's wake, and the fortress lies at anchor.
use super::*;

impl Battle {
    /// Hold every yoked hull to her place, after the helms have had their say.
    pub(super) fn yoke(&mut self) {
        self.lay_trails();
        let rigs = self.rigs.rigs.clone();
        for rig in &rigs {
            match rig.part {
                Part::Lead if rig.kind == BossKind::Fortress => self.anchor(rig.id),
                Part::Consort { lead } => self.hold_consort(rig.id, lead),
                Part::Car { engine, .. } => self.couple(rig.id, engine, &rigs),
                Part::Lead => {}
            }
        }
    }

    /// The fortress lies where she first came to anchor.
    fn anchor(&mut self, id: u64) {
        let Some(rig) = self.rigs.rigs.iter_mut().find(|r| r.id == id) else {
            return;
        };
        let Some(r) = self.raiders.iter_mut().find(|r| r.body.id == id) else {
            return;
        };
        let home = *rig.home.get_or_insert(r.body.pos);
        r.body.pos = home;
        r.way = Vec2::ZERO;
        r.knock = Vec2::ZERO;
    }

    /// The consort keeps station on her lead's starboard beam while the lead floats.
    fn hold_consort(&mut self, id: u64, lead: u64) {
        let Some(l) = self.raiders.iter().find(|r| r.body.id == lead) else {
            return;
        };
        if !l.afloat() {
            return;
        }
        let (pos, heading, way) = (
            l.body.pos + l.body.forward().perp() * TWIN_SPAN,
            l.body.heading,
            l.way,
        );
        if let Some(r) = self
            .raiders
            .iter_mut()
            .find(|r| r.body.id == id && r.afloat())
        {
            r.body.pos = pos;
            r.body.heading = heading;
            r.way = way;
            r.knock = Vec2::ZERO;
        }
    }

    /// Each engine notes where she has been, for her barges to follow.
    fn lay_trails(&mut self) {
        for rig in &mut self.rigs.rigs {
            if rig.kind != BossKind::Train || !rig.is_lead() {
                continue;
            }
            let Some(r) = self.raiders.iter().find(|r| r.body.id == rig.id) else {
                continue;
            };
            let at = r.body.pos;
            if rig
                .trail
                .first()
                .is_none_or(|p| p.distance(at) >= TRAIL_STEP)
            {
                rig.trail.insert(0, at);
            }
            let keep =
                ((CAR_LEAD + CAR_GAP * f32::from(rig.cars.max(1))) / TRAIL_STEP) as usize + 8;
            rig.trail.truncate(keep);
        }
    }

    /// A barge rides her place in the engine's wake, closing up as those ahead of
    /// her are cut away. Cut loose of a sunk engine, she fights on alone.
    fn couple(&mut self, id: u64, engine: u64, rigs: &[Rig]) {
        let Some(head) = rigs.iter().find(|r| r.id == engine) else {
            return;
        };
        let Some(e) = self.raiders.iter().find(|r| r.body.id == engine) else {
            return;
        };
        if !e.afloat() {
            return;
        }
        let afloat = |car: u64| self.raiders.iter().any(|r| r.body.id == car && r.afloat());
        let mut cars: Vec<(u8, u64)> = rigs
            .iter()
            .filter_map(|r| match r.part {
                Part::Car {
                    engine: of, index, ..
                } if of == engine && afloat(r.id) => Some((index, r.id)),
                _ => None,
            })
            .collect();
        cars.sort();
        let Some(place) = cars.iter().position(|&(_, car)| car == id) else {
            return;
        };
        let back = CAR_LEAD + CAR_GAP * place as f32;
        let (at, ahead) = along_trail(e.body.pos, &head.trail, back);
        let way = e.way;
        if let Some(r) = self.raiders.iter_mut().find(|r| r.body.id == id) {
            r.body.pos = at;
            r.body.heading = bearing(ahead - at);
            r.way = way;
            r.knock = Vec2::ZERO;
        }
    }
}

/// The point `back` metres astern along a trail from `head` (newest point first), and
/// a point a little ahead of it, for her heading.
fn along_trail(head: Vec2, trail: &[Vec2], back: f32) -> (Vec2, Vec2) {
    let mut left = back;
    let mut from = head;
    for &p in trail {
        let step = from.distance(p);
        if step >= left && step > 1e-3 {
            return (from.lerp(p, left / step), from);
        }
        left -= step;
        from = p;
    }
    // Past the end of the trail: carry on straight astern of its last leg.
    let last = trail.last().copied().unwrap_or(head);
    let before = trail.iter().rev().nth(1).copied().unwrap_or(head);
    let astern = (last - before).normalize_or(Vec2::Y);
    (last + astern * left, last)
}
