//! Accents: how an English text is said, chosen by one id.
//!
//! An accent is a language-plus-accent pair: its id names both (`en-original`, `en-california`), and
//! [`Accent::language`] is the language it reads. The engine only ever sees the [`Plan`] an accent
//! returns.
//!
//! This is an enum and a `match`, not a trait and a registry: a handful of accents don't need dynamic
//! dispatch, and with no Cargo feature gating them every accent is compiled in. Adding one is a
//! variant, its `match` arm in [`Accent::read`], an id, a label and (if it differs) a language.
//!
//! - [`Accent::Original`] is CHIMERA's own English: the dictionary, weak forms and calibrated
//!   planner in [`english`](super::english) and [`planner`](super::planner).
//! - [`Accent::California`] is the conversational Southern California accent in
//!   [`california`](super::california), which keeps the same dictionary and phoneme inventory and
//!   adds its own connected speech, rhythm, vowels, consonants and prosody.
//! - [`Accent::Australian`] is General Australian English, stage 1: the segmental rules in
//!   [`australian`](super::australian) over the English reader's phones (no rhythm or melody yet).
//!
//! The selection travels as [`Accent::id`]: a URL, a plugin project, the wasm call and the CLI say
//! `en-california`, and the spellings from before the ids (`california`, `original`) are aliases for
//! them ([`canonical_id`]).
//!
//! The live-note planners ([`sing::plan_note_on`](super::sing::plan_note_on) and
//! [`sing::plan_note_off`](super::sing::plan_note_off)) are deliberately **not** accents: they run
//! on the audio thread and allocate nothing. Accents plan whole utterances of text, off the audio
//! thread.

use super::Phrase;
use super::Plan;
use super::english::EnglishG2P;
use super::planner::{PhraseInput, PlanOptions, plan_phrases};
use super::syllables::Lang;
use serde::{Deserialize, Serialize};

/// The default accent's id: CHIMERA's own English.
pub const ORIGINAL: &str = "en-original";
/// The California English accent's id.
pub const CALIFORNIA: &str = "en-california";
/// The Australian English accent's id.
pub const AUSTRALIAN: &str = "en-australian";

/// The accent an id names. The old spellings are kept as aliases, so a saved project, a URL or a
/// script written for the `california: true` / `--dialect california` days still names its accent.
/// A name no accent has is returned as it is: [`Accent::from_id`] then finds nothing.
pub fn canonical_id(id: &str) -> &str {
    match id {
        "original" => ORIGINAL,
        "california" => CALIFORNIA,
        "australian" => AUSTRALIAN,
        other => other,
    }
}

/// How English words are said: the language they are said in and the accent they are said with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Accent {
    /// CHIMERA's own English: the dictionary's phrases, planned by the shared planner.
    #[default]
    Original,
    /// Conversational California English: keeps the same dictionary and lexically-stressed phones
    /// and adds its own connected speech, rhythm, vowels, consonants and prosody.
    California,
    /// General Australian English, stage 1: the dictionary's phones said with Australian vowel
    /// qualities and non-rhoticity. Segmental only; its rhythm and melody come next.
    Australian,
}

impl Accent {
    /// Every accent this build has, the default first: what the Voice menu lists and the CLI
    /// accepts.
    pub const ALL: &[Accent] = &[Accent::Original, Accent::California, Accent::Australian];

    /// Stable id for UI state, a URL, a plugin project and the CLI (`en-original`,
    /// `en-california`).
    pub fn id(&self) -> &'static str {
        match self {
            Accent::Original => ORIGINAL,
            Accent::California => CALIFORNIA,
            Accent::Australian => AUSTRALIAN,
        }
    }

    /// What the UI calls it ("Original", "California").
    pub fn label(&self) -> &'static str {
        match self {
            Accent::Original => "Original",
            Accent::California => "California",
            Accent::Australian => "Australian",
        }
    }

    /// A short note the menu shows beside it ("American accent"); `""` for none.
    pub fn note(&self) -> &'static str {
        match self {
            Accent::Original => "",
            Accent::California => "American accent",
            Accent::Australian => "Australian accent",
        }
    }

    /// The language it reads: the accent is tied to its language, so it only exists for that one.
    pub fn language(&self) -> Lang {
        Lang::En
    }

    /// The accent an id names, its aliases resolved (`california` → `en-california`); `None` for a
    /// name no accent has.
    pub fn from_id(id: &str) -> Option<Accent> {
        match canonical_id(id) {
            ORIGINAL => Some(Accent::Original),
            CALIFORNIA => Some(Accent::California),
            AUSTRALIAN => Some(Accent::Australian),
            _ => None,
        }
    }

    /// Whether it says this text at all: its language, words rather than IPA, and text the app reads
    /// as that language (not the mixed reader's: see [`SpeechRequest::mixed`]).
    pub fn applies(&self, req: &SpeechRequest<'_>) -> bool {
        self.language() == req.options.lang && !req.ipa && !req.mixed
    }

    /// Text → the same [`Plan`] the engine plays, with the pronunciations it said.
    pub fn read(&self, req: &SpeechRequest<'_>, g2p: &EnglishG2P) -> (Vec<Phrase>, Plan) {
        match self {
            Accent::Original => {
                let phrases = g2p.to_phrases(req.text);
                let inputs: Vec<PhraseInput> = phrases.iter().map(PhraseInput::from).collect();
                (phrases, plan_phrases(&inputs, &req.options))
            }
            Accent::California => super::california::read(g2p, req.text, &req.options),
            Accent::Australian => super::australian::read(g2p, req.text, &req.options),
        }
    }
}

/// Serialised as its id: a project, a URL and the CLI carry `en-california`, not a number.
impl Serialize for Accent {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

/// Read through [`Accent::from_id`]: an old spelling names its accent, and one this version doesn't
/// have (a project from another build) keeps [`Accent::default`] rather than failing the load.
impl<'de> Deserialize<'de> for Accent {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Accent::from_id(&String::deserialize(d)?).unwrap_or_default())
    }
}

/// What an accent reads: the text and the options the caller planned it with, and what the caller
/// knows of it that the text alone doesn't say.
#[derive(Clone, Debug)]
pub struct SpeechRequest<'a> {
    pub text: &'a str,
    /// the planner's options as the caller set them (body, t0, rate, f0, intonation, the language of
    /// Latin-script words). `accent` here is the pitch-excursion scalar it always was, not which
    /// accent says the text: that is the [`Accent`] the caller looks up.
    pub options: PlanOptions,
    /// the text is IPA, which no accent reads (they read words)
    pub ipa: bool,
    /// the app's mixed reader says this text (Han characters or a line of pinyin), so a language's
    /// own accent isn't what reads it. The plugin and CLI read such text as English and leave this
    /// false, as they always did.
    pub mixed: bool,
}

impl<'a> SpeechRequest<'a> {
    /// Text said as words: not IPA, no mixed script.
    pub fn new(text: &'a str, options: PlanOptions) -> Self {
        SpeechRequest { text, options, ipa: false, mixed: false }
    }

    pub fn with_ipa(mut self, ipa: bool) -> Self {
        self.ipa = ipa;
        self
    }

    pub fn with_mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }
}

/// Why no accent read a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccentError {
    /// The accent that was asked for, and the default one, don't read this request (IPA, another
    /// language's text, the mixed reader's).
    NotApplicable { accent: Accent },
}

impl std::fmt::Display for AccentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AccentError::NotApplicable { accent } => write!(f, "{} does not read this text", accent.id()),
        }
    }
}

impl std::error::Error for AccentError {}

/// Say `text` with `id`'s accent, or with the default accent when that id names none this build has
/// or the accent doesn't apply to this request. The accent that said it comes back with the
/// pronunciations and the plan, so the UI shows what was said rather than what was asked for. `Err`
/// only when even the default accent doesn't apply (IPA, another language's text).
pub fn read_with(id: &str, req: &SpeechRequest<'_>, g2p: &EnglishG2P) -> Result<(Accent, Vec<Phrase>, Plan), AccentError> {
    let chosen = Accent::from_id(id).filter(|a| a.applies(req)).unwrap_or_default();
    if !chosen.applies(req) {
        return Err(AccentError::NotApplicable { accent: chosen });
    }
    let (phrases, plan) = chosen.read(req, g2p);
    Ok((chosen, phrases, plan))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request<'a>(text: &'a str, lang: Lang, ipa: bool, mixed: bool) -> SpeechRequest<'a> {
        SpeechRequest::new(text, PlanOptions { lang, english_speech: true, ..Default::default() }).with_ipa(ipa).with_mixed(mixed)
    }

    #[test]
    fn every_accent_is_compiled_in_with_unique_ids_and_a_label() {
        assert_eq!(Accent::default(), Accent::Original, "the default accent comes first");
        assert_eq!(Accent::ALL[0], Accent::Original);
        let mut ids: Vec<&str> = Accent::ALL.iter().map(|a| a.id()).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "ids are unique: the UI and project state key on them");
        for a in Accent::ALL {
            assert_eq!(a.language(), Lang::En);
            assert!(!a.label().is_empty(), "{}: a menu entry needs a label", a.id());
            assert!(!a.note().contains('\n'), "{}: the menu shows the note on one line", a.id());
        }
    }

    #[test]
    fn an_accent_is_found_by_its_id_or_its_old_name() {
        assert_eq!(Accent::from_id(ORIGINAL), Some(Accent::Original));
        assert_eq!(Accent::from_id("original"), Some(Accent::Original));
        assert_eq!(Accent::from_id(CALIFORNIA), Some(Accent::California));
        assert_eq!(Accent::from_id("california"), Some(Accent::California));
        assert_eq!(Accent::from_id("en-newjersey"), None);
        assert_eq!(canonical_id("en-california"), CALIFORNIA);
        assert_eq!(canonical_id("en-newjersey"), "en-newjersey");
        assert_eq!(Accent::California.id(), "en-california");
    }

    #[test]
    fn an_accent_applies_to_words_in_its_language_not_to_ipa_or_mixed_text() {
        for a in Accent::ALL {
            assert!(a.applies(&request("Hello world.", Lang::En, false, false)), "{}", a.id());
            assert!(!a.applies(&request("Hello world.", Lang::En, true, false)), "{}: IPA is not words", a.id());
            assert!(!a.applies(&request("你好 world", Lang::En, false, true)), "{}: the mixed reader says this", a.id());
            assert!(!a.applies(&request("Hola mundo.", Lang::Es, false, false)), "{}: another language", a.id());
            assert!(!a.applies(&request("Merhaba dünya.", Lang::Tr, false, false)), "{}: another language", a.id());
        }
    }

    #[test]
    fn a_project_and_a_url_carry_the_accent_as_its_id() {
        assert_eq!(serde_json::to_value(Accent::California).unwrap(), serde_json::json!(CALIFORNIA));
        assert_eq!(serde_json::from_value::<Accent>(serde_json::json!(CALIFORNIA)).unwrap(), Accent::California);
        // an old spelling, and a name this build doesn't have (the default rather than a failed load)
        assert_eq!(serde_json::from_value::<Accent>(serde_json::json!("california")).unwrap(), Accent::California);
        assert_eq!(serde_json::from_value::<Accent>(serde_json::json!("en-newjersey")).unwrap(), Accent::Original);
    }

    #[test]
    fn read_with_falls_back_to_the_default_and_says_which_accent_read_it() {
        let (chosen, _, _) = read_with("en-newjersey", &request("Hello world.", Lang::En, false, false), &EnglishG2P::default()).expect("the default accent reads English");
        assert_eq!(chosen, Accent::Original);
        let (chosen, _, _) = read_with("california", &request("Hello world.", Lang::En, false, false), &EnglishG2P::default()).expect("its old name reads it");
        assert_eq!(chosen, Accent::California);
        // IPA and other languages are the caller's own front ends, not an accent's
        for req in [request("həˈloʊ", Lang::En, true, false), request("Hola mundo.", Lang::Es, false, false)] {
            match read_with(CALIFORNIA, &req, &EnglishG2P::default()) {
                Err(e) => assert_eq!(e, AccentError::NotApplicable { accent: Accent::Original }),
                Ok(_) => panic!("no accent reads IPA or another language's words"),
            }
        }
    }
}
