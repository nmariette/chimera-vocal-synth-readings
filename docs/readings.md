# Readings: text → plan behind one trait

A **reading** is how a voice says words: a language plus the accent it is said in. CHIMERA has two,
both English:

| id | label | what it is |
|---|---|---|
| `en-original` | Original | the default: the dictionary's phrases, planned by the shared planner |
| `en-california` | California | [conversational Southern California English](california.md) |

The engine only ever sees the `Plan` a reading returns. A reading is not a body, a tone, a register
or a language: those stay where they were (voice presets, `PlanOptions.body`, the language chips).
`PlanOptions.accent` is a pitch-excursion scalar and has nothing to do with this.

## The trait

[`phonetics/reading.rs`](../crates/chimera/src/phonetics/reading.rs):

```rust
pub trait Reading: Sync {
    fn id(&self) -> &'static str;      // "en-original", "en-california"
    fn label(&self) -> &'static str;   // "Original", "California"
    fn language(&self) -> Lang;        // the accent is tied to its language
    fn note(&self) -> &'static str;    // the Voice menu's tooltip: "American accent", or ""
    fn applies(&self, req: &SpeechRequest) -> bool;
    fn read(&self, req: &SpeechRequest, res: &SpeechResources)
        -> Result<ReadOutput, ReadingError>;
}
```

- `SpeechRequest` is the text, the caller's `PlanOptions`, whether the text is IPA, the optional
  Spanish dialect preset, and whether the app's mixed reader says the text (Han characters or a line
  of pinyin — a language's own reading is not what reads that).
- `SpeechResources` is the dictionaries the caller loaded: the English G2P, the Spanish G2P and the
  Mandarin lexicon. An English reading reads through the first alone; nothing is built into a
  reading.
- `ReadOutput` is the phrases (the pronunciations to highlight) and their plan.
- `ReadingId` is the id as the page, a URL, a project and the CLI carry it: a string that resolves
  the old spellings (`california` → `en-california`, `original` → `en-original`).

`OriginalEnglish` wraps `EnglishG2P::to_phrases` + `plan_phrases`; `CaliforniaEnglish` wraps
[`california::read`](../crates/chimera/src/phonetics/california.rs), which is unchanged. Both are
stateless unit structs.

## The registry

```rust
static READINGS: &[&'static dyn Reading] = &[&OriginalEnglish, &CaliforniaEnglish];
pub fn reading(id: &str) -> Option<&'static dyn Reading>;
pub fn read_with(id: &str, req, res) -> Result<(&'static dyn Reading, ReadOutput), ReadingError>;
```

`&'static dyn Reading`, not `Box<dyn Reading>`: the implementations hold no state. `read_with` falls
back to the default reading when this build doesn't have the one asked for, or when it doesn't apply
to the request (IPA, another language); it returns the reading that read, so the page shows what was
said rather than what was asked for.

**Runtime selection** is by id: every reading a build has is compiled in, and the caller picks one.
The browser's wasm module has no imports, so this is the only kind of selection there is online — a
reading is never fetched or loaded at runtime.

**Build-time selection** is Cargo features, one per reading besides the default:

```toml
[features]
default = ["reading-california"]
reading-california = []
```

`#[cfg(feature = "reading-california")]` gates the registry entry. A build without it has
`en-original` alone: the Voice menu lists no accent, and a project or URL that names one falls back
to the default. Check with
`cargo test -p chimera --no-default-features` (the trimming case) and `cargo test -p chimera`.

## Where the id travels

| Layer | Shape |
|---|---|
| Page state | `useSpeech.reading` (`src/ui/speech.ts`); the Voice menu is built from `readings(text, lang, ipa)`'s `{ id, label, language, note, applies, default }` |
| URL | `?reading=en-california`; `?voice=california` is the name it had and still opens it |
| wasm | `speech { text, options, reading, ipa?, mixed?, dialect? }` → `{ reading, phrases, plan }`; `readings { text?, lang?, ipa? }` → the menu's list. `californiaSpeech` is kept as the old name of the first, replying `[phrases, plan]` as it did |
| Plugin project | `speech { text, ipa, reading, rate, startLine }`; a project saved before the ids has `california: true/false` instead, which names the same two readings |
| Plugin bridge | `{"type":"speech","reading":"en-california"}`; `california` is still accepted |
| CLI | `chimera render text <out> [text] [body] --reading en-california`; `--dialect california` is the old name of the option and the old values still resolve |

## What stays off the trait

The live-note planners (`src/phonetics/sing.rs`: `plan_note_on`/`plan_note_off`) run on the audio
thread and allocate nothing. They are deliberately not readings, and no `dyn Reading` is in their
path; readings plan whole utterances of text, off the audio thread.

## Tests

- `cargo test -p chimera --test readings`: the registry's ids, labels and languages; `en-original`
  and `en-california` saying exactly what the paths they wrap said (plans compared as JSON, since a
  gesture's unset control is NaN); the mixed reader's text, IPA and other languages not being a
  reading's; the ids and their aliases over serde.
- `cargo test -p chimera --lib reading`: registry lookup and metadata, `applies`, and the trimmed
  build's fallback under `--no-default-features`.
- `cargo test -p chimera-cli`: `--reading`, `--dialect`, the old values, and an unknown reading
  naming what this build has.
- `cargo test -p chimera-plugin` (`tests/core.rs`) and `crates/chimera-plugin/src/speech.rs`: a
  project with `california: true` still says the accent; a project with no reading says the default.
- `bun test tests`: `src/ui/voices.ts`'s menu built from the registry's metadata (the reading entry
  greyed out for IPA, another chip and the mixed reader's text), and `tests/words.test.ts` reading
  California through `readWith`.
- `tools/e2e.ts` and `tools/plugin-e2e.ts` check the page and the plugin through both URL names and
  the bridge (needs a browser or a host; not run by `cargo test`).
