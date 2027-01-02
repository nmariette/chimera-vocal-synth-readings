//! Accents: the enum's metadata, and that both accents say exactly what the paths they are said
//! with said (the default English front end, and `california::read`). The engine and the planner are
//! untouched by the selection; an accent only chooses which text→plan code runs.

use chimera::phonetics::{Phrase, Plan};
use chimera::phonetics::accent::{Accent, AUSTRALIAN, CALIFORNIA, ORIGINAL, SpeechRequest, read_with};
use chimera::phonetics::california;
use chimera::phonetics::english::EnglishG2P;
use chimera::phonetics::planner::{PhraseInput, PlanOptions, expand, plan_phrases};
use chimera::phonetics::syllables::Lang;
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

/// Whether two plans are the same score: compared as JSON, because a gesture's unset control is
/// NaN, and NaN is not equal to itself (`Plan`'s `==` would say two identical runs differ).
fn same_plan(a: &Plan, b: &Plan) -> bool {
    serde_json::to_value(a).unwrap() == serde_json::to_value(b).unwrap()
}

const TEXTS: [&str; 6] = [
    "I put the blue bag in the back of the van.",
    "I left my new blue shoes by the pool.",
    "Hey, I thought you were coming over after work. Do you still want to go?",
    "The store's still open. I think it's still open. It's still open?",
    "We got coffee at the little place by the water.",
    "Wait, did you just say you got a new job?",
];

/// What the product said before the selection existed: the dictionary's phrases, the shared planner.
fn original_path(text: &str) -> (Vec<Phrase>, Plan) {
    let phrases = g2p().to_phrases(text);
    let inputs: Vec<PhraseInput> = phrases.iter().map(PhraseInput::from).collect();
    let plan = plan_phrases(&inputs, &options());
    (phrases, plan)
}

#[test]
fn the_enum_lists_the_default_accent_first_and_names_its_language() {
    assert_eq!(Accent::default(), Accent::Original);
    assert_eq!(Accent::ALL, &[Accent::Original, Accent::California, Accent::Australian], "every accent is compiled in");
    assert_eq!(Accent::Original.id(), ORIGINAL);
    assert_eq!(Accent::California.id(), CALIFORNIA);
    assert_eq!(Accent::Original.label(), "Original");
    assert_eq!(Accent::California.label(), "California");
    assert_eq!(Accent::California.note(), "American accent");
    assert_eq!(Accent::California.language(), Lang::En);
    assert_eq!(Accent::Australian.id(), AUSTRALIAN);
    assert_eq!(Accent::Australian.label(), "Australian");
    assert_eq!(Accent::Australian.language(), Lang::En);
    assert_eq!(Accent::from_id("australian"), Some(Accent::Australian));
    assert_eq!(Accent::from_id("original"), Some(Accent::Original));
    assert_eq!(Accent::from_id("en-newjersey"), None);
}

#[test]
fn the_original_accent_says_exactly_what_the_default_english_path_said() {
    for text in TEXTS {
        let req = SpeechRequest::new(text, options());
        let (chosen, phrases, plan) = read_with("original", &req, g2p()).expect("English text is what the default accent reads");
        assert_eq!(chosen, Accent::Original);
        let (want_phrases, want_plan) = original_path(text);
        assert_eq!(phrases, want_phrases, "{text}");
        assert!(same_plan(&plan, &want_plan), "{text}: the selection moved the plan");
        // and the pronunciation the UI highlights is the dictionary's
        assert_eq!(phrases.iter().map(|p| p.words.clone()).collect::<Vec<_>>(), want_phrases.iter().map(|p| p.words.clone()).collect::<Vec<_>>(), "{text}");
    }
}

#[test]
fn the_california_accent_says_exactly_what_california_read_said() {
    for text in TEXTS {
        let req = SpeechRequest::new(text, options());
        let (chosen, phrases, plan) = read_with(CALIFORNIA, &req, g2p()).expect("English text is what the California accent reads");
        assert_eq!(chosen, Accent::California);
        let (want_phrases, want_plan) = california::read(g2p(), text, &options());
        assert_eq!(phrases, want_phrases, "{text}");
        assert!(same_plan(&plan, &want_plan), "{text}: the selection moved the plan");
    }
}

/// The phones of one word, as the accent said them.
fn phones(phrases: &[Phrase]) -> String {
    phrases.iter().flat_map(|p| p.segments.iter()).map(|s| s.ipa.as_str()).collect()
}

#[test]
fn the_australian_accent_says_its_segmental_rules() {
    // one word per rule (docs/australian.md has the listening examples)
    for (word, want) in [
        // the short vowels: DRESS raised, STRUT opened, LOT rounded and raised
        ("dress", "dɹes"),
        ("strut", "stɹat"),
        ("lot", "lɔt"),
        // THOUGHT/FORCE raised, GOOSE centralised, FLEECE diphthongised when stressed
        ("walk", "wok"),
        ("blue", "blʉ"),
        ("see", "sɪi"),
        // "happy" is unstressed: it keeps [i]
        ("happy", "hæpi"),
        // the wide closing diphthongs
        ("day", "dæɪ"),
        ("my", "mɑe"),
        ("choice", "tʃoɪs"),
        ("go", "gəʉ"),
        ("house", "hæɔs"),
        // NURSE is a long schwa, and no /r/ colours it
        ("nurse", "nəs"),
        // non-rhoticity: a coda /r/ is said in its vowel, a linking /r/ is said
        ("car", "ka"),
        ("near", "nɪə"),
        ("square", "skweə"),
        ("cure", "kjʊə"),
        ("far away", "faɹəwæɪ"),
    ] {
        let req = SpeechRequest::new(word, options());
        let (chosen, phrases, _) = read_with(AUSTRALIAN, &req, g2p()).expect(word);
        assert_eq!(chosen, Accent::Australian);
        assert_eq!(phones(&phrases), want, "{word}");
    }
    // NURSE is long: the shared table gives a schwa 120 ms and an r-coloured NURSE 180 ms
    let req = SpeechRequest::new("nurse", options());
    let (_, phrases, _) = read_with(AUSTRALIAN, &req, g2p()).expect("nurse");
    assert_eq!(phrases[0].segments[1].length, Some(1.5), "the schwa it becomes keeps NURSE's length");
}

#[test]
fn the_australian_accent_plans_every_phone_it_says() {
    for text in TEXTS {
        let req = SpeechRequest::new(text, options());
        let (_, phrases, plan) = read_with(AUSTRALIAN, &req, g2p()).expect(text);
        // nothing fell through to an unknown phone (the planner marks those "?")
        assert!(plan.segments.iter().all(|s| s.kind != "?"), "{text}: an unknown phone in the plan");
        assert!(plan.segments.windows(2).all(|w| w[0].t1 <= w[1].t0), "{text}");
        assert!(plan.segments.iter().all(|s| s.t0 <= s.t1), "{text}");
        assert!(plan.end.is_finite() && plan.end > 0.0, "{text}");
        // one planned segment per expanded phone, and every word still ends a word
        let phones: usize = phrases.iter().flat_map(|p| p.segments.iter()).map(|s| expand(&s.ipa).map_or(1, <[_]>::len)).sum();
        assert_eq!(plan.segments.len(), phones, "{text}");
        assert_eq!(phrases.iter().map(|p| p.words.len()).collect::<Vec<_>>(), g2p().to_phrases(text).iter().map(|p| p.words.len()).collect::<Vec<_>>(), "{text}: the words are the same");
        assert!(plan.gestures.iter().any(|g| g.label_str() == "breath"), "{text}: no breath group");
    }
}

#[test]
fn the_australian_accent_is_not_the_original_one() {
    let text = "I left my new blue shoes by the pool.";
    let read = |id: &str| {
        let req = SpeechRequest::new(text, options());
        read_with(id, &req, g2p()).expect(id).1
    };
    assert_eq!(read(ORIGINAL).iter().map(|p| p.words.clone()).collect::<Vec<_>>(), read(AUSTRALIAN).iter().map(|p| p.words.clone()).collect::<Vec<_>>());
    assert_ne!(phones(&read(ORIGINAL)), phones(&read(AUSTRALIAN)), "the accent says different phones");
}

#[test]
fn a_text_with_no_accent_falls_back_to_the_default_one() {
    let req = SpeechRequest::new("Hello world.", options());
    // a name no build has: the default accent, not an error
    let (chosen, _, plan) = read_with("en-newjersey", &req, g2p()).expect("the default accent reads English");
    assert_eq!(chosen, Accent::Original);
    assert!(same_plan(&plan, &original_path("Hello world.").1));
}

#[test]
fn mixed_script_text_is_no_accent_s_and_ipa_and_other_languages_are_the_caller_s() {
    // the browser's mixed reader says a line with Han characters: no accent applies, and the page
    // reads it through `speak::to_phrases` instead (that is what greys the accent out)
    let mixed = SpeechRequest::new("Say 你好 to them.", options()).with_mixed(true);
    match read_with(CALIFORNIA, &mixed, g2p()) {
        Err(e) => assert_eq!(e, chimera::phonetics::accent::AccentError::NotApplicable { accent: Accent::Original }),
        Ok(_) => panic!("the mixed reader's text is no accent's"),
    }
    // the plugin and the CLI read such text as English (`mixed` false), as they always have
    let words = SpeechRequest::new("Say 你好 to them.", options());
    assert_eq!(read_with(CALIFORNIA, &words, g2p()).unwrap().0, Accent::California);
    // IPA and another language's text are the caller's own front ends
    for req in [
        SpeechRequest::new("həˈloʊ", options()).with_ipa(true),
        SpeechRequest::new("Hola mundo.", PlanOptions { lang: Lang::Es, ..options() }),
    ] {
        assert!(read_with(CALIFORNIA, &req, g2p()).is_err());
    }
}

/// One word's segments as `ipa`, stress and length, so a split affricate, a wrong stress or a
/// missing length mark each fail the test.
fn segments(phrases: &[Phrase]) -> Vec<(String, Option<u8>, Option<f64>)> {
    phrases.iter().flat_map(|p| p.segments.iter()).map(|s| (s.ipa.clone(), s.stress, s.length)).collect()
}

#[test]
fn the_australian_accent_says_its_word_overrides() {
    // one row per word: each phone with its stress (1 on the CMUdict-stressed nucleus) and its
    // length mark (the FAR vowel only). FAR: BATH, PATH, CLASS take the START vowel, long. BAD:
    // DANCE, CHANCE keep TRAP's vowel, and CHANCE's affricate is one phone. Y-onset -URE: the /j/
    // glide and the [ʊə] nucleus, stressed on that nucleus (CMUdict's -URE vowel).
    let long = Some(1.3);
    let rows: &[(&str, &[(&str, Option<u8>, Option<f64>)])] = &[
        ("bath", &[("b", Some(0), None), ("a", Some(1), long), ("θ", Some(0), None)]),
        ("path", &[("p", Some(0), None), ("a", Some(1), long), ("θ", Some(0), None)]),
        ("class", &[("k", Some(0), None), ("l", Some(0), None), ("a", Some(1), long), ("s", Some(0), None)]),
        ("dance", &[("d", Some(0), None), ("æ", Some(1), None), ("n", Some(0), None), ("s", Some(0), None)]),
        ("chance", &[("tʃ", Some(0), None), ("æ", Some(1), None), ("n", Some(0), None), ("s", Some(0), None)]),
        ("pure", &[("p", Some(0), None), ("j", Some(0), None), ("ʊə", Some(1), None)]),
        ("cure", &[("k", Some(0), None), ("j", Some(0), None), ("ʊə", Some(1), None)]),
        ("secure", &[("s", Some(0), None), ("ɪ", Some(0), None), ("k", Some(0), None), ("j", Some(0), None), ("ʊə", Some(1), None)]),
        ("immature", &[("ɪ", Some(0), None), ("m", Some(0), None), ("ə", Some(0), None), ("t", Some(0), None), ("j", Some(0), None), ("ʊə", Some(1), None)]),
        // CMUdict stresses the first syllable here (EH1 … UH2 R): the stress is on ɛ, not on the -URE vowel
        ("epicure", &[("ɛ", Some(1), None), ("p", Some(0), None), ("ɪ", Some(0), None), ("k", Some(0), None), ("j", Some(0), None), ("ʊə", Some(0), None)]),
    ];
    for (word, want) in rows {
        let req = SpeechRequest::new(word, options());
        let (_, phrases, _) = read_with(AUSTRALIAN, &req, g2p()).expect(word);
        let want: Vec<(String, Option<u8>, Option<f64>)> = want.iter().map(|(i, s, l)| (i.to_string(), *s, *l)).collect();
        assert_eq!(segments(&phrases), want, "{word}");
    }
    // the rest of the -URE class: one /j/ glide, one [ʊə] nucleus. The stress is on that nucleus,
    // except where CMUdict stresses an earlier syllable (epicure, above)
    for word in ["obscure", "endure", "procure", "impure", "demure", "inure"] {
        let req = SpeechRequest::new(word, options());
        let (_, phrases, _) = read_with(AUSTRALIAN, &req, g2p()).expect(word);
        let segs = segments(&phrases);
        assert_eq!(segs.last().map(|s| s.0.as_str()), Some("ʊə"), "{word}");
        assert_eq!(segs.last().map(|s| s.1), Some(Some(1)), "{word}: the -URE nucleus is stressed");
        assert_eq!(segs.iter().filter(|s| s.1 == Some(1)).count(), 1, "{word}: one primary stress");
        assert_eq!(segs.iter().filter(|s| s.0 == "j").count(), 1, "{word}: one /j/ glide");
    }
    // an override keeps the word's end, so the next word is still its own word
    let req = SpeechRequest::new("bath and class", options());
    let (_, phrases, _) = read_with(AUSTRALIAN, &req, g2p()).expect("bath and class");
    assert_eq!(phrases[0].words, vec!["bath", "and", "class"]);
    assert_eq!(phrases[0].segments.iter().filter(|s| s.word_end == Some(true)).count(), 3, "three word ends");
    // a word that is not listed is untouched: TRAP keeps [æ]
    let req = SpeechRequest::new("cat", options());
    let (_, phrases, _) = read_with(AUSTRALIAN, &req, g2p()).expect("cat");
    assert_eq!(phones(&phrases), "kæt");
}

