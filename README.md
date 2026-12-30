<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="Deckprep app icon">
</p>

<h1 align="center">Deckprep</h1>

<p align="center">
  <a href="https://github.com/wesseleon/deckprep/releases/latest"><img src="https://img.shields.io/badge/Download_for_macOS-000000?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS"></a>
  <a href="https://github.com/wesseleon/deckprep/releases/latest"><img src="https://img.shields.io/badge/Download_for_Windows-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMS40djExLjRIMHpNMTIuNiAwSDI0djExLjRIMTIuNnpNMCAxMi42aDExLjRWMjRIMHpNMTIuNiAxMi42SDI0VjI0SDEyLjZ6Ii8%2BPC9zdmc%2B" alt="Download for Windows"></a>
  <a href="https://github.com/wesseleon/deckprep/releases/latest"><img src="https://img.shields.io/badge/Download_for_Linux-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux"></a>
</p>

Get your music ready for Pioneer CDJs and XDJs without rekordbox. Open a USB stick or a music folder; Deckprep shows which tracks are ready for the players and which still need work, fills in BPM, key (Camelot), covers and details, lets you check and change everything, and then writes a stick the players read: waveforms, beat grids, BPM and key included.

Runs on macOS, Windows and Linux, in light and dark, with the look of each system.

## What it does

- **Reads a stick as it is.** Tracks rekordbox already exported stay as they are, with their cue points and waveforms. New or changed files are marked *Needs processing*.
- **Analysis.** BPM, beat grid, key and loudness are worked out on your computer (no AI, no upload). Waveforms are written in the formats the players show: preview, scrolling and colour.
- **Details and covers.** Matches come from Deezer and Apple Music (no account needed). Spotify and SoundCloud playlists can be imported to match your files to the right releases.
- **One file format.** Optionally converts everything to FLAC, AIFF, WAV or MP3 at a bit depth and sample rate you choose. MP3 and AAC files are left alone unless you ask, since converting them only makes them bigger.
- **Review first.** Every change shows the old value next to it; nothing is written until you press Apply. The stick's previous library is backed up in `PIONEER/DECKPREP/`.
- **Save location.** Write to the open stick, or copy everything to another folder or stick.
- **Optional AI.** With your own Anthropic API key, *Fix Names* asks Claude to split messy file names into artist, title and mix. Only names and tags are sent.

## Install

Download the latest release for your system from the Releases page.

- **macOS:** The app is not notarised (that needs a paid Apple developer account). Open it the first time with right-click → Open. Later updates install from inside the app.
- **Windows:** Run the installer. SmartScreen may ask you to confirm the first time.
- **Linux:** Use the AppImage, `.deb` or `.rpm`.

The app checks GitHub for new versions when it starts (you can turn that off in Settings → Updates) and installs them when you say so. Updates are signed; the app refuses any that aren't.

## Player support

| Format | CDJ-2000NXS and older | CDJ-2000NXS2, CDJ-3000, XDJ-1000MK2 and newer |
|---|---|---|
| MP3, AAC, WAV, AIFF | yes | yes |
| FLAC, ALAC | no | yes |
| Sample rates | up to 48 kHz | up to 96 kHz |

Files that are really AAC but named `.flac` (common with downloads) are found and renamed, because players refuse them.

## Limitations

- New tracks get the preview, detail and colour waveforms, but not the 3-band waveform that the CDJ-3000 can show. Tracks rekordbox analysed keep theirs.
- The newer `exportLibrary.db` (OneLibrary) is not written. By default it is moved into the backup so newer players read the `export.pdb` this app writes. Turn this off in Settings if you prefer.
- Tested by reading the result back with independent parsers. Testing on more player models and firmware is welcome; please report what you find.

## Building

Needs Rust (stable), Node 22 and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. On Linux also `libdbus-1-dev`.

```bash
npm ci
npm run tauri dev
```

The engine has a command-line tool too:

```bash
cargo run --release -p deckprep-core --bin deckprep-cli -- scan /Volumes/STICK
```

```bash
cargo run --release -p deckprep-core --bin deckprep-cli -- export /Volumes/STICK --format flac --bits 16 --rate 44100
```

Run the tests with `cargo test --workspace`.

## Releasing

1. Make an update signing key once, and keep the private key secret:

   ```bash
   npx tauri signer generate -w ~/.tauri/deckprep.key
   ```

2. Put the public key in `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`. Forks: replace `wesseleon` in the updater endpoint and in `src/config.ts` with your own GitHub user or organisation.
3. Add the repository secrets `TAURI_SIGNING_PRIVATE_KEY` (the key file's contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Raise the version in `src-tauri/tauri.conf.json` and `package.json`, then push a tag such as `v0.2.0`. The Release workflow builds every platform and opens a draft release with `latest.json`; publish it and installed apps will offer the update.

## Credits and licences

Deckprep is MIT-licensed. It builds on:

- [cdj-export](https://crates.io/crates/cdj-export) (MIT), vendored in `crates/cdj-export` with changes, for the Pioneer library and analysis files;
- [beatgrid](https://crates.io/crates/beatgrid) (MIT) for tempo, beat grid and key;
- [Symphonia](https://github.com/pdeljanov/Symphonia), [lofty](https://github.com/Serial-ATA/lofty-rs), [flacenc](https://github.com/yotarok/flacenc-rs), [rubato](https://github.com/HEnquist/rubato) and [hound](https://github.com/ruuda/hound);
- [LAME](https://lame.sourceforge.io) for MP3 encoding, under the LGPL. It is linked statically; because this project's full source is public, you can rebuild the app against a changed LAME, as the LGPL requires.

Pioneer, CDJ, XDJ and rekordbox are trademarks of AlphaTheta Corporation. This project is not affiliated with them.
