// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the language and resource pack pages choose from.
//!
//! The screen reads no file itself: the window builds a [`Catalog`] when the
//! options open ([`Catalog::discover`]) and hands it over, and the tests
//! build one by hand ([`Catalog::new`]).

use cindral_assets::cache::{data_dir, AssetCache};
use cindral_assets::cindral_pack;
use cindral_assets::languages::{available_languages, LanguageInfo};
use cindral_assets::pack_discovery::DiscoveredPack;
use cindral_core::lang::Lang;

use crate::options::{available_packs, PACKS_FOLDER};

/// The languages and resource packs the player can pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    languages: Vec<LanguageInfo>,
    packs: Vec<DiscoveredPack>,
}

impl Default for Catalog {
    /// What is always there: English and the built-in pack.
    fn default() -> Self {
        Self::new(vec![english()], Vec::new())
    }
}

impl Catalog {
    /// A catalog of the given languages and packs. The built-in pack is always
    /// among them: it is a part of the program and cannot be deleted.
    #[must_use]
    pub fn new(languages: Vec<LanguageInfo>, mut packs: Vec<DiscoveredPack>) -> Self {
        if packs.iter().all(|pack| pack.name != cindral_pack::ID) {
            packs.insert(0, cindral_pack::listing());
        }
        Self { languages, packs }
    }

    /// Reads the languages of the downloaded assets and the packs of the
    /// `resourcepacks` folder. A missing asset index leaves English alone
    /// and a missing folder leaves no pack, so the pages always open.
    #[must_use]
    pub fn discover() -> Self {
        let languages = AssetCache::in_data_dir()
            .ok()
            .and_then(|cache| available_languages(&cache).ok())
            .filter(|languages| !languages.is_empty())
            .unwrap_or_else(|| vec![english()]);
        let packs = available_packs(data_dir().map(|dir| dir.join(PACKS_FOLDER)).as_deref());
        Self::new(languages, packs)
    }

    /// The selectable languages.
    #[must_use]
    pub fn languages(&self) -> &[LanguageInfo] {
        &self.languages
    }

    /// Replaces just pack discovery results, leaving languages intact.
    pub fn update_packs(&mut self, packs: Vec<DiscoveredPack>) -> bool {
        if self.packs == packs {
            return false;
        }
        self.packs = packs;
        true
    }

    /// The built-in pack and those found in the packs folder.
    #[must_use]
    pub fn packs(&self) -> &[DiscoveredPack] {
        &self.packs
    }
}

fn english() -> LanguageInfo {
    LanguageInfo {
        code: Lang::DEFAULT_CODE.to_string(),
        name: "English".to_string(),
        region: "US".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_catalog_offers_english_and_the_built_in_pack() {
        let catalog = Catalog::default();
        assert_eq!(catalog.languages().len(), 1);
        assert_eq!(catalog.languages()[0].code, "en_US");
        assert_eq!(catalog.packs().len(), 1);
        assert_eq!(catalog.packs()[0].name, cindral_pack::ID);
    }
}
