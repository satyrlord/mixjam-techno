# Deliver the song for review by ear

This file gives the substeps of step 9 of the [song-review skill](SKILL.md).

1. Copy the completed pass and its final render to `SONG_FOLDER`.
   Use the application render from step 8. If there is no such render,
   use the last `master.wav` that passed the gate.
   Completion criterion: `SONG_FOLDER` holds the completed song and final WAV.
2. If metadata exists, copy it beside the song with the matching `.meta.json`
   name.
   Completion criterion: `SONG_FOLDER` holds the available metadata and each
   other output that the artist profile requires.
3. If the profile names an A/B tool, use it to compare this pass with the
   last delivered pass.
   Completion criterion: The A/B page has one row per change, or the profile
   names no tool.
4. If the profile names an A/B tool, give the owner the path to the page.
   Do not open or play the page yourself.
   Completion criterion: The owner has the path, or the profile names no tool.
5. Check the sample and library paths in the delivered song for files in the
   review folder.
   Completion criterion: No path points into the review folder, or you keep
   those files and your report names the dependency.
6. If the owner gives notes, record them in the round log before the next
   round. Add each judgement that applies after the next version to the
   [standing notes](REFERENCE-NOTES.md#standing-notes).
   Completion criterion: Each note is in the round log, the standing notes, or
   the artist profile.
7. Apply the owner's keep and reject choices from the A/B page.
   Completion criterion: The working copy includes each choice, or the report
   states that the owner must still listen.
