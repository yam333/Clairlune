//! `contact-sheet`: many seeds as small tiles in one image, for checking variety
//! (activities, landscapes, palettes, character art) at a glance.

use crate::{LeftOut, ThemeArg, parse_size, save_to};
use clairlune_render::{render_still, to_rgba};
use clairlune_scene::{Aspect, BuildError, BuildOptions, ContentContext, Theme, compose};
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct ContactArgs {
    /// Number of seeds.
    #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(1..=10_000))]
    count: u32,
    /// First seed; the sheet shows seeds from..from+count.
    #[arg(long, default_value_t = 1)]
    from: u64,
    /// Tiles per row.
    #[arg(long, default_value_t = 4)]
    columns: u32,
    /// Size of each tile.
    #[arg(long, default_value = "480x270", value_parser = parse_size)]
    tile: (u32, u32),
    /// Theme. Night-only scenes are shown in dark either way.
    #[arg(long, value_enum, default_value_t = ThemeArg::Dark)]
    theme: ThemeArg,
    /// Only this activity.
    #[arg(long)]
    activity: Option<String>,
    /// Only this landscape.
    #[arg(long)]
    archetype: Option<String>,
    /// Only this look: `line` or `dither`.
    #[arg(long)]
    look: Option<String>,
    /// Only this zoom: `close`, `wide` or `vast`.
    #[arg(long)]
    zoom: Option<String>,
    /// Ink contrast: `soft`, `normal`, `high` or `vary`.
    #[arg(long)]
    contrast: Option<String>,
    /// Only this palette (see `generate --palette`).
    #[arg(long)]
    palette: Option<String>,
    /// Only this letter set (see `generate --letters`).
    #[arg(long)]
    letters: Option<String>,
    /// Render without the character.
    #[arg(long)]
    no_buddy: bool,
    /// Output PNG.
    #[arg(long)]
    out: PathBuf,
}

const GAP: u32 = 6;
/// About 32K by 16K: a sheet bigger than this is a mistake, not a check.
const MAX_SHEET_PIXELS: u64 = 512 * 1024 * 1024;
const GAP_RGB: [u8; 3] = [0x80, 0x80, 0x80];

pub fn contact_sheet(args: ContactArgs) -> Result<(), String> {
    let (tw, th) = args.tile;
    let cols = args.columns.clamp(1, args.count.max(1));
    let rows = args.count.div_ceil(cols);
    let side = |n: u32, t: u32| u64::from(n) * u64::from(t) + u64::from(n + 1) * u64::from(GAP);
    let (w, h) = (side(cols, tw), side(rows, th));
    if w > u64::from(u32::MAX) || h > u64::from(u32::MAX) || w * h > MAX_SHEET_PIXELS {
        return Err(format!(
            "a {w}x{h} sheet is too big; use fewer seeds, fewer columns or smaller tiles"
        ));
    }
    let (w, h) = (w as u32, h as u32);
    if args.from.checked_add(u64::from(args.count - 1)).is_none() {
        return Err("--from plus --count goes past the last seed".into());
    }
    let mut rgb = vec![0u8; w as usize * h as usize * 3];
    for px in rgb.as_chunks_mut::<3>().0 {
        *px = GAP_RGB;
    }

    let mut ctx = ContentContext::default();
    if let Some(id) = &args.archetype {
        crate::restrict_archetype(&mut ctx, id)?;
    }
    crate::restrict_look(&mut ctx, args.look.as_deref(), args.contrast.as_deref())?;
    crate::restrict_zoom(&mut ctx, args.zoom.as_deref())?;
    crate::restrict_palette(&mut ctx, args.palette.as_deref())?;
    crate::restrict_letters(&mut ctx, args.letters.as_deref())?;
    if let Some(id) = &args.activity {
        crate::restrict_activity(&mut ctx, id)?;
    }
    let wanted: Theme = args.theme.into();
    let mut left_out = LeftOut::default();
    for i in 0..args.count {
        let seed = args.from + u64::from(i);
        let recipe = compose(seed, Aspect::from_size(tw, th), &ctx);
        left_out.check(&ctx, &recipe);
        let mut opts = BuildOptions {
            width: tw,
            height: th,
            theme: wanted,
            buddy: !args.no_buddy,
        };
        let still = match render_still(&recipe, &opts, None) {
            Err(BuildError::ThemeLocked(_)) => {
                opts.theme = if wanted == Theme::Light {
                    Theme::Dark
                } else {
                    Theme::Light
                };
                render_still(&recipe, &opts, None)
            }
            other => other,
        }
        .map_err(|e| format!("seed {seed}: {e}"))?;
        let tile = to_rgba(&still.image, &still.palette);
        let (x0, y0) = (GAP + (i % cols) * (tw + GAP), GAP + (i / cols) * (th + GAP));
        for y in 0..th {
            for x in 0..tw {
                let s = ((y * tw + x) * 4) as usize;
                let d = ((y0 + y) as usize * w as usize + (x0 + x) as usize) * 3;
                rgb[d..d + 3].copy_from_slice(&tile[s..s + 3]);
            }
        }
        say!(
            "  seed {seed:>6}  {:<13} {:<14} {}",
            recipe.activity.as_deref().unwrap_or("-"),
            recipe.archetype,
            opts.theme.as_str()
        );
    }

    save_to(&args.out, |f| {
        let mut enc = png::Encoder::new(f, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&rgb)?;
        writer.finish()
    })?;
    left_out.tell();
    say!(
        "wrote {} ({w}x{h}, {} tiles)",
        args.out.display(),
        args.count
    );
    Ok(())
}
