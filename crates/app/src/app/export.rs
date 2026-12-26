//! Saving the wallpaper as a PNG or a GIF, and where to.

use crate::*;

impl App {
    /// Saves the wallpaper on screen (not the newest archive entry: that's
    /// another one after Previous or a Library pick).
    pub(crate) fn export_png(&mut self) {
        if self.scene_is_gone(true) {
            return;
        }
        let dest = self.export_dir();
        let theme = self
            .shown_theme
            .unwrap_or_else(|| apply::resolve_theme(&self.settings.theme));
        self.submit(Job::Export {
            sign: self.settings.export.sign,
            dest,
            source: self.current.clone(),
            still: self.shown_still.clone(),
            theme: Some(theme),
            buddy: Some(self.current_buddy.unwrap_or(self.settings.buddy.show)),
        });
    }

    /// Whether the wallpaper on screen was deleted since it was put there, so
    /// there's nothing to save it from (said in a note). Saving would take
    /// the newest one in the archive instead, which is another one. `still`:
    /// its image on the main monitor would do.
    pub(crate) fn scene_is_gone(&mut self, still: bool) -> bool {
        let gone = self.scene_on_screen().is_none()
            && self.shown_theme.is_some()
            && !(still && self.shown_still.as_ref().is_some_and(|p| p.is_file()));
        if gone {
            self.status.note =
                Some("The wallpaper on screen was deleted, so there is nothing to save.".into());
            self.redraw_windows();
        }
        gone
    }

    /// Copies a wallpaper's primary PNG to the clipboard (signed when asked,
    /// matching Save PNG).
    pub(crate) fn copy_png_to_clipboard(
        &mut self,
        source: Option<PathBuf>,
        still: Option<PathBuf>,
        theme: Option<Theme>,
        buddy: Option<bool>,
    ) {
        let dir = source.or_else(|| {
            let archive = self.archive()?;
            let entry = archive.latest()?;
            Some(archive.dir().join(entry.name))
        });
        let decoded = dir
            .ok_or_else(|| "There's no wallpaper to copy yet.".to_string())
            .and_then(|d| {
                let bytes = apply::png_bytes_for_export(
                    &d,
                    still.as_deref(),
                    theme,
                    buddy,
                    self.settings.export.sign,
                )?;
                ui::decode_png_rgba(&bytes)
                    .ok_or_else(|| "Couldn't decode the wallpaper image.".to_string())
            });
        match decoded {
            Ok((size, rgba)) => {
                self.copy_rgba_to_clipboard(size, &rgba, "Copied the wallpaper to the clipboard.");
                return;
            }
            Err(e) => self.status.note = Some(e),
        }
        self.redraw_windows();
    }

    pub(crate) fn copy_rgba_to_clipboard(&mut self, size: [usize; 2], rgba: &[u8], note: &str) {
        let res = arboard::Clipboard::new().and_then(|mut cb| {
            cb.set_image(arboard::ImageData {
                width: size[0],
                height: size[1],
                bytes: std::borrow::Cow::Borrowed(rgba),
            })
        });
        match res {
            Ok(()) => self.status.note = Some(note.to_string()),
            Err(e) => self.status.note = Some(format!("Couldn't copy image to the clipboard: {e}")),
        }
        self.redraw_windows();
    }

    /// Opens the system's file picker to choose an image for Image to ASCII.
    pub(crate) fn choose_ascii_image(&mut self) {
        if self.picking_ascii_image {
            return;
        }
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("Choose an image")
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
            );
        if let Some(pics) = clairlune_platform::pictures_dir()
            && pics.is_dir()
        {
            dialog = dialog.set_directory(&pics);
        }
        if let Some(w) = &self.ascii_window {
            dialog = dialog.set_parent(w.window());
        }
        let picking = dialog.pick_file();
        let proxy = self.proxy.clone();
        let started = std::thread::Builder::new()
            .name("clairlune-ascii-pick".into())
            .spawn(move || {
                let picked = pollster::block_on(picking).map(|f| f.path().to_path_buf());
                let _ = proxy.send_event(AppEvent::AsciiImagePicked(picked));
            });
        self.picking_ascii_image = started.is_ok();
    }

    /// Decodes an image file (PNG, JPEG, WebP, GIF, BMP, TIFF) into the Studio.
    pub(crate) fn load_ascii_file(&mut self, path: &Path) {
        use clairlune_render::img2ascii::RgbaImage;
        let loaded = open_image(path)
            .map_err(|e| {
                let name = path.file_name().unwrap_or(path.as_os_str());
                format!("Couldn't open {}: {e}", name.to_string_lossy())
            })
            .and_then(|dyn_img| {
                let rgba = dyn_img.into_rgba8();
                let (w, h) = rgba.dimensions();
                RgbaImage::new(w, h, rgba.into_raw())
            });
        match loaded {
            Ok(img) => {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Image".into());
                self.status.note = None;
                if let Some(w) = &mut self.ascii_window {
                    w.set_ascii_image(stem, img);
                }
            }
            Err(e) => {
                self.status.note = Some(e);
                self.redraw_windows();
            }
        }
    }

    /// Pastes an image (or copied image file) from the system clipboard into the Studio.
    pub(crate) fn paste_ascii_image(&mut self) {
        use clairlune_render::img2ascii::RgbaImage;
        let Ok(mut cb) = arboard::Clipboard::new() else {
            self.status.note = Some("Couldn't open the system clipboard.".into());
            self.redraw_windows();
            return;
        };
        // Check copied files first (Explorer CF_HDROP / Finder NSURL, where
        // get_image() either fails or returns the generic file icon).
        if let Ok(files) = cb.get().file_list()
            && let Some(first) = files.first()
        {
            self.load_ascii_file(first);
            return;
        }
        let pasted = cb
            .get_image()
            .map_err(|_| "There is no image on the clipboard to paste.".to_string())
            .and_then(|img| {
                RgbaImage::new(img.width as u32, img.height as u32, img.bytes.into_owned())
            });
        match pasted {
            Ok(img) => {
                self.status.note = None;
                if let Some(w) = &mut self.ascii_window {
                    w.set_ascii_image("Clipboard image".into(), img);
                }
            }
            Err(e) => {
                self.status.note = Some(e);
                self.redraw_windows();
            }
        }
    }

    /// Saves converted ASCII text as `<name>-ascii.txt` in the export folder.
    pub(crate) fn save_ascii_txt(&mut self, name: &str, text: &str) {
        let dest = self.export_dir();
        let res = std::fs::create_dir_all(&dest).and_then(|()| {
            let out = unique_export_path(&dest, &format!("{}-ascii", file_name(name)), "txt");
            clairlune_render::write_bytes(&out, text.as_bytes()).map(|()| out)
        });
        match res {
            Ok(path) => self.set_saved_note(&path),
            Err(e) => self.status.note = Some(format!("Couldn't save text file: {e}")),
        }
        self.redraw_windows();
    }

    /// Saves a rendered RGBA ASCII image as `<name>-ascii.png` in the export folder.
    pub(crate) fn export_ascii_png(&mut self, name: &str, width: u32, height: u32, rgba: &[u8]) {
        let dest = self.export_dir();
        let res =
            clairlune_render::img2ascii::encode_rgba_png(width, height, rgba).and_then(|png| {
                std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
                let out = unique_export_path(&dest, &format!("{}-ascii", file_name(name)), "png");
                clairlune_render::write_bytes(&out, &png).map_err(|e| e.to_string())?;
                Ok(out)
            });
        match res {
            Ok(path) => self.set_saved_note(&path),
            Err(e) => self.status.note = Some(format!("Couldn't save PNG: {e}")),
        }
        self.redraw_windows();
    }

    pub(crate) fn export_gif(&mut self) {
        if self.scene_is_gone(false) {
            return;
        }
        self.status.note = Some("Making the GIF...".to_string());
        let dest = self.export_dir();
        let theme = self
            .shown_theme
            .unwrap_or_else(|| apply::resolve_theme(&self.settings.theme));
        self.submit(Job::ExportGif {
            sign: self.settings.export.sign,
            dest,
            source: self.current.clone(),
            theme,
            buddy: self.current_buddy.unwrap_or(self.settings.buddy.show),
        });
    }

    /// Opens the system's folder picker for where saved images go: a sheet
    /// on Settings on macOS, a dialog on Windows. It's waited for on a
    /// thread of its own; the answer comes back as an event.
    pub(crate) fn choose_export_folder(&mut self) {
        if self.picking_folder {
            return;
        }
        let mut dialog = rfd::AsyncFileDialog::new().set_title("Where saved images go");
        let current = self.export_dir();
        if current.is_dir() {
            dialog = dialog.set_directory(&current);
        }
        if let Some(w) = &self.settings_window {
            dialog = dialog.set_parent(w.window());
        }
        let picking = dialog.pick_folder();
        let proxy = self.proxy.clone();
        let started = std::thread::Builder::new()
            .name("clairlune-folder".into())
            .spawn(move || {
                let picked = pollster::block_on(picking).map(|f| f.path().to_path_buf());
                let _ = proxy.send_event(AppEvent::FolderPicked(picked));
            });
        self.picking_folder = started.is_ok();
    }

    /// The export folder: the setting, or `Pictures/Clairlune`.
    pub(crate) fn export_dir(&self) -> PathBuf {
        if self.settings.export.folder.trim().is_empty() {
            clairlune_platform::pictures_dir()
                .unwrap_or_else(|| self.data_dir.clone())
                .join(APP_NAME)
        } else {
            PathBuf::from(self.settings.export.folder.trim())
        }
    }
}

/// Opens an image by what's in it (a PNG saved as `.jpg` opens too), the
/// right way up (phones turn photos with a tag, not the pixels).
fn open_image(path: &Path) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let turned = decoder.orientation();
    let mut img = image::DynamicImage::from_decoder(decoder)?;
    if let Ok(turned) = turned {
        img.apply_orientation(turned);
    }
    Ok(img)
}

/// An image's name as part of a file name every system takes.
fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .take(60)
        .collect();
    match clean.trim() {
        "" => "image".into(),
        c => c.into(),
    }
}

fn unique_export_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    for n in 2..10_000 {
        let candidate = dir.join(format!("{stem}-{n}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_names_make_file_names() {
        assert_eq!(file_name("Holiday 2026"), "Holiday 2026");
        assert_eq!(file_name("../a:b\\c\n"), "..-a-b-c-");
        assert_eq!(file_name("  "), "image");
        assert_eq!(file_name(&"\u{6708}".repeat(300)).chars().count(), 60);
    }

    #[test]
    fn images_open_by_what_they_are_and_the_right_way_up() {
        let dir = std::env::temp_dir().join(format!("clairlune-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 3 wide, 2 high.
        let img = image::RgbImage::from_fn(3, 2, |x, _| image::Rgb([80 * x as u8, 0, 0]));
        let png = dir.join("really a png.jpg");
        img.save_with_format(&png, image::ImageFormat::Png).unwrap();
        assert_eq!(open_image(&png).unwrap().width(), 3);
        // A JPEG with the tag for "turn it a quarter".
        let mut jpg = Vec::new();
        img.write_to(
            &mut std::io::Cursor::new(&mut jpg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
        let tiff = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut exif = vec![0xff, 0xe1, 0, (2 + 6 + tiff.len()) as u8];
        exif.extend(b"Exif\0\0");
        exif.extend(tiff);
        jpg.splice(2..2, exif);
        let phone = dir.join("phone.jpg");
        std::fs::write(&phone, jpg).unwrap();
        let turned = open_image(&phone).unwrap();
        assert_eq!((turned.width(), turned.height()), (2, 3));
        std::fs::write(&png, b"not an image").unwrap();
        assert!(open_image(&png).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
