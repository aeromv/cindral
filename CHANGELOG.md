# Changelog

## 0.9.25 — 26 December 2026

- Higher frame rates in crowds. In an arena with 60 players in armor, Cindral drew about 1.6 times as many frames as 0.9.24 on the same PC.
- A player and the armor it wears are posed once, and the text of a name tag is laid out once instead of every frame.
- Held, dropped and framed items are now placed by the graphics card, like players and armor since 0.9.22.
- The HUD is only built again when something in it changes.

## 0.9.24 — 25 December 2026

- New option **Raw Input** in Options → Controls, off by default (Windows). Off, the look follows the Windows cursor with its pointer speed and acceleration, as Minecraft 1.8.9 does, so a sensitivity feels the same in both.
- Until now Cindral always read the mouse directly. If you liked that, or your aim feels different after the update, turn Raw Input on.

## 0.9.23 — 25 December 2026

- The buttons of a tick run in the order of Minecraft 1.8.9: attack clicks, use, then the held attack button. A sword raised while you hit a block no longer sends one more dig after the block.
- Fixed: changing the held item while blocking or eating started using the new item one tick earlier than 1.8.9 does.
- What the crosshair points at is found once a tick for all buttons, as in 1.8.9.
- Fixed: the log said the server confirmed a block break when it had refused it, and called ender pearls and teleports setbacks. A kick from a server is no longer logged as an error.

## 0.9.22 — 25 December 2026

- The graphics card now places players, armor and the enchantment glint. In an arena with 60 players in armor, half of it enchanted, Cindral drew about 5 times as many frames as Minecraft 1.8.9 with the same settings on the same PC, up from about 3 times in 0.9.21.
- 3D skin layers send a third less data to the graphics card.
- New mod: Fight Summary. After a fight it shows how long it lasted, the hits dealt and taken, your best combo and your average ping. It is off until you turn it on.
- New option: Crowd Mode, under Video Settings, Performance. When many players are around and the frame rate falls under 60, far players lose their outer skin layer and their glint, and far held items are drawn flat. Nobody is hidden. It can be set to 120 or 240 FPS, or turned off.
- Every change to the code is now tested against a new set of random hostile server packets.

## 0.9.21 — 25 December 2026

- Higher frame rates where many players wear enchanted armor, on servers with long name tags, sidebars and chat.
- Team, tab list and score updates no longer recompute every name tag for each packet, only once a tick.
- Fixed: a server could freeze the game with an extreme knockback, a huge particle effect, millions of hearts, a chat message nested thousands of times, or an oversized skin or icon. All of them now have limits.
- Fixed: extreme positions and values sent by a server could stop the game with an internal error.
- Fixed: memory grew slowly with every new player skin seen in a session.
- Server resource packs on the disk are limited to the 10 newest, as in 1.8.9.
- Updated network and DNS libraries with security fixes.

## 0.9.20 — 23 December 2026

- The sword block of 1.7 Animations is the original 1.7 one again: the sword is in the hand in front of the chest, at its normal size. 0.9.19 had laid it flat on the chest.
- Fixed: on servers that give players Mining Fatigue 255, the arm swung about 3 times a second however fast you clicked. It now moves at the normal speed, as in 1.8.9. Only the animation was slow; the clicks themselves were not affected.

## 0.9.19 — 22 December 2026

- Higher frame rates: the small writes of a frame share one reused buffer, terrain is drawn without an extra check pass, and on processors with 6 threads or more frames are handed to the graphics card on a thread of their own.
- The Cindral PvP pack is redrawn: short broad swords, clean gear, dark diamond armor with an ember edge, flat blocks with a fine edge, ores that stand out, short grass, a quieter glint, and see-through containers and hotbar.
- Titles in containers turn light when a resource pack makes the window dark or see-through.
- 1.7 Animations is on for new players: the grip stays in the fist and the blade lies on the chest in a block, and it swings with a block hit.
- Fixed: after a missed click, blocking with the sword delayed the next hits for longer than it should.

## 0.9.18 — 22 December 2026

- New built-in resource pack, Cindral PvP: short swords, low fire that never covers the screen, clear glass, calmer blocks and orange diamond gear. It is part of the client and on by default, beneath your own packs. Turn it off in Resource Packs to get the normal look back.
- New look for the Mods menu: category tabs, an All/Enabled filter, clearer rows, and cards that show the widget itself. Icons match their mod: Ping shows the connection bars, Health Display the heart.
- New Better F3 mod: choose what the F3 screen shows, in which order, column and color.
- New 3D Skin Layers mod: the outer layer of player skins as small voxels.
- Color Enhancement is on for new players. The world is a little richer in color; switch it off or adjust it in the Mods menu.
- Keystrokes, Health Display and Scoreboard are redrawn. Keys fade when released, the health number is darker with a clean edge, and the sidebar can be resized.
- Video Settings: Tune for This PC picks a profile from your graphics card, processor and memory. Weak, Medium, Strong and Max FPS profiles can also be chosen by hand.
- The GUI scale starts at Normal for new players.
- Held items from packs with large textures have solid sides, without gaps between the steps.
- Blocks buried in the ground are skipped before meshing, and terrain no longer looks up large textures when no pack has any.

## 0.9.17 — 8 December 2026

- Ammo Display counts down as you use items. After the last one in your hand, the count stays for 3 seconds.
- Ammo Display can always show one item, like heals or pearls.
- New Ammo Display settings: hide time, low warning, text color and background.
- New Back View mod: hold V to look behind you. Change the key in Controls.

## 0.9.16 — 7 December 2026

- Ammo Display counts all your stacks, not only the one in your hand.
- Ammo Display counts throwables and arrows by default. You can turn on food, drinks and blocks.
- Dynamic Lights is lighter on performance.

## 0.9.15 — 6 December 2026

- Servers and proxies that compress every packet (`network-compression-threshold=0`) no longer disconnect you while joining.
- A server that stops answering now ends with "Timed out" after 30 seconds, instead of staying on Connecting or a frozen world.
- After a server switch or a change of dimension, terrain from the previous world no longer stays on screen when the game was minimized or busy. Resource pack prompts, sign editors, inventory updates and statistics are no longer lost in that case either.
- Resource packs load in the background, so accepting a server pack or changing packs no longer freezes the game.
- Chunks build faster where grass, dirt, fences, panes, walls and stairs are common: up to 4 times faster in the chunk meshing benchmark.
- Signs, chests, skulls and banners outside the view are no longer built every frame, and sign text is laid out once instead of every frame.
- Crashes are written to `logs/latest.log`. An internal error now shows the disconnect screen instead of a frozen game, and closing the game right after a disconnect no longer leaves it running in the background.
- The updater refuses files GitHub lists no checksum for, stops a stalled download, and also updates `dxcompiler.dll` next to a portable `cindral.exe`.
- Discord shows your status again after Discord restarts.
- Server resource packs with oversized files are refused, and chunk data with trailing bytes loads as in 1.8.9.

## 0.9.14 — 6 December 2026

- The Mods menu starts in List view. Switch to Cards from the search row at any time.
- The HUD makes room for default widgets. Potion effects use compact timers, and Ammo Display shows only the selected item.
- Impact plays on outgoing hits. A softer Hit Color keeps skin and armor details visible.
- Resource packs appear while their menu is open. Tab keeps the server's formatted header and footer.
- Added HUD and visual options including Status Bar, Small Boss Bar, Low Fire and WorldEdit CUI.
- Particles sample only the texture they use.

## 0.9.13 — 5 December 2026

- Terrain uses less GPU memory and smaller vertex uploads, with the same block detail and lighting.
- Added Match F3, a compact FPS, 1% low and ping panel. Enable it in Video Settings > Other.
- F4 can now be assigned in Controls. The frame-time graph has its own video option and starts off.
- Match F3 makes room for existing HUD widgets near the top-left corner.

## 0.9.12 — 4 December 2026

- Chunk loading now budgets GPU uploads by time per frame. Use **Chunk Updates** in Video Settings to balance loading speed and frame pacing.
- Terrain rendering reuses more work as you move around, skips hidden block faces, and groups draw calls on supported graphics drivers.
- If a graphics driver shows terrain problems, set `CINDRAL_MULTI_DRAW=0` to use direct draws.

## 0.9.11 — 2 December 2026

- If a server connection fails, retry from the same screen or copy a short report with the server address and what went wrong.
- Cindral renews saved Microsoft sessions when needed before joining a server.
- If graphics fail to start, the next launch tries safe settings for one session.
- Chat links now open a confirmation dialog styled like the rest of Cindral.

## 0.9.10 — 1 December 2026

- Click a web link in chat to see where it goes. Open it once, copy it, cancel, or remember that exact link for next time.
- Press F11 from the main menu to enter or leave fullscreen.
- Mod cards have wider text areas and clearer spacing around the switch and settings button. Small windows show one column.

## 0.9.9 — 1 December 2026

`play.mcdistrict.net` now works as entered. Cindral uses DNS SRV to find the
right port when it pings or joins a server. You can still use
`play.mcdistrict.net:5886` to connect directly.

## 0.9.8 — 30 November 2026

Close the Mods menu halfway down a list or while editing a mod, and it'll open
where you left off. It remembers your search, category, and Enabled filter too.

Each mod card now has a short description and a separate spot for its switch
and settings button. Enabled mods have an orange switch. The grid uses fewer
columns on smaller windows.

## 0.9.7 — 29 November 2026

- Added Color Enhancement under Visual mods, with saturation, contrast,
  brightness, vibrance, and a reset button. HUD and menu colors retain
  their original appearance.
- Right Shift opens the Mods list directly in game.
- Redesigned the Mods menu with compact cards, clearer controls, and
  faster transitions.

## 0.9.6 — 29 November 2026

### Server list in the pause menu
- The pause menu's Open to LAN button, which never worked (Cindral has no
  singleplayer), is now Server List. The list opens over the game, with
  the world behind a dark veil and the pings refreshed, while you stay on
  the server. Back and Escape return to the pause menu; joining another
  server (or Direct Connect) moves you there.

### Your own name tag
- Your name tag, with your team colours and the below-name score, now
  shows above your head in the second and third person (F5). First person
  stays clear.

### Licence
- The installer now ships `OFL-Inter.txt`, the licence of the Inter menu
  font.

## 0.9.5 — 29 November 2026

### Faster start
- The asset thread starts first, before the language, the window and the
  menus, so the title screen shows earlier.
- The sky, colour, panorama and splash pictures are decoded on the asset
  thread; the window only uploads them.
- The entity and map pictures (about 340 ms of decoding) load in the
  background once the title screen is on screen, on at most 4 threads so
  the render thread keeps its cores. A resource pack reload in that moment
  drops the older pictures.
- The verified client jar is looked up once, and a block of a chunk
  section is read without a hardware division.

### Closer to 1.8.9
- Snowballs, eggs, pearls, arrows and fireballs hit water, lava and
  entities as in 1.8.9, and go on through the blocks they should.
- The ender dragon is hit through its seven body parts.
- New particles: footprints, the large explosion, the firework shell, and
  the burst of a snowball, egg or pearl that lands on a block.
- The texture animation timeline matches 1.8.9, and diagonal liquid
  corners are drawn correctly.

### Chat and HUD
- The chat keeps its place while you scroll up and new lines arrive.
- Italic text is slanted like `FontRenderer`.
- Achievement and statistic tooltips on chat hover events.
- Tab list heads turn upside down for Dinnerbone and Grumm; the hearts
  flash when you take damage.
- The hotbar pop-up bounces, the crosshair follows the spectator rule, and
  the held item tooltip has its option (`heldItemTooltips`).
- The mount's health shows its real maximum; F3 shows the block state
  properties and counts the entities left out of view.
- The window title shows the version.

## 0.9.4 — 27 November 2026

### GrimAC: no more flags after a W-tap
- Tested against GrimAC 2.3.75 on a local Spigot 1.8.8 server and a
  Paper 26.3 server with ViaVersion/ViaRewind (the setup of most 1.8 PvP
  networks), with two Cindral players fighting at 55 ms and at 120-170 ms
  of ping: sprint hits, block hits, jump hits, W-taps and strafes.
- Cindral 0.9.3 drew `Simulation` flags (and the setbacks that follow
  them) after W-taps: 8 to 62 flags in two minutes, 51 at high ping. The
  sprint speed now follows the server as in 1.8.9: the server's
  `Entity Properties` replace the sprint modifier (MC-69459) and its
  metadata clears the sprint flag after a hit, which the next tick starts
  again. The same fights now draw no flag at all on 1.8.8, at both pings,
  and one W-tap edge on the Via server that a vanilla client shares.

## 0.9.3 — 25 November 2026

### Anticheats
- Clicks in an inventory, chat lines, signs, books and the respawn button
  now leave inside the next tick, before its movement packet, as in 1.8.9
  (`GuiScreen.handleInput` runs inside `Minecraft.runTick`). They left the
  moment they were made, between two ticks, and GrimAC flagged the clicks
  as `Post` ("click window"): a click after the movement packet of a tick
  is what an inventory cheat sends.
- The 0.9.2 knockback fix also covers a batch that stops at its size limit
  (256 packets, on a crowded server or after a stutter): the knockback,
  explosions and teleports that already arrived behind it still come
  before the tick.

### Hits, plainly
- The README and the website said Cindral registers hits better than
  1.8.9. The server decides the hits; Cindral sends each click at the time
  1.8.9 would, using the aim of that moment. The wording now says so.

## 0.9.2 — 25 November 2026

### Smooth knockback again
- Since 0.9.0 a batch of packets that ran past the start of a tick left
  the rest of the batch for after that tick, to keep the ticks on time. If
  the player's knockback was in that rest, it was applied a tick late:
  the knockback felt heavy and uneven, and the server, which had expected
  it a tick earlier, pulled the player back to an older position. As in
  1.8.9, the knockback, explosions, teleports and the player's own input
  that have already arrived now always come before the tick, with every
  packet before them; only what follows them (chunks, mostly) waits.

### Logs
- When `logs/latest.log` cannot be replaced (another copy of the game holds
  it, for example), the session writes `logs/session-<number>.log`
  instead of going without a log.

## 0.9.1 — 25 November 2026

### The world no longer stays empty after joining
- Since 0.6.1 the chunk meshing workers ran below normal priority, so that
  they would not delay the ticks. Below normal, they also waited behind
  every other busy program on the PC: with a video wallpaper or a browser
  using the CPU, the world stayed empty for about ten seconds after a join
  on a two-core CPU. They are back at normal priority; the game and network
  threads stay above normal, which keeps the ticks on time on its own. With
  every CPU thread busy, the chunks around the player now show after
  1.4 s instead of 10.2 s, and the whole view after 4.6 s instead of 110 s.

### Camera
- In the first person the camera sits 0.1 block behind the eye, as in
  1.8.9 (`EntityRenderer.orientCamera`). It sat on the eye, so players and
  blocks close by looked slightly bigger than in 1.8.9.
- Under water the view narrows to 60/70 of the FOV, the hand included, as
  in 1.8.9.

### Entities
- Armour stands are drawn, with their pose, arms, base plate, worn armour,
  held item and head. Lobbies use them for displays and NPCs.
- The arrows stuck in your own body show in the third person and in the
  inventory portrait.
- The end portal surface and the beacon beam are drawn again.
- Picking up an item plays its pop, and the ender dragon beats its wings.

## 0.9.0 — 24 November 2026

### Fewer setbacks, steadier ping
- Ticks no longer start late behind a long batch of packets. Chunk columns
  are decoded on the game thread, and on a two-core CPU a batch of a few
  chunk packets ran past the start of the next tick; that tick then went
  out late, together with the next one. Servers read two movement packets
  at once as a timer cheat, or the knockback in them as taken a tick late,
  and pulled the player back (one session had 91 setbacks
  in 22 minutes, most of them on the steps of a knockback). The replies to
  the server's checks also waited, which shows as a higher ping. A batch
  now stops when a tick is due; the rest of the packets follow right after
  it, in the same order.
- `logs/latest.log` now explains setbacks: each one says how many ticks
  ago the last knockback and the last late tick were, and whether the
  player was sprinting or using an item. Once a minute the game thread
  writes how many ticks were late, how late, and how long its longest tick
  and packet batch took.

### The world appears faster
- Chunks go to the renderer nearest to the player first. When the server
  sends a whole view distance at once (joining, a respawn, a new map), they
  went in coordinate order, so the ground under the player could wait
  behind chunks far away.
- Chunks go to the renderer as soon as they arrive, not at the next tick.

### Resource packs
- Mini items packs work with the 1.7 Animations mod. The 1.7 position of a
  held item ignored the pack's `firstperson` pose; the pack's change from
  the vanilla pose (size and place) now applies on top of it.
- A pack zipped inside its own folder (`MyPack.zip/MyPack/assets/...`)
  loads. It loaded as an empty pack before.

### Updates
- The title screen says when a new version is out. One click downloads it
  in the background, checks it against the SHA-256 GitHub lists for it,
  installs it and restarts Cindral. A portable `cindral.exe` replaces
  itself.

## 0.8.0 — 24 November 2026

### Loading screen
- The loading screen always shows now. The game files often finished
  loading before the window's first frame; the game then went straight to
  the title screen while the window was still hidden, so the player saw
  nothing for a few seconds and then the menu.
- New design: the logo, a bar that follows the real loading steps (resource
  packs, block models, textures, font, upload), the name of the step and a
  percentage. It fades into the title screen.

### Faster end of loading
- The sky, custom sky and title pictures are decoded on the loading thread;
  the window only uploads them. A pack's custom sky is several large PNGs,
  and decoding them on the window thread could freeze it for half a second.
- The brand font was rasterized a second time when the game files arrived;
  once is enough.
- The upload is done in two frames (block textures, then the rest), so the
  bar moves during it instead of stopping.

### Finding hitches
- A frame that takes over 100 ms in a game now writes its own line in
  `logs/latest.log`: how long it took and which part of the frame took the
  time (world, HUD, scene, render, or outside the drawing). The minute
  summary only said that hitches happened.

### README
- Rewritten in plain words: what Cindral is, how to install it, what is
  better than Java in PvP and what stays the same on purpose.

## 0.7.0 — 24 November 2026

### PvP: every click counts
- Two clicks inside one 50 ms tick are two attacks, as in 1.8 (its mouse
  event loop runs `clickMouse` for each press). Cindral kept one flag per
  tick and merged them, so a fast clicker lost hits: at 12 to 20 CPS two
  clicks often share a tick. A miss still blocks the clicks after it in the
  same tick, as vanilla's `leftClickCounter` does.
- The crosshair ray already uses the look of the moment, not one blended
  with the previous tick (the 1.8 delay that the MouseDelayFix mod
  removes).
- Attacks still leave at the start of a tick, as Java sends them: sending
  them earlier, between ticks, is what anticheats flag as a hacked client.

## 0.6.2 — 24 November 2026

- Only the game writes `logs/latest.log`. Benchmarks, demos and the
  installer's asset check replaced it before, losing the session a player
  wanted to send.
- The last five game sessions are kept: `latest.log`, `previous.log`, then
  `previous-2.log` to `previous-4.log`.

## 0.6.1 — 24 November 2026

### Smoother play on small CPUs
- The game thread (ticks) and the network thread run at above-normal
  priority, the chunk meshing workers below normal. On a two-core,
  four-thread CPU the busy threads outnumber the CPU's
  slots while chunks load; Windows shared them evenly, so ticks and packets
  waited behind mesh jobs, arrived in bunches and the camera jumped: a high
  frame rate that felt like 30.
- On four threads or fewer, two meshing workers instead of three, so the
  render, game and network threads keep room.
- The minute summary in `logs/latest.log` adds how evenly the ticks reach
  the render thread (P50/P95/P99 interval, repeated and collapsed ticks).

## 0.6.0 — 24 November 2026

### Display
- **Display** moved to the main Options page, across the bottom row. It
  opens a list of every resolution the monitor offers (read from the
  monitor, not a fixed list); a click picks one.
- **Desktop resolution on Alt+Tab** (on by default, on the Display page):
  leaving a fullscreen game at another resolution gives the desktop its
  own back at once, and the game takes its own again when you return.
- Leaving fullscreen always restores the desktop resolution and puts the
  window back where it was and at its size; a game started in fullscreen
  comes out centred at 1280x720 instead of somewhere off to the side.
- Super Secret Settings and the Twitch stream button are gone: nothing was
  behind them.

### Mods
- New **No Enchants**: no enchantment glint on swords, armour and items, in
  the hand, on players, on the ground and in the inventory; the glint pass
  is skipped entirely.
- **Hit Color** starts on a much darker red (#800000 at 60 %). A colour
  chosen before keeps its value.
- **Speed** is removed: blocks per second does not help in a fight.

### Knockback
- A burst of more than 256 server packets (chunks, a crowded spawn) no
  longer waits a frame between passes, so the knockback behind it is
  applied on time.

## 0.5.0 — 23 November 2026

### Fewer setbacks
- Server packets are never held longer than one tick, and always reach the
  game before its next tick. Before, a slow frame (a stutter) held the
  knockback and teleports of the server for its whole length while the
  game kept sending movement from the old state; many servers answered by
  pulling the player back.

### Display
- New **Display** option (Video Settings → Other): the screen resolution in
  fullscreen, from Desktop down to 800x600. A lower one switches the monitor
  to it and stretches the picture: softer, but far fewer pixels to draw.
  The window ignores it.
- Switching to another window keeps the frame rate. It used to drop to 30
  FPS, so coming back started on slow, stuttering frames.

### Hit Color
- New Hit Color mod, on by default: players and mobs you hit turn a deeper
  red than vanilla's pale tint. Colour and strength can be changed; turning
  the mod off brings back the vanilla tint.

### Logs
- `%APPDATA%\cindral\logs\latest.log` records each run (the previous one is
  kept as `previous.log`): every setback with how far the server pulled you
  and your ping, and once a minute the average FPS, the slowest frame and
  the number of stutters. Send it along with a bug report.

## 0.4.0 — 23 November 2026

### Performance
- The sky is drawn after the blocks, so its layers (dome, sunrise, stars,
  a pack's custom sky) only cover the pixels no block hides. In our
  benchmark scene a frame needs 25 % less GPU time and the frame rate is
  about a third higher.
- New **Render Scale** option (Video Settings → Performance): the world is
  drawn at 25 to 100 % of the window resolution and stretched, while the
  hand, the HUD and all text stay sharp. The Low preset uses 50 %.
  `--render-scale N` sets it for one run.
- The benchmark reports the CPU time of the scene update (entity meshing).

### Inventory and containers
- Clicking outside an inventory window drops the item, and the pick-block
  key works in inventories, as in 1.8.
- Anvil cost and result, villager trades (used-up offers crossed out),
  the enchanting table's book, clues and costs, beacon tooltips, and the
  horse in its window.
- Item tooltips gain books, fireworks, attributes, blocks, and the
  advanced (F3 + H) lines; the written book gets its glint.

### Rendering
- The grass side overlay shows again over the dirt side.

## 0.3.0 — 22 November 2026

### Install
- A Windows installer, `cindral-setup-0.3.0.exe` (16 MB). It installs per
  user without an administrator prompt, adds Start menu and desktop
  shortcuts, and downloads the Minecraft 1.8.8 game files and sounds from
  Mojang as its last step. Updating is running the new installer.
- Without those files, the game now downloads them by itself on the first
  launch and shows the progress on the title screen. Textures and sounds
  switch on as soon as the download ends, with no restart.
- The game files are found even when Cindral is started by a launcher or a
  terminal that does not pass `APPDATA`. Before, such a start showed pink
  and black blocks, no items, no armor and no sounds.
- `cindral.exe` has its own icon, and it no longer opens a console window
  next to the game. Run from a terminal, it still prints there.

### Start
- A loading screen with the Cindral logo and a moving bar replaces the black
  window of the first second. The window opens only once it can draw it.
- The first start tunes the video settings to the machine: the graphics
  chip, the CPU threads and the memory pick the PvP, Medium or High preset,
  and the choice is saved like any other setting.
- `--preset` now applies its settings; it was read and then ignored.

### Discord
- The Rich Presence card shows the Cindral logo, the version and its author,
  the server you play on when it has a public name (never a raw IP address),
  the time played, and a "Get Cindral" button.

### HUD
- Widgets have rounder corners, more room around the text and a thin
  outline that keeps them readable against a bright sky. The outline has its
  own colour and opacity, and can be turned off per widget.
- The title screen says "Cindral 0.3.0 by AeroMV".

## 0.2.0 — 22 November 2026

### Gameplay
- The game catches up on up to ten missed ticks after a stall, as the 1.8
  timer does. Before, ticks lost during a busy moment (a burst of chunks, a
  crowded fight) were dropped, so movement ran under 20 ticks per second and
  felt heavy.
- The game thread's inbox has no size limit any more. When it was full, the
  network thread stopped, Keep Alive was answered late, and the game stopped
  ticking while it waited.
- The local player moves with the 1.8 float maths and angle tables, which
  stops small differences from turning into server setbacks.
- Collisions with slabs, stairs, boats, pistons and the world border, a 0.6
  block step, slime blocks, and digging with a sword in hand, as in 1.8.
- An Entity Teleport of your own player moves you and sends nothing back, as
  in 1.8; some servers use it to check the client.
- Riding horses, minecarts and boats.

### Mods
- New: Speed, Item Counter (splash potions, golden apples, ender pearls,
  arrows), Clock, Memory, 1.7 Animations, Direction HUD and Capes.
- Keystrokes, Armor Status and Potion Effects show item and effect pictures.
- The mods menu shows each mod as a tile with a large icon and an
  enabled/disabled bar, four to a row on a wide screen.

### Resource packs and visuals
- Connected textures, custom items, custom skies, custom colours, random and
  custom entity models, custom GUIs and fonts, and texture animations from
  OptiFine and MCPatcher packs.
- Dynamic Lights, Smart Animations, a lagometer, and video settings split
  into Quality, Details, Performance, Animations and Other pages.
- Three themes: Ember (the default), Amethyst and Vanilla.

### Other
- Signs and the sign editor, jukeboxes, fire on the player, spawner
  particles, Discord Rich Presence and the F3 key combinations.
- Screenshots and other off-screen renders use Direct3D 12 on Windows; the
  Vulkan driver of Intel integrated GPUs crashed on them.

## 0.1.0 — 15 November 2026

First release.

- Launch time went from 4.9 s to 2.2 s on the same PC: textures and packs load while the window and the GPU start, the
  Minecraft jar is read once, and PNGs decode on every core.
- Direct3D 12 by default on Windows.
- Reach Display, Combo Counter and the Toggle Sprint indicator.
- The scoreboard stays after a respawn into another dimension, and long chat
  messages no longer disconnect you.
