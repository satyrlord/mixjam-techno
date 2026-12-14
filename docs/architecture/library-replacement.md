# Library replacement and song opening

## Provider adoption and saved bindings

`Session::catalog_revision` advances when the application replaces the library.
Until then, the frontend keeps its filtered palette. Folder adoption takes the
providers that are already loaded from the current library. It reads a provider
from disk only when the folder of that provider is not there. When the user
chooses a packed provider in a scanned WAV folder, its packed sources take
precedence for the matching native IDs. After a scan of that same provider
folder, the new WAVs fill the available IDs that the packed provider lacks.
Removing that folder from the WAV scan removes its supplemental WAV identities.

When a saved provider replaces a partial product during song opening, it keeps
the loaded sample identities that the saved provider does not have. If an
original provider is already loaded, the opening also examines the saved WAV
folder of the song. It searches for used native IDs that the provider does not
have. It adds only those IDs, and it keeps the identities of the current
provider and the saved binding.

Sometimes the used native WAVs of one product cannot all be under one saved
folder. Then `project_io::save_with_library` keeps their exact file bytes
together under `native-providers/<product>/<content hash>` in the data folder.
Before it saves that binding, it verifies the native IDs, the decoded audio, and
the timing. Repeated saves use the verified content again. If this step fails,
the current song does not change. This keeps the native identities without a
change to the song format.

WAV path resolution includes verified duplicate copies that the palette does not
show. MixJam v7 suffix relocation and native WAV lookup use this complete path
inventory. Thus a reference to a duplicate still resolves after its folder
moves. The current song format records one provider for each product. That
binding cannot hold a song that uses a packed original provider and supplemental
WAVs for the same product. Save rejects this combination before it replaces the
song.

## Native WAV identity

The [WAV matcher](../../src/library/wav_folders/identification.rs) plans
each product registration against the folder index. It checks catalog
metadata and reserves audio matches first. Identical audio can serve several
IDs. For the remaining IDs, an archive code takes precedence over a display
label. A comparable audio digest that differs excludes a name match.

The matcher checks for ties twice. Each ID must have a unique best file, and
each file that matches by code or label must have a unique best ID. Release
aliases that match the same file do not create a tie. The matcher checks for
conflicts with the current library before it applies the plan in sample ID
order.

## Deferred opens and WAV replacement

A song that waits for a folder scan records the render revision and the editor
generation. A project edit in that time cancels the deferred open. This includes
a master-only edit followed by Save. Master-only edits still keep the prepared
dry mix. When a project opens, it adopts freshly measured WAV metadata. This
includes changes to the length and channel count at the same path. History
changes can still use the current metadata again, without a new read of each
source.

Folder adoption can relink WAV paths without creating an edit. When the new
sources change a clip's frame offset or other song data, Save is required.

A WAV can appear in several palette categories. An import into the same category
keeps its ID. Category matching ignores ASCII letter case. An import with a
saved product origin keeps a separate ID from an ordinary WAV import. The Techno
1 decoder reads the source as mono audio at 44.1 kHz.

When the application replaces a WAV, its entries in other categories keep their
names and tempos. Entries that use the same decoder share the new audio
measurements. If the sample rate changes, registration, song opening, Undo, and
Redo convert saved trim offsets to the new frame rate. When the application
saves a sound, it reads the staged WAV and checks the resulting project before
it replaces the WAV or its pattern. A failed check keeps both files and the
current song.

## Collapsed dialogs and active scans

The agent Choose path request for Open also records this edit identity. Assume
the user edits the song, or makes a recorded take, while that dialog is in its
collapsed state. Then a confirmation of the old request keeps the current song
and the path draft. The user must cancel and start Open again. Changes that the
user accepted before the request do not prevent the request from opening the
selected song.

While a recording or a sample folder scan runs, the user cannot add or remove
an optional sample provider. The rejection keeps the current libraries, the
scan, the recorded take, the project, and the settings.
