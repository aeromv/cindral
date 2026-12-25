// SPDX-License-Identifier: MIT OR Apache-2.0

//! The attack button: digging, breaking and hitting entities.

use cindral_game::combat::Pointed;
use cindral_game::digging::{enchantment_level, Digger, AQUA_AFFINITY, HASTE, MINING_FATIGUE};
use cindral_game::entity::EntityId;
use cindral_game::gamemode::GameMode;
use cindral_game::interaction::{AttackTick, Outgoing};
use cindral_protocol::packets::play::clientbound::BlockBreakAnim;
use cindral_world::{BlockPos, BlockState};

use super::swing_effects;
use crate::game::combat;
use crate::game::commands::{command_of, CommandQueue};
use crate::game::particles::chip_dug_block;
use crate::game::state::Game;

/// The block ids of water (MCP `Blocks.flowing_water`, `Blocks.water`).
const WATER_FLOWING: u16 = 8;
const WATER_STILL: u16 = 9;

/// A `Block Break Animation` stage that removes the cracks.
const CLEAR_BREAK_STAGE: u8 = 255;

/// The 1.7 block hit (ADR-0079): with the 1.7 Animations mod, holding attack
/// at a block while an item is in use swings the arm, as 1.7.10
/// `Minecraft.func_147115_a` did; 1.8.9 `sendClickBlockToController` skips
/// it while an item is in use. Only the local animation runs: no dig and no
/// swing packet leaves, so the server sees a 1.8 client. Adventure mode never
/// swings (1.7 swung there only with the right tool for the block).
fn swing_while_using(game: &mut Game, pointed: &Pointed) {
    let applies = game.legacy.block_hit
        && game.item_use.is_using()
        && game.controls.input.attack
        && !game.spectating()
        && !game.dead()
        && game.gamemode != GameMode::Adventure
        && pointed.block().is_some();
    if applies {
        let effects = swing_effects(game);
        game.hand.swing(effects);
        game.body.animation.swing_item();
    }
}

/// The part of the attack button a call runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The presses of the tick.
    Clicks(u8),
    /// The button held down.
    Hold,
}

/// The presses of the attack button, the first of the buttons in a tick
/// (`cindral_game::interaction`).
///
/// `pointed` is what the crosshair was on when the tick began: MCP
/// `Minecraft.runTick` looks once (`getMouseOver`) for all the buttons.
pub(in crate::game) fn run_clicks(game: &mut Game, queue: &mut CommandQueue, pointed: &Pointed) {
    let clicks = std::mem::take(&mut game.controls.attack_presses);
    game.interaction.count_down();
    if clicks == 0 {
        return;
    }
    // MCP `Minecraft.runTick` lines 2098-2121: the attack button does
    // nothing while an item is in use.
    if game.spectating() || game.dead() || game.item_use.is_using() {
        tracing::debug!(
            spectating = game.spectating(),
            dead = game.dead(),
            using_item = game.item_use.is_using(),
            "attack click ignored"
        );
        return;
    }
    combat::log_click(game, pointed);
    run_stage(game, queue, pointed, Stage::Clicks(clicks));
}

/// The attack button held down (MCP `sendClickBlockToController`), after the
/// use button: a sword raised in this tick already stops the dig.
pub(in crate::game) fn run_hold(game: &mut Game, queue: &mut CommandQueue, pointed: &Pointed) {
    if game.spectating() || game.dead() || game.item_use.is_using() {
        game.interaction.rest_hold(game.controls.input.attack);
        swing_while_using(game, pointed);
        return;
    }
    run_stage(game, queue, pointed, Stage::Hold);
    chip_dug_block(game, pointed.block().as_ref());
}

/// Runs a stage and applies what it did.
///
/// The client removes the blocks it breaks at once, like MCP
/// `PlayerControllerMP.onPlayerDestroyBlock`; the server confirms or
/// restores them with a block change.
fn run_stage(game: &mut Game, queue: &mut CommandQueue, pointed: &Pointed, stage: Stage) {
    let target = pointed.block();
    let entity = pointed.entity().map(|hit| hit.id);
    let (Some(state), Some(world)) = (game.state.as_ref(), game.world.as_ref()) else {
        return;
    };
    let player = state.player();
    let eye = player.eye_position();
    let water = world.block(BlockPos::new(
        eye.x.floor() as i32,
        eye.y.floor() as i32,
        eye.z.floor() as i32,
    ));
    let effects = game.server.effects();
    let amplifier = |id: u8| effects.get(id).map(|effect| effect.amplifier);
    let digger = Digger {
        held: game.windows.selected_item(),
        haste: amplifier(HASTE),
        fatigue: amplifier(MINING_FATIGUE),
        in_water: matches!(water.id(), WATER_FLOWING | WATER_STILL),
        aqua_affinity: game
            .windows
            .helmet()
            .and_then(|helmet| helmet.nbt.as_deref())
            .is_some_and(|nbt| enchantment_level(nbt, AQUA_AFFINITY) > 0),
        on_ground: player.on_ground,
    };
    let tick = AttackTick {
        mode: game.gamemode,
        pressed: stage != Stage::Hold,
        held: game.controls.input.attack,
        target,
        entity,
        world,
        digger,
    };
    let output = match stage {
        Stage::Clicks(clicks) => game.interaction.click(&tick, clicks),
        Stage::Hold => game.interaction.hold(&tick),
    };
    let effects = swing_effects(game);
    if let Some(state) = game.state.as_mut() {
        state.queue_sound_cues(output.sounds);
    }
    for outgoing in output.packets {
        match outgoing {
            Outgoing::Swing => {
                game.hand.swing(effects);
                game.body.animation.swing_item();
            }
            Outgoing::Attack { entity } => combat::after_attack(game, EntityId(entity)),
            _ => {}
        }
        queue.push(command_of(outgoing));
    }
    if let Some(world) = game.world.as_mut() {
        for position in output.broken {
            tracing::debug!(block = ?position, "breaking a block");
            let broken = world.block(position);
            game.dirty
                .extend(world.apply_block_change(position, BlockState::AIR));
            game.particles
                .add_block_destroy_effects(position, broken, [1.0; 3]);
        }
    }
    if let Some(progress) = output.progress {
        game.server.apply_block_break_anim(&BlockBreakAnim {
            entity_id: game.entity_id,
            x: progress.block.x,
            y: progress.block.y,
            z: progress.block.z,
            stage: u8::try_from(progress.stage).unwrap_or(CLEAR_BREAK_STAGE),
        });
    }
}
