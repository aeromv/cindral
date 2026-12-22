// SPDX-License-Identifier: MIT OR Apache-2.0

//! The built-in pack made from the client jar of this machine.
//!
//! `CINDRAL_PACK_OUT=<folder> cargo test -p cindral-client --test cindral_pack
//! -- --ignored --nocapture` also writes its pictures there, to look at them.

use cindral_assets::cindral_pack;
use cindral_client::resources::game_files::load_packs;
use cindral_client::resources::models::ModelResources;

#[test]
#[ignore = "needs an official installation"]
fn the_built_in_pack_covers_the_game_and_keeps_the_block_size() {
    let start = std::time::Instant::now();
    let packs = load_packs(&[cindral_pack::ID.into()]);
    println!("made in {:?}", start.elapsed());
    let pack = packs.first().expect("the built-in pack");
    println!(
        "{} files, {} bytes",
        pack.file_count(),
        pack.files().values().map(Vec::len).sum::<usize>()
    );
    assert!(pack.file_count() > 150);
    for name in ["items/diamond_sword", "gui/icons", "blocks/fire_layer_1"] {
        let path = format!("assets/minecraft/textures/{name}.png");
        assert!(pack.get(&path).is_some(), "{path}");
    }
    let plain = ModelResources::load_with_packs(&[]).expect("the game");
    let styled = ModelResources::load_with_packs(&packs).expect("the pack");
    assert_eq!(styled.atlas().width(), plain.atlas().width());
    assert!(styled.atlas().hires_layers().is_empty(), "nothing larger");
    assert!(!styled.atlas().has_large_blocks(), "free for the world");
    if let Some(out) = std::env::var_os("CINDRAL_PACK_OUT") {
        for (path, bytes) in pack.files() {
            let to = std::path::Path::new(&out).join(path);
            std::fs::create_dir_all(to.parent().expect("a folder")).expect("folder");
            std::fs::write(to, bytes).expect("picture");
        }
    }
}
