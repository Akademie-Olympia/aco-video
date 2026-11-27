# ACO Video (`aco-video`)

A calm video player: GStreamer plays practically every format (with gst-libav) and hands frames to GTK through gtk4paintablesink. Floating controls that fade while playing, subtitles (embedded, or a .srt/.ass next to the file), audio tracks, and long videos continue where they stopped. The player buttons and arrow keys skip 10 seconds.

Native app in Rust with GTK 4 and libadwaita: it follows the ACO theme (profile, light/dark, accent) through
aco-gtk4 without code of its own, starts on demand and keeps nothing in the background. Shared parts (app start,
dialogs, the GStreamer player) come from [aco-common](https://github.com/Akademie-Olympia/aco-common).
Part of the [ACO media tools](https://github.com/Akademie-Olympia/aco-media-tools).

```bash
aco-video [FILE…]                 # open files, or start empty
cargo build --release          # needs gtk4 and libadwaita (the normal Arch packages)
```

Package: `aco-arch-dotfiles-video` (`packaging/arch/PKGBUILD`, built from source with cargo following the Arch Rust
package guidelines). [MIT licence](LICENSE).
