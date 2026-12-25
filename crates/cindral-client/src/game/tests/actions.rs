// SPDX-License-Identifier: MIT OR Apache-2.0

//! Clicks on entities and blocks, and the use of the held item.

use super::*;
use cindral_game::legacy::LegacyAnimations;

#[test]
fn a_click_swings_the_hand_and_a_placement_swings_it_too() {
    let mut game = game_on_floor_with(BlockState::AIR);
    let mut queue = CommandQueue::default();
    game.pitch = 85.9;
    game.controls.input.attack = true;
    game.controls.attack_presses = 1;
    run_attack(&mut game, &mut queue);
    tick_hand(&mut game);
    assert!(game.hand.pose().swing > 0.0 || game.hand.swing_progress(1.0) >= 0.0);
    assert!(queue
        .ordered
        .iter()
        .any(|command| matches!(command, ClientCommand::Swing)));

    // Placing with an item swings; with an empty hand it does not.
    let mut empty = game_on_floor_with(BlockState::AIR);
    let mut queue = CommandQueue::default();
    // Aim ahead of the feet: the block below the player cannot be built on.
    empty.pitch = 57.3;
    click_use(&mut empty, &mut queue);
    assert!(!queue
        .ordered
        .iter()
        .any(|command| matches!(command, ClientCommand::Swing)));
    empty.windows.apply_set_slot(
        0,
        36,
        WireItemStack {
            item_id: 1,
            stack_size: 8,
            damage: 0,
            nbt: None,
        },
    );
    click_use(&mut empty, &mut queue);
    assert!(queue
        .ordered
        .iter()
        .any(|command| matches!(command, ClientCommand::Swing)));
}

fn click_attack(game: &mut Game, queue: &mut CommandQueue) {
    game.controls.input.attack = true;
    game.controls.attack_presses = 1;
    run_attack(game, queue);
}

#[test]
fn a_left_click_on_an_entity_swings_then_attacks_it() {
    let mut game = game_on_floor_with(BlockState::AIR);
    let mut queue = CommandQueue::default();
    spawn_ahead(&mut game, false);
    click_attack(&mut game, &mut queue);
    let sent = commands(&queue);
    assert!(matches!(sent[0], ClientCommand::Swing));
    assert!(matches!(
        sent[1],
        ClientCommand::UseEntity {
            target: 7,
            action: UseEntityAction::Attack
        }
    ));
    assert_eq!(sent.len(), 2, "no dig packet while an entity is targeted");
}

#[test]
fn an_entity_behind_a_block_is_not_attacked() {
    let mut game = game_on_floor_with(BlockState::new(1, 0));
    let mut queue = CommandQueue::default();
    spawn_ahead(&mut game, false);
    game.pitch = 0.0;
    // A wall one block ahead of the eyes.
    if let Some(world) = game.world.as_mut() {
        world.set_block(BlockPos::new(0, 65, 1), BlockState::new(1, 0));
    }
    click_attack(&mut game, &mut queue);
    assert!(!commands(&queue)
        .iter()
        .any(|command| matches!(command, ClientCommand::UseEntity { .. })));
}

#[test]
fn a_knockback_hit_on_a_player_slows_the_attacker_but_a_mob_does_not() {
    for (player, factor) in [(true, 0.6), (false, 1.0)] {
        let mut game = game_on_floor_with(BlockState::AIR);
        let mut queue = CommandQueue::default();
        spawn_ahead(&mut game, player);
        game.windows.apply_set_slot(
            0,
            36,
            WireItemStack {
                nbt: Some(enchanted_nbt(19, 1)),
                ..wire_item(267, 0)
            },
        );
        if let Some(state) = game.state.as_mut() {
            state.set_velocity(DVec3::new(1.0, 0.0, 1.0));
        }
        click_attack(&mut game, &mut queue);
        let velocity = game.state.as_ref().unwrap().player().velocity;
        assert!((velocity.x - factor).abs() < 1e-9, "player: {player}");
    }
}

#[test]
fn a_right_click_on_a_mob_interacts_before_using_the_item() {
    let mut game = game_on_floor_with(BlockState::AIR);
    let mut queue = CommandQueue::default();
    spawn_ahead(&mut game, false);
    game.windows.apply_set_slot(0, 36, wire_item(267, 0));
    click_use(&mut game, &mut queue);
    let sent = commands(&queue);
    assert!(matches!(
        sent[0],
        ClientCommand::UseEntity {
            action: UseEntityAction::InteractAt { .. },
            ..
        }
    ));
    assert!(matches!(
        sent[1],
        ClientCommand::UseEntity {
            action: UseEntityAction::Interact,
            ..
        }
    ));
    assert!(matches!(sent[2], ClientCommand::UseItem { .. }));
}

/// A hungry player who holds bread starts eating on the click, walks at
/// a fifth of the speed while the button is held, and releases it.
#[test]
fn holding_the_use_button_eats_slowly_and_releasing_tells_the_server() {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.vitals.food = 10.0;
    game.windows.apply_set_slot(0, 36, wire_item(297, 0));
    game.pitch = -28.6;
    let mut queue = CommandQueue::default();
    game.controls.input.use_item = true;
    click_use(&mut game, &mut queue);
    assert!(game.item_use.is_using());
    assert!(matches!(
        commands(&queue)[0],
        ClientCommand::UseItem { item } if item.item_id == 297
    ));

    game.controls.input.use_item = false;
    run_use(&mut game, &mut queue);
    assert!(!game.item_use.is_using());
    assert!(commands(&queue).iter().any(|command| matches!(
        command,
        ClientCommand::PlayerDigging {
            status: DiggingStatus::ReleaseUseItem,
            ..
        }
    )));
}

/// A player blocking with a sword, aiming at the floor with attack held.
fn blocking_at_the_floor(legacy: LegacyAnimations) -> (Game, CommandQueue) {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.legacy = legacy;
    game.windows.apply_set_slot(0, 36, wire_item(276, 0));
    game.pitch = -28.6;
    game.controls.input.use_item = true;
    let mut queue = CommandQueue::default();
    click_use(&mut game, &mut queue);
    assert!(game.item_use.is_using(), "the sword is raised");
    game.pitch = 85.9;
    game.controls.input.attack = true;
    (game, queue)
}

#[test]
fn the_1_7_block_hit_swings_the_arm_without_a_packet() {
    let legacy = LegacyAnimations {
        block_hit: true,
        ..LegacyAnimations::default()
    };
    let (mut game, mut queue) = blocking_at_the_floor(legacy);
    let sent = queue.ordered.len();
    run_attack(&mut game, &mut queue);
    tick_hand(&mut game);
    assert!(game.hand.pose().swing == 0.0 && game.hand.swing_progress(1.0) == 0.0);
    tick_hand(&mut game);
    assert!(game.hand.pose().swing > 0.0, "the arm swings");
    assert_eq!(queue.ordered.len(), sent, "the server is told nothing");
}

#[test]
fn the_1_8_attack_does_nothing_while_an_item_is_in_use() {
    let (mut game, mut queue) = blocking_at_the_floor(LegacyAnimations::default());
    run_attack(&mut game, &mut queue);
    tick_hand(&mut game);
    tick_hand(&mut game);
    assert_eq!(game.hand.pose().swing, 0.0);
}

#[test]
fn the_published_hand_carries_the_item_use_until_it_ends() {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.vitals.food = 10.0;
    game.windows.apply_set_slot(0, 36, wire_item(297, 0));
    game.pitch = -28.6;
    game.controls.input.use_item = true;
    let mut queue = CommandQueue::default();
    click_use(&mut game, &mut queue);
    let (frames, received) = mpsc::sync_channel(32);
    let frame = |game: &Game| {
        publish_frame(game, &frames, Instant::now());
        match received.try_recv() {
            Ok(RenderEvent::Frame(frame)) => frame,
            _ => panic!("a frame was expected"),
        }
    };
    let using = frame(&game).state.effects.hand.item_use.expect("a use");
    assert_eq!(using.action, UseAction::Eat);
    assert_eq!(using.count, 32.0);
    game.item_use.finish();
    assert_eq!(frame(&game).state.effects.hand.item_use, None);
}

#[test]
fn the_local_player_eating_throws_crumbs_on_the_bite_ticks() {
    // Regression: the local player's own meal showed no crumbs.
    let mut game = game_on_floor_with(BlockState::AIR);
    game.vitals.food = 10.0;
    game.windows.apply_set_slot(0, 36, wire_item(297, 0));
    game.controls.input.use_item = true;
    let mut queue = CommandQueue::default();
    click_use(&mut game, &mut queue);
    let mut bites = Vec::new();
    for _ in 0..40 {
        let Some(view) = game.item_use.view() else {
            break;
        };
        let before = game.particles.len();
        spawn_local_crumbs(&mut game);
        if game.particles.len() > before {
            bites.push(view.count as u32);
        }
        run_use(&mut game, &mut queue);
    }
    assert_eq!(bites, [24, 20, 16, 12, 8, 4]);
}

#[test]
fn the_local_player_eating_bites_out_loud() {
    // Regression: the local player's own meal made no sound.
    let mut game = game_on_floor_with(BlockState::AIR);
    game.vitals.food = 10.0;
    game.windows.apply_set_slot(0, 36, wire_item(297, 0));
    game.controls.input.use_item = true;
    let mut queue = CommandQueue::default();
    click_use(&mut game, &mut queue);
    let mut bites = 0;
    for _ in 0..40 {
        if game.item_use.view().is_none() {
            break;
        }
        spawn_local_crumbs(&mut game);
        let cues = game.state.as_mut().unwrap().drain_sound_cues();
        bites += cues.iter().filter(|c| c.name == "random.eat").count();
        run_use(&mut game, &mut queue);
    }
    assert_eq!(bites, 6);
}

#[test]
fn the_server_finishing_the_meal_ends_the_use() {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.vitals.food = 10.0;
    game.entity_id = 7;
    game.windows.apply_set_slot(0, 36, wire_item(297, 0));
    game.pitch = -28.6;
    game.controls.input.use_item = true;
    let mut queue = CommandQueue::default();
    click_use(&mut game, &mut queue);
    let (frames, _received) = mpsc::sync_channel(8);
    let status =
        PlayEvent::EntityStatus(cindral_protocol::packets::play::clientbound::EntityStatus {
            entity_id: 7,
            status: 9,
        });
    handle_net(&mut game, status, &mut queue, &frames);
    assert!(!game.item_use.is_using());
}

/// Two clicks that reach the game thread inside one tick are two attacks, as
/// the mouse event loop of `Minecraft.runTick` makes them; a flag merged
/// them into one and lost every second click of a fast clicker.
#[test]
fn two_clicks_inside_one_tick_are_two_attacks() {
    let mut game = game_on_floor_with(BlockState::AIR);
    let mut queue = CommandQueue::default();
    spawn_ahead(&mut game, false);
    for _ in 0..2 {
        let update = InputUpdate {
            break_block: true,
            ..InputUpdate::default()
        };
        handle_input(&mut game, update, &mut queue);
    }
    run_attack(&mut game, &mut queue);
    let attacks = commands(&queue)
        .iter()
        .filter(|command| {
            matches!(
                command,
                ClientCommand::UseEntity {
                    action: UseEntityAction::Attack,
                    ..
                }
            )
        })
        .count();
    assert_eq!(attacks, 2);
    assert_eq!(game.controls.attack_presses, 0, "the tick took them all");
}

/// The attacks sent in `ticks` ticks of clicking every `period` ms with the
/// button down for `contact` ms, `first` ms after a tick; the ray hits an
/// entity from tick `aimed` on, and nothing before.
fn attacks_while_clicking(period: u32, contact: u32, ticks: u32, aimed: u32) -> usize {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.pitch = -80.0;
    let mut queue = CommandQueue::default();
    for tick in 0..ticks {
        if tick == aimed {
            game.pitch = 0.0;
            spawn_ahead(&mut game, false);
        }
        for ms in tick * 50..(tick + 1) * 50 {
            let pressed = ms % period == 0;
            if pressed || ms % period == contact {
                let mut update = InputUpdate {
                    break_block: pressed,
                    look_pitch: 0.0,
                    ..InputUpdate::default()
                };
                update.state.attack = pressed;
                handle_input(&mut game, update, &mut queue);
            }
        }
        run_attack(&mut game, &mut queue);
    }
    commands(&queue)
        .iter()
        .filter(|command| matches!(command, ClientCommand::Swing))
        .count()
}

#[test]
fn every_click_on_an_entity_is_an_attack_whatever_the_contact() {
    // 13 clicks a second for four seconds, on target from the start.
    for contact in [8, 45, 70] {
        assert_eq!(attacks_while_clicking(77, contact, 80, 0), 52, "{contact}");
    }
    // Clicks into the air: a button that comes up between them swings nearly
    // every time, one that stays down is held back by `leftClickCounter`.
    let short = attacks_while_clicking(77, 8, 80, u32::MAX);
    let long = attacks_while_clicking(77, 70, 80, u32::MAX);
    println!("air: contact 8 ms {short}, 70 ms {long}");
    assert!(short >= 42, "{short}");
    assert!(long < short);
}

/// A miss just before a block: the pause of the miss goes on under the sword.
#[test]
fn the_pause_after_a_miss_runs_out_while_blocking() {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.windows.apply_set_slot(0, 36, wire_item(276, 0));
    game.pitch = -80.0;
    let mut queue = CommandQueue::default();
    click_attack(&mut game, &mut queue);
    game.controls.input.use_item = true;
    click_use(&mut game, &mut queue);
    assert!(game.item_use.is_using());
    game.controls.input.attack = false;
    run_attack(&mut game, &mut queue);
    game.controls.input.use_item = false;
    run_use(&mut game, &mut queue);
    assert!(!game.item_use.is_using(), "the sword is down");
    let before = queue.ordered.len();
    click_attack(&mut game, &mut queue);
    assert!(
        queue.ordered.len() > before,
        "the first click after the block swings"
    );
}

/// `Minecraft.runTick` handles the use button before the held attack button:
/// a sword raised in the tick of the click stops the dig there and then.
#[test]
fn a_block_hit_at_the_floor_digs_no_further_in_the_tick_the_sword_goes_up() {
    let mut game = game_on_floor_with(BlockState::AIR);
    game.windows.apply_set_slot(0, 36, wire_item(276, 0));
    game.pitch = 85.9;
    game.controls.input.attack = true;
    let mut queue = CommandQueue::default();
    let pointed = combat::pointed(&game);
    game.controls.attack_presses = 1;
    run_clicks(&mut game, &mut queue, &pointed);
    run_hold(&mut game, &mut queue, &pointed);
    // A dig in progress swallows the press; the sword goes up once the
    // crosshair left the block.
    game.controls.input.attack = false;
    run_attack(&mut game, &mut queue);
    game.controls.input.attack = true;
    game.controls.input.use_item = true;
    game.controls.use_pressed = true;
    let sent = queue.ordered.len();
    run_clicks(&mut game, &mut queue, &pointed);
    crate::game::actions::use_item::run_use(&mut game, &mut queue, &pointed);
    assert!(game.item_use.is_using());
    let raised = queue.ordered.len();
    assert!(raised > sent);
    run_hold(&mut game, &mut queue, &pointed);
    assert_eq!(queue.ordered.len(), raised, "nothing after the sword");
    assert_eq!(game.interaction.digging_block(), None);
}

#[test]
fn a_pearl_and_a_warp_are_not_setbacks() {
    use crate::game::net::player::is_setback;
    assert!(is_setback(0.5, false));
    assert!(is_setback(0.5, true), "a small pull stays one");
    assert!(!is_setback(5.0, true), "the pearl landed");
    assert!(!is_setback(13.0, false), "a warp");
    assert!(!is_setback(0.01, false));
}

/// A press in the middle of a fast flick reaches the tick: every later
/// update of the mouse, a thousand a second, leaves it alone.
#[test]
fn a_press_during_a_flick_down_is_not_lost() {
    let mut game = placed_game();
    game.entity_id = 1;
    game.state = Some(GameState::new(DVec3::new(8.5, 64.0, 8.5)));
    game.windows.apply_set_slot(0, 36, wire_item(373, 16421));
    for press_at in 0..50 {
        let mut queue = CommandQueue::default();
        game.pitch = 0.0;
        for ms in 0..50 {
            let update = InputUpdate {
                look_pitch: 10.0,
                place_block: ms == press_at,
                ..InputUpdate::default()
            };
            handle_input(&mut game, update, &mut queue);
        }
        assert!(game.pitch > 70.0, "the aim went down: {}", game.pitch);
        run_ticks(&mut game, &mut queue, 1);
        let throws = queue
            .ordered
            .iter()
            .filter(|c| matches!(c, ClientCommand::UseItem { .. }))
            .count();
        assert_eq!(throws, 1, "use pressed {press_at} ms into the tick");

        let mut queue = CommandQueue::default();
        for ms in 0..50 {
            let update = InputUpdate {
                look_pitch: -10.0,
                break_block: ms == press_at,
                ..InputUpdate::default()
            };
            handle_input(&mut game, update, &mut queue);
        }
        run_ticks(&mut game, &mut queue, 1);
        assert!(
            queue
                .ordered
                .iter()
                .any(|c| matches!(c, ClientCommand::Swing)),
            "attack pressed {press_at} ms into the tick"
        );
        // The pause after a miss ends with the button up.
        run_ticks(&mut game, &mut queue, 1);
    }
}
