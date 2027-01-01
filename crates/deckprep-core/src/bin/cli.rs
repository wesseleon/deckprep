//! A command-line front end for testing the engine without the app:
//!
//!   deckprep-cli scan <root>
//!   deckprep-cli analyze <file>
//!   deckprep-cli export <root> [--to <destination>] [--no-tags] [--format flac|wav|aiff|mp3] [--bits 16|24] [--rate 44100] [--lossy]

use deckprep_core::{analyze, export, model::Status, scan};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cache = std::env::temp_dir().join("deckprep-cli-cache");
    match args.first().map(String::as_str) {
        Some("scan") => {
            let root = PathBuf::from(args.get(1).ok_or("scan <root>")?);
            let s = scan::scan(&root, &cache, &|_, _| {})?;
            for t in &s.tracks {
                println!("{:<9} {:<60} {:>7} {:>4}  {} — {}", format!("{:?}", t.status), t.id, t.proposed.bpm.map(|b| format!("{b:.2}")).unwrap_or_default(), t.proposed.key, t.proposed.artist, t.proposed.title);
            }
            let count = |st| s.tracks.iter().filter(|t| t.status == st).count();
            println!("{} files: {} ready, {} new, {} outdated", s.tracks.len(), count(Status::Ready), count(Status::New), count(Status::Outdated));
        }
        Some("analyze") => {
            let file = PathBuf::from(args.get(1).ok_or("analyze <file>")?);
            let t = std::time::Instant::now();
            let a = analyze::analyze(&file, &cache, Default::default())?;
            println!("{a:#?}\n{:.1} s", t.elapsed().as_secs_f64());
        }
        Some("export") => {
            let root = PathBuf::from(args.get(1).ok_or("export <root>")?);
            let mut opts = export::Options::default();
            if let Some(i) = args.iter().position(|a| a == "--to") {
                opts.destination = args.get(i + 1).map(PathBuf::from);
            }
            let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
            if let Some(f) = arg("--format") {
                opts.convert.format = serde_json::from_value(serde_json::Value::String(f)).map_err(|e| e.to_string())?;
            }
            opts.convert.bit_depth = arg("--bits").and_then(|b| b.parse().ok());
            opts.convert.sample_rate = arg("--rate").and_then(|b| b.parse().ok());
            opts.convert.convert_lossy = args.iter().any(|a| a == "--lossy");
            if args.iter().any(|a| a == "--no-tags") {
                opts.write_tags = false;
            }
            // Also write the Engine DJ library.
            opts.engine_library = args.iter().any(|a| a == "--engine");
            // Rename files after their tags, e.g. --rename "{artist} - {title}".
            if let Some(p) = arg("--rename") {
                opts.rename = true;
                opts.file_pattern = p;
            }
            let mut s = scan::scan(&root, &cache, &|_, _| {})?;
            let r = export::export(&root, &mut s.tracks, &[], &opts, &cache, &|p| {
                if p.stage == "tracks" {
                    eprintln!("{}/{} {}", p.done, p.total, p.current);
                }
            })?;
            println!("{r:#?}");
        }
        Some("lookup") => {
            let root = PathBuf::from(args.get(1).ok_or("lookup <root> [filter]")?);
            let filter = args.get(2).cloned().unwrap_or_default();
            let s = scan::scan(&root, &cache, &|_, _| {})?;
            let rt = tokio::runtime::Runtime::new().unwrap();
            let c = deckprep_core::metadata::client();
            for t in s.tracks.iter().filter(|t| t.id.contains(&filter)).take(8) {
                let cands = rt.block_on(deckprep_core::metadata::lookup(&c, t))?;
                println!("{}  [{} — {}]", t.id, t.proposed.artist, t.proposed.title);
                for c in cands.iter().take(3) {
                    println!("   {:.2} {:<7} {} — {} | {} | #{:?} {:?} {} | {}", c.score, c.source, c.tags.artist, c.tags.title, c.tags.album, c.tags.track_number, c.tags.year, c.tags.genre, c.tags.label);
                }
            }
        }
        Some("playlist") => {
            let root = PathBuf::from(args.get(1).ok_or("playlist <root> <link>")?);
            let link = args.get(2).ok_or("playlist <root> <link>")?;
            let mut s = scan::scan(&root, &cache, &|_, _| {})?;
            let rt = tokio::runtime::Runtime::new().unwrap();
            let c = deckprep_core::metadata::client();
            let (name, remote) = rt.block_on(deckprep_core::metadata::import_playlist(&c, link, &Default::default()))?;
            println!("{name}: {} tracks", remote.len());
            let pl = deckprep_core::metadata::match_playlist(&name, "spotify", link, remote, &mut s.tracks);
            println!("matched {}, missing {}", pl.track_ids.len(), pl.missing.len());
            for id in &pl.track_ids { println!("  ✓ {id}"); }
        }
        _ => return Err("usage: deckprep-cli scan|analyze|export …".into()),
    }
    Ok(())
}
