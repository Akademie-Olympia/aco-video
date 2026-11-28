//! The start page: "Continue watching" cards and ways to open something.

use adw::prelude::*;
use aco_common::{format_time, tr};

use crate::history::Entry;

pub struct Home {
    pub root: adw::ToolbarView,
    pub header: adw::HeaderBar,
    cards: gtk::FlowBox,
    recent: gtk::Box,
    pub open: gtk::Button,
    pub open_disc: gtk::Button,
    pub open_url: gtk::Button,
}

impl Home {
    pub fn new() -> Self {
        let open = gtk::Button::builder()
            .label(tr!("Open video …"))
            .css_classes(["pill", "suggested-action"])
            .build();
        let open_disc = gtk::Button::builder()
            .label(tr!("Play DVD or disc image …"))
            .css_classes(["pill"])
            .build();
        let open_url = gtk::Button::builder()
            .label(tr!("Open stream address …"))
            .css_classes(["pill"])
            .build();
        let buttons = gtk::Box::builder()
            .spacing(10)
            .halign(gtk::Align::Center)
            .build();
        buttons.append(&open);
        buttons.append(&open_disc);
        buttons.append(&open_url);

        let title = gtk::Label::builder()
            .label(tr!("Continue watching"))
            .xalign(0.0)
            .css_classes(["title-3"])
            .build();
        let cards = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .homogeneous(true)
            .min_children_per_line(1)
            .max_children_per_line(4)
            .column_spacing(12)
            .row_spacing(12)
            .build();
        let recent = gtk::Box::new(gtk::Orientation::Vertical, 12);
        recent.append(&title);
        recent.append(&cards);

        let empty = adw::StatusPage::builder()
            .icon_name("video-x-generic-symbolic")
            .title(tr!("Video"))
            .description(tr!("Drop a video here, or open a file, a DVD or a stream."))
            .build();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_margin_top(24);
        content.set_margin_bottom(24);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.append(&empty);
        content.append(&buttons);
        content.append(&recent);
        let clamp = adw::Clamp::builder().maximum_size(980).child(&content).build();
        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .vexpand(true)
            .build();

        let header = adw::HeaderBar::new();
        let root = adw::ToolbarView::new();
        root.add_top_bar(&header);
        root.set_content(Some(&scrolled));
        Self { root, header, cards, recent, open, open_disc, open_url }
    }

    /// Show `entries` as cards; `play` gets the URI of a clicked card.
    pub fn fill(&self, entries: &[Entry], play: impl Fn(String) + Clone + 'static) {
        self.cards.remove_all();
        self.recent.set_visible(!entries.is_empty());
        for entry in entries {
            let card = gtk::Button::builder().css_classes(["card", "continue-card"]).build();
            let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
            let icon = gtk::Image::from_icon_name(if entry.uri.starts_with("dvd://") {
                "media-optical-symbolic"
            } else {
                "video-x-generic-symbolic"
            });
            icon.set_pixel_size(40);
            icon.add_css_class("dim-label");
            let name = gtk::Label::builder()
                .label(&entry.title)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::Middle)
                .css_classes(["heading"])
                .build();
            let left = tr!("{} left", format_time(entry.length - entry.position));
            let info = gtk::Label::builder()
                .label(left)
                .xalign(0.0)
                .css_classes(["caption", "dim-label"])
                .build();
            let progress = gtk::ProgressBar::builder().fraction(entry.progress()).build();
            column.append(&icon);
            column.append(&name);
            column.append(&progress);
            column.append(&info);
            card.set_child(Some(&column));
            let (play, uri) = (play.clone(), entry.uri.clone());
            card.connect_clicked(move |_| play(uri.clone()));
            self.cards.append(&card);
        }
    }
}
