// SPDX-License-Identifier: MIT OR Apache-2.0

//! A server that sends well-formed packets with hostile contents: huge and
//! negative numbers, unknown ids, items with odd NBT, chat no player could
//! type. Nothing a server sends may stop the game thread.
//!
//! The fuzz targets cover the decoding; this covers what the game does with
//! the decoded values. The packets come from a seeded generator, so a failure
//! repeats: the message names the seed and the packet.

use std::panic::{catch_unwind, AssertUnwindSafe};

use cindral_net::play::{PlayOptions, PlaySession};

use super::*;

/// Rounds of a normal test run, on one thread: the tests of the game loop run
/// beside it and measure time. `CINDRAL_HOSTILE_ROUNDS` asks for more, on
/// half the processor.
const ROUNDS: u64 = 6;
/// Packets of one round.
const PACKETS: usize = 400;

/// The body of each packet, one letter per field; see [`Hostile::field`].
const LAYOUTS: &[(u8, &str)] = &[
    (0x01, "ibbbbS?"),
    (0x02, "Jp"),
    (0x02, "Jp"),
    (0x03, "ll"),
    (0x04, "esI"),
    (0x04, "esI"),
    (0x05, "P"),
    (0x06, "fvf"),
    (0x07, "wbbS"),
    (0x08, "dddffb"),
    (0x09, "b"),
    (0x0A, "eP"),
    (0x0B, "eb"),
    (0x0C, "eUxxxbbsM"),
    (0x0C, "eUxxxbbsM"),
    (0x0D, "ee"),
    (0x0E, "ekxxxbbisss"),
    (0x0E, "ekxxxbbisss"),
    (0x0F, "emxxxbbbsssM"),
    (0x0F, "emxxxbbbsssM"),
    (0x10, "eSPb"),
    (0x11, "exxxs"),
    (0x12, "esss"),
    (0x13, "[e]"),
    (0x15, "ebbb?"),
    (0x16, "ebb?"),
    (0x17, "ebbbbb?"),
    (0x18, "exxxbb?"),
    (0x19, "eb"),
    (0x1A, "Eq"),
    (0x1B, "EE?"),
    (0x1C, "eM"),
    (0x1C, "eM"),
    (0x1D, "eqbvb"),
    (0x1E, "eq"),
    (0x1F, "fvv"),
    (0x20, "eA"),
    (0x21, "C"),
    (0x22, "cc[Bv]"),
    (0x23, "Pt"),
    (0x24, "Pqqt"),
    (0x25, "ePb"),
    (0x27, "ffffX"),
    (0x28, "aPi?"),
    (0x29, "Sxxxfb"),
    (0x2A, "T"),
    (0x2B, "gf"),
    (0x2C, "ebxxx"),
    (0x2D, "W"),
    (0x2E, "q"),
    (0x2F, "qsI"),
    (0x2F, "qsI"),
    (0x30, "qL"),
    (0x31, "qss"),
    (0x32, "qs?"),
    (0x33, "PJJJJ"),
    (0x34, "V"),
    (0x35, "PqN"),
    (0x35, "PqN"),
    (0x36, "P"),
    (0x37, "[Sv]"),
    (0x38, "Y"),
    (0x38, "Y"),
    (0x39, "bff"),
    (0x3A, "[S]"),
    (0x3B, "O"),
    (0x3C, "o"),
    (0x3D, "gn"),
    (0x3E, "K"),
    (0x3F, "Z"),
    (0x41, "b"),
    (0x43, "e"),
    (0x44, "R"),
    (0x45, "Q"),
    (0x47, "JJ"),
    (0x48, "SS"),
    (0x49, "eN"),
];

/// Chat documents: the shapes of vanilla and the ones that break parsers.
const CHATS: &[&str] = &[
    r#""""#,
    r#"{"text":""}"#,
    r#"null"#,
    r#"[]"#,
    r#"{}"#,
    r#"[[[["a"]]]]"#,
    r#"{"text":"§","extra":["§","§l§k§","é§r𝕏","\n\n\n","\t"]}"#,
    r#"{"translate":"%s%s%1$s%99999999999$s%0$s%$s%","with":["a"]}"#,
    r#"{"translate":"chat.type.text","with":[]}"#,
    r#"{"translate":"death.attack.player.item","with":["%s",{"translate":"%2$s"},{"text":"x","hoverEvent":{"action":"show_item","value":"{id:276s,tag:{display:{Name:\"\\u00a7\"},ench:[{id:-1s,lvl:32767s}]},Damage:-5s,Count:-1b}"}}]}"#,
    r#"{"text":"x","hoverEvent":{"action":"show_entity","value":"{name:,type:-1,id:"},"clickEvent":{"action":"open_file","value":"C:\\"}}"#,
    r#"{"text":"x","hoverEvent":{"action":"show_achievement","value":"achievement.zzz"},"insertion":"","color":"nope","bold":"yes"}"#,
    r#"{"score":{"name":"*","objective":"a","value":"é"}}"#,
    r#"{"selector":"@e[type=zz"}"#,
    r#"{"text":5,"extra":[true,1.5e300,null]}"#,
    "not json at all §",
];

/// Names and texts, short enough for every string field.
const TEXTS: &[&str] = &[
    "",
    "a",
    "§",
    "§§§§",
    "§l§",
    "b",
    "é𝕏日",
    "sidebar",
    "random.orb",
    "minecraft:chest",
    "EntityHorse",
    "\u{0}\u{7f}\u{202e}",
    "Notch",
    "default",
    "0123456789abcdef",
    "https://example.invalid/%zz",
];

/// The tag names the client looks for in items and block entities.
const TAGS: &[&str] = &[
    "ench",
    "id",
    "lvl",
    "display",
    "Name",
    "Lore",
    "color",
    "SkullOwner",
    "Id",
    "Properties",
    "textures",
    "Value",
    "pages",
    "title",
    "author",
    "generation",
    "Patterns",
    "Pattern",
    "Color",
    "Base",
    "BlockEntityTag",
    "StoredEnchantments",
    "CustomPotionEffects",
    "Amplifier",
    "Duration",
    "Fireworks",
    "Explosion",
    "Explosions",
    "Colors",
    "FadeColors",
    "Type",
    "Flight",
    "Unbreakable",
    "HideFlags",
    "AttributeModifiers",
    "AttributeName",
    "Amount",
    "Operation",
    "CanDestroy",
    "CanPlaceOn",
    "RepairCost",
    "Text1",
    "Text2",
    "SkullType",
    "Rot",
    "EntityId",
    "SpawnData",
    "Delay",
    "Levels",
    "Primary",
    "Secondary",
    "Item",
    "Data",
    "map_scale_direction",
];

/// Writes packet bodies from a seeded xorshift generator.
struct Hostile {
    state: u64,
    out: Vec<u8>,
}

impl Hostile {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            out: Vec::new(),
        }
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 8
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u64) as usize]
    }

    /// Mostly small numbers, sometimes the edges of the type.
    fn number(&mut self) -> i64 {
        match self.below(8) {
            0..=4 => self.below(12) as i64,
            5 => self.below(512) as i64 - 256,
            6 => self.pick(&[
                -1,
                i64::from(i32::MAX),
                i64::from(i32::MIN),
                i64::MAX,
                i64::MIN,
                32_767,
                -32_768,
                127,
                -128,
            ]),
            _ => self.next() as i64,
        }
    }

    fn float(&mut self) -> f64 {
        match self.below(6) {
            0..=2 => self.below(200) as f64 / 10.0,
            3 => self.below(2_000) as f64 - 1_000.0,
            _ => self.pick(&[
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::MAX,
                -1.0e30,
                3.0e7,
                -0.0,
                1.0e-310,
            ]),
        }
    }

    fn var(&mut self, value: i32) {
        cindral_protocol::varint::write_var_u32(&mut self.out, value as u32).expect("a vec");
    }

    fn short(&mut self, value: i16) {
        self.out.extend(value.to_be_bytes());
    }

    fn int(&mut self, value: i32) {
        self.out.extend(value.to_be_bytes());
    }

    fn string(&mut self, text: &str) {
        self.var(text.len() as i32);
        self.out.extend(text.as_bytes());
    }

    fn entity(&mut self) -> i32 {
        if self.below(20) == 0 {
            self.number() as i32
        } else {
            self.below(12) as i32
        }
    }

    /// A block next to the player, or anywhere at all.
    fn position(&mut self) {
        let (x, y, z) = if self.below(12) == 0 {
            (self.number(), self.number(), self.number())
        } else {
            (
                self.below(18) as i64 - 1,
                self.below(16) as i64 + 56,
                self.below(18) as i64 - 1,
            )
        };
        let packed = ((x & 0x3FF_FFFF) << 38) | ((y & 0xFFF) << 26) | (z & 0x3FF_FFFF);
        self.out.extend(packed.to_be_bytes());
    }

    fn item(&mut self) {
        let id = match self.below(10) {
            0 => -1,
            1 => self.number() as i16,
            2..=4 => self.pick(&[
                52, 54, 95, 144, 176, 261, 276, 298, 299, 346, 358, 373, 383, 386, 387, 397, 401,
                402, 403, 416, 425,
            ]),
            _ => self.below(440) as i16,
        };
        self.short(id);
        if id >= 0 {
            let (count, damage) = (self.number() as u8, self.number() as i16);
            self.out.push(count);
            self.short(damage);
            self.nbt();
        }
    }

    fn nbt(&mut self) {
        if self.below(3) == 0 {
            self.out.push(0);
        } else {
            self.out.extend([10, 0, 0]);
            self.tag(10, 0);
        }
    }

    fn nbt_string(&mut self) {
        let text = if self.below(3) == 0 {
            self.pick(CHATS)
        } else {
            self.pick(TEXTS)
        };
        self.short(text.len() as i16);
        self.out.extend(text.as_bytes());
    }

    fn tag(&mut self, kind: u8, depth: u32) {
        match kind {
            1 => {
                let value = self.number() as u8;
                self.out.push(value);
            }
            2 => {
                let value = self.number() as i16;
                self.short(value);
            }
            3 => {
                let value = self.number() as i32;
                self.int(value);
            }
            4 => {
                let value = self.number();
                self.out.extend(value.to_be_bytes());
            }
            5 => {
                let value = self.float() as f32;
                self.out.extend(value.to_be_bytes());
            }
            6 => {
                let value = self.float();
                self.out.extend(value.to_be_bytes());
            }
            7 | 11 => {
                let len = self.below(5) as i32;
                self.int(len);
                for _ in 0..len {
                    self.tag(if kind == 7 { 1 } else { 3 }, depth + 1);
                }
            }
            8 => self.nbt_string(),
            9 => {
                let element = if depth > 4 {
                    8
                } else {
                    self.pick(&[1, 2, 3, 6, 8, 8, 9, 10, 10, 10])
                };
                let len = self.below(5) as i32;
                self.out.push(element);
                self.int(len);
                for _ in 0..len {
                    self.tag(element, depth + 1);
                }
            }
            _ => {
                for _ in 0..self.below(8) {
                    let element = if depth > 4 {
                        self.pick(&[1, 2, 3, 8])
                    } else {
                        self.pick(&[1, 2, 3, 4, 5, 6, 7, 8, 8, 9, 9, 9, 10, 10, 10, 11])
                    };
                    let name = self.pick(TAGS);
                    self.out.push(element);
                    self.short(name.len() as i16);
                    self.out.extend(name.as_bytes());
                    self.tag(element, depth + 1);
                }
                self.out.push(0);
            }
        }
    }

    fn metadata(&mut self) {
        for _ in 0..self.below(8) {
            let (kind, index) = (self.below(8) as u8, self.below(32) as u8);
            self.out.push((kind << 5) | index);
            match kind {
                0 => self.fields("q"),
                1 => self.fields("s"),
                2 => self.fields("i"),
                3 => self.fields("f"),
                4 => self.fields("S"),
                5 => self.fields("I"),
                6 => self.fields("iii"),
                _ => self.fields("fff"),
            }
        }
        self.out.push(0x7F);
    }

    fn list(&mut self, fields: &str) {
        let len = self.below(6) as i32;
        self.var(len);
        for _ in 0..len {
            self.fields(fields);
        }
    }

    fn fields(&mut self, layout: &str) {
        let mut rest = layout;
        while let Some(letter) = rest.chars().next() {
            rest = &rest[1..];
            if letter == '[' {
                let end = rest.find(']').expect("a closed list");
                self.list(&rest[..end]);
                rest = &rest[end + 1..];
            } else {
                self.field(letter);
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn field(&mut self, letter: char) {
        match letter {
            'b' => {
                let value = self.number() as u8;
                self.out.push(value);
            }
            // Small bytes: window ids, statuses, effects, slots.
            'q' => {
                let value = self.below(48) as u8;
                self.out.push(value);
            }
            'g' => {
                let value = self.below(20) as u8;
                self.out.push(value);
            }
            'p' => {
                let value = self.below(3) as u8;
                self.out.push(value);
            }
            // Object and mob types.
            'k' => {
                let value = self.below(100) as u8;
                self.out.push(value);
            }
            'm' => {
                let value = if self.below(2) == 0 {
                    self.pick(&[50, 51, 54, 63, 64, 65, 90, 91, 98, 100, 101, 120])
                } else {
                    self.below(130) as u8
                };
                self.out.push(value);
            }
            '?' => {
                let value = self.below(2) as u8;
                self.out.push(value);
            }
            's' => {
                let value = self.number() as i16;
                self.short(value);
            }
            'B' => {
                let value = self.next() as i16;
                self.short(value);
            }
            'i' => {
                let value = self.number() as i32;
                self.int(value);
            }
            'c' => {
                let value = self.below(3) as i32 - 1;
                self.int(value);
            }
            'w' => {
                let value = self.pick(&[0, 0, 0, -1, 1, 7]);
                self.int(value);
            }
            'a' => {
                let value = self.pick(&[1000, 1003, 1005, 1013, 2000, 2001, 2002, 2005, 2006, -1]);
                self.int(value);
            }
            // Entity coordinates, 1/32 of a block.
            'x' => {
                let value = if self.below(12) == 0 {
                    self.number() as i32
                } else {
                    self.below(2_400) as i32
                };
                self.int(value);
            }
            'l' => {
                let value = self.number();
                self.out.extend(value.to_be_bytes());
            }
            'f' => {
                let value = self.float() as f32;
                self.out.extend(value.to_be_bytes());
            }
            'd' => {
                let value = if self.below(4) == 0 {
                    self.float()
                } else {
                    self.below(70) as f64
                };
                self.out.extend(value.to_be_bytes());
            }
            'v' => {
                let value = self.number() as i32;
                self.var(value);
            }
            't' => {
                let value = self.below(4_096) as i32;
                self.var(value);
            }
            'e' => {
                let value = self.entity();
                self.var(value);
            }
            'E' => {
                let value = self.entity();
                self.int(value);
            }
            'S' => {
                let text = self.pick(TEXTS);
                self.string(text);
            }
            // Objective, team and score holder names: few, so that they meet.
            'n' => {
                let text = self.pick(&["a", "b", "Notch", "", "§k"]);
                self.string(text);
            }
            'J' => {
                let text = self.pick(CHATS);
                self.string(text);
            }
            'P' => self.position(),
            'U' => {
                let who = self.below(6) as u8;
                self.out.extend([who; 16]);
            }
            'I' => self.item(),
            'M' => self.metadata(),
            'N' => self.nbt(),
            'L' => {
                let len = self.below(60) as i16;
                self.short(len);
                for _ in 0..len {
                    self.item();
                }
            }
            'A' => {
                let len = self.below(4) as i32;
                self.int(len);
                for _ in 0..len {
                    let name = self.pick(&[
                        "generic.movementSpeed",
                        "generic.maxHealth",
                        "horse.jumpStrength",
                        "zz",
                    ]);
                    self.string(name);
                    self.fields("d[Udb]");
                }
            }
            'C' => {
                self.fields("cc");
                let full = self.below(2) as u8;
                let mask = if self.below(6) == 0 {
                    0
                } else {
                    1u16 << self.below(5)
                };
                self.out.push(full);
                self.out.extend(mask.to_be_bytes());
                let len = cindral_world::chunk::payload_len(mask, true, full == 1);
                self.var(len as i32);
                for _ in 0..len {
                    let byte = self.next() as u8;
                    self.out.push(byte);
                }
            }
            'X' => {
                let len = self.below(30) as i32;
                self.int(len);
                for _ in 0..len {
                    self.fields("bbb");
                }
                self.fields("fff");
            }
            'T' => {
                let id = self.below(45) as i32;
                self.int(id);
                self.fields("?fffffff");
                let count = self.number() as i32;
                self.int(count);
                self.fields("vv");
            }
            'W' => {
                self.fields("q");
                let kind = self.pick(&[
                    "minecraft:chest",
                    "minecraft:furnace",
                    "minecraft:anvil",
                    "minecraft:villager",
                    "minecraft:enchanting_table",
                    "minecraft:beacon",
                    "minecraft:brewing_stand",
                    "minecraft:hopper",
                    "EntityHorse",
                    "minecraft:container",
                    "zz",
                ]);
                self.string(kind);
                self.fields("Jb");
                if kind == "EntityHorse" {
                    self.fields("E");
                }
            }
            'V' => {
                self.fields("eb[bbb]");
                let (columns, rows) = (self.number() as u8, self.number() as u8);
                self.out.push(columns);
                if columns > 0 {
                    self.out.push(rows);
                    self.fields("bb");
                    let len = if self.below(4) == 0 {
                        self.below(300) as i32
                    } else {
                        i32::from(columns) * i32::from(rows)
                    };
                    self.var(len);
                    for _ in 0..len {
                        let byte = self.next() as u8;
                        self.out.push(byte);
                    }
                }
            }
            'Y' => {
                let action = self.below(5) as i32;
                self.var(action);
                let fields = match action {
                    0 => "Un[SS0]vvj",
                    1 | 2 => "Uv",
                    3 => "Uj",
                    _ => "U",
                };
                self.list(fields);
            }
            '0' => self.out.push(0),
            'j' => {
                let named = self.below(2) as u8;
                self.out.push(named);
                if named == 1 {
                    self.fields("J");
                }
            }
            'O' => {
                self.fields("n");
                let mode = self.below(3) as u8;
                self.out.push(mode);
                if mode != 1 {
                    self.fields("S");
                    let kind = self.pick(&["integer", "hearts"]);
                    self.string(kind);
                }
            }
            'o' => {
                self.fields("n");
                let action = self.below(2) as u8;
                self.out.push(action);
                self.fields("n");
                if action == 0 {
                    self.fields("v");
                }
            }
            'K' => {
                self.fields("n");
                let mode = self.below(5) as u8;
                self.out.push(mode);
                if mode == 0 || mode == 2 {
                    self.fields("SSSb");
                    let visibility = self.pick(&["always", "never", "hideForOwnTeam", "zz"]);
                    self.string(visibility);
                    self.fields("b");
                }
                if mode == 0 || mode >= 3 {
                    self.fields("[n]");
                }
            }
            'Z' => {
                let channel = self.pick(&[
                    "MC|Brand",
                    "MC|TrList",
                    "MC|BOpen",
                    "WECUI",
                    "REGISTER",
                    "FML|HS",
                ]);
                self.string(channel);
                if channel == "MC|TrList" {
                    self.fields("i");
                    let count = self.below(4) as u8;
                    self.out.push(count);
                    for _ in 0..count {
                        self.fields("II");
                        let second = self.below(2) as u8;
                        self.out.push(second);
                        if second == 1 {
                            self.fields("I");
                        }
                        self.fields("?ii");
                    }
                } else if channel == "WECUI" {
                    let text = self.pick(&[
                        "s|cuboid",
                        "p|0|1|2|3|-1",
                        "p|99999999999|1|2|3|1",
                        "p2|0|",
                        "poly|1|2|3",
                        "|||",
                        "mm|-1|99999",
                        "e|0|1|nan|3",
                    ]);
                    self.out.extend(text.as_bytes());
                } else {
                    self.fields("S");
                }
            }
            'R' => {
                let action = self.below(6) as i32;
                self.var(action);
                self.fields(match action {
                    0 => "d",
                    1 => "ddv",
                    2 => "dd",
                    3 => "ddddvvvv",
                    _ => "v",
                });
            }
            'Q' => {
                let action = self.below(5) as i32;
                self.var(action);
                self.fields(match action {
                    0 | 1 => "J",
                    2 => "iii",
                    _ => "",
                });
            }
            other => panic!("no field letter {other:?}"),
        }
    }
}

/// Feeds one seeded round to a placed game. Returns the packet or the tick
/// that made it panic, and how many packets reached the game.
fn round(seed: u64) -> Result<usize, String> {
    let mut hostile = Hostile::new(seed);
    let mut game = placed_game();
    game.own_name = "Notch".to_string();
    let mut session = PlaySession::new(PlayOptions::default());
    let mut queue = CommandQueue::default();
    let (frames, frame_queue) = mpsc::sync_channel(4_096);
    let (chunks, chunk_queue) = mpsc::sync_channel(4_096);
    let mut applied = 0;
    let mut last = Vec::new();
    for step in 0..PACKETS {
        // The first packet is a join, as the session expects.
        let (id, layout) = if step == 0 {
            LAYOUTS[0]
        } else {
            hostile.pick(&LAYOUTS[1..])
        };
        hostile.out.clear();
        hostile.fields(layout);
        let body = std::mem::take(&mut hostile.out);
        let Ok(reaction) = session.handle(id, &body) else {
            continue;
        };
        let Some(event) = reaction.into_event() else {
            continue;
        };
        applied += 1;
        let text: String = format!("{event:?}").chars().take(600).collect();
        catch_unwind(AssertUnwindSafe(|| {
            handle_net(&mut game, event, &mut queue, &frames);
        }))
        .map_err(|_| format!("seed {seed}, step {step}, packet {id:#04x}: {text}"))?;
        last.push(text);
        if step % 6 == 5 {
            let now = Instant::now();
            game.controls.input.forward = hostile.below(2) as f32;
            game.controls.attack_presses = hostile.below(2) as u8;
            game.controls.use_pressed = hostile.below(3) == 0;
            catch_unwind(AssertUnwindSafe(|| {
                tick(&mut game, &mut queue, &frames, &chunks, now);
                publish_unsent(&mut game, &frames);
                refresh_tags(&mut game);
                publish_frame(&game, &frames, now);
                publish_inventory(&game, &frames);
                publish_stats(&game, &frames);
                publish_chunks(&mut game, &chunks);
            }))
            .map_err(|_| format!("seed {seed}, tick after step {step}: {last:#?}"))?;
            last.clear();
            queue.ordered.clear();
        }
        while frame_queue.try_recv().is_ok() {}
        while chunk_queue.try_recv().is_ok() {}
    }
    Ok(applied)
}

#[test]
fn nothing_a_server_sends_stops_the_game_thread() {
    let asked = std::env::var("CINDRAL_HOSTILE_ROUNDS")
        .ok()
        .and_then(|rounds| rounds.parse().ok());
    let rounds = asked.unwrap_or(ROUNDS);
    let threads = match asked {
        Some(_) => std::thread::available_parallelism()
            .map_or(1, |threads| (threads.get() / 2).max(1) as u64),
        None => 1,
    };
    // CI starts somewhere else at every run, to try packets nobody has seen.
    let first = std::env::var("CINDRAL_HOSTILE_SEED")
        .ok()
        .and_then(|seed| seed.parse::<u64>().ok())
        .map_or(1, |seed| seed.saturating_mul(rounds).saturating_add(1));
    let results: Vec<Result<usize, String>> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                scope.spawn(move || {
                    (first..first.saturating_add(rounds))
                        .filter(|seed| seed % threads == worker)
                        .map(round)
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("the rounds catch their panics"))
            .collect()
    });
    let applied: usize = results.iter().flatten().sum();
    let failures: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // The generator must write packets the client accepts, or it tests nothing.
    let sent = rounds as usize * PACKETS;
    assert!(
        applied * 10 > sent * 7,
        "{applied} of {sent} packets decoded"
    );
}

/// A packet of the generator, as the connection sends it.
pub(super) struct Raw {
    pub(super) id: u8,
    pub(super) body: Vec<u8>,
}

impl cindral_protocol::EncodablePacket for Raw {
    fn packet_id(&self) -> u8 {
        self.id
    }

    fn encode_body(
        &self,
        writer: &mut impl std::io::Write,
    ) -> Result<(), cindral_protocol::ProtocolError> {
        writer.write_all(&self.body)?;
        Ok(())
    }
}

/// The same packets over a socket, to a real Cindral window: what the test
/// above cannot reach is how the values are drawn.
///
/// ```text
/// CINDRAL_HOSTILE_PORT=25598 cargo test -p cindral-client --lib -- --ignored serve_hostile
/// cindral 127.0.0.1 25598
/// ```
///
/// It serves one player for `CINDRAL_HOSTILE_SECONDS` (30) and fails when the
/// player leaves before the end.
#[tokio::test]
#[ignore = "waits for a Cindral window to join"]
async fn serve_hostile_packets_to_a_window() {
    let setting = |name: &str, default: u64| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let port = setting("CINDRAL_HOSTILE_PORT", 25_598) as u16;
    let length = Duration::from_secs(setting("CINDRAL_HOSTILE_SECONDS", 30));
    let mut hostile = Hostile::new(setting("CINDRAL_HOSTILE_SEED", 1));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("a free port");
    let (stream, _) = listener.accept().await.expect("a player");
    let mut player = cindral_net::Connection::adopt(stream, "127.0.0.1", port);
    player.read_packet().await.expect("the handshake");
    player.read_packet().await.expect("the login");
    hostile.string("00000000-0000-0000-0000-000000000001");
    hostile.string("Notch");
    let body = std::mem::take(&mut hostile.out);
    player
        .write_packet(&Raw { id: 0x02, body })
        .await
        .expect("the login answer");
    let end = Instant::now() + length;
    let mut last = std::collections::VecDeque::new();
    let mut step = 0_u64;
    while Instant::now() < end {
        let (id, layout) = if step == 0 {
            LAYOUTS[0]
        } else {
            hostile.pick(&LAYOUTS[1..])
        };
        // A resource pack offer stops the world behind its question.
        if id == 0x48 {
            continue;
        }
        if step % 400 == 1 {
            // Back to a place with blocks, so that there is something to draw.
            hostile.out.extend(8.5_f64.to_be_bytes());
            hostile.out.extend(80.0_f64.to_be_bytes());
            hostile.out.extend(8.5_f64.to_be_bytes());
            hostile.out.extend([0; 9]);
        } else {
            hostile.fields(layout);
        }
        let id = if step % 400 == 1 { 0x08 } else { id };
        let body = std::mem::take(&mut hostile.out);
        step += 1;
        // Only what the client accepts: a malformed packet ends the session.
        if PlaySession::new(PlayOptions::default())
            .handle(id, &body)
            .is_err()
        {
            continue;
        }
        last.push_back(format!(
            "{step} {id:#04x} {:?}",
            &body[..body.len().min(80)]
        ));
        if last.len() > 60 {
            last.pop_front();
        }
        if let Err(error) = player.write_packet(&Raw { id, body }).await {
            panic!("the player left after {step} packets: {error}\n{last:#?}");
        }
        // Waiting for the answers costs a timer tick, so not at every packet.
        if !step.is_multiple_of(20) {
            continue;
        }
        while let Ok(read) =
            tokio::time::timeout(Duration::from_micros(300), player.read_packet()).await
        {
            if let Err(error) = read {
                panic!("the player left after {step} packets: {error}\n{last:#?}");
            }
        }
    }
    println!("{step} packets sent");
}
