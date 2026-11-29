---
name: song-review
description: >
  Review, rate, or master a song made with MixJam Techno. Run the critique
  loop, brief a critic, Devil's advocate, rater, or mastering engineer, or act
  as one role.
---

# Review a song

The loop improves a song in rounds. Each round has a mechanical gate,
independent critiques, an integration by the main agent, and a blind rating.
A mastering engineer recommends a master board after mix edits end. The tools
measure, but no agent can hear the song. The owner's ear outranks every score.

## Core rules

These rules apply to every branch, and to every role.

- Obey the applicable creative, review, and delivery rules of the artist
  profile. They outrank a critic finding and the generic targets. The current
  instructions of the user outrank the profile. Do not copy private profile
  details into a public file.
- Obey the window and playback notice rules in the [operate-app skill](../operate-app/SKILL.md).
  Use headless renders for all measurement.
- In the Improvement loop and the Recommendation branch, give no pass that
  fails the mechanical gate to a role. In the Evaluation branch, tell each
  role and the report about each failed or unavailable check.

## Reference files

Only when its condition is true, read a file below:

| File | Read it when |
| --- | --- |
| [ROLE-RULES.md](ROLE-RULES.md) | You act as one of the roles. |
| [EVALUATION-RULES.md](EVALUATION-RULES.md) | The branch is Evaluation or Recommendation, or Mastering with a request for feedback. |
| [REFERENCE-INPUTS.md](REFERENCE-INPUTS.md) | You write a brief or a role output, or you report a measurement limit. It has the evidence package, the role inputs, the tools, and the measurement limits. |
| [REFERENCE-NOTES.md](REFERENCE-NOTES.md) | You use the standing notes, the level history, the reference test, or the audibility bar. |
| [REFERENCE-FINDINGS.md](REFERENCE-FINDINGS.md) | You decide the kind of a finding, or you write a finding. |
| [REFERENCE-CONTROLS.md](REFERENCE-CONTROLS.md) | You write or check a fix, a proposal, or a brief that sets a control. |
| [REFERENCE-ROUNDS.md](REFERENCE-ROUNDS.md) | You write the merged list or the round log, name a file of a round, or need the generic targets. |

## 1. Select the branch

1. Find the row of the request in this table.

   | Request | Branch | Steps to do |
   | --- | --- | --- |
   | You act as one of the roles | Role | The role rules and your role file (step 1.3) |
   | Feedback or a rating only | Evaluation | 2 to 5, then 10 |
   | A mastering recommendation only | Recommendation | 2, 3, substep 1 of [MASTER-SONG.md](MASTER-SONG.md), then 10 |
   | Master the song, with no mix or arrangement change | Mastering | 2, 3, 8, 9, 10 |
   | Improve the mix or the arrangement, with or without a master | Improvement loop | 2 to 10, as step 6 routes |

   Completion criterion: You know your branch and its steps.
2. If the branch is Mastering and the user also asks for feedback, also apply
   the evaluation rules.
   Completion criterion: Each requested role is in your plan.
3. If you are a role, read [ROLE-RULES.md](ROLE-RULES.md) and your role file.
   Completion criterion: Your role file and the role rules are in your context.
4. If you are a role, stop after your role file.
   Completion criterion: You run no coordinator steps outside your role.

   | Role | Role file |
   | --- | --- |
   | Composition critic | [COMPOSITION-CRITIC.md](COMPOSITION-CRITIC.md) |
   | Mix critic | [MIX-CRITIC.md](MIX-CRITIC.md) |
   | Rhythm critic | [RHYTHM-CRITIC.md](RHYTHM-CRITIC.md) |
   | Devil's advocate | [DEVILS-ADVOCATE.md](DEVILS-ADVOCATE.md) |
   | Blind rater | [RATER.md](RATER.md) |
   | Mastering engineer | [MASTERING-ENGINEER.md](MASTERING-ENGINEER.md) |

   Completion criterion: Your role file and the role rules are in your context.

## 2. Prepare the review

Read [PREPARE-REVIEW.md](PREPARE-REVIEW.md). Do its substeps in order.
Completion criterion: The working copy, standing notes, level history, approved
version, and reference sheet are ready in the review folder.

## 3. Pass the mechanical gate

Read [MECHANICAL-GATE.md](MECHANICAL-GATE.md). Do its substeps in order.
Completion criterion: `render.py` and `measure.py` passed on the current pass,
or the report names the blocker.

## 4. Get the critiques

Read [GET-CRITIQUES.md](GET-CRITIQUES.md). Do its substeps in order.
Completion criterion: Every requested role output for this round passes its
role file and the control-range rules.

## 5. Record the rating and merge the findings

1. If a rater ran, record its score and three reasons in the round log, and
   name the reviewed pass.
   Completion criterion: Each score names its pass and has no later song changes
   attributed to it.
2. Do not launch a second rater for a rated pass.
   Completion criterion: Each pass has at most one rater run.
3. Merge all milestone role outputs into `roundN-merged.md`, per the Merged
   list section of [REFERENCE-ROUNDS.md](REFERENCE-ROUNDS.md).
   Completion criterion: Each finding of each role is in one item of the list
   or under "Conflicts".
4. Give the owner the merged list. In Evaluation, do not apply any item. In
   the Improvement loop, continue at step 6.
   Completion criterion: The list states each item's status and the pass that
   its score describes.

## 6. Apply the stop rules

Before you change the reviewed pass in the Improvement loop, do these steps.
The rater's score is information for the owner. It does not start or stop a
round.

1. Check if one of these stop rules applies:
   - The merged list has no correctness item over the audibility bar, and the
     owner selects no taste item or audition.
   - The round count reached the maximum. The maximum is the limit of the
     artist profile, or the one in the Generic targets section of
     [REFERENCE-ROUNDS.md](REFERENCE-ROUNDS.md).
   - The owner's notes call the song done, or change its direction.

   Completion criterion: The round log names the reviewed pass and each stop
   rule that applies.
2. If no stop rule applies, continue at step 7.
   Completion criterion: The round log records the next step.
3. If a stop rule applies, keep the reviewed pass and skip step 7.
   Completion criterion: The reviewed pass stays unchanged.
4. After a stop rule, if the user asked for a master, continue at step 8;
   otherwise continue at step 9.
   Completion criterion: The round log names step 8 or step 9.

## 7. Integrate the findings

1. Apply each correctness item without asking the owner.
   Completion criterion: Each correctness item is applied in the working copy.
2. Verify each applied correctness item with the tool that measured it. If the
   measurement improved and the gate passes, keep it.
   Completion criterion: Each correctness item has one line in the merged
   list: built and verified, or reverted with its reason.
3. Update the merged list: the correctness items as done, then the taste items,
   the auditions, and the conflicts. Until the owner selects a taste item or an
   audition, do not apply it. The owner can select "all". Then the owner keeps
   or rejects each change by ear on the A/B page (step 9.3).
   Completion criterion: Each applied taste item and audition has the owner's
   choice in the round log.
4. Record each decided item of the merged list in the round log, with a
   reason. Use the accepted table or the rejected table. Keep undecided owner
   choices pending.
   Completion criterion: Each rejection of a conflict names the note, the rule,
   or the earlier round.
5. Build the next pass with the accepted items.
   Completion criterion: The accepted table states each change as built, with
   bars and tracks.
6. Pass the mechanical gate (step 3) on the new pass.
   Completion criterion: The gate passes.
7. Start the next round at step 4 at the next milestone.
   Do not apply a previous pass's score to the new pass.
   Completion criterion: The next round reviews the new pass, or the report
   names the pending milestone.

## 8. Master the song

Read [MASTER-SONG.md](MASTER-SONG.md). Do its substeps in order.
Completion criterion: You decided on the mastering engineer's recommendation.
For Mastering, you saved and measured any fitted master.

## 9. Get the owner's ear

1. Copy the completed pass and its final render to `SONG_FOLDER`. The final
   render is the application render of step 8, or else the last `master.wav`
   that passed the gate.
   Completion criterion: `SONG_FOLDER` holds the completed song and final WAV.
2. If metadata exists, copy it beside the song with the matching `.meta.json`
   name.
   Completion criterion: `SONG_FOLDER` holds the available metadata and every
   other output that the artist profile requires.
3. If the profile names an A/B listening tool, build a page that compares this
   pass with the last delivered pass, with one row for each change.
   Completion criterion: The A/B comparison page exists on disk.
4. Give the owner the A/B page's path. Do not open or play the page yourself.
   Completion criterion: The owner has the page's path, or the profile names
   no tool.
5. Search the sample and library paths of the delivered song for paths in the
   review folder.
   Completion criterion: No path points into the review folder, or you keep
   those files and your report names the dependency.
6. If the owner gives notes, record them in the round log before the next
   round, and put each judgement that outlasts the next version in the
   standing notes.
   Completion criterion: Each note is in the round log, the standing notes, or
   the artist profile.
7. Apply the owner's keep and reject choices from the A/B page.
   Completion criterion: Every A/B choice is reflected in the working copy, or
   your report says that listening is pending.

## 10. Report

1. Report each pass, its gate result, each score, the stop rule, and the open
   questions that need ears. Name the pass for each score.
   If the song changed after that rating, state that no rating covers the
   final pass.
   Completion criterion: The owner can decide the next step without the logs.

## Completion criterion

- Improvement loop: a stop rule applies, the round log records each decision
  with a reason, and the report says which judgements need listening.
- Evaluation: the report gives the requested findings or rating and the
  limits of their evidence.
- Recommendation and Role: the role output is in the review folder.
- Mastering: the fitted master is in `SONG_FOLDER`, and the report states its
  measurement limits.
