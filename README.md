<div align="center">

<img src=".github/assets/logo.png" width="88" alt="Cindral">

# Cindral

Minecraft 1.8.9 client for PvP, made by AeroMV.

**[Download](https://cindral.aeromv.com)** ·
[Releases](https://github.com/aeromv/cindral/releases) ·
[Changelog](CHANGELOG.md)

[![Release](https://img.shields.io/github/v/release/aeromv/cindral?color=ff7329)](https://github.com/aeromv/cindral/releases)
![Minecraft](https://img.shields.io/badge/Minecraft-1.8.9-3c8527)

<img src=".github/assets/title.png" alt="Cindral title screen" width="820">

</div>

Cindral is not Minecraft with mods added on top. It is a separate game
client, written in Rust, that connects to 1.8.8 and 1.8.9 servers exactly
like the normal game does. Because of that:

- you don't need Java,
- it opens in a couple of seconds,
- it draws many more frames, most of all when the screen is full of players.

## Download

1. Get `cindral-setup-<version>.exe` from
   [cindral.aeromv.com](https://cindral.aeromv.com) or the
   [latest release](https://github.com/aeromv/cindral/releases/latest).
2. Run it. No admin rights needed.
3. The installer downloads the Minecraft 1.8.8 textures and sounds from
   Mojang (about 110 MB). Cindral doesn't ship any Mojang files.

When a new version is out, the title screen tells you. Click **Update**:
it downloads in the background, installs, and restarts Cindral.

You can also use `cindral.exe` alone, without installing. Keep
`dxcompiler.dll` in the same folder so it starts faster.

## Performance

Cindral 0.9.22 and Minecraft 1.8.9, one after the other on the same PC:
same place, same settings, 1920×1080, 12 chunks, no FPS limit.

| Scene | Cindral compared with Minecraft 1.8.9 |
|---|---|
| Arena with 60 armored players | **about 5× the FPS** |
| Looking over a landscape | **about 2.4× the FPS** |

Your own numbers depend on your PC, your settings and the server.

Where the frames come from:

- **The graphics card places the players.** Bodies, armor and the
  enchantment glint are uploaded once. Each frame only sends where every
  part is, so a full arena costs little.
- **Only what you can see is drawn.** Blocks behind other blocks and caves
  under solid ground are skipped, and equal faces next to each other become
  one.
- **Every core has a job.** Chunks are built on their own threads, away
  from the game, the network and the drawing.
- **Crowd Mode.** If the FPS drops among many players, the far ones are
  drawn simpler until it is back. Nobody is hidden.

The first time you start it, Cindral picks video settings that fit your PC.
You can change them later in **Options → Video Settings**. If you need more
FPS, lower **Render Scale** under Performance: the HUD stays sharp. Or pick
a lower resolution in **Options → Display**, which fullscreen stretches to
fill the screen.

## Troubleshooting

- After a failed connection, use **Retry** or **Copy diagnostics** on the disconnect screen.
- If the renderer fails to start, the next launch uses temporary safe graphics. Restart to return to your saved settings.

## PvP

Hits are decided by the server: it checks your reach and your aim, and it
gives the damage and the knockback. A client only decides when the attack
packet leaves and which player it names. Cindral does that part like Java
1.8.9, with two differences the server cannot tell apart from a normal
player:

- **Your hit goes where you're aiming.** Java 1.8.9 aims the hit at where
  the mouse was a tick earlier (the bug the MouseDelayFix mod fixes).
  Cindral uses your aim at that moment.
- **Loading chunks doesn't delay your hits.** The game, the network and the
  drawing each run on their own thread, and the game and network threads
  get the CPU first, so a busy frame doesn't hold back your clicks or the
  packets.

The mouse feels like Java too: the look follows the Windows cursor, with its
speed and acceleration. Turn on **Raw Input** in **Options → Controls** to
read the mouse directly instead.

Every click is an attack, even two clicks inside the same game tick, as in
Java. Clicking faster than that does not hit harder: for half a second
after a hit, the server gives no knockback and only the extra damage of a
stronger hit.

Things that are **the same as Java on purpose**: knockback, sprinting,
W-tap, S-tap, block-hitting, the 0.5 second wait after you miss a swing,
and reach (3 blocks). The server checks these. A client that changes them,
for example an automatic W-tap or no miss delay, gets flagged by
anticheats. In Cindral, W-tapping works the same way your hands already
know.

## Mods

Press **Right Shift** to open the Mods list directly. Every mod has its own
settings, and you can move and resize everything on the HUD.

There are 39. Show them as a list or as cards, filter them by category, or
search.

**HUD:** Info Bar, Status Bar, Armor Status, Potion Effects, Ammo Display
(pots, gapples, pearls, arrows), Direction Bar, Small Boss Bar, Tablist
Customization, Combo Counter, Fight Summary, Scoreboard, Keystrokes, Hide
Coordinates, Health Display, Better F3, FPS, Coordinates, CPS, Ping, Clock.

**Gameplay:** Toggle Sprint, Zoom (C), Back View (V), No Hurt Cam, 1.7
Animations.

**Visual:** Custom Environment, Dynamic Lights, Motion Blur, Low Fire, Clear
Water, Impact, Hit Color, See Own Nickname, WorldEdit CUI, Color
Enhancement, Fullbright, No Enchants, Capes, 3D Skin Layers.

**Fight Summary** is new: when a fight is over it shows how long it lasted,
the hits dealt and taken, your best combo and your average ping.

None of them play for you: nothing clicks, aims, reaches or moves on its
own.

Capes are on by default. To show them, Cindral asks OptiFine,
MinecraftCapes, LabyMod and Cosmetica for the capes of the players near
you, which means it sends those players' names to them. Turn the mod off
if you don't want that.

<table>
  <tr>
    <td><img src=".github/assets/mods.png" alt="Mods menu as a list"></td>
    <td><img src=".github/assets/cards.png" alt="Mods menu as cards"></td>
  </tr>
  <tr>
    <td align="center">Mods as a list</td>
    <td align="center">Mods as cards, with a preview</td>
  </tr>
  <tr>
    <td><img src=".github/assets/hud-editor.png" alt="HUD editor"></td>
    <td><img src=".github/assets/video.png" alt="Video settings"></td>
  </tr>
  <tr>
    <td align="center">HUD editor</td>
    <td align="center">Options → Video Settings</td>
  </tr>
</table>

## Resource packs

Cindral PvP is built in and on by default: short swords, low fire, clear glass
and calmer blocks, made from the textures of your own Minecraft. It is listed
in **Options → Resource Packs** like any other pack; move it out to get the
normal look back.

Put packs in `%APPDATA%\cindral\resourcepacks` and turn them on in
**Options → Resource Packs**. PvP packs and server packs work, including
the OptiFine features most packs use: connected textures, custom items,
custom sky and colours, custom mob models, custom GUIs and fonts, and
animated textures. Mini items packs work, also with 1.7 Animations, and a
pack zipped inside its own folder loads too.

## Controls

| Key | |
|---|---|
| Right Shift | Mods menu and HUD editor |
| C | Zoom |
| F3 | Debug screen (F3 + A, B, D, G, H, T work like 1.8) |
| F2 | Screenshot |
| F5 | Change camera |

Change any key in **Options → Controls**.

## Questions

**Will I get banned?** Cindral sends the same packets as Minecraft 1.8.9,
so an anticheat sees a normal 1.8.9 player. Servers still make their own
rules about which clients they allow.

**Does it work with my Microsoft account?** Yes. You can add several
accounts and switch between them, or play offline.

**Where are my settings and logs?** In `%APPDATA%\cindral`. If the game
lags or stutters, send `logs\latest.log` from that folder when you report
it. It has a summary of the frame times every minute.

**Linux or macOS?** You can build it from source (below). Only Windows has
an installer for now.

## Building from source

Install [Rust](https://rustup.rs), then:

```sh
git clone https://github.com/aeromv/cindral.git
cd cindral
cargo build --release
```

The game is `target/release/cindral.exe` (`cindral` on Linux and macOS).
On Linux you need the ALSA headers first (`libasound2-dev` on Debian and
Ubuntu).

Local development and test builds omit debug symbols and incremental caches
to keep `target/debug` small. When debugging needs symbols, use
`cargo build -p cindral-client --config profile.dev.debug=2`.
Use `cargo clean --profile dev` to reclaim old development artifacts.

Useful launch options:

| Option | |
|---|---|
| `cindral play.example.net 25565` | Join a server straight away |
| `--setup-assets` | Download the Minecraft files and exit |
| `--render-scale 75` | Draw the world at 75 % of the window size; the HUD stays sharp |
| `--preset pvp` | Render distance 4, no FPS cap. Also `low`, `medium`, `high` |
| `--backend vulkan` | Use Vulkan instead of DirectX 12 |

Pull requests are welcome. Before you open one, run:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## License

MIT or Apache 2.0, your choice ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)). The menu font is
[Inter](https://rsms.me/inter/) (SIL Open Font License 1.1).

Cindral is not an official Minecraft product and is not made by or
connected to Mojang or Microsoft.
