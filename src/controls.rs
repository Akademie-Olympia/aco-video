//! The playing view: the picture, a top bar (back, title, playlist, menu) and
//! bottom controls over soft gradients that fade out while playing, a centre
//! notice (speed, pause), the "resumed" and "up next" cards and the playlist.

use adw::prelude::*;
use aco_common::tr;

pub struct Controls {
    pub root: gtk::Overlay,
    pub picture: gtk::Picture,
    pub top: gtk::Revealer,
    pub bottom: gtk::Revealer,
    pub home: gtk::Button,
    pub title: gtk::Label,
    pub subtitle: gtk::Label,
    pub menu: gtk::MenuButton,
    pub playlist_toggle: gtk::ToggleButton,
    pub play: gtk::Button,
    pub rewind: gtk::Button,
    pub forward: gtk::Button,
    pub next: gtk::Button,
    pub scale: gtk::Scale,
    pub elapsed: gtk::Button,
    pub length: gtk::Label,
    pub volume: gtk::Scale,
    pub volume_button: gtk::MenuButton,
    pub speed: gtk::MenuButton,
    pub tracks: gtk::MenuButton,
    pub chapters: gtk::MenuButton,
    pub fullscreen: gtk::Button,
    pub notice: gtk::Revealer,
    pub notice_label: gtk::Label,
    pub resume: gtk::Revealer,
    pub resume_label: gtk::Label,
    pub restart: gtk::Button,
    pub up_next: gtk::Revealer,
    pub up_next_title: gtk::Label,
    pub up_next_time: gtk::Label,
    pub play_next: gtk::Button,
    pub cancel_next: gtk::Button,
    pub playlist: gtk::Revealer,
    pub playlist_list: gtk::ListBox,
}

fn button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = aco_common::icon_button(icon, tooltip);
    button.add_css_class("flat");
    button
}

fn card(child: &impl IsA<gtk::Widget>, halign: gtk::Align) -> gtk::Revealer {
    let frame = gtk::Box::builder().css_classes(["video-card"]).build();
    frame.append(child);
    gtk::Revealer::builder()
        .child(&frame)
        .transition_type(gtk::RevealerTransitionType::Crossfade)
        .halign(halign)
        .valign(gtk::Align::End)
        .margin_bottom(118)
        .margin_start(24)
        .margin_end(24)
        .build()
}

impl Controls {
    pub fn new(menu_model: &gtk::gio::MenuModel) -> Self {
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Contain)
            .hexpand(true)
            .vexpand(true)
            .css_classes(["video-view"])
            .build();

        // Top: back to the start page, title, playlist, menu (also the window's drag area).
        let home = button("go-previous-symbolic", &tr!("Back to the start page (Esc)"));
        let title = gtk::Label::builder()
            .xalign(0.5)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .css_classes(["video-title"])
            .build();
        let subtitle = gtk::Label::builder()
            .xalign(0.5)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["video-subtitle", "caption"])
            .build();
        let titles = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .build();
        titles.append(&title);
        titles.append(&subtitle);
        let playlist_toggle = gtk::ToggleButton::builder()
            .icon_name("view-list-symbolic")
            .tooltip_text(tr!("Playlist (L)"))
            .css_classes(["flat"])
            .build();
        let menu = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(menu_model)
            .tooltip_text(tr!("Menu"))
            .css_classes(["flat"])
            .build();
        let header = adw::HeaderBar::builder()
            .css_classes(["video-header"])
            .title_widget(&titles)
            .build();
        header.pack_start(&home);
        header.pack_end(&menu);
        header.pack_end(&playlist_toggle);
        let top_box = gtk::Box::builder().css_classes(["video-top"]).build();
        header.set_hexpand(true);
        top_box.append(&header);
        let top = gtk::Revealer::builder()
            .child(&top_box)
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .valign(gtk::Align::Start)
            .reveal_child(true)
            .build();

        // Bottom: progress with chapter marks, then the transport row.
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1.0);
        scale.set_hexpand(true);
        scale.add_css_class("video-progress");
        let elapsed = gtk::Button::builder()
            .label("0:00")
            .css_classes(["flat", "numeric", "caption"])
            .tooltip_text(tr!("Show elapsed or remaining time"))
            .build();
        let length = gtk::Label::builder()
            .label("0:00")
            .css_classes(["numeric", "caption"])
            .build();
        let progress_row = gtk::Box::builder().spacing(8).build();
        progress_row.append(&elapsed);
        progress_row.append(&scale);
        progress_row.append(&length);

        let play = button("media-playback-start-symbolic", &tr!("Play / pause (Space)"));
        play.add_css_class("video-play");
        let rewind = button("media-seek-backward-symbolic", &tr!("10 seconds back (←)"));
        let forward = button("media-seek-forward-symbolic", &tr!("10 seconds forward (→)"));
        let next = button("media-skip-forward-symbolic", &tr!("Next video (N)"));
        let volume = gtk::Scale::with_range(gtk::Orientation::Vertical, 0.0, 1.5, 0.02);
        volume.set_inverted(true);
        volume.set_size_request(-1, 150);
        volume.set_value(1.0);
        volume.add_mark(1.0, gtk::PositionType::Right, Some("100 %"));
        let volume_button = gtk::MenuButton::builder()
            .icon_name("audio-volume-high-symbolic")
            .tooltip_text(tr!("Volume (↑ ↓, M mutes)"))
            .popover(&gtk::Popover::builder().child(&volume).build())
            .css_classes(["flat"])
            .build();
        let speed = gtk::MenuButton::builder()
            .label("1×")
            .tooltip_text(tr!("Speed (− slower, + faster, Backspace normal)"))
            .css_classes(["flat", "numeric"])
            .build();
        let tracks = gtk::MenuButton::builder()
            .icon_name("media-view-subtitles-symbolic")
            .tooltip_text(tr!("Subtitles and audio"))
            .css_classes(["flat"])
            .build();
        let chapters = gtk::MenuButton::builder()
            .icon_name("view-paged-symbolic")
            .tooltip_text(tr!("Chapters"))
            .css_classes(["flat"])
            .visible(false)
            .build();
        let fullscreen = button("view-fullscreen-symbolic", &tr!("Full screen (F)"));
        let left = gtk::Box::builder().spacing(4).hexpand(true).build();
        for widget in [rewind.upcast_ref::<gtk::Widget>(), play.upcast_ref(), forward.upcast_ref(), next.upcast_ref(), volume_button.upcast_ref()] {
            left.append(widget);
        }
        let right = gtk::Box::builder().spacing(4).build();
        for widget in [speed.upcast_ref::<gtk::Widget>(), tracks.upcast_ref(), chapters.upcast_ref(), fullscreen.upcast_ref()] {
            right.append(widget);
        }
        let transport = gtk::Box::builder().spacing(8).build();
        transport.append(&left);
        transport.append(&right);
        let bottom_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .css_classes(["video-bottom"])
            .build();
        bottom_box.append(&progress_row);
        bottom_box.append(&transport);
        let bottom = gtk::Revealer::builder()
            .child(&bottom_box)
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .valign(gtk::Align::End)
            .reveal_child(true)
            .build();

        // Centre notice ("1.5×", "Paused", …).
        let notice_label = gtk::Label::builder().css_classes(["video-notice"]).build();
        let notice = gtk::Revealer::builder()
            .child(&notice_label)
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .can_target(false)
            .build();

        // "Resumed at 12:34 – Start over".
        let resume_label = gtk::Label::new(None);
        let restart = gtk::Button::builder().label(tr!("Start over")).css_classes(["pill"]).build();
        let resume_box = gtk::Box::builder().spacing(14).build();
        resume_box.append(&resume_label);
        resume_box.append(&restart);
        let resume = card(&resume_box, gtk::Align::Start);

        // "Up next".
        let up_next_title = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .max_width_chars(36)
            .css_classes(["heading"])
            .build();
        let up_next_time = gtk::Label::builder().xalign(0.0).css_classes(["caption", "dim-label"]).build();
        let play_next = gtk::Button::builder().label(tr!("Play now")).css_classes(["pill", "suggested-action"]).build();
        let cancel_next = gtk::Button::builder().label(tr!("Cancel")).css_classes(["pill"]).build();
        let next_text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
        let heading = gtk::Label::builder().label(tr!("Up next")).xalign(0.0).css_classes(["caption"]).build();
        next_text.append(&heading);
        next_text.append(&up_next_title);
        next_text.append(&up_next_time);
        let next_box = gtk::Box::builder().spacing(14).build();
        next_box.append(&next_text);
        next_box.append(&play_next);
        next_box.append(&cancel_next);
        let up_next = card(&next_box, gtk::Align::End);

        // Playlist on the right.
        let playlist_list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .css_classes(["navigation-sidebar"])
            .build();
        let playlist_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&playlist_list)
            .width_request(300)
            .vexpand(true)
            .build();
        let playlist_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["video-playlist"])
            .build();
        let playlist_title = gtk::Label::builder()
            .label(tr!("Playlist"))
            .xalign(0.0)
            .css_classes(["heading"])
            .margin_top(64)
            .margin_start(14)
            .margin_bottom(6)
            .build();
        playlist_box.append(&playlist_title);
        playlist_box.append(&playlist_scroll);
        let playlist = gtk::Revealer::builder()
            .child(&playlist_box)
            .transition_type(gtk::RevealerTransitionType::SlideLeft)
            .halign(gtk::Align::End)
            .build();

        let root = gtk::Overlay::builder().child(&picture).css_classes(["video-view"]).build();
        for layer in [notice.upcast_ref::<gtk::Widget>(), resume.upcast_ref(), up_next.upcast_ref(), bottom.upcast_ref(), top.upcast_ref(), playlist.upcast_ref()] {
            root.add_overlay(layer);
        }

        Self {
            root, picture, top, bottom, home, title, subtitle, menu, playlist_toggle, play, rewind,
            forward, next, scale, elapsed, length, volume, volume_button, speed, tracks, chapters,
            fullscreen, notice, notice_label, resume, resume_label, restart, up_next, up_next_title,
            up_next_time, play_next, cancel_next, playlist, playlist_list,
        }
    }

    /// Whether a popover or the playlist is open (then the controls stay).
    pub fn busy(&self) -> bool {
        [&self.volume_button, &self.speed, &self.tracks, &self.chapters, &self.menu]
            .iter()
            .any(|b| b.is_active())
            || self.playlist.reveals_child()
    }
}

/// One popover entry: label, whether it is the active one, what it does.
pub type MenuEntry = (String, bool, Box<dyn Fn()>);

/// A popover list: title, then entries with a check mark on the active one.
pub fn popover_list(title: &str, entries: Vec<MenuEntry>) -> gtk::Popover {
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
    if !title.is_empty() {
        column.append(
            &gtk::Label::builder()
                .label(title)
                .xalign(0.0)
                .css_classes(["heading"])
                .margin_top(4)
                .margin_start(6)
                .margin_bottom(4)
                .build(),
        );
    }
    let popover = gtk::Popover::new();
    for (label, active, run) in entries {
        if label.is_empty() {
            column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            continue;
        }
        let row = gtk::Box::builder().spacing(8).build();
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.set_opacity(if active { 1.0 } else { 0.0 });
        row.append(&check);
        row.append(&gtk::Label::builder().label(&label).xalign(0.0).build());
        let entry = gtk::Button::builder().css_classes(["flat"]).child(&row).build();
        let weak = popover.downgrade();
        entry.connect_clicked(move |_| {
            run();
            if let Some(p) = weak.upgrade() {
                p.popdown();
            }
        });
        column.append(&entry);
    }
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(420)
        .child(&column)
        .build();
    popover.set_child(Some(&scroll));
    popover
}
