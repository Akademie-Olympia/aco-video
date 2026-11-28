//! ACO Video: a video player for the ACO desktop.
//!
//! GStreamer plays the file (gst-libav covers practically every format), DVDs
//! (disc, disc image, VIDEO_TS folder) and network streams, and hands frames
//! to GTK through gtk4paintablesink. The start page continues where you
//! stopped; while playing, the controls float over the picture and fade out.

mod app;
mod controls;
mod history;
mod home;
mod prefs;
mod source;

use std::cell::OnceCell;
use std::rc::Rc;

use aco_common::tr;
use adw::prelude::*;
use gtk::glib;

const CSS: &str = "
.video-view { background: black; }
.video-header { background: none; box-shadow: none; color: white; }
.video-top { background: linear-gradient(to bottom, alpha(black, 0.7), alpha(black, 0)); padding-bottom: 40px; }
.video-bottom { background: linear-gradient(to top, alpha(black, 0.8), alpha(black, 0)); padding: 48px 18px 10px 18px; color: white; }
.video-top button, .video-bottom button, .video-bottom menubutton > button { color: white; }
.video-title { font-weight: 700; }
.video-subtitle { opacity: 0.75; }
.video-bottom scale trough { min-height: 4px; border-radius: 2px; background: alpha(white, 0.25); }
.video-bottom scale highlight { background: @accent_bg_color; border-radius: 2px; }
.video-bottom scale marks indicator { color: alpha(white, 0.8); min-height: 4px; }
.video-play { min-width: 40px; min-height: 40px; }
.video-notice { background: alpha(black, 0.55); color: white; border-radius: 16px; padding: 14px 24px; font-size: 22px; font-weight: 700; }
.video-card { background: alpha(#141416, 0.9); color: white; border-radius: 16px; padding: 14px 16px; }
.video-playlist { background: alpha(#101012, 0.92); color: white; }
.continue-card { padding: 12px; }
menubutton.accent > button { color: @accent_color; }
";

thread_local! {
    /// System theme or the app's own style ("Appearance" in the preferences).
    pub static APPEARANCE: OnceCell<Rc<aco_common::appearance::Appearance>> = const { OnceCell::new() };
}

fn main() -> glib::ExitCode {
    aco_common::i18n::init("aco-video", &[("de", include_str!("../po/de.po"))]);
    aco_common::run("org.aco.Video", false, |gtk_app, files| {
        aco_common::style(CSS);
        APPEARANCE.with(|a| {
            a.get_or_init(|| aco_common::appearance::Appearance::init("aco-video"));
        });
        match app::App::build(gtk_app) {
            Ok(app) => {
                let sources: Vec<source::Source> = files.iter().filter_map(source::Source::from_file).collect();
                match sources.len() {
                    0 => {}
                    1 => app.open(sources[0].clone()),
                    _ => app.open_list(sources, 0),
                }
                app.window.present();
            }
            Err(e) => aco_common::fatal(gtk_app, &tr!("Video cannot play"), &e),
        }
    })
}
