//! Landscapes put together on a [`Stage`], a file for each group Settings
//! lists them in. What the rest of the terrain code wants to know about each
//! is in [`SETS`].

mod desert;
mod fields;
mod mountains;
mod sky;
mod snow;
mod town;
mod water;
mod woods;

use super::ledge::{self, LedgeStyle};
use super::stage::Stage;

pub(crate) struct Set {
    pub id: &'static str,
    pub paint: fn(&mut Stage),
    /// What the group stands on.
    pub ledge: &'static LedgeStyle,
    /// Drawn on the land more than against the sky (see
    /// [`super::drawn_land`]).
    pub drawn: bool,
    /// Where still water starts in front, as [`Stage::row`] takes it.
    pub water: Option<f64>,
}

const fn set(id: &'static str, paint: fn(&mut Stage), ledge: &'static LedgeStyle) -> Set {
    Set {
        id,
        paint,
        ledge,
        drawn: false,
        water: None,
    }
}
const fn drawn(s: Set) -> Set {
    Set { drawn: true, ..s }
}
const fn wet(s: Set, from: f64) -> Set {
    Set {
        water: Some(from),
        ..s
    }
}

use ledge::{DUNE, GRASS, ICE, ROCK};

pub(crate) const SETS: [Set; 63] = [
    // Mountains.
    set("cliff_monastery", mountains::cliff_monastery, &ROCK),
    set("rope_bridge", mountains::rope_bridge, &ROCK),
    drawn(set("mine", mountains::mine, &ROCK)),
    drawn(set("mountain_pass", mountains::mountain_pass, &ROCK)),
    wet(
        set("crater_lake", mountains::crater_lake, &ROCK),
        mountains::CRATER_WATER,
    ),
    // Woods.
    drawn(set("birches", woods::birches, &GRASS)),
    drawn(set("redwoods", woods::redwoods, &GRASS)),
    drawn(set("jungle_temple", woods::jungle_temple, &GRASS)),
    drawn(set("forest_cabin", woods::forest_cabin, &GRASS)),
    drawn(set("blossom_grove", woods::blossom_grove, &GRASS)),
    wet(
        drawn(set("mangroves", woods::mangroves, &GRASS)),
        woods::MANGROVE_WATER,
    ),
    drawn(set("autumn_road", woods::autumn_road, &GRASS)),
    drawn(set("campsite", woods::campsite, &GRASS)),
    // Fields.
    drawn(set("pumpkins", fields::pumpkins, &GRASS)),
    drawn(set("farm", fields::farm, &GRASS)),
    drawn(set("tulips", fields::tulips, &GRASS)),
    drawn(set("orchard", fields::orchard, &GRASS)),
    drawn(set("hedge_maze", fields::hedge_maze, &GRASS)),
    drawn(set("beehives", fields::beehives, &GRASS)),
    drawn(set("steam_train", fields::steam_train, &GRASS)),
    // Water.
    wet(
        drawn(set("lily_pond", water::lily_pond, &GRASS)),
        water::LILY_WATER,
    ),
    wet(
        drawn(set("stilt_village", water::stilt_village, &DUNE)),
        water::STILT_WATER,
    ),
    wet(
        set("tall_ships", water::tall_ships, &ROCK),
        water::SHIPS_WATER,
    ),
    wet(
        drawn(set("watermill", water::watermill, &GRASS)),
        water::MILL_WATER,
    ),
    drawn(set("beach_huts", water::beach_huts, &DUNE)),
    wet(
        drawn(set("sunken_city", water::sunken_city, &ROCK)),
        water::SUNKEN_WATER,
    ),
    wet(
        drawn(set("riverboat", water::riverboat, &GRASS)),
        water::RIVER_WATER,
    ),
    // Desert.
    set("rock_arches", desert::rock_arches, &DUNE),
    set("hoodoos", desert::hoodoos, &DUNE),
    drawn(set("desert_camp", desert::desert_camp, &DUNE)),
    drawn(set("ghost_town", desert::ghost_town, &DUNE)),
    drawn(set("adobe_village", desert::adobe_village, &DUNE)),
    set("buttes", desert::buttes, &DUNE),
    drawn(set("rock_temple", desert::rock_temple, &DUNE)),
    drawn(set("fossils", desert::fossils, &DUNE)),
    drawn(set("desert_road", desert::desert_road, &DUNE)),
    drawn(set("sand_palace", desert::sand_palace, &DUNE)),
    // Snow.
    drawn(set("igloos", snow::igloos, &ICE)),
    drawn(set("ice_palace", snow::ice_palace, &ICE)),
    drawn(set("ski_slopes", snow::ski_slopes, &ICE)),
    drawn(set("glacier", snow::glacier, &ICE)),
    drawn(set("winter_cabin", snow::winter_cabin, &ICE)),
    drawn(set("penguins", snow::penguins, &ICE)),
    drawn(set("frozen_falls", snow::frozen_falls, &ICE)),
    drawn(set("ice_cave", snow::ice_cave, &ICE)),
    drawn(set("polar_station", snow::polar_station, &ICE)),
    drawn(set("snowmen", snow::snowmen, &ICE)),
    drawn(set("icebound_ship", snow::icebound_ship, &ICE)),
    // Town.
    wet(
        drawn(set("canal_town", town::canal_town, &ROCK)),
        town::CANAL_WATER,
    ),
    drawn(set("clock_tower", town::clock_tower, &ROCK)),
    drawn(set("tram_street", town::tram_street, &ROCK)),
    drawn(set("neon_city", town::neon_city, &ROCK)),
    drawn(set("cathedral", town::cathedral, &ROCK)),
    drawn(set("pagoda_town", town::pagoda_town, &ROCK)),
    // Sky and space.
    drawn(set("mars_base", sky::mars_base, &DUNE)),
    drawn(set("radio_dishes", sky::radio_dishes, &GRASS)),
    drawn(set("airships", sky::airships, &GRASS)),
    drawn(set("asteroids", sky::asteroids, &ROCK)),
    drawn(set("space_station", sky::space_station, &ROCK)),
    drawn(set("galaxy", sky::galaxy, &ROCK)),
    drawn(set("alien_garden", sky::alien_garden, &ROCK)),
    drawn(set("cloud_city", sky::cloud_city, &ROCK)),
    drawn(set("black_hole", sky::black_hole, &ROCK)),
];

pub(crate) fn find(id: &str) -> Option<&'static Set> {
    SETS.iter().find(|s| s.id == id)
}
