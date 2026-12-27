# Prose slop

Keep the true meaning and any required distinct voice. Remove prose that hides
the point or that conflicts with its owner.

## Writing policy: ASD-STE100

This section owns the writing policy for all documentation, skills, and agent
tools in this repository. Other files point here.

- Use strict ASD-STE100 Simplified Technical English (STE) for procedures,
  instructions, skills, agent definitions, safety text, and error messages.
- Apply the STE rules to descriptive technical documentation too.
- Do not apply STE to code, identifiers, command syntax, quoted owner words, or
  a required distinct voice. If a branch needs a distinct voice, the skill must
  name that branch and its boundary.

The official standard has copyright protection. Do not copy it into the
repository. If a source is necessary, link to the
[official ASD-STE100 site](https://asd-ste100.org).

## STE checks

Use these checks after the evidence pass. Form alone does not prove that a
claim is true.

- Use one word for one meaning. Use the term that the code uses.
- Use simple, common words. Use technical names and technical verbs when the
  domain requires them.
- Do not use phrasal verbs, contractions, idioms, or Latin abbreviations.
- For an instruction or a rule, use the imperative, "must", or "do not". Do not
  use "should", "may", or "might". Use "can" only for ability or possibility.
- Use simple tenses and the active voice. Avoid "-ing" verb forms.
- Write one topic in each sentence and one action in each procedural step.
- Keep procedural sentences to 20 words or fewer. Keep descriptive sentences
  to 25 words or fewer. A code span counts as one word.
- Put a condition before its instruction. Do not join clauses with a semicolon.
- Use noun clusters of three words or fewer.
- Use a vertical list for a sequence or for three or more parallel items.

Do not delete a needed fact to make a text shorter. STE changes the form, not
the content.

## Meaning and voice

1. Identify the reader and the purpose of the text.
   For a personal draft, use the author's examples or the draft itself.
   Completion criterion: You know which terms and features of the voice to keep.
2. Test each proposed cut in context.
   If the next paragraph can open the text, check the first for unique facts.
   Completion criterion: No cut removes a condition, warning, or useful example.
3. If you revise the text, compare each claim with the original.
   Completion criterion: Names, values, units, sources, and uncertainty agree.
   The sequence of actions and the author's position remain clear.

For example, shorten "It is worth noting that the export took about 3 s in
one trial" to "The export took about 3 s in one trial." Keep both limits.
"Exports take 3 s" turns one estimate into a general claim.

Do not invent a cause, a number, or a personal experience to make prose
more specific. If a claim needs evidence, identify the gap.

## Empty framing

Inspect these candidates:

- an introduction that delays the actual point
- a rhetorical question or fragment used only for emphasis
- a vague declaration with no concrete information
- text about what the document will say
- a transition that the heading already supplies
- a heading that fits any section and gives no clue to its contents

Read the headings alone. Keep standard names such as "Installation" when
they help the reader find a task. Check links before you rename a heading.

## Inflated style

Inspect these candidates:

- business or trend words that replace a specific claim
- repeated contrasts that restate one conclusion
- absolute claims without evidence
- repeated sentence patterns that imply false equivalence
- modifiers or passive clauses that hide the actor or claim
- short fragments that hide a condition or the relation between events

Use the precise verb where the facts support it. For example, change
"has the ability to export" to "can export". Do not vary a technical term
for style or remove a word solely because it appears on a list.

## Stale information

Inspect these candidates:

- historical notes with no current constraint
- TODO items with no owner, condition, or work item
- descriptions of removed files, commands, or behavior
- summaries that omit evidence needed for action

If history explains a current constraint or prevents a rejected decision, keep
it. If necessary, move that fact to its durable owner.
