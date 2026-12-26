//! Handing work to the worker thread, and what comes back.

use crate::*;

/// What the worker is making, and what waits for it.
pub(crate) struct Queue<J> {
    /// Wallpaper jobs the worker still has (Restore may be a second one).
    making: usize,
    waiting: Option<J>,
    /// The settings changed what's on screen while a wallpaper was made.
    redraw: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Something new on the desktop.
    Wallpaper,
    /// The user's own wallpaper back.
    Restore,
    /// Only a file.
    Save,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Next<J> {
    Nothing,
    /// Send this to the worker.
    Job(J),
    /// Draw what's on screen again.
    Redraw,
}

impl<J> Default for Queue<J> {
    fn default() -> Self {
        Queue {
            making: 0,
            waiting: None,
            redraw: false,
        }
    }
}

impl<J> Queue<J> {
    /// A wallpaper is being made or put back.
    pub(crate) fn busy(&self) -> bool {
        self.making > 0
    }

    pub(crate) fn waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// Takes a job; returns it if the worker should have it now.
    pub(crate) fn offer(&mut self, job: J, kind: Kind) -> Option<J> {
        match kind {
            Kind::Save => return Some(job),
            Kind::Wallpaper if self.busy() => {
                // It has the settings as they are by now.
                self.redraw = false;
                self.waiting = Some(job);
                return None;
            }
            Kind::Wallpaper => {}
            // The user's own wallpaper, not what was asked for before it. It
            // needn't wait here: the worker does one thing after another.
            Kind::Restore => {
                self.redraw = false;
                self.waiting = None;
            }
        }
        self.making += 1;
        Some(job)
    }

    /// Whether drawing again has to wait (it's remembered).
    pub(crate) fn redraw_later(&mut self) -> bool {
        self.redraw |= self.busy();
        self.busy()
    }

    /// A wallpaper job ended.
    pub(crate) fn over(&mut self) -> Next<J> {
        self.making = self.making.saturating_sub(1);
        if self.busy() {
            return Next::Nothing;
        }
        if let Some(job) = self.waiting.take() {
            self.making = 1;
            return Next::Job(job);
        }
        if std::mem::take(&mut self.redraw) {
            return Next::Redraw;
        }
        Next::Nothing
    }
}

impl App {
    /// Hands a job to the worker. A wallpaper asked for while another is
    /// being made waits for it (the newest one asked for, if several).
    pub(crate) fn submit(&mut self, job: Job) {
        let kind = match &job {
            Job::RestoreToRemove => Kind::Restore,
            // Clairlune is on its way out.
            _ if self.removing => return,
            Job::Restore => Kind::Restore,
            j if j.only_saves() => Kind::Save,
            _ => Kind::Wallpaper,
        };
        if let Some(job) = self.queue.offer(job, kind)
            && self.jobs.send(job).is_err()
        {
            tracing::error!(target: "clairlune", "worker thread is gone");
        }
        self.show_busy();
    }

    /// Shows what can be asked for now, in the menu and the windows.
    pub(crate) fn show_busy(&mut self) {
        self.busy = self.queue.busy();
        if !self.busy {
            self.status.at_oldest = self.earlier().is_none();
        }
        if let Some(t) = &self.tray {
            t.set_busy(self.busy, self.status.at_oldest);
        }
    }

    /// The folder of what's on screen, unless it was deleted since.
    pub(crate) fn scene_on_screen(&self) -> Option<&PathBuf> {
        self.current
            .as_ref()
            .filter(|d| d.join("recipe.json").is_file())
    }

    /// Draws what's on screen again for the settings as they are now; if a
    /// wallpaper is being made with the old ones, once that's up.
    pub(crate) fn draw_again(&mut self) {
        if self.queue.redraw_later() || self.restored() {
            return;
        }
        if self.scene_on_screen().is_some() {
            self.reapply(false);
        } else if self.shown_theme.is_some() {
            // Its scene is gone (deleted while on screen). One the user
            // picked, or a paused one, stays as it is.
            if self.chosen || self.settings.schedule.paused {
                self.asked_theme = Some(apply::resolve_theme(&self.settings.theme));
            } else {
                self.new_wallpaper();
            }
        }
    }

    /// A wallpaper job ended, well or not: what waited for it comes next.
    pub(crate) fn job_over(&mut self) {
        match self.queue.over() {
            Next::Nothing => {}
            Next::Job(job) => {
                if self.jobs.send(job).is_err() {
                    tracing::error!(target: "clairlune", "worker thread is gone");
                }
            }
            Next::Redraw => self.draw_again(),
        }
        self.show_busy();
    }

    pub(crate) fn on_done(&mut self, done: Done) {
        match done {
            Done::Applied {
                source,
                seed,
                theme,
                wanted,
                archetype,
                activity,
                is_photo,
                monitors,
                ms,
                live,
            } => {
                if self.removing {
                    // The old wallpaper goes back next; nothing plays over it.
                    return self.job_over();
                }
                self.set_restored(false);
                self.current = source;
                diagnostics::set_current(self.current.clone());
                self.shown_theme = Some(theme);
                self.asked_theme = Some(wanted);
                self.shown_journey = live.iter().any(|s| s.package.recipe.is_journey());
                self.shown_still = live
                    .iter()
                    .find(|s| s.monitor.primary)
                    .or(live.first())
                    .filter(|s| s.view.is_none())
                    .and_then(|s| s.still.clone());
                // One scene per monitor: each can get a new one. (A span is
                // one scene.)
                let span = live.iter().any(|s| s.view.is_some());
                self.span_shown = span;
                self.screens = live.iter().map(|s| s.monitor.clone()).collect();
                self.tray_monitors = if span {
                    Vec::new()
                } else {
                    live.iter().map(|s| s.monitor.clone()).collect()
                };
                if let Some(t) = &self.tray {
                    t.set_monitors(&self.tray_monitors);
                }
                self.live.show(live);
                self.refresh_archive();
                let what = if is_photo {
                    archetype
                } else {
                    match activity {
                        Some(a) => {
                            format!("{} in {}", a.replace('_', " "), archetype.replace('_', " "))
                        }
                        None => archetype.replace('_', " "),
                    }
                };
                let mut text = if is_photo {
                    format!("{APP_NAME}: {what}")
                } else {
                    format!("{APP_NAME}: {what} (seed {seed})")
                };
                if self.timeline_mode()
                    && !self.settings.schedule.paused
                    && let Some(next) = self.timeline_next
                {
                    text.push_str(&format!(", next at {}", timeline::local_hhmm(next)));
                }
                tracing::debug!(target: "clairlune", monitors, ms, "{text}");
                self.status.what = what;
                self.status.seed = Some(seed);
                self.status.is_photo = is_photo;
                self.status.theme = Some(theme);
                if is_photo && std::mem::take(&mut self.pending_pause_note) {
                    self.status.note = Some(
                        "Applied your ASCII wallpaper. Scheduled changes are paused until you resume them."
                            .into(),
                    );
                }
                self.refresh_window_thumb();
                self.redraw_windows();
                if let Some(t) = &self.tray {
                    t.set_tooltip(&text);
                }
                self.job_over();
                self.trim_if_idle();
            }
            Done::Exported(path) => {
                tracing::info!(target: "clairlune", path = %path.display(), "saved");
                self.set_saved_note(&path);
                self.redraw_windows();
            }
            Done::SavedLibrary(name) => {
                self.saving_ascii_library = false;
                self.status.note = Some(format!("Saved to the library as {name}."));
                self.refresh_library();
            }
            Done::NoHost(why) => {
                self.status.note = Some(why);
                self.redraw_windows();
            }
            // Handled where events arrive (it ends the app).
            Done::ReadyToRemove(_) => {}
            Done::Restored => {
                // A wallpaper asked for since keeps its own choices.
                let next = self.queue.waiting();
                if !next {
                    self.pending_pause_note = false;
                    self.current_theme = None;
                    self.current_buddy = None;
                    self.current_live = None;
                }
                self.set_restored(true);
                // Stop playing over it (with no scenes left, stopping
                // doesn't set Clairlune's stills again).
                self.live.show(Vec::new());
                self.shown_theme = None;
                self.asked_theme = None;
                self.shown_journey = false;
                self.shown_still = None;
                self.current = None;
                self.timeline_since = None;
                self.timeline_applied = None;
                self.timeline_generate = false;
                self.manual_until = None;
                diagnostics::set_current(None);
                self.follow_display_settings();
                self.status.what.clear();
                self.status.seed = None;
                self.status.is_photo = false;
                self.status.theme = None;
                if !next {
                    self.status.note = Some(
                        "Your wallpaper is back. Changes are paused until you resume them."
                            .to_string(),
                    );
                }
                if let Some(w) = &mut self.settings_window {
                    w.clear_thumb();
                }
                self.redraw_windows();
                if let Some(t) = &self.tray {
                    t.set_tooltip(APP_NAME);
                }
                self.job_over();
            }
            Done::Failed(ref e) | Done::NotSaved(ref e) => {
                let wallpaper = matches!(done, Done::Failed(_));
                if !wallpaper {
                    self.saving_ascii_library = false;
                } else if !self.queue.waiting() {
                    self.pending_pause_note = false;
                }
                tracing::debug!(target: "clairlune", error = %e, "shown in the tray tooltip");
                self.status.note = Some(capitalise_first(e));
                self.redraw_windows();
                if let Some(t) = &self.tray {
                    t.set_tooltip(&format!("{APP_NAME}: {e}"));
                }
                if wallpaper {
                    self.job_over();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_for_meanwhile_comes_next() {
        let mut q = Queue::default();
        assert_eq!(q.offer("new", Kind::Wallpaper), Some("new"));
        assert!(q.busy());
        // Saving never waits, and doesn't end the wallpaper being made.
        assert_eq!(q.offer("gif", Kind::Save), Some("gif"));
        assert!(q.busy());
        // The newest of several.
        assert_eq!(q.offer("library", Kind::Wallpaper), None);
        assert_eq!(q.offer("ascii", Kind::Wallpaper), None);
        assert_eq!(q.over(), Next::Job("ascii"));
        assert!(q.busy());
        assert_eq!(q.over(), Next::Nothing);
        assert!(!q.busy());
    }

    #[test]
    fn a_setting_changed_meanwhile_is_drawn_after() {
        let mut q = Queue::default();
        assert!(!q.redraw_later());
        q.offer("new", Kind::Wallpaper);
        assert!(q.redraw_later());
        assert_eq!(q.over(), Next::Redraw);
        assert!(!q.busy());
        assert_eq!(q.offer("again", Kind::Wallpaper), Some("again"));
        // A job made after the change has it; one made before doesn't.
        q.redraw_later();
        q.offer("picked", Kind::Wallpaper);
        assert_eq!(q.over(), Next::Job("picked"));
        q.redraw_later();
        assert_eq!(q.over(), Next::Redraw);
        assert_eq!(q.over(), Next::Nothing);
    }

    #[test]
    fn restore_wins_over_what_was_asked_for_before_it() {
        let mut q = Queue::default();
        q.offer("new", Kind::Wallpaper);
        q.offer("library", Kind::Wallpaper);
        assert_eq!(q.offer("restore", Kind::Restore), Some("restore"));
        // The new one ends; the restore is still to come.
        assert_eq!(q.over(), Next::Nothing);
        assert!(q.busy());
        // Asked for after it: comes after it.
        q.offer("archive", Kind::Wallpaper);
        assert_eq!(q.over(), Next::Job("archive"));
    }
}
