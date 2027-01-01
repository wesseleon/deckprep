# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

The desktop app follows each system's own design language: SwiftUI with Liquid Glass on macOS, Fluent on Windows, GNOME/libadwaita on Linux. The landing page (`site/`) is web.

## Stack

App: Tauri 2 (Rust core, React/TypeScript web view, native SwiftUI shell on macOS).
Landing page: Astro in `site/`, built to static files and published with GitHub Pages (user's choice).

## Users

DJs who play from USB sticks on Pioneer CDJs/XDJs and Engine DJ gear, from bedroom DJs to working club DJs, equally. They want a stick the players read (waveforms, beat grids, BPM, key, covers, playlists) without using rekordbox, and want to see and fix what's wrong with their files before a gig.

## Product Purpose

Deckprep opens a USB stick or music folder, shows which tracks are ready for the players and which need work, fills in BPM, key, covers and details, lets the DJ review every change, and writes a stick the players read. Success: a DJ plugs the stick into a CDJ and everything is there and correct.

## Positioning

A free, open-source desktop app that writes the Pioneer export (and the Engine DJ library) itself, without rekordbox, and keeps what rekordbox already analysed. Everything core works offline and without AI; AI is optional and limited to naming help and finding SoundCloud sets.

## Operating Context

- DJs prepare sticks at home before gigs; sticks then go into club CDJs (CDJ-2000NXS and older, NXS2, CDJ-3000, XDJ) and Engine DJ players.
- Music comes from downloads, Bandcamp/Beatport, SoundCloud and Spotify playlists, rekordbox/Traktor/Serato libraries.
- Nothing is written until the DJ presses Apply; the previous library is backed up on the stick.

## Capabilities and Constraints

- Reads a stick as it is; rekordbox-analysed tracks keep their cues and waveforms.
- On-device analysis: BPM, beat grid, key (Camelot), energy, loudness (LUFS); waveforms incl. CDJ-3000 3-band.
- Quality check: fake lossless, low bitrate, clipping, mono/silent channel, silence, sample rates old players can't play.
- Favourites, stats and library health, name clean-up, covers and details from Deezer and Apple Music.
- Imports from rekordbox, Traktor, Serato, Spotify, SoundCloud (no SoundCloud app needed) and pasted tracklists.
- Sets in chapters, gigs, smart crates, mix points and a DJ Tutor that plays the transition.
- Converts to one file format; linked sticks that sync with each other.
- Download for macOS, Windows and Linux from GitHub Releases; macOS build is not notarised (right-click → Open the first time).
- Version 1.2.0 (January 2027).

## Brand Commitments

- Name: Deckprep. App icon: lime green rounded square with a USB-stick/waveform mark (`src-tauri/icons/`, `src/assets/app-icon.png`, `app-icon-dark.png`).
- Made by LEEEON (https://www.leeeon.studio) in Amsterdam. MIT licence.
- Voice: plain, concrete, US spelling on buttons ("Favourites" in labels follows the app). No hype.
- Donations: https://paypal.me/wlb02 (secondary to downloading).
- Must say clearly what works without AI and what needs AI.

## Evidence on Hand

- Real app screenshots of a made-up demo library in `docs/screenshots/` (library, quality check, stats, set, gig, tutor). No real artists' music.
- No testimonials, user counts, press or reviews exist: do not invent any.

## Product Principles

1. The stick is the product: everything serves a stick that works on the players.
2. Review before write: nothing changes until the DJ says so.
3. Works without accounts, AI or internet for the core job.
4. Native on every system.
5. Honest about limits (not notarised, reverse-engineered formats).
