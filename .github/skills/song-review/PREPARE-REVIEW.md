# Prepare the review

This file holds the body of step 2 of the [song-review skill](SKILL.md).

1. Read `AGENTS.md`, `.env.example`, and `tools/song/README.md`.
   Completion criterion: The tools and required `.env.local` keys are noted.
2. Read the artist profile at the path that `ARTIST_PROFILE` sets.
   Completion criterion: The style, rules, targets, reference sheet, and
   maximum round count are noted.
3. If there is no artist profile, use the
   [generic targets](REFERENCE-ROUNDS.md#generic-targets). Use a
   reference-profile target where a configured reference profile gives one.
   Completion criterion: Your report and each brief name the source of each
   target. They say when there is no artist profile.
4. Select a private review folder for the song under `tmp/`.
   Completion criterion: The folder holds the round log, or you made the folder.
5. Copy the song and, if present, its `.meta.json` into the review folder.
   Do all work on this working copy, because `render.py --fit-gain` changes
   the song that it gets.
   Completion criterion: The original song and its metadata are unchanged.
6. If the song's `formatVersion` is below 18, or if its linked WAVs need
   library folders, convert the working copy to the
   [current song format](../../../docs/SONG-FORMAT.md) using the steps in
   [Earlier songs](../../../tools/song/WRITING-METHODS.md#earlier-songs).
   Completion criterion: The converted copy loads without format errors.
7. Check the converted copy for missing sources and sample conflicts. If a
   source is missing or you cannot confirm a conflict, report a blocker and do
   not substitute a sound.
   Completion criterion: The converted copy has the expected clips and
   sources, or your report names each blocker.
8. Find the song's [standing notes](REFERENCE-NOTES.md#standing-notes). If
   the owner gave judgements on the song and no file exists, create one from
   the round log or the handoff.
   Completion criterion: Each brief names the standing notes file, or the song
   has no owner judgements yet.
9. Find the song's [level history](REFERENCE-NOTES.md#level-history). If a
   control moved in two directions over the passes and no file exists, create
   one from the round log or the handoff.
   Completion criterion: Each brief names the level history file, or no
   control reversed direction.
10. Find the last version that the owner approved by ear, and its master
    render.
    Completion criterion: Each critic brief names that render, or the song has
    no approved version yet.
11. Find the reference sheet that the artist profile names.
    Completion criterion: Each brief names the reference sheet, or the profile
    names none.
