<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="Deckprep app icon">
</p>

<h1 align="center">Deckprep</h1>

<p align="center">
  <a href="https://github.com/wesseleon/deckprep/releases/latest"><img src="https://img.shields.io/badge/Download_for_macOS-000000?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS"></a>
  <a href="https://github.com/wesseleon/deckprep/releases/latest"><img src="https://img.shields.io/badge/Download_for_Windows-0078D4?style=for-the-badge&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMS40djExLjRIMHpNMTIuNiAwSDI0djExLjRIMTIuNlpNMCAxMi42aDExLjRWMjRIMHpNMTIuNiAxMi42SDI0VjI0SDEyLjZ6Ii8%2BPC9zdmc%2B" alt="Download for Windows"></a>
  <a href="https://github.com/wesseleon/deckprep/releases/latest"><img src="https://img.shields.io/badge/Download_for_Linux-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux"></a>
</p>

Get your music ready for Pioneer CDJs and XDJs without rekordbox. Open a USB stick or a music folder; Deckprep shows which tracks are ready for the players and which still need work, fills in BPM, key (Camelot), covers and details, lets you check and change everything, and then writes a stick the players read: waveforms, beat grids, BPM and key included.

Runs on macOS, Windows and Linux, in light and dark, with the look of each system.

![Deckprep with a real stick: the track list and the inspector](docs/screenshots/library.png)

## What it does

- **Reads a stick as it is.** Tracks rekordbox already exported stay as they are, with their cue points and waveforms. New or changed files are marked *Needs processing*.
- **Analysis.** BPM, beat grid, key, energy (1–10) and loudness are worked out on your computer. Waveforms are written in the formats the players show: preview, scrolling, colour, and the CDJ-3000's 3-band waveform (bass, mids and highs). The inspector shows the 3-band waveform with the hot cues; click it to play from there.
- **Loudness meter.** Each track's loudness (LUFS) and peak, set against the rest of the stick, with a hint such as "3 dB louder than most of this stick: turn the gain down a little".
- **Quality check.** A score, the files by sound quality and a tile per kind of problem (click one to see only those). Finds "lossless" files made from MP3s (the highs stop at about 16 kHz), low-bitrate files, clipping, mono or a silent channel, long silence at the start or end, and sample rates older players can't play. Each gets a plain reason in the inspector and under *Quality Check* in the sidebar.
  ![The quality check: a score, the files by sound quality and a tile per kind of problem, with the quality card in the inspector](docs/screenshots/quality-check.png)
- **Favourites.** Click the heart on a track. On the stick it gets five stars and goes into a *Favourites* playlist, so you find it on Pioneer and Engine DJ players. Favourites are read back from the stick next time.
- **Stats.** Genres, a Camelot key wheel, BPM and energy spread, loudness, formats, sample rates and eras for the stick or folder, plus a library health score with one-click fixes.
- **Clean up names.** Evens out genre spellings ("deep-house", "Deep House ") and artist names ("KINGS OF TOMORROW", "ft." and "feat."). Changes show up for review like any other.
- **Import from rekordbox, Traktor and Serato.** Choose File → Import (or + next to Playlists), then *DJ App*. Deckprep finds Traktor's `collection.nml` and Serato's `_Serato_` folder on its own; for rekordbox, export its collection as XML first. Missing tags, hot cues, five-star ratings (as favourites) and playlists come across, for review before Apply.
- **Play a set.** Right-click a playlist and choose *Play Set*: its tracks play in order, each from its first cue.
- **Mix points.** Between every two tracks of a set, Deckprep finds where B comes in, where the bass swaps and where A leaves, on 8-, 16- and 32-bar phrases from the beat grid and each track's bass and energy. Choose *Blend* (32 bars), *Rolling* (16 bars with a bass swap) or *Drop Swap* (a cut on the phrase); it suggests one from the keys and tempos. Drum & bass goes drop to drop, with a double drop if you like, and half or double time is matched (87 into 174).
- **DJ Tutor.** Open a handover in a set for the moves, step by step: "Set B's tempo to −1.6%", "Start B at 1:22", "Swap the bass at 1:30", "A is out at 1:38". *Play Mix* plays both decks with the fader and bass EQ moves, on repeat if you like, so you hear the transition before you try it.
  ![The DJ Tutor: both decks' waveforms shrinking with their faders, the bass swap, the steps and Play Mix](docs/screenshots/tutor.png)
- **Sets in chapters.** Build a night of up to 8 hours from chapters (Warm-Up, Opening, Build, Peak Time, After the Peak, Closing, Sunrise, Back to Back), each with its own energy curve. *Plan Tracks* fills them from the library by energy, tempo and key, timed to the minute with the real track lengths and mix points. A chart shows the planned energy against the tracks.
  ![A set of three chapters on a timeline, the planned energy against the tracks, timed to the minute](docs/screenshots/set.png)
- **Gigs.** A gig has a venue, date, start time and slot length, and the sets you'll play there. Deckprep says whether they fill the slot ("12 min short of the 2 h slot") and gives every track its clock time. *Make Gig Crate* puts all of it in one playlist on the stick, or exports it for rekordbox (XML), Traktor (NML) or Serato (a crate).
  ![A gig: the slot as a bar with its set laid in, and whether it fills it](docs/screenshots/gig.png)
- **Smart crates.** Saved rules (genre, tempo, energy, key and the keys that mix with it, year, date added, favourites) that update as the library changes, like a smart folder. They go onto the stick as playlists with Apply. Sets, gigs and smart crates are saved in `PIONEER/DECKPREP/planner.json` on the stick, so they travel with it.
- **Details and covers.** Matches come from Deezer and Apple Music (no account needed), and from Spotify too once you sign in. Spotify and SoundCloud playlists, or a pasted tracklist, can be imported to match your files to the right releases.
- **SoundCloud without an app.** SoundCloud now lets only Artist Pro subscribers register an API app, so Deckprep reads public SoundCloud pages instead: paste a set link in Import, a track link in the inspector for its cover and details, or your profile in Settings → SoundCloud and choose *Look Up SoundCloud* to turn your sets into playlists and give matching files their covers. SoundCloud's pages list only some of a profile's sets; with an online AI set up (Claude, ChatGPT, Gemini, Mistral or OpenRouter), it searches the web for the rest, using that provider's own search. Signing in, or your own app if you have Artist Pro, adds private sets.
- **One file format.** Optionally converts everything to FLAC, AIFF, WAV or MP3 at a bit depth and sample rate you choose. MP3 and AAC files are left alone unless you ask, since converting them only makes them bigger.
- **Review first.** Every change shows the old value next to it; nothing is written until you press Apply. The stick's previous library is backed up in `PIONEER/DECKPREP/`.
  ![Apply Changes: what will be written to the stick, before anything is](docs/screenshots/apply.png)
- **Save location.** Write to the open stick, or copy everything to another folder or stick.
- **Linked sticks.** Right-click a stick and choose *Link with…* another one, such as a backup. When both are plugged in, Deckprep offers to sync them: music added to either is copied to the other, a retagged file replaces the older copy, and playlists, sets, gigs and crates are merged. A track removed from one is moved to `PIONEER/DECKPREP/Removed` on the other, never deleted. Press Apply on each stick afterwards so its library for the players includes everything.
- **Choose what you use.** The first-run tour and Settings → View turn features on or off (writing tags, renaming, the Engine DJ library, sets and gigs), and pick the track list's columns and the inspector's sections.

![Stats for a stick: health score, genres, key wheel and BPM](docs/screenshots/stats.png)

## Without AI, and with AI

Almost everything works without AI, without an account and offline (apart from looking up details online):

| Works without AI | Needs AI |
|---|---|
| Reading and writing the stick, waveforms, beat grids | *Fix Names*: splitting messy file names such as `artist_-_title_(extended_mix)_320` into artist, title and mix |
| BPM, key, energy and loudness (measured on your computer) | |
| Quality check, favourites, stats, health score | |
| Clean Up Names (fixed rules, no AI) | |
| Details and covers from Deezer and Apple Music | |
| Importing Spotify and SoundCloud playlists or a pasted tracklist | |
| SoundCloud covers and details from track, set and profile pages | *Look Up SoundCloud*, with an online AI (Claude, ChatGPT, Gemini, Mistral or OpenRouter): finding the sets a profile's pages don't list, with the provider's web search. Models on your computer can't search the web. |
| Importing rekordbox, Traktor and Serato libraries | |
| Mix points, the DJ Tutor and its preview | |
| Sets, gigs, smart crates, and crates for rekordbox, Traktor and Serato | |
| Converting formats | |
| Syncing linked sticks | |

For *Fix Names* you choose where the AI runs, in Settings → AI:

- **On your computer, nothing leaves it:** Apple Intelligence (macOS), Windows AI (Foundry Local), Ollama, LM Studio or oMLX.
- **Online, with your own account:** Claude, ChatGPT, OpenRouter, or any OpenAI-compatible server. Only file names and tags are sent, never the audio.

## Quick guide

1. **Open a stick or folder.** Pick it in the sidebar, or drop a folder on the window. Deckprep reads what's there; nothing changes yet.
2. **Analyze.** New tracks are marked *Needs processing*. Press **Analyze** to measure BPM, key, energy, loudness and quality.
3. **Check the details.** Select a track to see it in the inspector. Press **Find Info** for covers and tags from Deezer and Apple Music, or pick a match by hand. Messy names? **Fix Names** (needs AI) or **Clean Up Names** (in Stats, no AI).
4. **Look at the problems.** *Needs a Look* and *Quality Check* in the sidebar list what's missing or wrong, each with a reason.
5. **Mark favourites.** Click the heart in the list or the inspector. Coming from another app? File → Import brings your rekordbox, Traktor or Serato cues, ratings and playlists along.
6. **Plan a night.** Press + next to *Sets & Gigs* for a new set, choose its chapters, then **Plan Tracks**. Click the line between two tracks for the DJ Tutor and **Play Mix**. Add the set to a gig to check it fills the slot.
7. **Apply.** Press **Apply** and check the summary. Deckprep writes the tags, covers, analysis and playlists, and keeps a backup of the old library.
8. **Play.** Eject the stick and put it in the player. Your tracks show with waveforms, BPM, key and covers, and favourites are in *Favourites*.

The screenshots use a demo library of made-up tracks. To make it yourself: `cargo run --release -p deckprep-core --example demo_library -- ~/Music/Deckprep\ Demo`. Add `--long` for four-to-six-minute tracks, as in the set and gig screenshots.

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

- The 3-band waveform's layout comes from reverse-engineering notes; how tall the players draw its values isn't documented, so it may look shorter or taller than rekordbox's on a CDJ-3000. Tracks rekordbox analysed keep their own.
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
3. Add the repository secrets `TAURI_SIGNING_PRIVATE_KEY` (the key file's contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Without them a release still publishes the downloads, only without the signed update files, so installed apps don't update themselves to that release.
4. Raise the version in `src-tauri/tauri.conf.json` and `package.json`, then push a tag such as `v0.2.0`. The Release workflow builds every platform and publishes the release with `latest.json`, so the download buttons above and installed apps get it straight away. Files are named without the version (`Deckprep_macOS.dmg`, `Deckprep_Windows-setup.exe`, `Deckprep_Linux.AppImage`), which keeps the buttons pointing at the newest release.

## Credits and licences

Deckprep is MIT-licensed. It builds on:

- [cdj-export](https://crates.io/crates/cdj-export) (MIT), vendored in `crates/cdj-export` with changes, for the Pioneer library and analysis files;
- [beatgrid](https://crates.io/crates/beatgrid) (MIT) for tempo, beat grid and key;
- [Symphonia](https://github.com/pdeljanov/Symphonia), [lofty](https://github.com/Serial-ATA/lofty-rs), [flacenc](https://github.com/yotarok/flacenc-rs), [rubato](https://github.com/HEnquist/rubato) and [hound](https://github.com/ruuda/hound);
- [LAME](https://lame.sourceforge.io) for MP3 encoding, under the LGPL. It is linked statically; because this project's full source is public, you can rebuild the app against a changed LAME, as the LGPL requires.

Pioneer, CDJ, XDJ and rekordbox are trademarks of AlphaTheta Corporation. This project is not affiliated with them.
