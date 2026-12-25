// SPDX-License-Identifier: MIT OR Apache-2.0
//! The fight summary: once a fight is over, how long it lasted, the hits dealt
//! and taken, the longest combo and the average ping, for a few seconds.
//!
//! It only reads what the combo counter reads: the hits the server confirmed
//! and the times the player was hurt.

use std::fmt::Write;

use super::hud_style::hud_settings;
use super::parse_color;
use crate::context::ModContext;
use crate::hud::{Anchor, HudContent, HudPlacement};
use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{ModSettings, SettingDef, SettingKind};
use crate::traits::{BuiltinMod, HudSpec};

static META: ModMeta = ModMeta {
    id: ModId::new("fight_summary"),
    name_key: "cindral.mods.fight_summary.name",
    description_key: "cindral.mods.fight_summary.desc",
    category: ModCategory::Hud,
    default_enabled: false,
};

const SETTINGS: &[SettingDef] = hud_settings![
    SettingDef {
        key: "color",
        label_key: "cindral.mods.fight_summary.color",
        kind: SettingKind::Color { default: "#ffffff" },
    },
    SettingDef {
        key: "duration",
        label_key: "cindral.mods.fight_summary.duration",
        kind: SettingKind::Slider {
            min: 3.0,
            max: 20.0,
            step: 1.0,
            default: 8.0,
        },
    },
];

/// Time without a hit either way after which the fight is over.
const FIGHT_TIMEOUT_MS: u64 = 5000;
/// Time without a hit after which a combo ends, as the combo counter has it.
const COMBO_TIMEOUT_MS: u64 = 2000;
/// The server reports one hurt in up to three ways, a few ticks apart at most;
/// nobody is hurt twice within the half second of invulnerability.
const SAME_HURT_MS: u64 = 400;
/// Hits dealt and taken under which a fight is not worth a summary: a single
/// stray hit, a fall.
const MIN_HITS: u32 = 3;

/// The counts of one fight.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Fight {
    start_ms: u64,
    last_ms: u64,
    dealt: u32,
    taken: u32,
    combo: u32,
    best_combo: u32,
    last_hit_ms: u64,
    last_hurt_ms: Option<u64>,
    /// Sum and number of the pings seen at each hit.
    pings: (u64, u32),
}

impl Fight {
    fn starting(now_ms: u64) -> Self {
        Self {
            start_ms: now_ms,
            last_ms: now_ms,
            last_hit_ms: now_ms,
            ..Self::default()
        }
    }

    fn note(&mut self, now_ms: u64, hits: u32, hurt: bool, ping: Option<u32>) {
        if hurt {
            let again = self
                .last_hurt_ms
                .is_some_and(|last| now_ms.saturating_sub(last) < SAME_HURT_MS);
            if !again {
                self.taken = self.taken.saturating_add(1);
                self.last_hurt_ms = Some(now_ms);
            }
            self.combo = 0;
        }
        if hits > 0 {
            if now_ms.saturating_sub(self.last_hit_ms) >= COMBO_TIMEOUT_MS {
                self.combo = 0;
            }
            self.dealt = self.dealt.saturating_add(hits);
            self.combo = self.combo.saturating_add(hits);
            self.best_combo = self.best_combo.max(self.combo);
            self.last_hit_ms = now_ms;
        }
        if let Some(ping) = ping {
            self.pings = (self.pings.0 + u64::from(ping), self.pings.1 + 1);
        }
        self.last_ms = now_ms;
    }

    /// Whether there was a fight at all: something was hit, more than once.
    fn counts(&self) -> bool {
        self.dealt > 0 && self.dealt.saturating_add(self.taken) >= MIN_HITS
    }

    fn average_ping(&self) -> Option<u64> {
        (self.pings.1 > 0).then(|| self.pings.0 / u64::from(self.pings.1))
    }
}

/// The fight summary mod.
#[derive(Default)]
pub(super) struct FightSummary {
    /// The totals of the last frame, `None` before the first.
    seen: Option<(u32, u32)>,
    current: Option<Fight>,
    /// The last fight and when it was found over.
    finished: Option<(Fight, u64)>,
}

impl BuiltinMod for FightSummary {
    fn meta(&self) -> &'static ModMeta {
        &META
    }

    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }

    fn hud(&self) -> Option<HudSpec> {
        Some(HudSpec {
            default_placement: HudPlacement::at(Anchor::TopLeft, 4.0, 126.0),
        })
    }

    fn update(&mut self, ctx: &ModContext, _settings: &ModSettings) {
        let totals = (ctx.combat.hits, ctx.combat.hurts);
        // Totals that went back belong to another session.
        let (hits, hurts) = match self.seen.replace(totals) {
            Some((hits, hurts)) if hits <= totals.0 && hurts <= totals.1 => {
                (totals.0 - hits, totals.1 - hurts)
            }
            Some(_) => {
                self.current = None;
                (0, 0)
            }
            None => (0, 0),
        };
        if hits > 0 || hurts > 0 {
            self.finished = None;
            self.current
                .get_or_insert_with(|| Fight::starting(ctx.now_ms))
                .note(ctx.now_ms, hits, hurts > 0, ctx.ping_ms);
        } else if let Some(fight) = self
            .current
            .take_if(|fight| ctx.now_ms.saturating_sub(fight.last_ms) >= FIGHT_TIMEOUT_MS)
        {
            self.finished = fight.counts().then_some((fight, ctx.now_ms));
        }
    }

    fn draw(&self, ctx: &ModContext, settings: &ModSettings, out: &mut HudContent) {
        let Some((fight, ended_ms)) = &self.finished else {
            return;
        };
        let shown_ms = (settings.number("duration") * 1000.0) as u64;
        if ctx.now_ms.saturating_sub(*ended_ms) >= shown_ms {
            return;
        }
        let color = parse_color(settings.text("color"));
        let seconds = (fight.last_ms - fight.start_ms) / 1000;
        // Writing into a `String` cannot fail.
        let _ = write!(
            out.line(color),
            "Fight {}:{:02}",
            seconds / 60,
            seconds % 60
        );
        let _ = write!(out.line(color), "Hits {} - {}", fight.dealt, fight.taken);
        let _ = write!(out.line(color), "Best Combo {}", fight.best_combo);
        if let Some(ping) = fight.average_ping() {
            let _ = write!(out.line(color), "Ping {ping} ms");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::CombatInfo;
    use crate::mods::{assert_reads_only_schema_keys, drawn_texts};

    fn frame(m: &mut FightSummary, now_ms: u64, hits: u32, hurts: u32) -> Vec<String> {
        let ctx = ModContext {
            now_ms,
            ping_ms: Some(40 + hits),
            combat: CombatInfo { hits, hurts },
            ..ModContext::default()
        };
        let settings = ModSettings::defaults(SETTINGS);
        m.update(&ctx, &settings);
        drawn_texts(m, &ctx, &settings)
    }

    #[test]
    fn a_fight_is_summed_up_once_it_is_over() {
        let mut m = FightSummary::default();
        assert!(frame(&mut m, 0, 0, 0).is_empty());
        frame(&mut m, 1000, 1, 0);
        frame(&mut m, 1500, 2, 0);
        frame(&mut m, 2000, 3, 0);
        frame(&mut m, 2500, 3, 1);
        // The same hurt, reported again.
        frame(&mut m, 2550, 3, 2);
        assert!(frame(&mut m, 64_000, 3, 2).len() == 4, "over by then");
        let mut m = FightSummary::default();
        frame(&mut m, 0, 0, 0);
        for (at, hits, hurts) in [(1000, 1, 0), (1500, 2, 0), (2000, 3, 0), (2500, 3, 1)] {
            assert!(frame(&mut m, at, hits, hurts).is_empty(), "still fighting");
        }
        assert!(frame(&mut m, 7499, 3, 1).is_empty());
        assert_eq!(
            frame(&mut m, 7500, 3, 1),
            ["Fight 0:01", "Hits 3 - 1", "Best Combo 3", "Ping 42 ms"]
        );
        assert_eq!(frame(&mut m, 15_499, 3, 1).len(), 4);
        assert!(frame(&mut m, 15_500, 3, 1).is_empty(), "shown for a while");
    }

    #[test]
    fn a_hurt_told_twice_counts_once() {
        let mut m = FightSummary::default();
        frame(&mut m, 0, 0, 0);
        frame(&mut m, 100, 2, 0);
        frame(&mut m, 200, 2, 1);
        frame(&mut m, 250, 2, 2);
        frame(&mut m, 700, 2, 3);
        assert_eq!(frame(&mut m, 6000, 2, 3)[1], "Hits 2 - 2");
    }

    #[test]
    fn a_hurt_or_a_pause_ends_the_combo() {
        let mut m = FightSummary::default();
        frame(&mut m, 0, 0, 0);
        frame(&mut m, 100, 2, 0);
        frame(&mut m, 2200, 3, 0);
        frame(&mut m, 2700, 4, 0);
        frame(&mut m, 3200, 5, 0);
        frame(&mut m, 3700, 5, 1);
        frame(&mut m, 4200, 6, 1);
        assert_eq!(frame(&mut m, 9200, 6, 1)[2], "Best Combo 3");
    }

    #[test]
    fn a_fall_or_a_stray_hit_is_not_a_fight() {
        let mut m = FightSummary::default();
        frame(&mut m, 0, 0, 0);
        for at in 1..6 {
            frame(&mut m, at * 1000, 0, at as u32);
        }
        assert!(frame(&mut m, 20_000, 0, 5).is_empty(), "only hurt");
        frame(&mut m, 30_000, 1, 5);
        assert!(frame(&mut m, 40_000, 1, 5).is_empty(), "one hit");
    }

    #[test]
    fn another_session_does_not_continue_the_fight() {
        let mut m = FightSummary::default();
        assert!(frame(&mut m, 0, 40, 7).is_empty());
        frame(&mut m, 100, 44, 7);
        frame(&mut m, 200, 0, 0);
        assert!(frame(&mut m, 10_000, 0, 0).is_empty());
    }

    #[test]
    fn reads_only_its_own_settings() {
        assert_reads_only_schema_keys(&FightSummary::default(), &["color", "duration"]);
    }
}
