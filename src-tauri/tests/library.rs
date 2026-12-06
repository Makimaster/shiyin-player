use std::{fs, path::Path, sync::Arc, time::Duration};

use lofty::{
    config::WriteOptions,
    picture::{MimeType, Picture, PictureType},
    tag::{Accessor, Tag, TagExt, TagType},
};
use shiyin_player_lib::{
    db::Database,
    error::AppError,
    library::{
        metadata::{derive_track_id, extract_metadata},
        watcher::LibraryWatcher,
        LibraryService, LibraryUpdate,
    },
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\x0bIDAT\x08\xd7c`\0\x02\0\0\x05\0\x01\xe2&\x05\x9b\0\0\0\0IEND\xaeB`\x82";

fn tagged_wav(path: &Path) {
    let data = vec![0_u8; 8_000];
    let mut wav = b"RIFF".to_vec();
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(
        b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data",
    );
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend(data);
    fs::write(path, wav).unwrap();

    let mut tag = Tag::new(TagType::Id3v2);
    tag.set_title("Tagged title".into());
    tag.set_artist("Tagged artist".into());
    tag.set_album("Tagged album".into());
    tag.push_picture(Picture::new_unchecked(
        PictureType::CoverFront,
        Some(MimeType::Png),
        None,
        PNG.to_vec(),
    ));
    tag.save_to_path(path, WriteOptions::default()).unwrap();
}

struct Fixture {
    dir: tempfile::TempDir,
    db: Database,
    library: Arc<LibraryService>,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let library = Arc::new(
            LibraryService::new(
                db.clone(),
                dir.path().join("covers"),
                dir.path().join("music"),
                Vec::new(),
            )
            .unwrap(),
        );
        Self { dir, db, library }
    }
}

#[tokio::test]
async fn incremental_scan_preserves_index_for_unchanged_files_and_reconciles_changes() {
    let fixture = Fixture::new();
    let album = fixture.library.music_root().unwrap().join("Album");
    fs::create_dir(&album).unwrap();
    let file = album.join("Song - Artist.MP3");
    fs::write(&file, b"invalid audio content").unwrap();
    let first = fixture.library.scan_incremental().await.unwrap();
    assert_eq!(
        (first.counts.total, first.counts.added, first.counts.updated),
        (1, 1, 0)
    );
    let mut track = first.tracks.into_iter().next().unwrap();
    assert_eq!(track.ext, ".mp3");
    assert_eq!(track.rel_path, "Album/Song - Artist.MP3");
    assert_eq!(
        (&*track.title, &*track.author, track.duration),
        ("Song", "Artist", 0.0)
    );
    assert_eq!(track.id, derive_track_id(&file.canonicalize().unwrap()));
    let id = track.id.clone();
    let added_at = track.added_at.clone();
    chrono::DateTime::parse_from_rfc3339(&added_at).unwrap();

    track.title = "Indexed marker".into();
    fixture.db.upsert_batch(&[track]).unwrap();
    let second = fixture.library.scan_incremental().await.unwrap();
    assert!(!second.counts.changed());
    assert_eq!(second.tracks[0].title, "Indexed marker");

    fs::write(&file, b"different size").unwrap();
    let changed = fixture.library.scan_incremental().await.unwrap();
    assert_eq!(changed.counts.updated, 1);
    assert_eq!(changed.tracks[0].title, "Song");
    assert_eq!(changed.tracks[0].id, id);
    assert_eq!(changed.tracks[0].added_at, added_at);

    fs::remove_file(&file).unwrap();
    let deleted = fixture.library.scan_incremental().await.unwrap();
    assert_eq!((deleted.counts.total, deleted.counts.removed), (0, 1));
    assert!(fixture.db.get_by_id(&id).unwrap().is_none());
}

#[tokio::test]
async fn search_treats_wildcards_as_literals_and_checks_all_requested_columns() {
    let fixture = Fixture::new();
    let root = fixture.library.music_root().unwrap();
    fs::write(root.join("100%_Été - Auteur.mp3"), b"broken").unwrap();
    fs::write(root.join("100XYÉté - Someone.mp3"), b"broken").unwrap();
    fixture.library.scan_incremental().await.unwrap();
    assert_eq!(
        fixture
            .db
            .search("%_été", "", "AUTEUR", "", 50)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(fixture.db.search("été", "", "", "", 50).unwrap().len(), 2);
    assert!(fixture.db.search("\\", "", "", "", 50).unwrap().is_empty());
    assert!(fixture
        .db
        .search("' OR 1=1 --", "", "", "", 50)
        .unwrap()
        .is_empty());
    let mut track = fixture.db.list(0, 1).unwrap().remove(0);
    track.album = "Collection\\Part".into();
    fixture.db.upsert_batch(&[track]).unwrap();
    assert_eq!(
        fixture
            .db
            .search("COLLECTION\\PART", "", "", "", 50)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(fixture.db.list(1, 10).unwrap().len(), 1);
}

#[tokio::test]
async fn reads_real_tags_deduplicates_covers_and_updates_sidecars() {
    let fixture = Fixture::new();
    let root = fixture.library.music_root().unwrap();
    let cache = fixture.dir.path().join("covers");
    let first = root.join("first.wav");
    let second = root.join("second.wav");
    tagged_wav(&first);
    tagged_wav(&second);
    let extracted = extract_metadata(&first, &cache);
    assert_eq!(
        (&*extracted.title, &*extracted.author, &*extracted.album),
        ("Tagged title", "Tagged artist", "Tagged album")
    );
    assert_eq!(extracted.duration, 1.0);
    assert_eq!(extracted.cover_key.len(), 20);
    assert_eq!(fs::read(cache.join(&extracted.cover_key)).unwrap(), PNG);

    let scan = fixture.library.scan_incremental().await.unwrap();
    assert!(scan
        .tracks
        .iter()
        .all(|track| track.cover_key == extracted.cover_key));
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
    let external = root.join("first.PNG");
    let mut different_png = PNG.to_vec();
    different_png.push(0);
    fs::write(&external, &different_png).unwrap();
    let scan = fixture.library.scan_incremental().await.unwrap();
    assert_eq!(scan.counts.updated, 1);
    let updated = scan
        .tracks
        .iter()
        .find(|track| track.rel_path == "first.wav")
        .unwrap();
    assert_ne!(updated.cover_key, extracted.cover_key);
    assert_eq!(
        fs::read(cache.join(&updated.cover_key)).unwrap(),
        different_png
    );
    assert!(!fixture
        .library
        .scan_incremental()
        .await
        .unwrap()
        .counts
        .changed());
    fs::remove_file(cache.join(&updated.cover_key)).unwrap();
    assert_eq!(
        fixture
            .library
            .scan_incremental()
            .await
            .unwrap()
            .counts
            .updated,
        1
    );
    fs::remove_file(external).unwrap();
    let scan = fixture.library.scan_incremental().await.unwrap();
    assert_eq!(scan.counts.updated, 1);
    assert!(scan
        .tracks
        .iter()
        .all(|track| track.cover_key == extracted.cover_key));
}

#[tokio::test]
async fn rejects_unsafe_track_and_cover_paths() {
    let fixture = Fixture::new();
    let root = fixture.library.music_root().unwrap();
    let inside = root.join("song.mp3");
    fs::write(inside, b"audio").unwrap();
    let scan = fixture.library.scan_incremental().await.unwrap();
    let track = &scan.tracks[0];
    assert_eq!(
        fixture.library.resolve_playable_track(&track.id).unwrap().1,
        "audio/mpeg"
    );
    for path in [
        fixture.dir.path().join("outside.mp3"),
        root.join("readme.txt"),
    ] {
        fs::write(&path, b"must stay private").unwrap();
        let path = path.canonicalize().unwrap();
        let mut invalid = track.clone();
        invalid.id = derive_track_id(&path);
        invalid.abs_path = path.to_str().unwrap().to_owned();
        fixture.db.upsert_batch(&[invalid.clone()]).unwrap();
        assert!(matches!(
            fixture.library.resolve_playable_track(&invalid.id),
            Err(AppError::PermissionDenied(_))
        ));
    }
    for key in [
        "../abcd.jpg",
        "..\\abcd.jpg",
        "0123456789abcdef/hi.jpg",
        "0123456789abcdef.jpeg",
        "0123456789abcdef.svg",
        "0123456789abcdef.png/",
        "0123456789ABCDEF.png",
    ] {
        assert!(
            matches!(
                fixture.library.resolve_cover_file(key),
                Err(AppError::InvalidInput(_))
            ),
            "{key}"
        );
    }
}

#[tokio::test]
async fn watcher_updates_for_creation_renames_and_cover_changes() {
    let fixture = Fixture::new();
    let root = fixture.library.music_root().unwrap();
    let (sender, mut updates) = tokio::sync::mpsc::unbounded_channel();
    let mut watcher = LibraryWatcher::start(fixture.library.clone(), move |update| {
        let _ = sender.send(update);
    })
    .unwrap();
    let file = root.join("first.mp3");
    fs::write(&file, b"bad MP3").unwrap();
    let created = next_update(&mut updates).await;
    assert_eq!((created.total, created.added, created.removed), (1, 1, 0));

    fs::rename(file, root.join("renamed.mp3")).unwrap();
    let renamed = next_update(&mut updates).await;
    assert_eq!((renamed.total, renamed.added, renamed.removed), (1, 1, 1));
    assert_eq!(fixture.db.list(0, 10).unwrap()[0].rel_path, "renamed.mp3");

    fs::write(root.join("renamed.png"), PNG).unwrap();
    assert_eq!(next_update(&mut updates).await.updated, 1);

    let new_root = fixture.dir.path().join("next");
    watcher.repoint(new_root.clone()).unwrap();
    assert_eq!(next_update(&mut updates).await.removed, 1);
    fs::write(new_root.join("next.mp3"), b"new").unwrap();
    assert_eq!(next_update(&mut updates).await.added, 1);
    drop(watcher);
}

async fn next_update(
    updates: &mut tokio::sync::mpsc::UnboundedReceiver<LibraryUpdate>,
) -> LibraryUpdate {
    tokio::time::timeout(Duration::from_secs(8), updates.recv())
        .await
        .expect("timed out waiting for watcher")
        .unwrap()
}

#[tokio::test]
async fn removing_scanned_tracks_preserves_files_and_hides_them_until_restore_or_import() {
    let fixture = Fixture::new();
    let root = fixture.library.music_root().unwrap();
    let path = root.join("keep.wav");
    tagged_wav(&path);
    let track = fixture
        .library
        .scan_incremental()
        .await
        .unwrap()
        .tracks
        .remove(0);

    assert!(fixture
        .library
        .remove_track_from_library(&track.id)
        .await
        .unwrap()
        .is_some());
    assert!(path.is_file());
    assert!(fixture
        .library
        .scan_incremental()
        .await
        .unwrap()
        .tracks
        .is_empty());
    let (update, restored) = fixture.library.restore_hidden_tracks().await.unwrap();
    assert_eq!((update.added, restored), (1, 1));
    assert_eq!(fixture.db.list(0, 10).unwrap()[0].id, track.id);

    fixture
        .library
        .remove_track_from_library(&track.id)
        .await
        .unwrap();
    let imported = fixture
        .library
        .import_tracks(vec![path.to_str().unwrap().to_owned()])
        .await
        .unwrap();
    assert_eq!(
        (imported.added, imported.skipped, imported.total),
        (1, 0, 1)
    );
    assert_eq!(
        fixture.library.scan_incremental().await.unwrap().tracks[0].id,
        track.id
    );
}
