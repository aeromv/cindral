// SPDX-License-Identifier: MIT OR Apache-2.0

//! A server with a full arena, to measure what a frame costs on a busy server:
//! players in enchanted armour that run and swing, holograms, a sidebar, a chat
//! line per second and a filled hotbar. The scene is the same at every run, so
//! two builds can be compared.
//!
//! ```text
//! CINDRAL_CROWD=60 cargo test -p cindral-client --lib -- --ignored serve_a_crowd
//! cindral 127.0.0.1 25597
//! ```
//!
//! The `frames:` lines of the client's log then carry the numbers.

use super::hostile_server::Raw;
use super::*;

/// A packet body under construction.
#[derive(Default)]
struct Body(Vec<u8>);

impl Body {
    fn varint(mut self, value: i32) -> Self {
        let mut value = value as u32;
        while value >= 0x80 {
            self.0.push(value as u8 | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
        self
    }

    fn bytes(mut self, bytes: &[u8]) -> Self {
        self.0.extend_from_slice(bytes);
        self
    }

    fn string(self, text: &str) -> Self {
        self.varint(text.len() as i32).bytes(text.as_bytes())
    }

    /// Three fixed-point coordinates.
    fn point(self, point: [f64; 3]) -> Self {
        point.into_iter().fold(self, |body, value| {
            body.bytes(&((value * 32.0) as i32).to_be_bytes())
        })
    }

    /// One item, with an enchantment when `enchanted` is set.
    fn item(self, id: i16, enchanted: bool) -> Self {
        let body = self.bytes(&id.to_be_bytes()).bytes(&[1, 0, 0]);
        if !enchanted {
            return body.bytes(&[0]);
        }
        body.bytes(&[10, 0, 0, 9, 0, 4])
            .bytes(b"ench")
            .bytes(&[10, 0, 0, 0, 1, 2, 0, 2])
            .bytes(b"id")
            .bytes(&[0, 0, 2, 0, 3])
            .bytes(b"lvl")
            .bytes(&[0, 1, 0, 0])
    }
}

fn packet(id: u8, body: Body) -> Raw {
    Raw { id, body: body.0 }
}

/// A flat chunk of stone and grass with a floor at y 64.
fn chunk(x: i32, z: i32) -> Raw {
    let mut blocks = vec![0_u8; 8192 * 5];
    for (index, state) in blocks.chunks_exact_mut(2).enumerate() {
        let y = index / 256;
        let id: u16 = match y {
            0..=62 => 1,
            63 => 2,
            64 if index % 256 == 40 => 98,
            _ => 0,
        };
        state.copy_from_slice(&(id << 4).to_le_bytes());
    }
    let mut data = blocks;
    data.extend(std::iter::repeat_n(0_u8, 2048 * 5));
    data.extend(std::iter::repeat_n(0xFF_u8, 2048 * 5));
    data.extend([1; 256]);
    let body = Body::default()
        .bytes(&x.to_be_bytes())
        .bytes(&z.to_be_bytes())
        .bytes(&[1, 0, 0b1_1111])
        .varint(data.len() as i32)
        .bytes(&data);
    packet(0x21, body)
}

/// Where player `index` stands: rings in front of the camera.
fn place(index: i32) -> [f64; 3] {
    let row = f64::from(index / 10);
    let column = f64::from(index % 10) - 4.5;
    [column * 1.6, 64.0, 5.0 + row * 2.5]
}

/// Puts the player before the crowd, looking at it.
fn look() -> Raw {
    let place = [0.5_f64, 66.0, 0.5];
    let body = place.iter().fold(Body::default(), |body, value| {
        body.bytes(&value.to_be_bytes())
    });
    packet(0x08, body.bytes(&[0; 9]))
}

/// The packets that fill the world once.
fn opening(players: i32) -> Vec<Raw> {
    let mut out = vec![packet(
        0x01,
        Body::default()
            .bytes(&[0, 0, 0, 1, 0, 0, 0, 100])
            .string("flat")
            .bytes(&[0]),
    )];
    for x in -6..=6 {
        out.extend((-6..=6).map(|z| chunk(x, z)));
    }
    out.push(look());
    out.push(packet(
        0x06,
        Body::default()
            .bytes(&20.0_f32.to_be_bytes())
            .varint(20)
            .bytes(&5.0_f32.to_be_bytes()),
    ));
    for slot in 36..45_i16 {
        let body = Body::default().bytes(&[0]).bytes(&slot.to_be_bytes());
        out.push(packet(0x2F, body.item(276, slot % 2 == 0)));
    }
    out.push(packet(
        0x3B,
        Body::default()
            .string("side")
            .bytes(&[0])
            .string("§6§lARENA")
            .string("integer"),
    ));
    out.push(packet(0x3D, Body::default().bytes(&[1]).string("side")));
    for line in 0..12 {
        out.push(packet(
            0x3C,
            Body::default()
                .string(&format!("§7Line §a{line} §fvalue"))
                .bytes(&[0])
                .string("side")
                .varint(line),
        ));
    }
    for index in 0..players {
        let id = 1000 + index;
        let uuid = (0x4000_8000_u128 << 64 | id as u128).to_be_bytes();
        let name = format!("Player_{index}");
        out.push(packet(
            0x38,
            Body::default()
                .varint(0)
                .varint(1)
                .bytes(&uuid)
                .string(&name)
                .varint(0)
                .varint(0)
                .varint(40)
                .bytes(&[0]),
        ));
        out.push(packet(
            0x3E,
            Body::default()
                .string(&format!("team{index}"))
                .bytes(&[0])
                .string("team")
                .string("§c[MVP] ")
                .string(" §7*")
                .bytes(&[0])
                .string("always")
                .bytes(&[15])
                .varint(1)
                .string(&name),
        ));
        out.push(packet(
            0x0C,
            Body::default()
                .varint(id)
                .bytes(&uuid)
                .point(place(index))
                .bytes(&[128, 0, 0, 0, 0x0A, 0x7F, 0x66])
                .bytes(&20.0_f32.to_be_bytes())
                .bytes(&[0x7F]),
        ));
        for (slot, item) in [276, 313, 312, 311, 310].into_iter().enumerate() {
            let body = Body::default()
                .varint(id)
                .bytes(&(slot as i16).to_be_bytes());
            out.push(packet(0x04, body.item(item, index % 2 == 0)));
        }
    }
    for line in 0..20 {
        let id = 5000 + line;
        let point = [
            f64::from(line % 4) * 5.0 - 7.0,
            65.0 + f64::from(line / 4) * 0.3,
            12.0,
        ];
        out.push(packet(
            0x0E,
            Body::default()
                .varint(id)
                .bytes(&[78])
                .point(point)
                .bytes(&[0; 6]),
        ));
        out.push(packet(
            0x1C,
            Body::default()
                .varint(id)
                .bytes(&[0, 0x20, 0x82])
                .string("§e§lHOLOGRAM §fline of text")
                .bytes(&[3, 1, 0x7F]),
        ));
    }
    out
}

/// What moves at tick `tick`.
fn movement(players: i32, tick: i32) -> Vec<Raw> {
    // The view stays the same however the mouse is moved during a
    // measurement.
    let mut out = vec![look()];
    for index in 0..players {
        let id = 1000 + index;
        // Back and forth, one second each way.
        let step = if (tick + index) / 20 % 2 == 0 {
            5
        } else {
            -5_i8
        };
        let yaw = (tick * 4 + index * 9) as u8;
        out.push(packet(
            0x17,
            Body::default()
                .varint(id)
                .bytes(&[step as u8, 0, 0, yaw, 0, 1]),
        ));
        out.push(packet(0x19, Body::default().varint(id).bytes(&[yaw])));
        if (tick + index) % 6 == 0 {
            out.push(packet(0x0B, Body::default().varint(id).bytes(&[0])));
        }
        if (tick + index) % 10 == 0 {
            out.push(packet(
                0x1C,
                Body::default()
                    .varint(id)
                    .bytes(&[0x66])
                    .bytes(&(10.0 + (tick % 10) as f32).to_be_bytes())
                    .bytes(&[0x7F]),
            ));
        }
    }
    if tick % 20 == 0 {
        out.push(packet(0x00, Body::default().varint(tick)));
        let text = format!(r#"{{"text":"§aPlayer_{} §7joined the arena"}}"#, tick / 20);
        out.push(packet(0x02, Body::default().string(&text).bytes(&[0])));
    }
    out
}

/// Serves the arena to one Cindral window for `CINDRAL_CROWD_SECONDS` (30).
#[tokio::test]
#[ignore = "waits for a Cindral window to join"]
async fn serve_a_crowd_to_a_window() {
    let setting = |name: &str, default: i32| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let players = setting("CINDRAL_CROWD", 60);
    let port = setting("CINDRAL_CROWD_PORT", 25_597) as u16;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("a free port");
    let (stream, _) = listener.accept().await.expect("a player");
    let mut player = cindral_net::Connection::adopt(stream, "127.0.0.1", port);
    player.read_packet().await.expect("the handshake");
    player.read_packet().await.expect("the login");
    let login = Body::default()
        .string("00000000-0000-0000-0000-000000000001")
        .string("Notch");
    player
        .write_packet(&packet(0x02, login))
        .await
        .expect("the login answer");
    for raw in opening(players) {
        player.write_packet(&raw).await.expect("the arena");
    }
    let mut clock = tokio::time::interval(Duration::from_millis(50));
    for tick in 0..setting("CINDRAL_CROWD_SECONDS", 30) * 20 {
        clock.tick().await;
        for raw in movement(players, tick) {
            player.write_packet(&raw).await.expect("a tick");
        }
        while let Ok(read) =
            tokio::time::timeout(Duration::from_micros(100), player.read_packet()).await
        {
            read.expect("the player is still there");
        }
    }
}
