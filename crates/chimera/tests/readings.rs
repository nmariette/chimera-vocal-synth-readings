//! Readings: the registry's metadata, and that the two built-in readings say exactly what the
//! paths they wrap said (the default English front end, and `california::read`). The engine and the
//! planner are untouched by the trait; a reading only chooses which text→plan code runs.
//!
//! Run with `--no-default-features` for the build-time-trimming case: the California reading is
//! then not compiled in, and everything here except its own test stays true.

use chimera::phonetics::california;
use chimera::phonetics::english::EnglishG2P;
use chimera::phonetics::mandarin::MandarinLexicon;
use chimera::phonetics::planner::{PhraseInput, PlanOptions, plan_phrases};
use chimera::phonetics::reading::{CALIFORNIA, ORIGINAL, ReadingError, ReadingId, SpeechRequest, SpeechResources, read_with, reading, readings};
use chimera::phonetics::spanish::SpanishG2P;
use chimera::phonetics::syllables::Lang;
use chimera::phonetics::{Phrase, Plan};
use std::io::Read;
use std::sync::OnceLock;

fn g2p() -> &'static EnglishG2P {
    static G: OnceLock<EnglishG2P> = OnceLock::new();
    G.get_or_init(|| {
        let path = format!("{}/../../public/data/cmudict.txt.gz", env!("CARGO_MANIFEST_DIR"));
        let gz = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut text = String::new();
        flate2::read::GzDecoder::new(&gz[..]).read_to_string(&mut text).unwrap();
        let mut g = EnglishG2P::new();
        g.load_dict(&text);
        assert!(g.is_loaded());
        g
    })
}

/// The options Speak plans English with: English speech's timing, and the body the page starts on.
fn options() -> PlanOptions {
    PlanOptions { t0: 0.05, f0: Some(205.0), english_speech: true, lang: Lang::En, ..Default::default() }
}

/// The readings' resources. An English reading reads through the dictionary alone.
struct Res {
    es: SpanishG2P,
    zh: MandarinLexicon,
}

impl Res {
    fn new() -> Self {
        Res { es: SpanishG2P::new(), zh: MandarinLexicon::default() }
    }

    fn resources(&self) -> SpeechResources<'_> {
        SpeechResources { english: g2p(), spanish: &self.es, mandarin: &self.zh }
    }
}

const TEXTS: [&str; 6] = [
    "I put the blue bag in the back of the van.",
    "I left my new blue shoes by the pool.",
    "Hey, I thought you were coming over after work. Do you still want to go?",
    "The store's still open. I think it's still open. It's still open?",
    "We got coffee at the little place by the water.",
    "Wait, did you just say you got a new job?",
];

/// Whether two plans are the same score: compared as JSON, because a gesture's unset control is
/// NaN, and NaN is not equal to itself (`Plan`'s `==` would say two different runs differ).
fn same_plan(a: &Plan, b: &Plan) -> bool {
    serde_json::to_value(a).unwrap() == serde_json::to_value(b).unwrap()
}

/// What the product said before this trait existed: the dictionary's phrases, the shared planner.
fn original_path(text: &str) -> (Vec<Phrase>, Plan) {
    let phrases = g2p().to_phrases(text);
    let inputs: Vec<PhraseInput> = phrases.iter().map(PhraseInput::from).collect();
    let plan = plan_phrases(&inputs, &options());
    (phrases, plan)
}

#[test]
fn the_registry_has_the_default_reading_first_and_names_its_language() {
    let all = readings();
    assert_eq!(all[0].id(), ORIGINAL);
    assert_eq!(all[0].label(), "Original");
    assert_eq!(all[0].language(), Lang::En);
    assert!(all.len() >= 1);
    // ids are what a URL, a project and the CLI carry, so they are stable and unique
    let mut ids: Vec<&str> = all.iter().map(|r| r.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    assert_eq!(reading("original").map(|r| r.id()), Some(ORIGINAL));
    assert!(reading("en-newjersey").is_none());
}

#[test]
fn the_original_reading_says_exactly_what_the_default_english_path_said() {
    let res = Res::new();
    let r = Res::resources(&res);
    for text in TEXTS {
        let req = SpeechRequest::new(text, options());
        let out = read_with("original", &req, &r).expect("English text is what the default reading reads").1;
        let (want_phrases, want_plan) = original_path(text);
        assert_eq!(out.phrases, want_phrases, "{text}");
        assert!(same_plan(&out.plan, &want_plan), "{text}: the reading moved the plan");
        // and the pronunciation the UI highlights is the dictionary's
        assert_eq!(out.phrases.iter().map(|p| p.words.clone()).collect::<Vec<_>>(), want_phrases.iter().map(|p| p.words.clone()).collect::<Vec<_>>(), "{text}");
    }
}

#[test]
#[cfg(feature = "reading-california")]
fn the_california_reading_says_exactly_what_california_read_said() {
    let res = Res::new();
    let r = Res::resources(&res);
    for text in TEXTS {
        let req = SpeechRequest::new(text, options());
        let out = read_with(CALIFORNIA, &req, &r).expect("English text is what the California reading reads").1;
        let (want_phrases, want_plan) = california::read(g2p(), text, &options());
        assert_eq!(out.phrases, want_phrases, "{text}");
        assert!(same_plan(&out.plan, &want_plan), "{text}: the reading moved the plan");
    }
}

#[test]
fn a_reading_that_is_not_this_build_falls_back_to_the_default() {
    let res = Res::new();
    let r = Res::resources(&res);
    let req = SpeechRequest::new("Hello world.", options());
    // a name no build has: the default reading, not an error
    let (chosen, out) = read_with("en-newjersey", &req, &r).expect("the default reading reads English");
    assert_eq!(chosen.id(), ORIGINAL);
    assert!(same_plan(&out.plan, &original_path("Hello world.").1));
}

#[test]
fn text_the_mixed_reader_says_is_no_reading_s_and_ipa_and_other_languages_are_the_caller_s() {
    let res = Res::new();
    let r = Res::resources(&res);
    // the browser's mixed reader says a line with Han characters: no reading applies, and the page
    // reads it through `speak::to_phrases` instead (that is what greys the accent out)
    let mixed = SpeechRequest::new("Say 你好 to them.", options()).with_mixed(true);
    match read_with(CALIFORNIA, &mixed, &r) {
        Err(e) => assert_eq!(e, ReadingError::NotApplicable { reading: ORIGINAL }),
        Ok(_) => panic!("the mixed reader's text is no reading's"),
    }
    // the plugin and the CLI read such text as English (`mixed` false), as they always have
    let words = SpeechRequest::new("Say 你好 to them.", options());
    let want = if cfg!(feature = "reading-california") { CALIFORNIA } else { ORIGINAL };
    assert_eq!(read_with(CALIFORNIA, &words, &r).unwrap().0.id(), want);
    // IPA and another language's text are the caller's own front ends
    for req in [SpeechRequest::new("həˈloʊ", options()).with_ipa(true), SpeechRequest::new("Hola mundo.", PlanOptions { lang: Lang::Es, ..options() })] {
        assert!(read_with(CALIFORNIA, &req, &r).is_err());
    }
}

#[test]
fn a_reading_id_carries_the_old_names_and_serialises_as_a_string() {
    assert_eq!(ReadingId::from("california").as_str(), CALIFORNIA);
    assert_eq!(ReadingId::from("original").as_str(), ORIGINAL);
    assert_eq!(ReadingId::default().as_str(), ORIGINAL);
    assert_eq!(serde_json::to_string(&ReadingId::from(CALIFORNIA)).unwrap(), format!("\"{CALIFORNIA}\""));
    assert_eq!(serde_json::from_str::<ReadingId>("\"california\"").unwrap().as_str(), CALIFORNIA);
    // the plugin's project state and the page's URL carry the id, not a boolean
    assert_eq!(serde_json::from_str::<ReadingId>("\"en-original\"").unwrap(), ReadingId::default());
}

#[test]
fn every_registry_entry_has_a_label_and_a_note_that_fits_the_menu() {
    for r in readings() {
        assert!(!r.label().is_empty(), "{}", r.id());
        assert!(!r.id().is_empty(), "{}", r.label());
        assert!(!r.note().contains('\n'), "{}: the menu shows the note on one line", r.id());
    }
}
