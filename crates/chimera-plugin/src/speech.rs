//! What a note says in Speak mode: the text's lines, planned ahead on the main thread. The audio
//! thread only copies a line's gestures into the score. See docs/plugin.md, "Speak".

use chimera::anatomy::human::BodyMix;
use chimera::engine::default_f0;
use chimera::phonetics::english::EnglishG2P;
use chimera::phonetics::ipa::tokenize_ipa;
use chimera::phonetics::mandarin::MandarinLexicon;
use chimera::phonetics::planner::{PhraseInput, PlanOptions, plan_phrases};
use chimera::phonetics::reading::{CALIFORNIA, ReadingId, SpeechRequest, SpeechResources, read_with};
use chimera::phonetics::spanish::SpanishG2P;
use chimera::phonetics::{Intonation, Phrase, Plan};
use serde::{Deserialize, Serialize};

/// The text to say and how, as a project saves it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, from = "SpeechSettingsFile")]
pub struct SpeechSettings {
    pub text: String,
    /// the text is IPA
    pub ipa: bool,
    /// the reading English speech is said in (`en-original`, `en-california`): one of
    /// `phonetics::reading`'s ids, read by whichever build opens the project. IPA and the consonant
    /// chart keep their own pronunciation.
    pub reading: ReadingId,
    pub rate: f64,
    /// where the lines restart when the transport starts
    pub start_line: usize,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        SpeechSettings { text: "Hello. Can you hear me?".to_string(), ipa: false, reading: ReadingId::default(), rate: 1.0, start_line: 0 }
    }
}

/// A project's speech settings as written: the `reading` id, or the boolean `california` that said
/// the one other reading there was before the ids. A project with neither keeps the default.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SpeechSettingsFile {
    text: String,
    ipa: bool,
    reading: Option<ReadingId>,
    california: Option<bool>,
    rate: f64,
    start_line: usize,
}

impl From<SpeechSettingsFile> for SpeechSettings {
    fn from(f: SpeechSettingsFile) -> Self {
        let reading = f.reading.unwrap_or(if f.california == Some(true) { ReadingId::from(CALIFORNIA) } else { ReadingId::default() });
        SpeechSettings { text: f.text, ipa: f.ipa, reading, rate: f.rate, start_line: f.start_line }
    }
}

/// One line, planned, with what the page needs to draw it.
#[derive(Clone, Debug, Serialize)]
pub struct SpokenLine {
    pub text: String,
    pub phrases: Vec<Phrase>,
    pub plan: Plan,
}

/// The same rules as `ipaToPhrases` on the website: `|`, `.`, `?` and `!` separate phrases.
fn ipa_phrases(text: &str) -> Vec<Phrase> {
    text.split(['|', '.', '?', '!']).map(str::trim).filter(|p| !p.is_empty()).map(|p| Phrase { segments: tokenize_ipa(p), intonation: Intonation::Statement, pause: 0.3, words: Vec::new() }).collect()
}

fn plan(text: &str, phrases: Vec<Phrase>, body: BodyMix, rate: f64, english_speech: bool) -> SpokenLine {
    let input: Vec<PhraseInput> = phrases.iter().map(|p| PhraseInput { segments: p.segments.clone(), intonation: Some(p.intonation), pause: Some(p.pause) }).collect();
    let plan = plan_phrases(&input, &PlanOptions { body, t0: 0.0, rate: Some(rate), f0: Some(default_f0(body)), english_speech, ..Default::default() });
    SpokenLine { text: text.to_string(), phrases, plan }
}

/// Every line of the text with something to say. Allocates: not on the audio thread.
///
/// A line of words goes to the project's reading (`en-original` says what the default voice always
/// said). IPA is not a reading's: it goes through the IPAs reader as before.
pub fn plan_lines(s: &SpeechSettings, body: BodyMix, g2p: &EnglishG2P) -> Vec<SpokenLine> {
    let mut lines = Vec::new();
    // the plugin's readings read English, through the one dictionary; the Spanish reader and the
    // Mandarin lexicon stay empty (they are another call's)
    let (es, zh) = (SpanishG2P::new(), MandarinLexicon::default());
    let res = SpeechResources { english: g2p, spanish: &es, mandarin: &zh };
    for line in s.text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !s.ipa {
            // a reading this build doesn't have falls back to the default one
            let req = SpeechRequest::new(line, PlanOptions { body, t0: 0.0, rate: Some(s.rate), f0: Some(default_f0(body)), english_speech: true, ..Default::default() });
            if let Ok((_, out)) = read_with(s.reading.as_str(), &req, &res) {
                if !out.phrases.is_empty() {
                    lines.push(SpokenLine { text: line.to_string(), phrases: out.phrases, plan: out.plan });
                }
                continue;
            }
        }
        let phrases = if s.ipa { ipa_phrases(line) } else { g2p.to_phrases(line) };
        if !phrases.is_empty() {
            lines.push(plan(line, phrases, body, s.rate, true));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_from_before_the_reading_ids_still_says_what_it_said() {
        // `california: true` spoke the accent; `false` and a missing field the default voice
        let ca: SpeechSettings = serde_json::from_str(r#"{"text":"Hi.","ipa":false,"california":true,"rate":1.0,"startLine":0}"#).unwrap();
        assert_eq!(ca.reading, ReadingId::from(CALIFORNIA));
        let plain: SpeechSettings = serde_json::from_str(r#"{"text":"Hi.","ipa":false,"california":false,"rate":1.0,"startLine":0}"#).unwrap();
        assert_eq!(plain.reading, ReadingId::default());
        // a project written now names the id, and the boolean is not written
        let json = serde_json::to_value(&ca).unwrap();
        assert_eq!(json["reading"], CALIFORNIA);
        assert!(json.get("california").is_none(), "{json}");
        // the id wins over a stale boolean beside it
        let both: SpeechSettings = serde_json::from_str(r#"{"reading":"en-original","california":true}"#).unwrap();
        assert_eq!(both.reading, ReadingId::default());
    }
}

/// One sound from the consonant chart, in flat intonation, as on the website.
pub fn plan_pad(ipa: &str, body: BodyMix, rate: f64) -> SpokenLine {
    plan(ipa, vec![Phrase { segments: tokenize_ipa(ipa), intonation: Intonation::Flat, pause: 0.25, words: Vec::new() }], body, rate, false)
}
