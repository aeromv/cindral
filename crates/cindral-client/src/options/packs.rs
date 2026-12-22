// SPDX-License-Identifier: MIT OR Apache-2.0

//! The enabled resource packs (`GameSettings.resourcePacks`).

use std::path::{Path, PathBuf};

use cindral_assets::cindral_pack;
use cindral_assets::pack_discovery::{discover_packs, DiscoveredPack};
use serde::{Deserialize, Serialize};

/// The folder of the data directory that holds the packs, like the
/// `resourcepacks` folder of the vanilla game directory.
pub const PACKS_FOLDER: &str = "resourcepacks";

/// The enabled resource packs, in the order they are applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourcePackOptions {
    /// File names (or folder names) inside the packs folder, lowest priority
    /// first: a later pack overrides an earlier one, as in
    /// `ResourcePackRepository.setRepositories`.
    pub enabled: Vec<String>,
    /// Whether the built-in pack was put into the list once. Settings saved
    /// before it existed lack this, and get it under the packs they have; a
    /// player who then turns it off keeps it off.
    #[serde(default)]
    pub builtin_offered: bool,
}

impl Default for ResourcePackOptions {
    fn default() -> Self {
        Self {
            enabled: vec![cindral_pack::ID.to_string()],
            builtin_offered: true,
        }
    }
}

impl ResourcePackOptions {
    /// Drops what cannot name a pack: an empty name, a name with a path
    /// separator or `..` (the file must lie inside the packs folder), and a
    /// repeated name.
    pub(super) fn clamp(&mut self) {
        if !self.builtin_offered {
            self.enabled.insert(0, cindral_pack::ID.to_string());
            self.builtin_offered = true;
        }
        let mut kept: Vec<String> = Vec::with_capacity(self.enabled.len());
        for name in self.enabled.drain(..) {
            if (is_pack_name(&name) || name == cindral_pack::ID) && !kept.contains(&name) {
                kept.push(name);
            }
        }
        self.enabled = kept;
    }

    /// The paths of the enabled packs inside `folder`, in application order.
    /// The built-in pack has no file: its key stands for it
    /// ([`crate::resources::game_files::load_packs`] knows it).
    #[must_use]
    pub fn paths_in(&self, folder: &Path) -> Vec<PathBuf> {
        self.enabled
            .iter()
            .map(|name| {
                if name == cindral_pack::ID {
                    PathBuf::from(name)
                } else {
                    folder.join(name)
                }
            })
            .collect()
    }
}

/// The packs the player can choose: the built-in one, which is a part of the
/// program and cannot be deleted, then those of `folder`.
#[must_use]
pub fn available_packs(folder: Option<&Path>) -> Vec<DiscoveredPack> {
    let mut packs = vec![cindral_pack::listing()];
    packs.extend(folder.map(discover_packs).unwrap_or_default());
    packs
}

/// Whether `name` names a pack that lies inside the packs folder: a file or
/// folder name, or the path of one below other folders (`Faithful/32x.zip`,
/// with `/` between them, at most [`MAX_PACK_DEPTH`] folders deep).
///
/// Nothing that could leave the folder is a pack name: no empty, `.` or `..`
/// part, no backslash, no NUL, and no `:` (a drive such as `C:` replaces the
/// whole path on Windows when it is joined).
#[must_use]
pub fn is_pack_name(name: &str) -> bool {
    let mut parts = 0;
    for part in name.split('/') {
        parts += 1;
        let plain = !part.is_empty() && part != "." && part != "..";
        if !plain || part.contains(['\\', '\0', ':']) {
            return false;
        }
    }
    parts <= MAX_PACK_DEPTH + 1
}

/// How many folders deep a pack may sit, as the search of
/// [`cindral_assets::pack_discovery::discover_packs`] goes.
pub const MAX_PACK_DEPTH: usize = cindral_assets::pack_discovery::MAX_DEPTH;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_pack_is_on_by_default_and_has_no_file() {
        let packs = ResourcePackOptions::default();
        assert_eq!(packs.enabled, [cindral_pack::ID]);
        assert_eq!(
            packs.paths_in(Path::new("/data/resourcepacks")),
            [PathBuf::from(cindral_pack::ID)]
        );
        assert!(
            !is_pack_name(cindral_pack::ID),
            "no file can take its place"
        );
    }

    #[test]
    fn older_settings_get_the_built_in_pack_once_under_their_own() {
        let mut old: ResourcePackOptions = toml::from_str("enabled = [\"mine.zip\"]").unwrap();
        old.clamp();
        assert_eq!(old.enabled, [cindral_pack::ID, "mine.zip"]);
        old.enabled.remove(0);
        let text = toml::to_string(&old).unwrap();
        let mut off: ResourcePackOptions = toml::from_str(&text).unwrap();
        off.clamp();
        assert_eq!(off.enabled, ["mine.zip"], "off stays off");
    }

    #[test]
    fn the_built_in_pack_is_listed_even_without_a_folder() {
        let packs = available_packs(None);
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].name, cindral_pack::ID);
    }

    #[test]
    fn names_that_escape_the_folder_or_repeat_are_dropped_in_order() {
        let mut packs = ResourcePackOptions {
            enabled: [
                "b.zip",
                "../evil.zip",
                "",
                "a",
                "b.zip",
                "x/../../y",
                "..",
                "c\\d",
                "/abs.zip",
                "x//y",
                "C:evil.zip",
                "a/b.zip:stream",
                "nul\0.zip",
            ]
            .map(String::from)
            .to_vec(),
            builtin_offered: true,
        };
        packs.clamp();
        assert_eq!(packs.enabled, ["b.zip", "a"]);
    }

    #[test]
    fn a_pack_inside_a_folder_is_a_valid_name_down_to_the_search_depth() {
        assert!(is_pack_name("Faithful/32x.zip"));
        assert!(is_pack_name("a/b/c/d/pack.zip"), "four folders deep");
        assert!(!is_pack_name("a/b/c/d/e/pack.zip"), "five folders is out");
        let mut packs = ResourcePackOptions {
            enabled: ["one.zip", "Folder/two.zip", "Folder/two.zip", "x/./y"]
                .map(String::from)
                .to_vec(),
            builtin_offered: true,
        };
        packs.clamp();
        assert_eq!(packs.enabled, ["one.zip", "Folder/two.zip"]);
    }

    #[test]
    fn the_path_of_a_nested_pack_stays_inside_the_folder() {
        let packs = ResourcePackOptions {
            enabled: vec!["Faithful/32x.zip".to_string()],
            builtin_offered: true,
        };
        let folder = Path::new("/data/resourcepacks");
        assert_eq!(
            packs.paths_in(folder),
            [folder.join("Faithful").join("32x.zip")]
        );
    }

    #[test]
    fn the_paths_keep_the_order_inside_the_folder() {
        let packs = ResourcePackOptions {
            enabled: vec!["low.zip".to_string(), "high".to_string()],
            builtin_offered: true,
        };
        let folder = Path::new("/data/resourcepacks");
        assert_eq!(
            packs.paths_in(folder),
            [folder.join("low.zip"), folder.join("high")]
        );
    }
}
