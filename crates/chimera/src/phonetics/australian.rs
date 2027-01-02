//! General Australian English, **stage 1: segmental (pronunciation) only**.
//!
//! Australian English shares the English dictionary, sentence structure and grammar of timing: it
//! is a set of segmental rules over [`EnglishG2P`](super::english::EnglishG2P)'s phones, not a front
//! end of its own. This module rewrites those phones, keeps every word boundary, and plans the
//! result with the shared planner and the caller's options, so `en-australian` is
//! `en-original`'s sentences said with Australian vowel qualities.
//!
//! What is modelled (see `docs/australian.md` for the listening examples and the sources):
//!
//! - **The short vowels**: DRESS raised to [e], STRUT opened to [a], LOT rounded and raised to [ɔ],
//!   THOUGHT/FORCE raised to [o], FOOT and KIT as they are.
//! - **The long vowels**: GOOSE centralised to [ʉ] (a blend of the calibrated [u] and [y], the
//!   nearest posture this instrument has), NURSE as a long schwa, and the wide closing diphthongs
//!   FLEECE [ɪi], FACE [æɪ], PRICE [ɑe], CHOICE [oɪ], GOAT [əʉ], MOUTH [æɔ].
//! - **Non-rhoticity**, the rule that shapes the rest: a coda /r/ is not said, and its vowel carries
//!   it — NEAR [ɪə], SQUARE [eə], CURE [ʊə], START [a], NORTH [o]. A /r/ before a vowel is kept
//!   (an onset, or the linking /r/ of "far away").
//!
//! Not yet (stage 2, and what only listening can settle): rhythm, melody, the high rising terminal,
//! /l/ vocalisation, the bad–lad split, and the exact targets above, which are this instrument's
//! nearest calibrated postures rather than measured formants. The numbers are a first pass to be
//! tuned by ear.

use super::english::EnglishG2P;
use super::planner::{PhraseInput, PlanOptions, plan_phrases};
use super::{Phrase, Plan, Segment};

/// The monophthongs and diphthongs, as the English reader says them → as Australian says them.
///
/// Sources for the targets: Mitchell & Delbridge (1965) for the broad/general/cultivated
/// description; Harrington, Cox & Evans (1997) and Cox & Fletcher (2017) for the formant
/// measurements that place LOT [ɔ], STRUT [a], DRESS [e], GOOSE [ʉː] and the wide diphthongs.
const VOWELS: &[(&str, &str)] = &[
    // KIT and FOOT keep their quality
    ("ɪ", "ɪ"),
    ("ʊ", "ʊ"),
    ("ə", "ə"),
    // DRESS is raised toward the close-mid front [e]
    ("ɛ", "e"),
    // STRUT is the open central [a], not the open-mid back [ʌ]
    ("ʌ", "a"),
    // LOT is rounded and raised: [lɔt], not [lɑt]
    ("ɑ", "ɔ"),
    // THOUGHT and FORCE are the close-mid back [o]
    ("ɔ", "o"),
    // GOOSE is centralised: [ʉ] (blended from the calibrated [u] and [y])
    ("u", "ʉ"),
    // FLEECE is a narrow closing diphthong when stressed; unstressed ("happy") it stays [i]
    ("i", "ɪi"),
    // the wide closing diphthongs
    ("eɪ", "æɪ"),
    ("aɪ", "ɑe"),
    ("ɔɪ", "oɪ"),
    ("oʊ", "əʉ"),
    ("aʊ", "æɔ"),
    // NURSE and the unstressed r-coloured vowel are schwas: this accent has no /r/ to colour them
    ("ɝ", "ə"),
    ("ɚ", "ə"),
];

/// A vowel and a **coda** /r/ → the one vowel Australian says instead. START and NORTH are long,
/// and the planner's durations for their targets are already long; NEAR, SQUARE and CURE are
/// centring diphthongs.
const RHOTIC: &[(&str, &str)] = &[("ɪ", "ɪə"), ("i", "ɪə"), ("ɛ", "eə"), ("eɪ", "eə"), ("ʊ", "ʊə"), ("u", "ʊə"), ("ɑ", "a"), ("ɔ", "o")];

/// The vowel an English phone is said as, or `None` for a symbol this accent doesn't touch.
pub fn vowel(ipa: &str) -> Option<&'static str> {
    VOWELS.iter().find(|(from, _)| *from == ipa).map(|(_, to)| *to)
}

/// The vowel a coda /r/ is said in, or `None` when the vowel keeps its own quality and the /r/ is
/// simply not said ("our" [æɔ]).
pub fn rhotic(ipa: &str) -> Option<&'static str> {
    RHOTIC.iter().find(|(from, _)| *from == ipa).map(|(_, to)| *to)
}

/// Whether `ipa` is one of the vowels this accent rewrites (the reader's whole vowel inventory).
fn is_english_vowel(ipa: &str) -> bool {
    VOWELS.iter().any(|(from, _)| *from == ipa)
}

/// Read an English text in General Australian English: the reader's phrases, their phones rewritten,
/// planned by the shared planner with the caller's options. Nothing else about the plan is touched.
pub fn read(g: &EnglishG2P, text: &str, options: &PlanOptions) -> (Vec<Phrase>, Plan) {
    let mut phrases = g.to_phrases(text);
    for phrase in &mut phrases {
        say(&mut phrase.segments);
    }
    let inputs: Vec<PhraseInput> = phrases.iter().map(PhraseInput::from).collect();
    (phrases, plan_phrases(&inputs, options))
}

/// Rewrite one phrase's phones in place. A coda /r/ is the only phone that goes: its vowel says it.
fn say(segments: &mut Vec<Segment>) {
    let mut i = 0;
    while i < segments.len() {
        let ipa = segments[i].ipa.clone();
        if is_english_vowel(&ipa) {
            // a vowel before /r/ takes the vowel that /r/ makes it (START [a], NORTH [o], NEAR
            // [ɪə]…), whether the /r/ is a coda or the linking /r/ of "far away"
            if segments.get(i + 1).is_some_and(|n| n.ipa == "ɹ") {
                if let Some(t) = rhotic(&ipa).or_else(|| vowel(&ipa)) {
                    segments[i].ipa = t.into();
                }
                // a coda /r/ is not said: the vowel already says it. A linking /r/ is said.
                if !segments.get(i + 2).is_some_and(|n| is_english_vowel(&n.ipa)) {
                    absorb(segments, i);
                }
                i += 1;
                continue;
            }
            // a stressed FLEECE is the diphthong; unstressed ("happy", "city") stays [i]
            let stress = segments[i].stress.unwrap_or(0);
            if let Some(t) = vowel(&ipa) {
                segments[i].ipa = if ipa == "i" && stress == 0 { "i".into() } else { t.into() };
                // NURSE is long: the schwa it becomes would otherwise be a short vowel's length
                if ipa == "ɝ" {
                    segments[i].length = Some(NURSE_LENGTH);
                }
            }
        }
        i += 1;
    }
}

/// NURSE's length: the shared table gives a schwa 120 ms, an r-coloured NURSE 180 ms.
const NURSE_LENGTH: f64 = 1.5;

/// Say the /r/ at `i + 1` in the vowel before it — the word boundary it ended stays with that vowel —
/// or leave the vowel alone when it keeps its own quality.
fn absorb(segments: &mut Vec<Segment>, i: usize) {
    let r = segments.remove(i + 1);
    if r.word_end == Some(true) {
        segments[i].word_end = Some(true);
    }
    // a merged vowel keeps this word's end and the vowel's own length: the /r/ had neither
    if let Some(d) = r.dur {
        segments[i].dur = Some(segments[i].dur.map_or(d, |v| v + d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anatomy::human::BodyMix;
    use crate::phonetics::planner::{expand, is_vowel, vowel_artic};

    /// Every target this accent writes must be a vowel the planner can place: a symbol it doesn't
    /// know would plan no vowel at all and leave a consonant-only word, silently.
    #[test]
    fn every_target_is_a_vowel_the_planner_can_say() {
        let targets: Vec<&str> = VOWELS.iter().map(|(_, to)| *to).chain(RHOTIC.iter().map(|(_, to)| *to)).collect();
        for t in targets {
            // every body preset, and a blend of two (a blend takes the presets' postures weighted)
            for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD, BodyMix { female: 0.7, child: 0.2, length: 0.9 }] {
                assert!(is_vowel(t, body), "{t}: not a vowel for {body:?}");
            }
        }
        // a monophthong has one calibrated posture; a diphthong expands into two that each do
        for (_, t) in VOWELS.iter().chain(RHOTIC.iter()) {
            match expand(t) {
                Some(halves) => {
                    assert_eq!(halves.len(), 2, "{t}: {} halves", halves.len());
                    for h in halves {
                        assert!(vowel_artic(h, BodyMix::MALE).is_some(), "{t} → {h}: no posture");
                    }
                }
                None => assert!(vowel_artic(t, BodyMix::MALE).is_some(), "{t}: no posture"),
            }
        }
    }

    #[test]
    fn the_vowel_map_covers_the_letter_to_sound_and_dictionary_vowels() {
        // every vowel English writes (english.rs's phone table and the weak-form reduction)
        for ipa in ["ɑ", "ʌ", "ɔ", "aʊ", "aɪ", "ɛ", "ɝ", "eɪ", "ɪ", "i", "oʊ", "ɔɪ", "ʊ", "u", "ə", "ɚ"] {
            let target = vowel(ipa).expect(ipa);
            assert!(is_vowel(target, BodyMix::MALE), "{ipa} → {target}");
        }
        // TRAP is not modelled yet: it is said as it is, and must not be rewritten by accident
        assert_eq!(vowel("æ"), None);
        // and a consonant is never rewritten
        assert_eq!(vowel("t"), None);
    }

    #[test]
    fn a_coda_r_is_said_in_its_vowel_and_a_linking_r_is_kept() {
        // "car" ends its word: the /r/ goes into [a]
        let mut car = vec![Segment { ipa: "k".into(), ..Default::default() }, Segment { ipa: "ɑ".into(), stress: Some(1), ..Default::default() }, Segment { ipa: "ɹ".into(), word_end: Some(true), ..Default::default() }];
        say(&mut car);
        assert_eq!(car.iter().map(|s| s.ipa.as_str()).collect::<String>(), "ka");
        assert_eq!(car.last().and_then(|s| s.word_end), Some(true), "the word still ends");
        // "car park": the /r/ is not said
        let mut carpark = vec![Segment { ipa: "k".into(), ..Default::default() }, Segment { ipa: "ɑ".into(), ..Default::default() }, Segment { ipa: "ɹ".into(), word_end: Some(true), ..Default::default() }, Segment { ipa: "p".into(), ..Default::default() }];
        say(&mut carpark);
        assert_eq!(carpark.iter().map(|s| s.ipa.as_str()).collect::<String>(), "kap");
        // "far away": the /r/ is a linking r, said before the vowel
        let mut linking = vec![Segment { ipa: "f".into(), ..Default::default() }, Segment { ipa: "ɑ".into(), ..Default::default() }, Segment { ipa: "ɹ".into(), word_end: Some(true), ..Default::default() }, Segment { ipa: "ə".into(), ..Default::default() }];
        say(&mut linking);
        assert_eq!(linking.iter().map(|s| s.ipa.as_str()).collect::<String>(), "faɹə");
        // "near" and "square" take a schwa offglide, as one vowel
        for (from, want) in [("ɪ", "ɪə"), ("ɛ", "eə"), ("ʊ", "ʊə")] {
            let mut segs = vec![Segment { ipa: from.to_string(), stress: Some(1), ..Default::default() }, Segment { ipa: "ɹ".into(), word_end: Some(true), ..Default::default() }];
            say(&mut segs);
            assert_eq!(segs.len(), 1, "{from}: merged");
            assert_eq!(segs[0].ipa, want);
            assert_eq!(segs[0].word_end, Some(true), "{from}: the word still ends");
        }
    }
}
