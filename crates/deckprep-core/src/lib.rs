//! Deckprep's engine: scan a folder or USB stick, analyse tracks (BPM, beat
//! grid, key, waveforms), find metadata and cover art, and write a USB
//! export that Pioneer CDJ / XDJ players read, without rekordbox.

pub mod ai;
pub mod analyze;
pub mod artwork;
pub mod connect;
pub mod convert;
pub mod cues;
pub mod export;
pub mod import;
pub mod mix;
pub mod planner;
pub mod share;
pub mod keys;
pub mod matching;
pub mod metadata;
pub mod model;
pub mod quality;
pub mod scan;
pub mod session;
pub mod soundcloud;
pub mod sync;
pub mod tags;
pub mod decode;
#[cfg(test)]
mod testutil;
