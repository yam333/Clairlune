# clairlune-cli

Developer CLI for [Clairlune](https://crates.io/crates/clairlune): renders procedural ASCII-art wallpapers to PNG from a seed, with no desktop app involved.

```sh
cargo install clairlune-cli
clairlune-cli generate --seed 7 --theme dark --size 3840x2160 --out wallpaper.png
```

| Flag | Meaning |
|---|---|
| `--seed <u64>` | Scene seed. Omit it for a random one (printed). |
| `--recipe <path>` | Render a saved recipe JSON instead of a seed. |
| `--theme light\|dark` | Palette and time of day. |
| `--size <W>x<H>` | Output size in pixels (default 1920x1080). |
| `--out <path>` | Output PNG (indexed, at most 255 colours). |
| `--activity <id>` | Force an activity: `warm_hands`, `stroll`, `stargaze` (night only), `wizard_magic`, `make_coffee`, `read_lantern`, `play_guitar`, `fishing` (shore only), `fly_kite` (daytime), `skip_stones` (shore only), `broom_flight` (evening and night), `paint_easel` (daytime), `snowballs` (snow only), `balloon_ride` (daytime), `picnic` (daytime), `chess`, `tennis` (daytime), `rowing` (shore only), `skiing` (snow only), `hike_ridge`, `ski_tour`, `sledding`, `forest_walk`, `desert_trek` (journeys: the land scrolls past), `broom_journey` (evening and night), `balloon_journey` (daytime) (flying journeys: the land scrolls past below), `bubbles` (daytime), `meditate`, `dance` (evening and night), `catch_snowflakes` (snow only), `sweep` (daytime), `hot_cocoa`, `gardening` (daytime), `play_flute`, `photography`, `birdwatching` (when birds are about), `sandcastle` (on sand, daytime), `yoga`, `nap`, `journal`, `code_laptop`, `juggle` (daytime), `toast_marshmallows` (evening and night), `paper_planes` (daytime), `knit`, `umbrella` (in the rain), `sparklers` (evening and night), `chop_wood` (daytime), `hula_hoop` (daytime), `drums`, `puzzle_cube`, `lift_weights` (daytime), `treasure_hunt` (on sand, daytime), `skateboard` (on roofs and rock, daytime), `yo_yo`. |
| `--moment <id>` | Put a rare moment in the scene: `comet`, `whale`, `dragon`, `saucer`, `eclipse` (by day) or `fox`. |
| `--weather <id>` | Force the weather where the scene allows it, such as `rain`, `fog`, `birds`, `butterflies`, `seeds` or `shooting_stars`. An unknown id lists them all. |
| `--look <look>` | `line` (line art), `dither` (light and dark masses of dots and bars) or `engraved` (ruled and hatched, like an old print). |
| `--contrast <c>` | `soft`, `normal`, `high`, or `vary` (one per seed). |
| `--zoom <z>` | `close` (Clawd as he has always been), `wide` (about half the size) or `vast` (about a quarter, the landscape huge). |
| `--no-buddy` | Same scene without the character. |
| `--recipe-out <path>` | Also write the recipe as JSON. |
| `--time-ms <t>` | Render a given animation time instead of the hero frame. |

To share an animated version, export a seamless looping GIF (6 s or 12 s; `--smoothness battery-saver|balanced|smooth|very-smooth|ultra-smooth`):

```sh
clairlune-cli gif --seed 7 --activity warm_hands --size 960x540 --out campfire.gif
```

To check variety, render many seeds into one grid:

```sh
clairlune-cli contact-sheet --count 12 --theme dark --out sheet.png
clairlune-cli contact-sheet --activity stroll --count 8 --out strolls.png
```

The same seed, size and theme always produce the same file, on any OS.

When drawing an activity, keep a preview open. Inside the repository, it plays the activity in the scenes it fits and reloads the activity files and sprite sheets each time you save them (N/P: next or previous scene, T: theme, B: Buddy, R: reload, Esc: close). With `--export`, saving a design script or an Aseprite source also runs `scripts/export_sprites.py` (Aseprite needed):

```sh
clairlune-cli preview-activity warm_hands --seed 3 --smoothness smooth
```

> Unofficial fan project. Not affiliated with or endorsed by Anthropic. Clawd is Anthropic's character. With the buddy on, images contain fan art of Clawd; `--no-buddy` images contain only this project's own content.

License: MIT OR Apache-2.0.
