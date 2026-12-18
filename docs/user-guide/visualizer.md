# Visualizer

To open the **Visualizer**, select its button in the **View** group of the tool
rail, or press `F9`. It has its own window, and it analyzes the live master
output while playback runs. To close it, press `F9` again in either window.

## Modes and controls

To change the mode, use the top bar or press `1`, `2`, or `3`:

- **1 Analyzer**: a log spectrum (`20 Hz` to `20 kHz`) with a **Live** trace, a
  filled **Average**, a **Max hold** trace, and a reference line (**Ref**). You
  can choose `Mid` or `Side`, the smoothing (`1/3`, `1/6`, or `1/12` octave),
  and the display tilt (`0`, `+3`, or `+4.5 dB/oct`).
- **2 Sample**: the 105 scenes and controls of Party, with the names of the
  sounds. A name fades in when its track outputs sound, and fades out when
  the track is silent. A muted track shows no name.
- **3 Party**: 105 scenes that move with the music. The **Tunnels & Abstract**
  group has 45 scenes. The other 60 are landscapes grouped into four
  15-scene **Voyages** (`Wild Earth`, `Ancient Realms`, `Arctic`, and
  `Neon Future`).

Select **Scene** to show an individual effect, such as **Blue Shoal** or
**Ember Passage**. **Water Dragon** and **Jade Cyclone** also carry you
through a vortex between landscapes. **Rain Mirror** adds ripples to water
in selected landscapes, including **Harbor Keep**.

In **Wild Earth**, **Sunset Drive** follows a desert road at dusk. The bass
drives the red taillights. The treble drives the approaching headlights.

Each landscape has a **Realm Gate**. Some gates follow a doorway or a cave.
Others appear in the landscape as the transition starts. With
**Auto-advance** on, choose a
**Voyage** (`All scenes`, `Semantic`, `Abstract & 3D`, `Wild Earth`,
`Ancient Realms`, `Arctic`, or `Neon Future`) to focus the journey's theme.
**Abstract & 3D** tours all 45 tunnel, abstract, and 3D shaders without
landscapes. Select **Semantic** under **Advance timing** to let the AI
director match abstract scenes to the music and set their duration.
With other timing choices, the scenes follow the list in order.

Auto-advance waits at least the configured **Repeat cooldown** (three minutes
by default, in **Options → Visualizer**, from 1 to 20 minutes in 30-second
steps) of song time between starts of the same landscape. The AI director also
waits that cooldown before it uses the same travel passage again. If all
included tunnels are on
cooldown, the director blends directly to the next scene at the planned
arrival. If no scene is eligible, it holds the current scene. You can
still select any scene by hand.

New settings enable **Auto-advance** with the **Semantic** Voyage and
**Each section** timing. The MixJam AI director runs locally. It chooses
among 60 landscapes and 13 variations on those places. It uses 32 passages
to travel between them. For example, **Blue Shoal** takes you underwater
at **Azure Cliffs**. **Orbital Dial** carries you through concentric rings.
Each variation shares the repeat cooldown with its landscape.

To see an original effect on its own, select it by hand or choose
**Abstract & 3D**. To hold it, turn off **Auto-advance**.

The director uses the song title, bookmarks, sample and pack names, and the
sound of the clips. It can recognize some nature, water, and city sounds
even when sample names are missing. A section named for a scene gives that
scene more weight if the filter permits it. A bookmark labeled **Climax**
favors stronger scenes. **Outro** favors quiet scenes as the music settles.
Analysis runs in the background.
If you start immediately, the first scene can use only the information
already available. Tags, energy and tempo guide tunnel selection.

**Advance timing** controls when scenes change. It works independently
of **Voyage** in playback and MP4 export.

- **Semantic** lets the director choose 16, 32, or 64 bars for each scene
  from energy and tempo. Tunnels last half that interval.
  Changes can cross section boundaries. With
  **Semantic** Voyage, the director can shorten or extend the interval
  to reach a new scene when a prominent sound begins.
- **Each section** follows bookmarks. Sections shorter than six bars
  blend directly into the next scene. Without bookmarks, the
  interval is 16 bars.
- **Every 8 bars**, **Every 16 bars**, and **Every 32 bars** set a
  fixed interval. Tunnels last half the selected interval.

Select **Semantic** in both lists for automatic timing and scene selection.

Opening fade-ins, closing fade-outs, and `Fade` sections fade from or to
black. Sustained sounds move more slowly than percussive drops. A manual
change during playback starts on the next beat. If you interrupt a transition,
the new scene fades in immediately from the picture on screen.

**Reset on Play** clears the average and Max hold when playback starts. It is on
by default. A seek keeps them. When playback stops, Analyzer keeps its last
reading. Sample and Party continue to animate.

The scenes show the sound that you hear when each frame is on the screen. The
Visualizer allows for the delay of the audio device and of the display by
itself, so you do not set an offset. The **Visualizer** page of
[Options](options.md#visualizer-page) sets the frame rate (30 or 60 FPS), film
grain and its opacity, frame blending for Sample and Party, and an FPS counter
for every mode.

## Export an MP4

Select **Export MP4…** in the Visualizer toolbar. The settings open
in the main window. The export uses the Party scenes, even when the window
shows Analyzer or Sample. Put `ffmpeg` on PATH before you export.

1. Select the resolution and frame rate.
2. Select **Current song mix** or choose an **External WAV file**. An
   external WAV uses the current song's tempo and section bookmarks.
3. Select the starting scene. With **Auto-advance** and **Semantic matching**
   on, **Auto (Semantic)** matches the opening. When Auto-advance is on, the
   filter starts with the current **Voyage**. You can toggle **Semantic
   matching** independently, choose a Voyage, or clear individual scenes.
   When the selected landscapes span multiple Voyages and matching is on,
   use **Landscape variants** to filter the 13 variations. Excluding a
   landscape also disables its variation. With one landscape theme, the
   director uses that theme and the 19 regular passages.
   With landscapes, keep at least one gate tunnel. **Abstract & 3D** needs
   only one scene. **Semantic matching** can also direct an abstract-only export.
   For an external WAV, the matcher uses the current song's bookmarks and
   analyzes the WAV for mood and environmental sounds. To help it hear
   quiet nature sounds, open the matching project before export. Keep the
   original sample files available. The director checks for the sound at
   its project position. A trimmed or retimed master can prevent a match.
4. Choose the output path and select **Export MP4**. To replace a file,
   select **Replace existing MP4** when asked.

You can cancel while the app prepares audio or renders frames. Wait for
cancellation to finish before starting another export.

## Keyboard shortcuts inside Visualizer

- `1`, `2`, `3`: Analyzer, Sample, and Party
- `Space`: play or pause, if no control has focus
- `R`: in Analyzer, clear the live trace, the average, and Max hold
- `F`: in Analyzer, freeze or unfreeze the plot and its advice
- `[` and `]`: in Sample and Party, go to the previous or next scene of the
  scene list. The left and right arrows do the same if no control has focus.
- `F11` or double-click: fullscreen on or off. Fullscreen hides the toolbar.
- `Esc`: exit fullscreen. In a window, close the Visualizer.
- `F9`: close the Visualizer

## Reading spectral advice hints

The **MIX ADVICE** panel shows a maximum of five hints. They compare the measured
average with the reference line, which falls 4.5 dB in each octave. The smoothing
and the display tilt do not change them.

- **Resonance**: a narrow peak that stays above the spectrum around it.
- **Spiky**: a narrow high peak that short hits cause.
- **Tilt**: the full balance is brighter or darker than the reference.
- **Buildup**: a range of one octave or more is louder than the rest.

Hints are measurements to help your ear. The Visualizer never changes a fader or
an EQ.
