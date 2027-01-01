use super::*;

#[test]
fn keys_follow_engines_circle() {
    // Engine: 0 C, 1 Am, 2 G, 3 Em, 4 D, 5 Bm … 17 Fm … 23 Dm.
    assert_eq!(engine_key("8B"), Some(0));
    assert_eq!(engine_key("8A"), Some(1));
    assert_eq!(engine_key("9B"), Some(2));
    assert_eq!(engine_key("10A"), Some(5));
    assert_eq!(engine_key("4A"), Some(17));
    assert_eq!(engine_key("7A"), Some(23));
    assert_eq!(engine_key("C"), Some(0));
    assert_eq!(engine_key("Am"), Some(1));
    assert_eq!(engine_key("G"), Some(2));
    assert_eq!(engine_key("Bm"), Some(5));
    assert_eq!(engine_key("F#m"), Some(7));
    assert_eq!(engine_key("Db"), Some(14));
    assert_eq!(engine_key("Bbm"), Some(15));
    assert_eq!(engine_key("Fm"), Some(17));
    assert_eq!(engine_key("Dm"), Some(23));
    assert_eq!(engine_key(""), None);
}

#[test]
fn dates_are_unix_days() {
    assert_eq!(date_unix("1970-01-01"), Some(0));
    assert_eq!(date_unix("2026-12-30"), Some(1_798_588_800));
}

#[test]
fn writes_a_library_engine_can_read() {
    let dir = std::env::temp_dir().join(format!("deckprep-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // One track on a fake stick, with analysis files carrying a grid and a hot cue.
    let sp = "/Contents/Genex/Figura.mp3";
    let beats = anlz::grid(128.0, 0.5, 30.0);
    let cues = [anlz::Cue { hot: 1, ms: 8_000, loop_end_ms: None, comment: "Drop".into(), color: 0 }];
    let files = anlz::build(sp, &anlz::Base::default(), &beats, &cues, None, 0);
    let anlz_dir = dir.join("PIONEER/USBANLZ/P001/0000001");
    std::fs::create_dir_all(&anlz_dir).unwrap();
    std::fs::write(anlz_dir.join("ANLZ0000.DAT"), &files.dat).unwrap();
    std::fs::write(anlz_dir.join("ANLZ0000.EXT"), &files.ext).unwrap();
    let e = pdb::Export {
        tracks: vec![pdb::Track {
            id: 1,
            title: "Figura".into(),
            artist_id: 1,
            key_id: 1,
            bpm_x100: 12_800,
            duration_sec: 30,
            sample_rate: 44_100,
            file_size: 1000,
            file_path: sp.into(),
            file_name: "Figura.mp3".into(),
            analyze_path: "/PIONEER/USBANLZ/P001/0000001/ANLZ0000.DAT".into(),
            date_added: "2026-12-30".into(),
            ..Default::default()
        }],
        artists: vec![(1, "Genex".into())],
        keys: vec![(1, "6A".into())],
        nodes: vec![pdb::Node { id: 1, parent_id: 0, sort_order: 0, is_folder: false, name: "Hard".into() }],
        entries: vec![(1, vec![1])],
        ..Default::default()
    };
    let report = write(&dir, &e, 1_798_588_800).unwrap();
    assert_eq!((report.tracks, report.playlists), (1, 1));

    let db = Connection::open(database_dir(&dir).join("m.db")).unwrap();
    let (path, artist, key, bpm): (String, String, i64, f64) =
        db.query_row("SELECT path, artist, key, bpmAnalyzed FROM Track", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
    assert_eq!((path.as_str(), artist.as_str(), key, bpm), ("../Contents/Genex/Figura.mp3", "Genex", engine_key("6A").unwrap(), 128.0));
    let (title, entries): (String, i64) = db
        .query_row("SELECT title, (SELECT COUNT(*) FROM PlaylistEntity WHERE listId = Playlist.id) FROM Playlist", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((title.as_str(), entries), ("Hard", 1));

    // The hot cue: slot A, at 8 s in samples, labelled.
    let blob: Vec<u8> = db.query_row("SELECT quickCues FROM PerformanceData", [], |r| r.get(0)).unwrap();
    let raw = inflate(&blob);
    assert_eq!(i64::from_be_bytes(raw[0..8].try_into().unwrap()), 8);
    assert_eq!(raw[8], 4);
    assert_eq!(&raw[9..13], b"Drop");
    assert_eq!(f64::from_be_bytes(raw[13..21].try_into().unwrap()), 8.0 * 44_100.0);
    // The beat grid is set and its first marker is the first beat.
    let blob: Vec<u8> = db.query_row("SELECT beatData FROM PerformanceData", [], |r| r.get(0)).unwrap();
    let raw = inflate(&blob);
    assert_eq!(raw[16], 1);
    assert!(i64::from_be_bytes(raw[17..25].try_into().unwrap()) >= 2);

    // A second write replaces Deckprep's own library without a backup.
    // (Close it first: Windows won't replace a file that is still open.)
    drop(db);
    let again = write(&dir, &e, 1_798_588_900).unwrap();
    assert!(again.backup.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

fn inflate(blob: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = vec![];
    flate2::read::ZlibDecoder::new(&blob[4..]).read_to_end(&mut out).unwrap();
    assert_eq!(out.len(), u32::from_be_bytes(blob[0..4].try_into().unwrap()) as usize);
    out
}

/// A locked leftover of a run that stopped halfway made SQLite open it
/// read-only: "attempt to write a readonly database".
#[test]
fn a_locked_leftover_is_no_problem() {
    let stick = std::env::temp_dir().join(format!("deckprep-engine-leftover-{}", std::process::id()));
    let dir = database_dir(&stick);
    std::fs::create_dir_all(&dir).unwrap();
    let left = dir.join("m.db.deckprep-tmp");
    std::fs::write(&left, b"").unwrap();
    let mut perm = std::fs::metadata(&left).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&left, perm).unwrap();
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/chflags").arg("uchg").arg(&left).status().unwrap();
    // What happened before: the leftover can't be removed, SQLite opens it read-only.
    let _ = std::fs::remove_file(&left);
    if left.exists() {
        let old = rusqlite::Connection::open(&left).and_then(|db| db.execute_batch("CREATE TABLE a(x);"));
        assert!(old.is_err());
    }
    let r = write(&stick, &cdj_export::pdb::Export::default(), 1_798_588_800);
    assert!(r.is_ok(), "{r:?}");
    let db = rusqlite::Connection::open(dir.join("m.db")).unwrap();
    let n: i64 = db.query_row("SELECT COUNT(*) FROM Information", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    assert!(!left.exists(), "the leftover is cleared");
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/chflags").args(["-R", "nouchg"]).arg(&stick).status();
    let _ = std::fs::remove_dir_all(&stick);
}

/// Run by hand against a mounted FAT32 or exFAT disk image:
/// DECKPREP_ENGINE_VOLUME=/Volumes/IMG cargo test -p engine-export on_a_volume -- --ignored --nocapture
#[test]
#[ignore]
fn on_a_volume() {
    let Ok(vol) = std::env::var("DECKPREP_ENGINE_VOLUME") else { return };
    let vol = std::path::PathBuf::from(vol);
    // What Deckprep used to do: build the database on the stick itself.
    let direct = vol.join("direct-test.db");
    let _ = std::fs::remove_file(&direct);
    let old = rusqlite::Connection::open(&direct).and_then(|db| db.execute_batch(super::SCHEMA));
    println!("building on the volume: {old:?}");
    let _ = std::fs::remove_file(&direct);
    let e = cdj_export::pdb::Export::default();
    let r = write(&vol, &e, 1_798_588_800);
    println!("write(): {r:?}");
    assert!(r.is_ok());
    let db = rusqlite::Connection::open(database_dir(&vol).join("m.db")).unwrap();
    let n: i64 = db.query_row("SELECT COUNT(*) FROM Information", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}
