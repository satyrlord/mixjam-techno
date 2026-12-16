use super::*;

#[test]
fn player_playlist_checks_files_without_erasing_history() {
    let folder = mixjam_techno::test_folder::TestFolder::new("player-playlist");
    let paths = [folder.join("missing.mix"), folder.join("song.mixjam")];
    std::fs::write(&paths[1], []).unwrap();
    let ctx = egui::Context::default();
    let mut list = Playlist::default();
    list.refresh(&ctx, &paths);
    let start = Instant::now();
    while list.pending.is_some() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
        list.refresh(&ctx, &paths);
    }
    assert_eq!(list.available, paths[1..]);
    assert_eq!(list.recent, paths);
    list.selected = Some(paths[1].clone());
    let (sender, receiver) = std::sync::mpsc::channel();
    list.pending = Some(receiver);
    sender.send(Vec::new()).unwrap();
    list.refresh(&ctx, &paths);
    assert!(list.selected.is_none());
    assert_eq!(list.recent, paths);
}

#[test]
fn player_rows_keep_their_place_when_a_song_moves_to_the_top() {
    let [a, b, c, d] = ["a", "b", "c", "d"].map(PathBuf::from);
    let order = stable_order(&[], &[a.clone(), b.clone(), c.clone()]);
    assert_eq!(order, [a.clone(), b.clone(), c.clone()]);
    // Opening c moves it to the top of the record; the Player keeps its rows.
    let order = stable_order(&order, &[c.clone(), a.clone(), b.clone()]);
    assert_eq!(order, [a.clone(), b.clone(), c.clone()]);
    // A new song leads; a forgotten song leaves.
    let order = stable_order(&order, &[d.clone(), c.clone(), a.clone()]);
    assert_eq!(order, [d, a, c]);

    // Windows letter case or slash changes keep the row in place with the new spelling.
    let [first, second] = [r"C:\Songs\Alpha.mixjam", r"C:\Songs\Beta.mixjam"].map(PathBuf::from);
    let order = stable_order(&[], &[first.clone(), second]);
    let reopened = PathBuf::from("c:/songs/BETA.MIXJAM");
    assert_eq!(
        stable_order(&order, &[reopened.clone(), first.clone()]),
        [first, reopened]
    );
}

#[test]
fn player_rows_name_the_song_and_its_last_folders() {
    assert_eq!(song_name("Night Shift.mixjam"), "Night Shift");
    assert_eq!(song_name("Night Shift.MIXJAM"), "Night Shift");
    assert_eq!(song_name("Old Song.mix"), "Old Song.mix");
    assert_eq!(song_name(".mixjam"), ".mixjam");
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(
        folder_tail(r"D:\music\albums\Melancholia\Masters"),
        format!("…{sep}Melancholia{sep}Masters")
    );
    assert_eq!(
        folder_tail(r"D:\music\Melancholia"),
        r"D:\music\Melancholia"
    );
    assert_eq!(folder_tail("/home/songs"), "/home/songs");
}
