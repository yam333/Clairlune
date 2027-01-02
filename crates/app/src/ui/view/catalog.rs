//! What scenes can be made of: the landscapes, activities, weather,
//! looks and zooms Settings lists.

/// Filter items: id, short label, and what limits it (shown on hover).
pub(crate) type Item = (&'static str, &'static str, &'static str);

/// A group of a long list: its name and its items' ids.
pub(crate) type Group = (&'static str, &'static [&'static str]);

/// The looks, by their ids in the recipe.
pub(crate) const LOOKS: [Item; 3] = [
    ("line", "Line art", "The land in strokes of text"),
    (
        "dither",
        "Dithered",
        "Light and dark masses of dots and bars",
    ),
    (
        "engraved",
        "Engraved",
        "Ruled skies and hatched land, like an old print",
    ),
];

/// The palettes, by their ids in the recipe.
pub(crate) const PALETTES: [Item; 22] = [
    ("classic", "Clairlune", ""),
    ("nord", "Nord", ""),
    ("gruvbox", "Gruvbox", ""),
    ("catppuccin", "Catppuccin", ""),
    ("solarized", "Solarized", ""),
    ("rose_pine", "Rosé Pine", ""),
    ("tokyo_night", "Tokyo Night", ""),
    ("phosphor", "Phosphor", ""),
    ("amber", "Amber", ""),
    ("everforest", "Everforest", ""),
    ("kanagawa", "Kanagawa", ""),
    ("dracula", "Dracula", ""),
    ("monokai", "Monokai", ""),
    ("one_dark", "One Dark", ""),
    ("ayu", "Ayu", ""),
    ("zenburn", "Zenburn", ""),
    ("synthwave", "Synthwave", ""),
    ("flexoki", "Flexoki", ""),
    ("blueprint", "Blueprint", ""),
    ("sepia", "Sepia", ""),
    ("ink", "Ink", ""),
    ("lcd", "LCD", ""),
];

/// The letter sets, by their ids in the recipe.
pub(crate) const LETTERS: [Item; 17] = [
    ("text", "Text", ""),
    ("braille", "Braille", ""),
    ("blocks", "Blocks", ""),
    ("lines", "Lines", ""),
    ("kana", "Kana", ""),
    ("shapes", "Shapes", ""),
    ("hex", "Hex", ""),
    ("binary", "Binary", ""),
    ("greek", "Greek", ""),
    ("cyrillic", "Cyrillic", ""),
    ("arrows", "Arrows", ""),
    ("maths", "Maths", ""),
    ("circles", "Circles", ""),
    ("tiles", "Tiles", ""),
    ("stitches", "Cross stitch", ""),
    ("pipes", "Pipes", ""),
    ("apl", "APL", ""),
];

/// The zooms, by their ids in the recipe.
pub(crate) const ZOOMS: [Item; 3] = [
    ("close", "Close", "Clawd up close, as he has always been"),
    (
        "wide",
        "Wide",
        "Clawd about half the size, in a bigger landscape",
    ),
    ("vast", "Vast", "Clawd tiny in a huge landscape"),
];

pub(crate) const LANDSCAPES: [Item; 57] = [
    ("canyon", "Canyon", ""),
    ("mountains", "Mountains", ""),
    ("forest", "Forest", ""),
    ("desert", "Desert", ""),
    ("snowfield", "Snowfield", ""),
    ("shore", "Shore", ""),
    ("city_rooftops", "Rooftops", "City rooftops"),
    ("night_sky", "Night sky", ""),
    ("cave", "Cave", ""),
    (
        "interior",
        "Indoors",
        "A room, with a landscape through the window",
    ),
    ("meadow", "Meadow", "Rolling grass and wildflowers"),
    ("lake", "Lake", "Mountains mirrored in still water"),
    ("volcano", "Volcano", "A smoking cone and lava fields"),
    ("islands", "Islands", "Palm islets on a calm sea"),
    ("lunar", "The Moon", "Craters, with the Earth in the sky"),
    ("bamboo", "Bamboo", "A bamboo grove"),
    ("waterfall", "Waterfall", "A fall into a misty pool"),
    (
        "countryside",
        "Countryside",
        "Fields, a windmill and a barn",
    ),
    ("ruins", "Ruins", "Old columns and an arch"),
    ("savanna", "Savanna", "Golden grass and acacias"),
    ("swamp", "Swamp", "Cypress trees in still water"),
    (
        "mushrooms",
        "Giant mushrooms",
        "A grove of towering toadstools",
    ),
    ("crystals", "Crystal cave", "Glowing crystals, no sky"),
    (
        "great_tree",
        "Great tree",
        "A colossal tree hung with lanterns",
    ),
    (
        "wizard_tower",
        "Wizard's tower",
        "A crooked tower on a crag",
    ),
    (
        "standing_stones",
        "Standing stones",
        "A ring of stones with glowing runes",
    ),
    (
        "lantern_lake",
        "Lantern lake",
        "Floating lanterns, a gate in the water",
    ),
    (
        "lighthouse",
        "Lighthouse",
        "A headland, its lamp lit after dark",
    ),
    (
        "harbour",
        "Harbour",
        "Boats at the quay, windows lit after dark",
    ),
    (
        "zen_garden",
        "Zen garden",
        "Raked gravel, rocks and a stone lantern",
    ),
    (
        "observatory",
        "Observatory",
        "Domes on a peak, the Milky Way above",
    ),
    ("oasis", "Oasis", "Palms round a pool among the dunes"),
    (
        "windmills",
        "Windmills",
        "Flower fields, a canal, sails set",
    ),
    (
        "fjord",
        "Fjord",
        "Steep cliffs, a waterfall and a boathouse",
    ),
    (
        "viaduct",
        "Viaduct",
        "Stone arches over a valley, a train crossing",
    ),
    (
        "shrine",
        "Hillside shrine",
        "Stone steps, gates and lanterns among cedars",
    ),
    (
        "greenhouse",
        "Glasshouse",
        "Palms and ferns under iron and glass",
    ),
    ("salt_flats", "Salt flats", "Wet salt mirroring the sky"),
    ("pyramids", "Pyramids", "Old stone in the sand, a caravan"),
    ("sunflowers", "Sunflowers", "Rows of them to the horizon"),
    ("icebergs", "Icebergs", "Drifting on a cold sea"),
    ("hot_springs", "Hot springs", "Steaming pools, a bathhouse"),
    (
        "rice_terraces",
        "Rice terraces",
        "Flooded steps down a hillside",
    ),
    ("castle", "Castle", "Towers on a hill over a village"),
    (
        "sky_islands",
        "Sky islands",
        "Floating rocks, bridges and falls",
    ),
    (
        "treehouses",
        "Treehouses",
        "A village in the trees, rope bridges",
    ),
    ("funfair", "Funfair", "A big wheel, a coaster and tents"),
    ("saguaros", "Saguaros", "A valley of giant cacti"),
    (
        "stone_heads",
        "Stone heads",
        "Old faces on a slope by the sea",
    ),
    (
        "sea_stacks",
        "Sea arches",
        "A cliff with a great arch worn through it",
    ),
    ("vineyard", "Vineyard", "Rows of vines, a villa on the hill"),
    (
        "ringed_planet",
        "Ringed planet",
        "Another world under a banded giant",
    ),
    (
        "suspension_bridge",
        "Suspension bridge",
        "Two towers over a strait, the far city lit",
    ),
    (
        "alpine_village",
        "Mountain village",
        "Snowy roofs under the peaks",
    ),
    ("night_market", "Night market", "Stalls and paper lanterns"),
    ("shipwreck", "Shipwreck", "An old ship aground on the beach"),
    (
        "rocket_pad",
        "Rocket pad",
        "A rocket by its tower, ready to go",
    ),
];

/// The landscapes by kind, each in one group.
pub(crate) const LANDSCAPE_GROUPS: [Group; 8] = [
    (
        "Mountains",
        &[
            "mountains",
            "canyon",
            "volcano",
            "fjord",
            "waterfall",
            "observatory",
            "viaduct",
            "rice_terraces",
            "cave",
            "crystals",
        ],
    ),
    (
        "Woods",
        &[
            "forest",
            "bamboo",
            "great_tree",
            "mushrooms",
            "treehouses",
            "swamp",
            "shrine",
        ],
    ),
    (
        "Fields",
        &[
            "meadow",
            "countryside",
            "sunflowers",
            "windmills",
            "savanna",
            "standing_stones",
            "stone_heads",
            "vineyard",
        ],
    ),
    (
        "Water",
        &[
            "lake",
            "shore",
            "islands",
            "lighthouse",
            "harbour",
            "lantern_lake",
            "sea_stacks",
            "shipwreck",
        ],
    ),
    (
        "Desert",
        &["desert", "oasis", "pyramids", "salt_flats", "saguaros"],
    ),
    (
        "Snow",
        &["snowfield", "icebergs", "hot_springs", "alpine_village"],
    ),
    (
        "Town",
        &[
            "city_rooftops",
            "interior",
            "castle",
            "funfair",
            "zen_garden",
            "greenhouse",
            "ruins",
            "suspension_bridge",
            "night_market",
        ],
    ),
    (
        "Sky and Space",
        &[
            "night_sky",
            "lunar",
            "sky_islands",
            "wizard_tower",
            "ringed_planet",
            "rocket_pad",
        ],
    ),
];

/// Which of [`LANDSCAPE_GROUPS`] are open: the first, to begin with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenGroups(pub(crate) [bool; LANDSCAPE_GROUPS.len()]);

impl Default for OpenGroups {
    fn default() -> Self {
        let mut open = [false; LANDSCAPE_GROUPS.len()];
        open[0] = true;
        OpenGroups(open)
    }
}

pub(crate) const ACTIVITIES: [Item; 55] = [
    ("warm_hands", "Campfire", "Warming hands by a fire"),
    ("stroll", "Strolling", ""),
    ("stargaze", "Stargazing", "Night only"),
    ("wizard_magic", "Spells", "Casting spells"),
    ("make_coffee", "Coffee", "Making coffee"),
    ("read_lantern", "Reading", "Reading by a lantern"),
    ("play_guitar", "Guitar", "Playing guitar"),
    ("fishing", "Fishing", "Off a pier, shore only"),
    ("fly_kite", "Kite", "Flying a kite, daytime"),
    ("skip_stones", "Skipping stones", "Shore only"),
    ("broom_flight", "Broom flight", "Evening and night"),
    ("paint_easel", "Painting", "At an easel, daytime"),
    ("snowballs", "Snowballs", "Snow only"),
    ("balloon_ride", "Balloon ride", "A hot-air balloon, daytime"),
    ("picnic", "Picnic", "Daytime"),
    ("chess", "Chess", ""),
    ("tennis", "Tennis", "Against a wall, daytime"),
    ("rowing", "Rowing", "A boat, shore only"),
    ("skiing", "Skiing", "Snow only"),
    (
        "hike_ridge",
        "Ridge hike",
        "Mountains; the land scrolls past",
    ),
    ("ski_tour", "Ski touring", "Snow; the land scrolls past"),
    ("sledding", "Sledding", "Snow; the land scrolls past"),
    (
        "forest_walk",
        "Forest walk",
        "Forest; the land scrolls past",
    ),
    (
        "desert_trek",
        "Desert trek",
        "Desert; the land scrolls past",
    ),
    (
        "broom_journey",
        "Broom journey",
        "Evening and night; the land scrolls past below",
    ),
    (
        "balloon_journey",
        "Balloon journey",
        "Daytime; the land drifts past below",
    ),
    ("bubbles", "Bubbles", "Blowing bubbles, daytime"),
    ("meditate", "Meditating", "By a cairn"),
    ("dance", "Dancing", "Evening and night"),
    (
        "catch_snowflakes",
        "Snowflakes",
        "Catching them, when it snows",
    ),
    ("sweep", "Sweeping", "Daytime"),
    ("hot_cocoa", "Hot cocoa", "In the cold"),
    ("gardening", "Gardening", "Watering flowers, daytime"),
    ("play_flute", "Flute", "Playing the flute"),
    ("photography", "Photography", "Photos of the view"),
    ("birdwatching", "Birdwatching", "When birds are about"),
    ("sandcastle", "Sandcastle", "On sand, daytime"),
    ("yoga", "Yoga", "Stretches by a mat"),
    ("nap", "Napping", "Dozing by a log"),
    ("journal", "Journaling", "Writing in a notebook"),
    ("code_laptop", "Coding", "On a laptop"),
    ("juggle", "Juggling", "Three balls, daytime"),
    (
        "toast_marshmallows",
        "Marshmallows",
        "Toasted over a fire, in the evening",
    ),
    ("paper_planes", "Paper planes", "Folded and thrown, daytime"),
    ("knit", "Knitting", "A long striped scarf"),
    ("umbrella", "Umbrella", "Out in the rain"),
    ("sparklers", "Sparklers", "Light drawn in the dark"),
    ("chop_wood", "Chopping wood", "An axe, a block and a log"),
    ("hula_hoop", "Hula hoop", "Round and round, daytime"),
    ("drums", "Drums", "A beat on the bongos"),
    (
        "puzzle_cube",
        "Puzzle cube",
        "Turn by turn until it's solved",
    ),
    ("lift_weights", "Weights", "A barbell overhead, daytime"),
    (
        "treasure_hunt",
        "Treasure hunt",
        "A metal detector on the sand",
    ),
    ("skateboard", "Skateboarding", "Jumps and flips, daytime"),
    ("yo_yo", "Yo-yo", "Down, up and round the world"),
];

/// Weather that shows as particles. Clear weather ("none", "stars") is
/// always allowed so every scene has something to fall back to.
pub(crate) const WEATHER: [Item; 41] = [
    ("snow", "Snow", ""),
    ("rain", "Rain", ""),
    ("fireflies", "Fireflies", ""),
    ("leaves", "Leaves", "Falling leaves"),
    ("dust", "Dust", ""),
    ("petals", "Petals", "Blossom drifting down"),
    ("fog", "Fog", "Mist along the ground"),
    ("blizzard", "Blizzard", "Snow on a gale"),
    ("ash", "Ash", "Falling ash, by a volcano"),
    ("sparkle", "Frost", "Ice crystals glinting in the cold"),
    ("confetti", "Confetti", "Over the rooftops"),
    ("birds", "Birds", "Crossing the sky by day"),
    ("butterflies", "Butterflies", "Fluttering low, by day"),
    ("seeds", "Dandelion seeds", "Drifting on the breeze"),
    (
        "shooting_stars",
        "Shooting stars",
        "Streaking by after dark",
    ),
    ("spray", "Sea spray", "Thrown up by the waves"),
    ("sandstorm", "Sandstorm", "Sand on the wind"),
    ("tumbleweed", "Tumbleweed", "Rolling across dry land"),
    ("cinders", "Cinders", "Rising from a volcano"),
    ("sky_lanterns", "Sky lanterns", "Rising after dark"),
    ("fireworks", "Fireworks", "Over the town after dark"),
    ("spores", "Glowing spores", "Drifting up in damp places"),
    ("wisps", "Wisps", "Lights in the dark that come and go"),
    ("bats", "Bats", "Flitting about after dark"),
    ("spindrift", "Spindrift", "Snow blown off the peaks"),
    (
        "dragonflies",
        "Dragonflies",
        "Darting over the water by day",
    ),
    ("clouds", "Clouds", "Sailing by in the daytime"),
    ("distant_storm", "Distant storm", "Lightning a long way off"),
    ("rainbow", "Rainbow", "By day, after the rain"),
    ("aurora", "Aurora", "Northern lights after dark"),
    ("dust_devil", "Dust devil", "Spinning over dry land"),
    ("hail", "Hail", "Hopping where it lands"),
    ("downpour", "Downpour", "Rain coming down hard"),
    ("gusts", "Gusts", "The wind in long curls"),
    ("geese", "Geese", "In a V by day"),
    ("starlings", "Starlings", "One great turning flock"),
    ("bees", "Bees", "About the flowers by day"),
    ("moths", "Moths", "Fluttering after dark"),
    ("balloons", "Balloons", "Hot-air balloons far off by day"),
    ("sunbeams", "Sunbeams", "Shafts of light by day"),
    (
        "searchlights",
        "Searchlights",
        "Sweeping the sky after dark",
    ),
];
pub(crate) const CLEAR_WEATHER: [&str; 2] = ["none", "stars"];
