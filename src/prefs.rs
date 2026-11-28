//! Settings (~/.config/aco-video/settings.ini) and the preferences dialog.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use aco_common::tr;
use gtk::glib;

#[derive(Clone, Debug)]
pub struct Settings {
    /// Continue long videos where they were stopped.
    pub resume: bool,
    /// Play the next video of the folder or playlist automatically.
    pub autoplay: bool,
    /// Subtitle size in points.
    pub subtitle_size: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { resume: true, autoplay: true, subtitle_size: 26 }
    }
}

const GROUP: &str = "video";

fn path() -> PathBuf {
    glib::user_config_dir().join("aco-video").join("settings.ini")
}

impl Settings {
    pub fn load() -> Self {
        let mut settings = Self::default();
        let file = glib::KeyFile::new();
        if file.load_from_file(path(), glib::KeyFileFlags::NONE).is_ok() {
            if let Ok(v) = file.boolean(GROUP, "resume") {
                settings.resume = v;
            }
            if let Ok(v) = file.boolean(GROUP, "autoplay") {
                settings.autoplay = v;
            }
            if let Ok(v) = file.integer(GROUP, "subtitle-size") {
                settings.subtitle_size = v.clamp(12, 72);
            }
        }
        settings
    }

    fn save(&self) {
        let file = glib::KeyFile::new();
        file.set_boolean(GROUP, "resume", self.resume);
        file.set_boolean(GROUP, "autoplay", self.autoplay);
        file.set_integer(GROUP, "subtitle-size", self.subtitle_size);
        let path = path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = file.save_to_file(path);
    }
}

pub type Shared = Rc<RefCell<Settings>>;

/// The preferences dialog; `changed` runs after every change.
pub fn show(
    parent: &impl IsA<gtk::Widget>,
    settings: &Shared,
    appearance: Option<&Rc<aco_common::appearance::Appearance>>,
    changed: impl Fn() + 'static,
) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title(&tr!("Preferences"));
    let page = adw::PreferencesPage::builder()
        .title(tr!("Playback"))
        .icon_name("media-playback-start-symbolic")
        .build();
    let group = adw::PreferencesGroup::new();
    let current = settings.borrow().clone();
    let resume = adw::SwitchRow::builder()
        .title(tr!("Continue where I stopped"))
        .subtitle(tr!("Videos longer than two minutes start at the last position"))
        .active(current.resume)
        .build();
    let autoplay = adw::SwitchRow::builder()
        .title(tr!("Play the next video automatically"))
        .subtitle(tr!("Next file of the folder or playlist, after a short countdown"))
        .active(current.autoplay)
        .build();
    let size = adw::SpinRow::builder()
        .title(tr!("Subtitle size"))
        .adjustment(&gtk::Adjustment::new(current.subtitle_size as f64, 12.0, 72.0, 2.0, 6.0, 0.0))
        .build();
    group.add(&resume);
    group.add(&autoplay);
    group.add(&size);
    page.add(&group);
    dialog.add(&page);
    if let Some(appearance) = appearance {
        dialog.add(&appearance.page());
    }

    let changed = Rc::new(changed);
    let update = {
        let settings = settings.clone();
        move |change: &dyn Fn(&mut Settings)| {
            change(&mut settings.borrow_mut());
            settings.borrow().save();
        }
    };
    let update = Rc::new(update);
    {
        let (update, changed) = (update.clone(), changed.clone());
        resume.connect_active_notify(move |row| {
            let on = row.is_active();
            update(&|s| s.resume = on);
            changed();
        });
    }
    {
        let (update, changed) = (update.clone(), changed.clone());
        autoplay.connect_active_notify(move |row| {
            let on = row.is_active();
            update(&|s| s.autoplay = on);
            changed();
        });
    }
    size.connect_value_notify(move |row| {
        let value = row.value() as i32;
        update(&|s| s.subtitle_size = value);
        changed();
    });
    dialog.present(Some(parent));
}
