//! One wallpaper leaving and the next one coming, as pictures: a PNG per
//! frame, to look at. Draws nothing on screen.
//!
//! `cargo run -p clairlune-live --example change --release -- FOLDER
//! fall|scatter|blow|stay [WxH] [FPS] [SEED] [dark|light] [dark|light]`

use clairlune_live::{Leaving, Player};
use clairlune_render::{IndexedPalette, ScenePackage, encode_png};
use clairlune_scene::{Aspect, ContentContext, Rgb, Theme, compose};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let dir = std::path::PathBuf::from(arg(0).expect("a folder for the pictures"));
    let leaving = match arg(1) {
        Some("scatter") => Leaving::Scatter,
        Some("blow") => Leaving::Blow,
        Some("stay") => Leaving::Stay,
        _ => Leaving::Fall,
    };
    let (w, h) = arg(2)
        .and_then(|s| s.split_once('x'))
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .unwrap_or((1280u32, 720u32));
    let fps: u64 = arg(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    let seed: u64 = arg(4).and_then(|s| s.parse().ok()).unwrap_or(1);
    let theme = |i: usize| match arg(i) {
        Some("light") => Theme::Light,
        _ => Theme::Dark,
    };
    std::fs::create_dir_all(&dir).expect("the folder");
    let player = |seed: u64, theme: Theme| {
        let ctx = ContentContext {
            theme: Some(theme),
            ..ContentContext::default()
        };
        let r = compose(seed, Aspect::from_size(w, h), &ctx);
        let pkg = Arc::new(ScenePackage::capture(&r, w, h).expect("scene"));
        println!(
            "{seed}: {} in {}",
            r.activity.as_deref().unwrap_or("-"),
            r.archetype
        );
        let mut p = Player::new(pkg.clone(), theme, true).expect("theme");
        p.set_smooth(true);
        p.advance(pkg.hero_ms(theme).unwrap_or(0));
        p
    };
    let old = player(seed, theme(5));
    let mut new = if leaving == Leaving::Stay {
        player(seed, theme(6))
    } else {
        player(seed + 1, theme(6))
    };
    let t = Instant::now();
    new.come_after(&old, leaving, seed);
    println!("made in {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
    let (mut spent, mut worst, mut pixels) = (Duration::ZERO, Duration::ZERO, 0u64);
    let all = Player::change_ms(leaving);
    let frames = all * fps / 1000 + 1;
    for k in 0..=frames {
        let t = Instant::now();
        let rects = new.step_change(k * 1000 / fps).expect("changing");
        let took = t.elapsed();
        spent += took;
        worst = worst.max(took);
        pixels += rects.iter().map(|r| u64::from(r.w * r.h)).sum::<u64>();
        let colors = new.colors().iter().map(|&c| Rgb::hex(c)).collect();
        let file = std::fs::File::create(dir.join(format!("{k:03}.png"))).expect("a file");
        encode_png(new.image(), &IndexedPalette::from_colors(colors), file).expect("png");
    }
    println!(
        "{frames} frames over {all} ms: {:.2} ms each, worst {:.2}; {:.0} % of the picture each",
        spent.as_secs_f64() * 1e3 / (frames + 1) as f64,
        worst.as_secs_f64() * 1e3,
        pixels as f64 / (frames + 1) as f64 / f64::from(w * h) * 100.0
    );
}
