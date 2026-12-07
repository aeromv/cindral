// SPDX-License-Identifier: MIT OR Apache-2.0
//! The read-only snapshot of the game a mod sees each frame.

/// The most potion effects a context carries; the 1.8 game has 23 kinds.
pub const MAX_EFFECTS: usize = 24;

/// The keys and buttons the keystrokes mod shows, `true` while held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyState {
    /// Walk forward.
    pub forward: bool,
    /// Strafe left.
    pub left: bool,
    /// Walk backward.
    pub back: bool,
    /// Strafe right.
    pub right: bool,
    /// Jump.
    pub jump: bool,
    /// The attack button (left mouse button by default).
    pub attack: bool,
    /// The use-item button (right mouse button by default).
    pub use_item: bool,
}

/// What the combo counter needs to know about the fights of the session. Both are
/// running totals, so a mod only compares them with what it saw last frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CombatInfo {
    /// Attacks on an entity that the server confirmed (the target was hurt).
    pub hits: u32,
    /// Times the local player was hurt.
    pub hurts: u32,
}

/// An item shown by the armor status mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmorPiece {
    /// The registry name of the item without namespace, e.g. `diamond_helmet`.
    pub name: &'static str,
    /// Durability used so far; can be negative on a corrupt stack.
    pub damage: i16,
    /// Durability of a new item, `0` for an item that does not wear out.
    pub max_damage: u16,
}

/// An active potion effect of the local player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectInfo {
    /// The 1.8 effect id, `1` for Speed.
    pub id: u8,
    /// Level minus one, as the server sends it.
    pub amplifier: i8,
    /// Ticks left; `32767` is an endless effect.
    pub ticks: i32,
}

/// Facts about the running game, built once per frame by the client and handed to
/// every enabled mod. It is `Copy` so building and passing it never allocates.
///
/// Mods read this instead of reaching into the client, which keeps them testable
/// and keeps the client free of any knowledge of a particular mod.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModContext {
    /// Monotonic time in milliseconds, for rates such as clicks per second.
    pub now_ms: u64,
    /// Frames drawn during the last second.
    pub fps: u32,
    /// Smoothed duration of a frame, in milliseconds.
    pub frame_ms: f32,
    /// Position of the player's feet, in blocks.
    pub position: [f64; 3],
    /// Whether to mask the local position in HUD elements.
    pub hide_coordinates: bool,
    /// Whether Toggle Sprint has latched the sprint key.
    pub sprint_latched: bool,
    /// Whether Info Bar or CPS is already showing click rates.
    pub separate_click_readout: bool,
    /// Horizontal view angle, in degrees.
    pub yaw: f32,
    /// Vertical view angle, in degrees.
    pub pitch: f32,
    /// Whether the player is sprinting.
    pub sprinting: bool,
    /// Walk, sneak, sprint and fly as reported by the simulation.
    pub movement: [bool; 4],
    /// Left clicks since the previous frame.
    pub left_clicks: u32,
    /// Right clicks since the previous frame.
    pub right_clicks: u32,
    /// Round-trip time to the server, if connected to one and measured.
    pub ping_ms: Option<u32>,
    /// The movement keys and mouse buttons held now.
    pub keys: KeyState,
    /// The fights of the session.
    pub combat: CombatInfo,
    /// The armor worn, helmet first then chestplate, leggings and boots.
    pub armor: [Option<ArmorPiece>; 4],
    /// The item in the hand.
    pub held: Option<ArmorPiece>,
    /// The active potion effects, packed at the front.
    pub effects: [Option<EffectInfo>; MAX_EFFECTS],
    /// The time of the computer: hour (0 to 23), minute and second.
    pub local_time: Option<[u8; 3]>,
    /// Current hotbar selection and the matching inventory count.
    pub ammo: AmmoContext,
}

/// The hotbar selection observed this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmmoContext {
    /// Index of the selected hotbar slot.
    pub slot: u8,
    /// The selected slot is now empty.
    pub empty: bool,
    /// The relevant item and its inventory count, when available.
    pub stack: Option<AmmoStack>,
    /// How many of each item the main inventory and hotbar hold, so a counter
    /// can keep counting an item after the selected stack of it runs out.
    pub totals: InventoryTotals,
}

/// What a counted item is, for the counter's filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AmmoKind {
    /// Arrows, shown while a bow is selected.
    #[default]
    Arrow,
    /// Ender pearls, snowballs, eggs, bottles o' enchanting, splash potions.
    Throwable,
    /// Food, golden apples included.
    Food,
    /// Drinkable potions and milk.
    Drink,
    /// Blocks.
    Block,
}

/// One selected consumable or ammunition for a selected bow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmmoStack {
    /// The displayed item's protocol 47 id.
    pub id: i16,
    /// Its item damage or variant.
    pub damage: i16,
    /// How many are in the main inventory and hotbar.
    pub count: u32,
    /// What it is.
    pub kind: AmmoKind,
}

/// The number of slots of the main inventory and hotbar.
pub const INVENTORY_SLOTS: usize = 36;

/// The count of every distinct item (id and damage) in the main inventory and
/// hotbar; at most one entry per slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InventoryTotals {
    entries: [(i16, i16, u32); INVENTORY_SLOTS],
    len: u8,
}

impl Default for InventoryTotals {
    fn default() -> Self {
        Self {
            entries: [(0, 0, 0); INVENTORY_SLOTS],
            len: 0,
        }
    }
}

impl InventoryTotals {
    /// Adds `count` of the item `id` with `damage`.
    pub fn add(&mut self, id: i16, damage: i16, count: u32) {
        let len = usize::from(self.len);
        if let Some(entry) = self.entries[..len]
            .iter_mut()
            .find(|entry| entry.0 == id && entry.1 == damage)
        {
            entry.2 = entry.2.saturating_add(count);
        } else if len < INVENTORY_SLOTS {
            self.entries[len] = (id, damage, count);
            self.len += 1;
        }
    }

    /// How many items there are of every id and damage `wanted` accepts,
    /// with the id and damage of the first of them.
    #[must_use]
    pub fn count_where(&self, wanted: impl Fn(i16, i16) -> bool) -> (u32, Option<(i16, i16)>) {
        self.entries[..usize::from(self.len)]
            .iter()
            .filter(|entry| wanted(entry.0, entry.1))
            .fold((0, None), |(sum, first), entry| {
                (
                    sum.saturating_add(entry.2),
                    first.or(Some((entry.0, entry.1))),
                )
            })
    }

    /// How many of the item `id` with `damage` there are.
    #[must_use]
    pub fn count(&self, id: i16, damage: i16) -> u32 {
        self.entries[..usize::from(self.len)]
            .iter()
            .find(|entry| entry.0 == id && entry.1 == damage)
            .map_or(0, |entry| entry.2)
    }
}
