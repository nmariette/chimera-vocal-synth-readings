//! Readings: the text → plan step behind one trait and a registry.
//!
//! A reading is a **language plus accent pair**, not an accent bolted onto every language: its id
//! names both (`en-original`, `en-california`), and its [`Reading::language`] is the language it
//! reads. The trait is what the browser, the plugin and the CLI select a reading by; the engine
//! only ever sees the [`Plan`] it returns.
//!
//! - `en-original` is CHIMERA's own English reading: the dictionary, weak forms and calibrated
//!   planner in [`english`](super::english) and [`planner`](super::planner).
//! - `en-california` is the conversational Southern California reading in
//!   [`california`](super::california), which keeps the same dictionary and phoneme inventory and
//!   adds its own connected speech, rhythm, vowels, consonants and prosody.
//!
//! **Runtime selection** is by id: every reading this build has is compiled in ([`READINGS`]) and
//! picked by [`reading`]/[`read_with`]. The browser's wasm module has no imports, so a reading is
//! never loaded at runtime, only chosen. **Build-time selection** is the Cargo feature that gates
//! an entry (`reading-california`): a trim build leaves it out and the registry then has the
//! default reading alone; a saved project or URL that names it falls back to the default.
//!
//! The live-note planners ([`sing::plan_note_on`](super::sing::plan_note_on) and
//! [`sing::plan_note_off`](super::sing::plan_note_off)) are deliberately **not** readings: they run
//! on the audio thread and allocate nothing, so nothing here puts a `dyn Reading` in their path.
//! Readings plan whole utterances of text, off the audio thread.

use super::Phrase;
use super::Plan;
use super::english::EnglishG2P;
use super::mandarin::MandarinLexicon;
use super::planner::{PhraseInput, PlanOptions, plan_phrases};
use super::spanish::Dialect;
use super::spanish::SpanishG2P;
use super::syllables::Lang;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// The default reading's id: CHIMERA's own English.
pub const ORIGINAL: &str = "en-original";
/// The California English reading's id.
pub const CALIFORNIA: &str = "en-california";

/// The registry's name for `id`. The old spellings are kept as aliases, so a saved project, a URL
/// or a script written for the `california: true` / `--dialect california` days still names its
/// reading. A name the registry doesn't know is returned as it is: [`reading`] finds nothing.
pub fn canonical_id(id: &str) -> &str {
    match id {
        "original" => ORIGINAL,
        "california" => CALIFORNIA,
        other => other,
    }
}

/// A reading's stable id (`en-original`, `en-california`), as the UI, a URL, a plugin project and
/// the CLI carry it. Serialised as a plain string; an old spelling (`california`) is read as its id.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct ReadingId(Cow<'static, str>);

/// Deserialised through [`ReadingId::new`], so a project saved before the ids still names its
/// reading.
impl<'de> Deserialize<'de> for ReadingId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(ReadingId::new(String::deserialize(d)?))
    }
}

impl ReadingId {
    /// `id`, its alias resolved (`california` → `en-california`). A name no reading has is kept as
    /// written: [`reading`] then finds nothing and the caller falls back to the default.
    pub fn new(id: impl Into<Cow<'static, str>>) -> Self {
        let id = id.into();
        // a known alias borrows the registry's own string; any other id keeps what it was given
        match id.as_ref() {
            "original" => ReadingId(Cow::Borrowed(ORIGINAL)),
            "california" => ReadingId(Cow::Borrowed(CALIFORNIA)),
            _ => ReadingId(id),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this is the default reading (`en-original`): the one Speak says when none is chosen.
    pub fn is_default(&self) -> bool {
        self.as_str() == ORIGINAL
    }
}

impl Default for ReadingId {
    fn default() -> Self {
        ReadingId(Cow::Borrowed(ORIGINAL))
    }
}

impl std::fmt::Display for ReadingId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<&'static str> for ReadingId {
    fn from(id: &'static str) -> Self {
        ReadingId::new(id)
    }
}

impl From<String> for ReadingId {
    fn from(id: String) -> Self {
        ReadingId::new(id)
    }
}

/// What a reading reads: the text and the options the caller planned it with, and what the caller
/// knows of it that the text alone doesn't say.
#[derive(Clone, Debug)]
pub struct SpeechRequest<'a> {
    pub text: &'a str,
    /// the planner's options as the caller set them (body, t0, rate, f0, intonation, the language
    /// of Latin-script words). `accent` here is the pitch-excursion scalar it always was, not a
    /// reading: the reading is the id the caller looks up.
    pub options: PlanOptions,
    /// the text is IPA, which no reading reads (they read words)
    pub ipa: bool,
    /// the Spanish dialect preset, for a reading with a Spanish word reader; `None` keeps the
    /// neutral default the other front ends use
    pub dialect: Option<Dialect>,
    /// the app's mixed reader says this text (Han characters or a line of pinyin), so a language's
    /// own reading isn't what reads it. The plugin and CLI read such text as English and leave
    /// this false, as they always did.
    pub mixed: bool,
}

impl<'a> SpeechRequest<'a> {
    /// Text said as words: not IPA, no mixed script, the neutral Spanish dialect.
    pub fn new(text: &'a str, options: PlanOptions) -> Self {
        SpeechRequest { text, options, ipa: false, dialect: None, mixed: false }
    }

    pub fn with_ipa(mut self, ipa: bool) -> Self {
        self.ipa = ipa;
        self
    }

    pub fn with_dialect(mut self, dialect: Option<Dialect>) -> Self {
        self.dialect = dialect;
        self
    }

    pub fn with_mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }
}

/// The dictionaries a reading reads through. They are the caller's (the page, the plugin and the
/// CLI each load one English dictionary), never built into a reading: an English reading uses
/// [`english`](SpeechResources::english) alone and the other two stay empty.
pub struct SpeechResources<'a> {
    pub english: &'a EnglishG2P,
    /// the Spanish reader, with `req.dialect` applied by the caller
    pub spanish: &'a SpanishG2P,
    pub mandarin: &'a MandarinLexicon,
}

/// What a reading reads: the pronunciations it produced, for highlighting and for the phone line,
/// and the plan its own rules timed.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadOutput {
    pub phrases: Vec<Phrase>,
    pub plan: Plan,
}

/// Why a reading couldn't read a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingError {
    /// The reading doesn't read this request (another language, IPA, the mixed reader's text).
    /// [`read_with`] falls back to the default reading before it reports this.
    NotApplicable { reading: &'static str },
}

impl std::fmt::Display for ReadingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadingError::NotApplicable { reading } => write!(f, "{reading} does not read this text"),
        }
    }
}

impl std::error::Error for ReadingError {}

/// Text → the same [`Plan`] the engine plays, with the pronunciations the reading said.
///
/// Implementations are stateless unit structs: one static value each in [`READINGS`], no
/// `Box<dyn Reading>`, nothing loaded at runtime. They are shared between threads like any other
/// static (`Sync`): a reading holds no state, so two threads can plan with one at once.
pub trait Reading: Sync {
    /// Stable id for UI state, a URL, a plugin project and the CLI (`en-original`,
    /// `en-california`).
    fn id(&self) -> &'static str;
    /// What the UI calls it ("Original", "California").
    fn label(&self) -> &'static str;
    /// The language it reads: the accent is tied to its language, so a reading is a
    /// language-plus-accent pair rather than an accent for every language.
    fn language(&self) -> Lang;
    /// A short note the menu shows beside it ("American accent"); `""` for none.
    fn note(&self) -> &'static str {
        ""
    }
    /// Whether this reading reads this request at all: its language, words rather than IPA, and
    /// text the app reads as that language.
    fn applies(&self, req: &SpeechRequest<'_>) -> bool;
    /// Read the text into phrases and their plan.
    fn read(&self, req: &SpeechRequest<'_>, res: &SpeechResources<'_>) -> Result<ReadOutput, ReadingError>;
}

/// CHIMERA's own English: the dictionary's phrases, planned by the shared planner. This is the
/// reading Speak has always said English in.
struct OriginalEnglish;

impl Reading for OriginalEnglish {
    fn id(&self) -> &'static str {
        ORIGINAL
    }

    fn label(&self) -> &'static str {
        "Original"
    }

    fn language(&self) -> Lang {
        Lang::En
    }

    fn applies(&self, req: &SpeechRequest<'_>) -> bool {
        req.options.lang == Lang::En && !req.ipa && !req.mixed
    }

    fn read(&self, req: &SpeechRequest<'_>, res: &SpeechResources<'_>) -> Result<ReadOutput, ReadingError> {
        let phrases = res.english.to_phrases(req.text);
        let inputs: Vec<PhraseInput> = phrases.iter().map(PhraseInput::from).collect();
        let plan = plan_phrases(&inputs, &req.options);
        Ok(ReadOutput { phrases, plan })
    }
}

/// Conversational California English: [`california::read`](super::california::read), which keeps
/// the same dictionary and lexically-stressed phones and adds its own connected speech, rhythm,
/// vowels, consonants and prosody. Speaks English words only.
// a build without `reading-california` has no entry for it (and so nothing names it), but the
// wrapper stays compiled: the file reads the same in every build, only the registry differs
#[cfg_attr(not(feature = "reading-california"), allow(dead_code))]
struct CaliforniaEnglish;

impl Reading for CaliforniaEnglish {
    fn id(&self) -> &'static str {
        CALIFORNIA
    }

    fn label(&self) -> &'static str {
        "California"
    }

    fn language(&self) -> Lang {
        Lang::En
    }

    fn note(&self) -> &'static str {
        "American accent"
    }

    fn applies(&self, req: &SpeechRequest<'_>) -> bool {
        req.options.lang == Lang::En && !req.ipa && !req.mixed
    }

    fn read(&self, req: &SpeechRequest<'_>, res: &SpeechResources<'_>) -> Result<ReadOutput, ReadingError> {
        let (phrases, plan) = super::california::read(res.english, req.text, &req.options);
        Ok(ReadOutput { phrases, plan })
    }
}

/// The readings this build has, the default first. Runtime selection is by id within this list: a
/// reading compiled out is not there to pick.
#[cfg(feature = "reading-california")]
pub static READINGS: &[&'static dyn Reading] = &[&OriginalEnglish, &CaliforniaEnglish];

/// The readings this build has, the default first: a build without `reading-california` reads
/// English one way.
#[cfg(not(feature = "reading-california"))]
pub static READINGS: &[&'static dyn Reading] = &[&OriginalEnglish];

/// Every reading this build has, the default first (the Voice menu is built from these).
pub fn readings() -> &'static [&'static dyn Reading] {
    READINGS
}

/// The reading with this id, its aliases resolved (`california` → `en-california`); `None` when
/// this build doesn't have it (compiled out) or no reading has that name.
pub fn reading(id: &str) -> Option<&'static dyn Reading> {
    let id = canonical_id(id);
    READINGS.iter().copied().find(|r| r.id() == id)
}

/// The default reading: the one Speak says English in when none is chosen, and the one a build
/// without a requested reading falls back to.
pub fn default_reading() -> &'static dyn Reading {
    reading(ORIGINAL).unwrap_or(&OriginalEnglish)
}

/// Read `text` with `id`'s reading, or with the default one when this build doesn't have it or it
/// doesn't apply to this request. The reading that read is returned with its output, so the UI
/// shows what was said rather than what was asked for. `Err` only when even the default reading
/// doesn't apply (IPA, another language's text).
pub fn read_with(id: &str, req: &SpeechRequest<'_>, res: &SpeechResources<'_>) -> Result<(&'static dyn Reading, ReadOutput), ReadingError> {
    let chosen = reading(id).filter(|r| r.applies(req)).unwrap_or_else(default_reading);
    if !chosen.applies(req) {
        return Err(ReadingError::NotApplicable { reading: chosen.id() });
    }
    Ok((chosen, chosen.read(req, res)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_lists_the_default_first_with_metadata() {
        let all = readings();
        assert_eq!(all[0].id(), ORIGINAL, "the default reading comes first");
        assert_eq!(all[0].language(), Lang::En);
        assert!(!all[0].label().is_empty());
        let mut ids: Vec<&str> = all.iter().map(|r| r.id()).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "ids are unique: the UI and project state key on them");
        for r in all {
            assert!(!r.label().is_empty(), "{}: a menu entry needs a label", r.id());
        }
    }

    #[test]
    fn a_reading_is_found_by_its_id_or_its_old_name() {
        assert_eq!(reading(ORIGINAL).map(|r| r.id()), Some(ORIGINAL));
        assert_eq!(reading("original").map(|r| r.id()), Some(ORIGINAL));
        assert!(reading("en-newjersey").is_none());
        assert_eq!(canonical_id("california"), CALIFORNIA);
        assert_eq!(canonical_id("en-california"), CALIFORNIA);
        assert_eq!(canonical_id("en-newjersey"), "en-newjersey");
    }

    #[test]
    fn reading_ids_carry_the_old_names_over_to_the_ids() {
        assert_eq!(ReadingId::from("california").as_str(), CALIFORNIA);
        assert_eq!(ReadingId::from("original").as_str(), ORIGINAL);
        assert_eq!(ReadingId::from("en-california").as_str(), CALIFORNIA);
        assert_eq!(ReadingId::default(), ReadingId::from(ORIGINAL));
        assert!(ReadingId::default().is_default());
        assert!(!ReadingId::from(CALIFORNIA).is_default());
        // an unknown name stays itself: the lookup decides what to do, the id doesn't invent a map
        assert_eq!(ReadingId::from("fr-meridional").as_str(), "fr-meridional");
        assert_eq!(ReadingId::from(String::from("california")).as_str(), CALIFORNIA);
        // project state, URLs and the wasm ABI carry a plain string
        assert_eq!(serde_json::to_value(ReadingId::from(CALIFORNIA)).unwrap(), serde_json::json!(CALIFORNIA));
        assert_eq!(serde_json::from_value::<ReadingId>(serde_json::json!("california")).unwrap(), ReadingId::from(CALIFORNIA));
    }

    fn request<'a>(text: &'a str, lang: Lang, ipa: bool, mixed: bool) -> SpeechRequest<'a> {
        SpeechRequest::new(text, PlanOptions { lang, english_speech: true, ..Default::default() }).with_ipa(ipa).with_mixed(mixed)
    }

    #[test]
    fn a_reading_applies_to_words_in_its_language_and_not_to_ipa_or_mixed_text() {
        for r in readings() {
            assert!(r.applies(&request("Hello world.", Lang::En, false, false)), "{}", r.id());
            assert!(!r.applies(&request("Hello world.", Lang::En, true, false)), "{}: IPA is not words", r.id());
            assert!(!r.applies(&request("你好 world", Lang::En, false, true)), "{}: the mixed reader says this", r.id());
            assert!(!r.applies(&request("Hola mundo.", Lang::Es, false, false)), "{}: another language", r.id());
            assert!(!r.applies(&request("Merhaba dünya.", Lang::Tr, false, false)), "{}: another language", r.id());
        }
    }

    #[test]
    #[cfg(feature = "reading-california")]
    fn california_is_compiled_in_by_default() {
        // the default feature set ships both readings; `cargo test -p chimera --no-default-features`
        // is the build-time-trimming case, where this test is compiled out
        let ca = reading(CALIFORNIA).expect("reading-california is a default feature");
        assert_eq!(ca.language(), Lang::En);
        assert_eq!(ca.label(), "California");
        assert_eq!(ca.note(), "American accent");
        assert!(readings().iter().any(|r| std::ptr::eq(*r, ca)));
    }

    #[test]
    #[cfg(not(feature = "reading-california"))]
    fn a_trim_build_has_the_default_reading_alone() {
        assert_eq!(readings().len(), 1);
        assert!(reading(CALIFORNIA).is_none());
        // a project or URL that names the compiled-out reading falls back to the default
        let res = SpeechResources { english: &EnglishG2P::default(), spanish: &SpanishG2P::new(), mandarin: &MandarinLexicon::default() };
        let (chosen, _) = read_with(CALIFORNIA, &request("Hello world.", Lang::En, false, false), &res).unwrap();
        assert_eq!(chosen.id(), ORIGINAL);
    }

    #[test]
    fn read_with_reports_a_request_no_reading_reads() {
        let res = SpeechResources { english: &EnglishG2P::default(), spanish: &SpanishG2P::new(), mandarin: &MandarinLexicon::default() };
        // IPA and other languages are the caller's own front ends, not a reading
        for req in [request("həˈloʊ", Lang::En, true, false), request("Hola mundo.", Lang::Es, false, false)] {
            match read_with(CALIFORNIA, &req, &res) {
                Err(e) => assert_eq!(e, ReadingError::NotApplicable { reading: ORIGINAL }),
                Ok(_) => panic!("no reading reads IPA or another language's words"),
            }
        }
    }
}
