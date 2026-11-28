# ACO Video (`aco-video`)

A calm video player in the style of streaming services. GStreamer plays practically every format (with gst-libav)
and hands frames to GTK through gtk4paintablesink.

- **Start page**: open a file, a DVD or a stream address; *Continue watching* shows started videos with their
  progress (history in `~/.local/state/aco/video/history`, only local files and discs longer than two minutes).
- **Player**: controls float over the picture and fade while playing; chapter marks on the progress bar;
  *Continuing at …* with *Start over* for videos stopped halfway; the next file of the folder plays after a short
  countdown (*Up next*), the playlist shows the folder in natural order (Episode 2 before Episode 10).
- **Speed** 0.25× – 3× with the pitch kept; the speed carries over to the next title, *Back to normal* (or
  Backspace) resets it.
- **Tracks**: audio and subtitle tracks, subtitles from the file or a `.srt`/`.ass`/`.vtt` next to it, or loaded
  by hand; subtitle size in the preferences.
- **DVDs**: drive (`/dev/sr0`), disc image (`.iso`, `.img`) or a folder with `VIDEO_TS`; menus with the arrow keys
  and Enter, `D` opens the disc menu. Encrypted discs need `libdvdcss`.
- **Streams**: http(s), HLS and other addresses GStreamer understands.
- **Appearance**: follows the ACO theme; own transparency and CSS in the preferences
  (`~/.config/aco/apps/aco-video.conf`).
- **Languages**: English, German (`po/de.po`); more catalogs in `~/.local/share/aco/locale/<lang>/aco-video.po`.

| Keys | |
|---|---|
| Space, K | play / pause |
| ← → (J, L) | 10 s back / forward, with Shift 60 s |
| ↑ ↓ | volume |
| − + (also = and the keypad) | slower / faster; Backspace: normal speed |
| . | one frame forward |
| F, F11 | fullscreen; Esc leaves it, or goes to the start page |
| M, C | mute, subtitles on/off |
| N, P | next / previous in the playlist; Shift+L shows it |
| Home | back to the beginning |
| Ctrl+O, Ctrl+D, Ctrl+L | open file, DVD, stream address |

Native app in Rust with GTK 4 and libadwaita: it starts on demand and keeps nothing in the background; the video
output is released when you go back to the start page. Shared parts (app start, appearance, translations, the
GStreamer player) come from [aco-common](https://github.com/Akademie-Olympia/aco-common).
Part of the [ACO media tools](https://github.com/Akademie-Olympia/aco-media-tools).

```bash
aco-video [FILE|FOLDER|ISO|URL…]   # open files, a DVD or a stream, or start with the start page
cargo build --release              # needs gtk4, libadwaita and GStreamer (the normal Arch packages)
```

Package: `aco-arch-dotfiles-video` (`packaging/arch/PKGBUILD`, built from source with cargo following the Arch Rust
package guidelines). [MIT licence](LICENSE).
