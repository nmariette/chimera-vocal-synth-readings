# Accents: text → plan, chosen by one id

An **accent** is how a voice says words: a language plus the accent it is said in. CHIMERA has
three, all English:

| id | label | what it is |
|---|---|---|
| `en-original` | Original | the default: the dictionary's phrases, planned by the shared planner |
| `en-california` | California | [conversational Southern California English](california.md) |
| `en-australian` | Australian | [General Australian English](australian.md), stage 1: segmental only |

The engine only ever sees the `Plan` an accent returns. An accent is not a body, a tone, a register
or a language: those stay where they were (voice presets, `PlanOptions.body`, the language chips).
`PlanOptions.accent` is a pitch-excursion scalar and has nothing to do with this.

## The enum

[`phonetics/accent.rs`](../crates/chimera/src/phonetics/accent.rs):

```rust
pub enum Accent {
    Original,   // "en-original", the default
    California, // "en-california"
    Australian, // "en-australian", stage 1: the segmental rules
}

impl Accent {
    pub const ALL: &[Accent] = &[Accent::Original, Accent::California, Accent::Australian];
    pub fn id(&self) -> &'static str;
    pub fn label(&self) -> &'static str;   // "Original", "California"
    pub fn note(&self) -> &'static str;    // the Voice menu's tooltip: "American accent", or ""
    pub fn language(&self) -> Lang;        // the accent is tied to its language
    pub fn applies(&self, req: &SpeechRequest) -> bool;
    pub fn read(&self, req: &SpeechRequest, g2p: &EnglishG2P) -> (Vec<Phrase>, Plan);
}
```

An enum and a `match`, not a trait and a registry: a handful of accents don't need dynamic
dispatch, and there is no Cargo feature gating them, so every accent is compiled in. `Accent::read`'s
arms are the front ends: `EnglishG2P::to_phrases` + `plan_phrases`,
[`california::read`](../crates/chimera/src/phonetics/california.rs), which is unchanged, and the
segmental rules in [`australian::read`](../crates/chimera/src/phonetics/australian.rs), which are a
rule set over the English reader. Adding an accent is a variant, its arm, an id, a label, and (if it
differs) a language.

- `SpeechRequest` is the text, the caller's `PlanOptions`, whether the text is IPA, and whether the
  app's mixed reader says it (Han characters or a line of pinyin): a language's own accent isn't
  what reads that.
- `read_with(id, req, g2p)` falls back to the default accent when this build doesn't have the one
  asked for, or when it doesn't apply, and returns the accent that said the text.

`Accent` serialises as its id, so a URL, a project and the CLI carry `en-california`. The spellings
from before the ids are aliases: `california` → `en-california`, `original` → `en-original`.

## Where the id travels

| Layer | Shape |
|---|---|
| Page state | `useSpeech.accent` (`src/ui/speech.ts`); the Voice menu is built from `accents(text, lang, ipa)`'s `{ id, label, language, note, applies, default }` |
| URL | `?accent=en-california`; `?voice=california` is the name it had and still opens it |
| wasm | `speech { text, options, accent, ipa?, mixed? }` → `{ accent, phrases, plan }`; `accents { text?, lang?, ipa? }` → the menu's list. `californiaSpeech` is kept as the old name of the first, replying `[phrases, plan]` as it did |
| Plugin project | `speech { text, ipa, accent, rate, startLine }`; a project saved before the ids has `california: true/false` instead, which names the same two accents |
| Plugin bridge | `{"type":"speech","accent":"en-california"}`; `california` is still accepted |
| CLI | `chimera render text <out> [text] [body] --accent en-australian`; `--dialect california` is the old name of the option and the old values still resolve |

## What stays off the enum

The live-note planners (`src/phonetics/sing.rs`: `plan_note_on`/`plan_note_off`) run on the audio
thread and allocate nothing. They are deliberately not accents; accents plan whole utterances of
text, off the audio thread.

## Why not a trait and a registry

Asked upstream before building this (issue #289). The answer was an enum and a `match`: not a trait,
a registry or wrapper modules for three accents, no Cargo features, and "accent" rather than
"reading" because that is the word the app uses. If a fourth accent shows the need for more, that is
the time to add it.

## Tests

- `cargo test -p chimera --test accents`: the enum's ids, labels, languages and aliases;
  `en-original` and `en-california` saying exactly what the paths they wrap said (plans compared as
  JSON, since a gesture's unset control is NaN); the mixed reader's text, IPA and other languages not
  being an accent's; and `en-australian` saying its own rules word by word, with every phone of its
  plans placeable (no "?" in the plan).
- `cargo test -p chimera --lib accent`: the enum's metadata, `applies`, `read_with`'s fallback, and
  the id's serde round trip (an old spelling, and an unknown one keeping the default).
  `--lib australian`: every phone the accent writes is one the planner can place, for every body,
  with a duration — the trap a pronunciation-only accent falls into silently.
- `cargo test -p chimera-cli`: `--accent`, `--dialect`, the old values, and an unknown accent naming
  what this build has.
- `cargo test -p chimera-plugin` (`tests/core.rs`) and `crates/chimera-plugin/src/speech.rs`: a
  project with `california: true` still says the accent; a project with no accent says the default.
- `bun test tests`: `src/ui/voices.ts`'s menu built from the enum's metadata (the accent entry
  greyed out for IPA, another chip and the mixed reader's text), and `tests/words.test.ts` saying
  California through `readWith`.
- `tools/e2e.ts` and `tools/plugin-e2e.ts` check the page and the plugin through both URL names and
  the bridge (they need a browser or the harness).
