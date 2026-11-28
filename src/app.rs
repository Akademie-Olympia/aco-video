//! The player window: start page and playing view, and everything they do.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use aco_common::player::{DiscCommand, Event, Player, RATES};
use aco_common::{format_time, tr};
use adw::prelude::*;
use gtk::{gdk, gio, glib};

use crate::controls::{popover_list, Controls, MenuEntry};
use crate::history::History;
use crate::home::Home;
use crate::prefs::{self, Settings};
use crate::source::{folder_playlist, Source};

const SUBTITLES: &[&str] = &["srt", "ass", "ssa", "vtt", "sub"];

thread_local! {
    /// Open windows. Signal handlers only hold weak references, so this list
    /// keeps each window's app (and its player) alive until the window closes.
    static OPEN: RefCell<Vec<Rc<App>>> = const { RefCell::new(Vec::new()) };
}
/// The "up next" card appears this many seconds before the end.
const UP_NEXT_SECONDS: f64 = 12.0;

pub struct App {
    pub window: adw::ApplicationWindow,
    gtk_app: adw::Application,
    player: Rc<Player>,
    stack: gtk::Stack,
    home: Home,
    ui: Controls,
    settings: prefs::Shared,
    history: RefCell<History>,
    playlist: RefCell<Vec<Source>>,
    index: Cell<usize>,
    hide_timer: RefCell<Option<glib::SourceId>>,
    notice_timer: RefCell<Option<glib::SourceId>>,
    dragging: Cell<bool>,
    show_remaining: Cell<bool>,
    /// The "up next" card was dismissed for the current video.
    next_cancelled: Cell<bool>,
    me: Weak<App>,
}

fn menu_model() -> gio::Menu {
    let menu = gio::Menu::new();
    let open = gio::Menu::new();
    open.append(Some(&tr!("Open video …")), Some("win.open"));
    open.append(Some(&tr!("Play DVD or disc image …")), Some("win.open-disc"));
    open.append(Some(&tr!("Open stream address …")), Some("win.open-url"));
    menu.append_section(None, &open);
    let more = gio::Menu::new();
    more.append(Some(&tr!("Preferences")), Some("win.preferences"));
    more.append(Some(&tr!("About Video")), Some("win.about"));
    menu.append_section(None, &more);
    menu
}

impl App {
    pub fn build(gtk_app: &adw::Application) -> Result<Rc<Self>, String> {
        let slot: Rc<RefCell<Weak<App>>> = Rc::default();
        let events = slot.clone();
        let player = Player::new(true, move |event| {
            if let Some(app) = events.borrow().upgrade() {
                app.on_event(event);
            }
        })?;

        let model = menu_model();
        let ui = Controls::new(model.upcast_ref());
        ui.picture.set_paintable(player.paintable());
        let home = Home::new();
        home.header.pack_end(
            &gtk::MenuButton::builder()
                .icon_name("open-menu-symbolic")
                .menu_model(&model)
                .build(),
        );
        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .build();
        stack.add_named(&home.root, Some("home"));
        stack.add_named(&ui.root, Some("video"));
        let window = adw::ApplicationWindow::builder()
            .application(gtk_app)
            .title(tr!("Video"))
            .default_width(1100)
            .default_height(640)
            .content(&aco_common::toast_overlay(&stack))
            .build();

        let settings = Rc::new(RefCell::new(Settings::load()));
        player.set_subtitle_font(&format!("Sans {}", settings.borrow().subtitle_size));
        let app = Rc::new_cyclic(|me| Self {
            window,
            gtk_app: gtk_app.clone(),
            player,
            stack,
            home,
            ui,
            settings,
            history: RefCell::new(History::load()),
            playlist: RefCell::default(),
            index: Cell::new(0),
            hide_timer: RefCell::default(),
            notice_timer: RefCell::default(),
            dragging: Cell::new(false),
            show_remaining: Cell::new(false),
            next_cancelled: Cell::new(false),
            me: me.clone(),
        });
        *slot.borrow_mut() = Rc::downgrade(&app);
        OPEN.with_borrow_mut(|open| open.push(app.clone()));
        app.wire();
        app.fill_speed();
        app.refresh_home();
        Ok(app)
    }

    // ---- opening ------------------------------------------------------------------------

    /// Play `source`; a local file brings the other videos of its folder as playlist.
    pub fn open(&self, source: Source) {
        let list = match &source {
            Source::File(path) => folder_playlist(path),
            _ => vec![source.clone()],
        };
        let index = list.iter().position(|s| *s == source).unwrap_or(0);
        self.open_list(list, index);
    }

    /// Play several sources as playlist, starting at `index`.
    pub fn open_list(&self, list: Vec<Source>, index: usize) {
        if list.is_empty() {
            return;
        }
        self.remember();
        *self.playlist.borrow_mut() = list;
        self.fill_playlist();
        self.start(index);
    }

    fn start(&self, index: usize) {
        let Some(source) = self.playlist.borrow().get(index).cloned() else { return };
        self.remember();
        self.index.set(index);
        self.next_cancelled.set(false);
        self.ui.up_next.set_reveal_child(false);
        self.ui.resume.set_reveal_child(false);
        let subtitles = source.path().and_then(|path| {
            SUBTITLES.iter().map(|e| path.with_extension(e)).find(|p| p.exists())
        });
        let uri = source.uri();
        self.player.open_uri(&uri, subtitles.as_deref());
        let title = source.title();
        self.window.set_title(Some(&title));
        self.ui.title.set_label(&title);
        let count = self.playlist.borrow().len();
        self.ui.subtitle.set_label(&if source.is_disc() {
            tr!("DVD · arrow keys and Enter in menus, D opens the disc menu")
        } else if count > 1 {
            tr!("{} of {}", index + 1, count)
        } else {
            String::new()
        });
        self.ui.next.set_sensitive(index + 1 < count);
        self.ui.chapters.set_visible(false);
        self.select_in_playlist(index);
        // Straight to the player: starting the video output can hold the main loop
        // for a moment, and a crossfade would stall on the start page meanwhile.
        self.stack.set_transition_type(gtk::StackTransitionType::None);
        self.stack.set_visible_child_name("video");
        self.stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        self.show_controls();

        let resume_at = self.history.borrow().resume_point(&uri);
        if let (true, Some(at)) = (self.settings.borrow().resume, resume_at) {
            // The player jumps as soon as the file is ready.
            self.player.seek(at);
            self.ui.resume_label.set_label(&tr!("Continuing at {}", format_time(at)));
            self.ui.resume.set_reveal_child(true);
            let me = self.me.clone();
            glib::timeout_add_local_once(Duration::from_secs(8), move || {
                if let Some(app) = me.upgrade() {
                    app.ui.resume.set_reveal_child(false);
                }
            });
        }
    }

    fn current(&self) -> Option<Source> {
        self.playlist.borrow().get(self.index.get()).cloned()
    }

    fn next_source(&self) -> Option<Source> {
        self.playlist.borrow().get(self.index.get() + 1).cloned()
    }

    fn step(&self, delta: isize) {
        let index = self.index.get() as isize + delta;
        if index >= 0 && (index as usize) < self.playlist.borrow().len() {
            self.start(index as usize);
        }
    }

    /// Store the position of the current video for "Continue watching".
    fn remember(&self) {
        let (Some(source), Some(at), Some(length)) =
            (self.current(), self.player.position(), self.player.duration())
        else {
            return;
        };
        self.history.borrow_mut().update(&source.uri(), &source.title(), at, length);
    }

    pub fn go_home(&self) {
        self.remember();
        self.player.stop();
        if self.window.is_fullscreen() {
            self.window.set_fullscreened(false);
        }
        self.refresh_home();
        self.stack.set_visible_child_name("home");
        self.window.set_title(Some(&tr!("Video")));
        self.window.set_cursor(None::<&gdk::Cursor>);
    }

    fn refresh_home(&self) {
        let me = self.me.clone();
        let entries = self.history.borrow().recent(8);
        self.home.fill(&entries, move |uri| {
            if let (Some(app), Some(source)) = (me.upgrade(), Source::from_text(&uri)) {
                app.open(source);
            }
        });
    }

    // ---- player events ------------------------------------------------------------------

    fn on_event(&self, event: Event) {
        match event {
            Event::State(playing) => {
                self.ui.play.set_icon_name(if playing {
                    "media-playback-pause-symbolic"
                } else {
                    "media-playback-start-symbolic"
                });
                self.show_controls();
            }
            Event::Finished => {
                let source = self.current();
                if let Some(source) = source {
                    self.history.borrow_mut().remove(&source.uri());
                }
                if self.settings.borrow().autoplay && !self.next_cancelled.get() && self.next_source().is_some() {
                    self.step(1);
                } else {
                    self.player.pause();
                    self.player.seek(0.0);
                    self.ui.up_next.set_reveal_child(self.next_source().is_some());
                }
            }
            Event::Streams => self.fill_tracks(),
            Event::Chapters => self.fill_chapters(),
            Event::Title(title) => {
                if matches!(self.current(), Some(Source::Url(_))) {
                    self.ui.subtitle.set_label(&title);
                }
            }
            Event::Error(error) => {
                let message = if self.current().is_some_and(|s| s.is_disc()) {
                    tr!("Cannot play the disc: {} (encrypted DVDs need libdvdcss)", error)
                } else {
                    tr!("Cannot play: {}", error)
                };
                aco_common::toast(&self.stack, &message);
            }
            Event::Duration(_) => {}
        }
    }

    /// Progress, time labels and the "up next" card (four times a second).
    fn tick(&self) {
        let (Some(position), Some(length)) = (self.player.position(), self.player.duration()) else {
            return;
        };
        if !self.dragging.replace(false) {
            self.ui.scale.set_range(0.0, length.max(1.0));
            self.ui.scale.set_value(position);
        }
        self.ui.elapsed.set_label(&if self.show_remaining.get() {
            format!("−{}", format_time(length - position))
        } else {
            format_time(position)
        });
        self.ui.length.set_label(&format_time(length));
        let remaining = length - position;
        let show_next = self.settings.borrow().autoplay
            && !self.next_cancelled.get()
            && remaining <= UP_NEXT_SECONDS
            && length > 60.0;
        if let (true, Some(next)) = (show_next, self.next_source()) {
            self.ui.up_next_title.set_label(&next.title());
            self.ui.up_next_time.set_label(&tr!("Starts in {} s", remaining.ceil().max(0.0) as u64));
            self.ui.up_next.set_reveal_child(true);
        }
    }

    // ---- controls -----------------------------------------------------------------------

    fn show_controls(&self) {
        self.ui.top.set_reveal_child(true);
        self.ui.bottom.set_reveal_child(true);
        self.window.set_cursor(None::<&gdk::Cursor>);
        if let Some(id) = self.hide_timer.take() {
            id.remove();
        }
        let me = self.me.clone();
        let id = glib::timeout_add_local_once(Duration::from_millis(2600), move || {
            let Some(app) = me.upgrade() else { return };
            app.hide_timer.take();
            if app.player.is_playing() && !app.ui.busy() {
                app.ui.top.set_reveal_child(false);
                app.ui.bottom.set_reveal_child(false);
                app.window.set_cursor_from_name(Some("none"));
            }
        });
        *self.hide_timer.borrow_mut() = Some(id);
    }

    /// A short notice in the middle of the picture.
    fn notice(&self, text: &str) {
        self.ui.notice_label.set_label(text);
        self.ui.notice.set_reveal_child(true);
        if let Some(id) = self.notice_timer.take() {
            id.remove();
        }
        let me = self.me.clone();
        let id = glib::timeout_add_local_once(Duration::from_millis(900), move || {
            if let Some(app) = me.upgrade() {
                app.notice_timer.take();
                app.ui.notice.set_reveal_child(false);
            }
        });
        *self.notice_timer.borrow_mut() = Some(id);
    }

    fn seek_by(&self, seconds: f64) {
        if let Some(position) = self.player.position() {
            self.player.seek(position + seconds);
            self.notice(&if seconds < 0.0 { format!("−{} s", -seconds) } else { format!("+{} s", seconds) });
        }
    }

    fn rate_text(rate: f64) -> String {
        let text = format!("{rate:.2}");
        format!("{}×", text.trim_end_matches('0').trim_end_matches('.'))
    }

    fn set_rate(&self, rate: f64) {
        self.player.set_rate(rate);
        self.ui.speed.set_label(&Self::rate_text(rate));
        if (rate - 1.0).abs() < f64::EPSILON {
            self.ui.speed.remove_css_class("accent");
        } else {
            self.ui.speed.add_css_class("accent");
        }
        self.notice(&if (rate - 1.0).abs() < f64::EPSILON {
            tr!("Normal speed")
        } else {
            Self::rate_text(rate)
        });
        self.fill_speed();
    }

    fn rate_step(&self, direction: i32) {
        let current = self.player.rate();
        let index = RATES.iter().position(|r| (r - current).abs() < 0.01).unwrap_or(3) as i32;
        let next = (index + direction).clamp(0, RATES.len() as i32 - 1) as usize;
        self.set_rate(RATES[next]);
    }

    fn fill_speed(&self) {
        let current = self.player.rate();
        let mut entries: Vec<MenuEntry> = RATES
            .iter()
            .map(|&rate| {
                let me = self.me.clone();
                let label = if (rate - 1.0).abs() < f64::EPSILON {
                    tr!("Normal")
                } else {
                    Self::rate_text(rate)
                };
                let run: Box<dyn Fn()> = Box::new(move || {
                    if let Some(app) = me.upgrade() {
                        app.set_rate(rate);
                    }
                });
                (label, (rate - current).abs() < 0.01, run)
            })
            .collect();
        let me = self.me.clone();
        entries.push((String::new(), false, Box::new(|| {})));
        entries.push((tr!("Back to normal"), false, Box::new(move || {
            if let Some(app) = me.upgrade() {
                app.set_rate(1.0);
            }
        })));
        self.ui.speed.set_popover(Some(&popover_list(&tr!("Speed"), entries)));
    }

    fn fill_tracks(&self) {
        let (audio, text) = self.player.tracks();
        let mut entries: Vec<MenuEntry> = Vec::new();
        let current_text = self.player.current_track("text");
        let me = self.me.clone();
        entries.push((tr!("Subtitles off"), text == 0 || current_text < 0, Box::new(move || {
            if let Some(app) = me.upgrade() {
                app.player.set_subtitles(false);
            }
        })));
        for i in 0..text {
            let name = self.player.track_name("text", i).unwrap_or_else(|| tr!("Subtitles {}", i + 1));
            let me = self.me.clone();
            entries.push((name, i == current_text, Box::new(move || {
                if let Some(app) = me.upgrade() {
                    app.player.set_subtitles(true);
                    app.player.set_track("text", i);
                    app.fill_tracks();
                }
            })));
        }
        let me = self.me.clone();
        entries.push((tr!("Load subtitles from a file …"), false, Box::new(move || {
            if let Some(app) = me.upgrade() {
                app.load_subtitles();
            }
        })));
        if audio > 1 {
            entries.push((String::new(), false, Box::new(|| {})));
            let current = self.player.current_track("audio");
            for i in 0..audio {
                let name = self.player.track_name("audio", i).unwrap_or_else(|| tr!("Audio track {}", i + 1));
                let me = self.me.clone();
                entries.push((name, i == current, Box::new(move || {
                    if let Some(app) = me.upgrade() {
                        app.player.set_track("audio", i);
                        app.fill_tracks();
                    }
                })));
            }
        }
        self.ui.tracks.set_popover(Some(&popover_list(&tr!("Subtitles and audio"), entries)));
    }

    fn load_subtitles(&self) {
        let me = self.me.clone();
        aco_common::open_files(
            &self.window,
            &tr!("Load subtitles"),
            &["application/x-subrip", "text/x-ssa", "text/vtt", "text/plain"],
            move |files| {
                if let (Some(app), Some(path)) = (me.upgrade(), files.first().and_then(|f| f.path())) {
                    app.player.set_external_subtitles(&path);
                }
            },
        );
    }

    fn fill_chapters(&self) {
        let chapters = self.player.chapters();
        self.ui.chapters.set_visible(chapters.len() > 1);
        self.ui.scale.clear_marks();
        let now = self.player.position().unwrap_or(0.0);
        let current = chapters.iter().rposition(|c| c.start <= now + 0.5).unwrap_or(0);
        let entries = chapters
            .iter()
            .enumerate()
            .map(|(i, chapter)| {
                self.ui.scale.add_mark(chapter.start, gtk::PositionType::Bottom, None);
                let title = if chapter.title.is_empty() {
                    tr!("Chapter {}", i + 1)
                } else {
                    chapter.title.clone()
                };
                let me = self.me.clone();
                let start = chapter.start;
                let run: Box<dyn Fn()> = Box::new(move || {
                    if let Some(app) = me.upgrade() {
                        app.player.seek(start);
                    }
                });
                (format!("{}   {}", format_time(chapter.start), title), i == current, run)
            })
            .collect();
        self.ui.chapters.set_popover(Some(&popover_list(&tr!("Chapters"), entries)));
    }

    fn fill_playlist(&self) {
        self.ui.playlist_list.remove_all();
        for source in self.playlist.borrow().iter() {
            let label = gtk::Label::builder()
                .label(source.title())
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::Middle)
                .margin_top(6)
                .margin_bottom(6)
                .build();
            self.ui.playlist_list.append(&label);
        }
        self.ui.playlist_toggle.set_visible(self.playlist.borrow().len() > 1);
    }

    fn select_in_playlist(&self, index: usize) {
        if let Some(row) = self.ui.playlist_list.row_at_index(index as i32) {
            self.ui.playlist_list.select_row(Some(&row));
        }
    }

    fn toggle_fullscreen(&self) {
        self.window.set_fullscreened(!self.window.is_fullscreen());
    }

    fn toggle_play(&self) {
        self.player.toggle();
        self.notice(if self.player.is_playing() { "▶" } else { "❚❚" });
    }

    // ---- dialogs ------------------------------------------------------------------------

    fn open_dialog(&self) {
        let me = self.me.clone();
        aco_common::open_files(&self.window, &tr!("Open video"), &["video/*"], move |files| {
            let Some(app) = me.upgrade() else { return };
            let list: Vec<Source> = files.iter().filter_map(Source::from_file).collect();
            match list.len() {
                0 => {}
                1 => app.open(list[0].clone()),
                _ => app.open_list(list, 0),
            }
        });
    }

    fn open_disc_dialog(&self) {
        let dialog = adw::AlertDialog::new(
            Some(&tr!("Play a DVD")),
            Some(&tr!("A disc in the drive, a disc image (.iso, .img) or a folder with VIDEO_TS.")),
        );
        dialog.add_response("cancel", &tr!("Cancel"));
        if Source::drive().is_some() {
            dialog.add_response("drive", &tr!("Disc in the drive"));
        }
        dialog.add_response("image", &tr!("Disc image …"));
        dialog.add_response("folder", &tr!("Folder …"));
        dialog.set_close_response("cancel");
        let me = self.me.clone();
        dialog.connect_response(None, move |_, response| {
            let Some(app) = me.upgrade() else { return };
            match response {
                "drive" => {
                    if let Some(drive) = Source::drive() {
                        app.open(drive);
                    }
                }
                "image" => {
                    let me = app.me.clone();
                    aco_common::open_files(
                        &app.window,
                        &tr!("Disc image"),
                        &["application/x-iso9660-image", "application/x-raw-disk-image", "application/x-cd-image"],
                        move |files| {
                            if let (Some(app), Some(path)) = (me.upgrade(), files.first().and_then(|f| f.path())) {
                                app.open(Source::Disc(path));
                            }
                        },
                    );
                }
                "folder" => {
                    let dialog = gtk::FileDialog::builder().title(tr!("DVD folder")).build();
                    let me = app.me.clone();
                    dialog.select_folder(Some(&app.window), gio::Cancellable::NONE, move |result| {
                        let (Some(app), Ok(folder)) = (me.upgrade(), result) else { return };
                        match folder.path().and_then(|p| Source::from_path(&p)) {
                            Some(source @ Source::Disc(_)) => app.open(source),
                            _ => aco_common::toast(&app.stack, &tr!("This folder contains no VIDEO_TS")),
                        }
                    });
                }
                _ => {}
            }
        });
        dialog.present(Some(&self.window));
    }

    fn open_url_dialog(&self) {
        let dialog = adw::AlertDialog::new(
            Some(&tr!("Open stream address")),
            Some(&tr!("An http or https address of a video or stream.")),
        );
        let entry = gtk::Entry::builder()
            .placeholder_text("https://")
            .activates_default(true)
            .input_purpose(gtk::InputPurpose::Url)
            .build();
        dialog.set_extra_child(Some(&entry));
        dialog.add_response("cancel", &tr!("Cancel"));
        dialog.add_response("open", &tr!("Play"));
        dialog.set_response_appearance("open", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("open"));
        dialog.set_close_response("cancel");
        let me = self.me.clone();
        dialog.connect_response(None, move |_, response| {
            if response != "open" {
                return;
            }
            let Some(app) = me.upgrade() else { return };
            match Source::from_text(&entry.text()) {
                Some(source) => app.open(source),
                None => aco_common::toast(&app.stack, &tr!("Use an address starting with http:// or https://")),
            }
        });
        dialog.present(Some(&self.window));
    }

    // ---- wiring -------------------------------------------------------------------------

    fn wire(&self) {
        let ui = &self.ui;
        let me = self.me.clone();
        let with = move |f: fn(&App)| {
            let me = me.clone();
            move || {
                if let Some(app) = me.upgrade() {
                    f(&app);
                }
            }
        };
        let on_click = |button: &gtk::Button, f: fn(&App)| {
            let run = with(f);
            button.connect_clicked(move |_| run());
        };
        on_click(&ui.play, |a| a.toggle_play());
        on_click(&ui.rewind, |a| a.seek_by(-10.0));
        on_click(&ui.forward, |a| a.seek_by(10.0));
        on_click(&ui.next, |a| a.step(1));
        on_click(&ui.fullscreen, |a| a.toggle_fullscreen());
        on_click(&ui.home, |a| a.go_home());
        on_click(&ui.restart, |a| {
            a.player.seek(0.0);
            a.ui.resume.set_reveal_child(false);
        });
        on_click(&ui.play_next, |a| a.step(1));
        on_click(&ui.cancel_next, |a| {
            a.next_cancelled.set(true);
            a.ui.up_next.set_reveal_child(false);
        });
        on_click(&ui.elapsed, |a| a.show_remaining.set(!a.show_remaining.get()));
        on_click(&self.home.open, |a| a.open_dialog());
        on_click(&self.home.open_disc, |a| a.open_disc_dialog());
        on_click(&self.home.open_url, |a| a.open_url_dialog());

        let me = self.me.clone();
        ui.volume.connect_value_changed(move |scale| {
            let Some(app) = me.upgrade() else { return };
            app.player.set_volume(scale.value());
            app.ui.volume_button.set_icon_name(match scale.value() {
                v if v <= 0.0 => "audio-volume-muted-symbolic",
                v if v < 0.5 => "audio-volume-low-symbolic",
                v if v <= 1.0 => "audio-volume-medium-symbolic",
                _ => "audio-volume-high-symbolic",
            });
        });
        let me = self.me.clone();
        ui.scale.connect_change_value(move |_, _, value| {
            if let Some(app) = me.upgrade() {
                // Skip the next progress update, so the knob does not jump back while dragging.
                app.dragging.set(true);
                app.player.seek(value);
            }
            glib::Propagation::Proceed
        });
        let me = self.me.clone();
        ui.playlist_toggle.connect_toggled(move |toggle| {
            if let Some(app) = me.upgrade() {
                app.ui.playlist.set_reveal_child(toggle.is_active());
                app.show_controls();
            }
        });
        let me = self.me.clone();
        ui.playlist_list.connect_row_activated(move |_, row| {
            if let Some(app) = me.upgrade() {
                app.start(row.index().max(0) as usize);
            }
        });

        let me = self.me.clone();
        glib::timeout_add_local(Duration::from_millis(250), move || match me.upgrade() {
            Some(app) => {
                app.tick();
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
        let me = self.me.clone();
        glib::timeout_add_seconds_local(10, move || match me.upgrade() {
            Some(app) => {
                app.remember();
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });

        // Mouse: movement shows the controls, a click pauses, a double click goes full screen.
        let motion = gtk::EventControllerMotion::new();
        let show = with(|a| a.show_controls());
        motion.connect_motion(move |_, _, _| show());
        ui.root.add_controller(motion);
        let click = gtk::GestureClick::new();
        let me = self.me.clone();
        click.connect_released(move |gesture, presses, _, _| {
            let Some(app) = me.upgrade() else { return };
            if presses == 2 {
                app.toggle_fullscreen();
            } else if presses == 1 {
                app.toggle_play();
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
        });
        ui.picture.add_controller(click);

        // Drop files (several make a playlist).
        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let me = self.me.clone();
        drop.connect_drop(move |_, value, _, _| {
            let (Some(app), Ok(list)) = (me.upgrade(), value.get::<gdk::FileList>()) else {
                return false;
            };
            let sources: Vec<Source> = list.files().iter().filter_map(Source::from_file).collect();
            match sources.len() {
                0 => return false,
                1 => app.open(sources[0].clone()),
                _ => app.open_list(sources, 0),
            }
            true
        });
        self.window.add_controller(drop);

        self.wire_keys();
        self.wire_actions();

        let me = self.me.clone();
        self.window.connect_close_request(move |_| {
            if let Some(app) = me.upgrade() {
                app.remember();
                app.player.stop();
                OPEN.with_borrow_mut(|open| open.retain(|other| !Rc::ptr_eq(other, &app)));
            }
            glib::Propagation::Proceed
        });
    }

    fn wire_keys(&self) {
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let me = self.me.clone();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let Some(app) = me.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if app.stack.visible_child_name().as_deref() != Some("video")
                || app.ui.busy()
                || modifiers.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK)
            {
                return glib::Propagation::Proceed;
            }
            let shift = modifiers.contains(gdk::ModifierType::SHIFT_MASK);
            let disc = app.current().is_some_and(|s| s.is_disc());
            match key {
                // DVD menus: arrows and Enter steer the disc, D opens its menu.
                gdk::Key::Up if disc => app.player.disc_command(DiscCommand::Up),
                gdk::Key::Down if disc => app.player.disc_command(DiscCommand::Down),
                gdk::Key::Left if disc && !shift => app.player.disc_command(DiscCommand::Left),
                gdk::Key::Right if disc && !shift => app.player.disc_command(DiscCommand::Right),
                gdk::Key::Return | gdk::Key::KP_Enter if disc => app.player.disc_command(DiscCommand::Activate),
                gdk::Key::d if disc => app.player.disc_command(DiscCommand::Menu),
                gdk::Key::space
                    if gtk::prelude::GtkWindowExt::focus(&app.window).is_some_and(|w| w.is::<gtk::Button>()) =>
                {
                    return glib::Propagation::Proceed;
                }
                gdk::Key::space | gdk::Key::k => app.toggle_play(),
                gdk::Key::Left | gdk::Key::j => app.seek_by(if shift { -60.0 } else { -10.0 }),
                gdk::Key::Right | gdk::Key::l => app.seek_by(if shift { 60.0 } else { 10.0 }),
                gdk::Key::Up => app.ui.volume.set_value(app.ui.volume.value() + 0.05),
                gdk::Key::Down => app.ui.volume.set_value(app.ui.volume.value() - 0.05),
                // Speed: keys that are plain keys on German and US keyboards.
                gdk::Key::minus | gdk::Key::KP_Subtract => app.rate_step(-1),
                gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => app.rate_step(1),
                gdk::Key::BackSpace => app.set_rate(1.0),
                gdk::Key::period => app.player.step_frame(),
                gdk::Key::f | gdk::Key::F11 => app.toggle_fullscreen(),
                gdk::Key::Escape if app.window.is_fullscreen() => app.window.set_fullscreened(false),
                gdk::Key::Escape => app.go_home(),
                gdk::Key::m => {
                    app.player.set_muted(!app.player.muted());
                    app.notice(&if app.player.muted() { tr!("Muted") } else { tr!("Sound on") });
                }
                gdk::Key::c => {
                    let (_, text) = app.player.tracks();
                    let on = text > 0 && app.player.current_track("text") < 0;
                    app.player.set_subtitles(on);
                    app.notice(&if on { tr!("Subtitles on") } else { tr!("Subtitles off") });
                }
                gdk::Key::n => app.step(1),
                gdk::Key::p => app.step(-1),
                gdk::Key::L => app.ui.playlist_toggle.set_active(!app.ui.playlist_toggle.is_active()),
                gdk::Key::Home => app.player.seek(0.0),
                _ => return glib::Propagation::Proceed,
            }
            app.show_controls();
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);
    }

    fn wire_actions(&self) {
        type Action = (&'static str, &'static [&'static str], fn(&App));
        let actions: [Action; 6] = [
            ("open", &["<Primary>o"], |a| a.open_dialog()),
            ("open-disc", &["<Primary>d"], |a| a.open_disc_dialog()),
            ("open-url", &["<Primary>l"], |a| a.open_url_dialog()),
            ("home", &[], |a| a.go_home()),
            ("preferences", &["<Primary>comma"], |a| a.preferences()),
            ("about", &[], |a| {
                adw::AboutDialog::builder()
                    .application_name(tr!("Video"))
                    .application_icon("video-x-generic")
                    .version(env!("CARGO_PKG_VERSION"))
                    .license_type(gtk::License::MitX11)
                    .website("https://github.com/Akademie-Olympia/aco-video")
                    .build()
                    .present(Some(&a.window));
            }),
        ];
        for (name, accels, run) in actions {
            let me = self.me.clone();
            aco_common::action(&self.gtk_app, &self.window, name, accels, move || {
                if let Some(app) = me.upgrade() {
                    run(&app);
                }
            });
        }
    }

    fn preferences(&self) {
        let me = self.me.clone();
        let appearance = crate::APPEARANCE.with(|a| a.get().cloned());
        prefs::show(&self.window, &self.settings, appearance.as_ref(), move || {
            if let Some(app) = me.upgrade() {
                let size = app.settings.borrow().subtitle_size;
                app.player.set_subtitle_font(&format!("Sans {size}"));
            }
        });
    }
}
