// SPDX-License-Identifier: MIT OR Apache-2.0

//! The combat side of the game thread: what the crosshair points at and the
//! consequences of a hit on the local player (ADR-0029).
//!
//! The rules live in `cindral_game::combat`; this module only gathers their
//! inputs from [`Game`], so `game.rs` does not grow with each combat feature.

use cindral_game::combat::sprint::KNOCKBACK;
use cindral_game::combat::{
    body_size, burst, local_stars, pick_target, sprint_reset, CriticalState, HitEmitter, HitStar,
    Pointed, Struck, TargetQuery, SHARPNESS,
};
use cindral_game::digging::enchantment_level;
use cindral_game::entity::dragon_parts::owner_of_part;
use cindral_game::entity::{EntityId, EntityRecord};
use cindral_game::gamemode::GameMode;
use cindral_game::media::is_on_ladder;
use cindral_game::particles::{ParticleKind, SpawnRequest};
use glam::DVec3;

use super::particles::particle_filter;
use super::state::Game;

/// What the crosshair points at: the block ray first, then the entities
/// (MCP `EntityRenderer.getMouseOver`).
pub(super) fn pointed(game: &Game) -> Pointed {
    let Some(eye) = game.eye() else {
        return Pointed::Miss;
    };
    let query = TargetQuery {
        eye,
        look: game.look(),
        block_reach: game.reach(),
        extended_reach: game.gamemode == GameMode::Creative,
        block: game.block_target(),
        vehicle: game.vehicle.map(EntityId),
    };
    pick_target(
        &query,
        game.entities
            .entities()
            .values()
            .filter(|entity| !is_spectator(game, entity)),
    )
}

/// True for a player in spectator mode, whom the ray ignores
/// (MCP `EntitySelectors.NOT_SPECTATING`).
fn is_spectator(game: &Game, entity: &EntityRecord) -> bool {
    entity
        .uuid
        .and_then(|uuid| game.social.player_list.get(&u128::from_be_bytes(uuid)))
        .is_some_and(|entry| {
            u8::try_from(entry.game_mode)
                .is_ok_and(|mode| GameMode::from_wire(mode) == GameMode::Spectator)
        })
}

/// Applies what a hit on `target` does to the local player: the sprint
/// reset of `EntityPlayer.attackTargetEntityWithCurrentItem`.
pub(super) fn after_attack(game: &mut Game, target: EntityId) {
    game.combat_log.attacked(target.0, game.status_data.ticks);
    let struck = match game.entities.kind(target) {
        Some(kind) => Struck::Entity(kind),
        None if owner_of_part(target, game.entities.entities()).is_some() => Struck::DragonPart,
        None => return,
    };
    let knockback = game
        .windows
        .selected_item()
        .and_then(|stack| stack.nbt.as_deref())
        .map_or(0, |nbt| enchantment_level(nbt, KNOCKBACK));
    let sharpness = game
        .windows
        .selected_item()
        .and_then(|stack| stack.nbt.as_deref())
        .map_or(0, |nbt| enchantment_level(nbt, SHARPNESS));
    let riding = game.vehicle.is_some();
    let Some(state) = game.state.as_mut() else {
        return;
    };
    if let Some(reset) = sprint_reset(struck, state.player().sprinting, knockback) {
        state.reset_sprint(reset);
    }
    // A part is no `EntityLivingBase`: neither critical nor magic stars.
    let Struck::Entity(kind) = struck else {
        return;
    };
    let player = state.player();
    let critical = CriticalState {
        falling: player.fall_distance > 0.0,
        on_ground: player.on_ground,
        on_ladder: game
            .world
            .as_ref()
            .is_some_and(|world| is_on_ladder(player, world)),
        in_water: player.in_water,
        blind: player.blinded,
        riding,
    };
    let stars = local_stars(kind, critical, sharpness);
    if game.impact_extra.is_some() {
        game.combat_log.set_pending_stars(stars);
    } else {
        if stars.critical {
            emit_stars(game, target, HitStar::Critical);
        }
        if stars.magic {
            emit_stars(game, target, HitStar::Magic);
        }
    }
}

/// Starts a burst of stars on `target` (MCP
/// `EffectRenderer.emitParticleAtEntity`): the first burst comes at once, two
/// more on the next ticks.
pub(super) fn emit_stars(game: &mut Game, target: EntityId, star: HitStar) {
    if game.impact_extra.is_none() {
        begin_stars(game, target, star, None);
    }
}

/// The target of our pending attack reported damage. A regular strike has
/// no vanilla star packet, so give it a short burst as well.
pub(super) fn confirmed_impact(game: &mut Game, target: EntityId) {
    let Some(extra) = game.impact_extra else {
        return;
    };
    let stars = game.combat_log.hit_stars();
    if stars.critical || !stars.magic {
        begin_stars(game, target, HitStar::Critical, Some(extra));
    }
    if stars.magic {
        begin_stars(game, target, HitStar::Magic, Some(extra));
    }
}

fn begin_stars(game: &mut Game, target: EntityId, star: HitStar, impact: Option<u8>) {
    let mut emitter = HitEmitter::new(target, star);
    emitter.outgoing_hit = impact.is_some();
    if emitter.tick() {
        throw_stars(game, &emitter, impact.unwrap_or(0));
        // Impact uses one quick flash for the crit shape. Vanilla and enchanted
        // emitters keep their existing three-tick trail.
        if emitter.outgoing_hit && star == HitStar::Critical {
            return;
        }
        game.hit_emitters.push(emitter);
    }
}

/// Bursts once for every emitter that is still alive.
pub(super) fn tick_emitters(game: &mut Game) {
    let mut emitters = std::mem::take(&mut game.hit_emitters);
    emitters.retain_mut(|emitter| {
        let alive = emitter.tick();
        if alive {
            throw_stars(game, emitter, 0);
        }
        alive
    });
    // Emitters started while these ticked (none today) stay in front.
    emitters.append(&mut game.hit_emitters);
    game.hit_emitters = emitters;
}

/// The feet, width and height of the body of `id`, the local player included.
fn body_of(game: &Game, id: EntityId) -> Option<(DVec3, f64, f64)> {
    if id.0 == game.entity_id {
        let feet = game.state.as_ref()?.position();
        return Some((feet, 0.6, 1.8));
    }
    let entity = game.entities.entities().get(&id)?;
    let (width, height) = body_size(entity)?;
    Some((entity.position, width, height))
}

/// One burst of `EntityParticleEmitter.onUpdate`.
fn throw_stars(game: &mut Game, emitter: &HitEmitter, extra: u8) {
    let Some((feet, width, height)) = body_of(game, emitter.target) else {
        return;
    };
    let Some(filter) = particle_filter(game) else {
        return;
    };
    let kind = match emitter.star {
        HitStar::Critical => ParticleKind::Crit,
        HitStar::Magic => ParticleKind::MagicCrit,
    };
    let extra = if filter.setting == cindral_game::particles::ParticleSetting::All {
        extra
    } else {
        0
    };
    for star in burst(game.particles.rng(), feet, width, height, extra) {
        let request = SpawnRequest {
            kind,
            arguments: &[],
            ignore_range: false,
            position: star.position,
            velocity: star.velocity,
        };
        if emitter.outgoing_hit {
            game.particles.spawn_outgoing_hit(&request, &filter);
        } else {
            game.particles.spawn(&request, &filter);
        }
    }
}

/// Logs what a click saw: the target and the entity nearest to the eye.
///
/// Tells apart "no entity known", "entity out of reach" and "ray misses the
/// box" when an attack does not land.
pub(super) fn log_click(game: &Game, pointed: &Pointed) {
    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    let nearest = game.eye().and_then(|eye| {
        game.entities
            .entities()
            .values()
            .map(|entity| (eye.distance(entity.position), entity))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    });
    tracing::debug!(
        ?pointed,
        known_entities = game.entities.len(),
        nearest = ?nearest.map(|(distance, entity)| (entity.id, entity.kind, entity.position, distance)),
        "attack click"
    );
}
