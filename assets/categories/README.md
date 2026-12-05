# Sound categories

`categories.json` gives each sound two things:

- A category color. The color shows on the clips in the arrangement, the sound
  rows, the overview, and the clip inspector.
- A two-letter badge. The badge shows beside the sound's name in the
  Visualizer's Sample mode.

The application reads the file when it starts. Restart it after an edit.

## Words

A sound's group is the category of its product, or the name of the folder
that holds its WAV file, such as `Drums`, `1 - Pads`, or `GrandPiano`. The
application splits a group or a sound name into words at every character that
is not a letter, and where a capital follows a small letter. A word of the
file selects an entry when it starts one of those words. So `rim` selects
`Rimshots`, but not `Primal`. Each list is in order of preference: the first
entry with a matching word wins.

## Colors

The first category that the group selects gives the color. So `Drum Loops` is
a drum, and `Synth Bass` is a bass. A group that selects no category gets the
`other` color. The color uses the group only, not the sound's name.

## Badges

The badge of a sound is the first of these that exists:

1. The first badge code that the group selects.
2. The first badge code that the sound's name selects.
3. The code of its group in `groups`, for broad groups such as `Loop`, whose
   sounds' names say more.
4. The first two letters or digits of the group, then of the name, in
   capitals.
5. The `other` badge.

So a `Loop` sound named `Rolling Bassline` shows `BA`, and a `Strings` sound
shows `ST`.

## Fields

- `schema`: `1`
- `other`: the color of a group without a category
- `categories`: the color categories in order of preference. Each one has:
  - `name`: a unique name of 1 to 32 characters
  - `color`: `#RRGGBB`
  - `words`: one or more words of small letters `a` to `z`
- `badges`:
  - `other`: the badge of a sound without letters or digits
  - `codes`: the badges in order of preference. Each one has a unique `code`
    of two capital letters or digits, and its `words`.
  - `groups`: each one has a unique `group` name (any case) and its `code`.

To add a category or a badge, add an entry. Put it above an entry whose words
would otherwise catch its sounds. To remove one, delete its entry. Its sounds
then take the next matching entry, or the fallback. A file with an error or an
unknown field does not load. Then every sound has one neutral color and the
fallback badge from its group or name (or `TR`), and the application writes the
error to its error output. To check the file without the application, run
`.\tools\runtime\cargo.ps1 test --lib categories --locked`.
