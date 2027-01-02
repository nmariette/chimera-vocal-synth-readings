# Australian English

Open **Speak**, choose **EN** and type “We got coffee at the little place by the water.”
Press **Speak**. Choose **Australian** in the **Voice** menu, beside Male / Female / Child, and
play it again. It is an [accent](accents.md) worn by the voice you have, like California.
Keep the body, pitch and rate the same for a fair comparison. Or open `?accent=en-australian`.

This is **stage 1: segmental (pronunciation) only**. It says CHIMERA's English words with
Australian vowel qualities and Australian non-rhoticity; its rhythm and melody are not modelled yet,
and the exact vowel targets are this instrument's nearest calibrated postures, tuned by ear rather
than measured from a speaker. The high rising terminal is the obvious missing melody.

## What to listen for

| Try saying | Listen for |
| --- | --- |
| I left my new blue shoes by the pool. | *left* [left] with DRESS raised, *my* and *by* [ɑe] with PRICE backed, *new/blue/shoes* [ʉ] central, *pool* [pʉɫ] keeping its dark L. |
| We got coffee at the little place by the water. | LOT rounded and raised: *got* [gɔt], *coffee* [kɔfi]; *water* [woɾə] with no /r/. |
| lot stop hot · strut cut | LOT [ɔ] against STRUT [a]; *lot* is not American [lɑt] and *strut* is not [stɹʌt]. |
| day play · go home · house mouth · choice boy | FACE [æɪ], GOAT [əʉ], MOUTH [æɔ], CHOICE [oɪ]. |
| see need tea | FLEECE as the narrow closing diphthong [ɪi], not a steady [i]. |
| square near cure | SQUARE [eə], NEAR [ɪə], CURE [ʊə]: no /r/, a schwa offglide instead. |
| car park · far away | *car* [ka] and *park* [pak] with no /r/, but *far away* [faɹəwæɪ] keeps the linking /r/. |
| nurse bird work | NURSE as a long schwa [əː], never [ɝ]. |
| happy city | unstressed /i/ stays [i]; only a stressed FLEECE diphthongises. |

`cargo build --release -p chimera-cli` and

```sh
line="We got coffee at the little place by the water."
target/release/chimera render text out/original   "$line" female --accent en-original
target/release/chimera render text out/australian "$line" female --accent en-australian
```

prints each reading's phones and writes two dry 48 kHz mono WAVs.

## How the accent is made

[`australian::read`](../crates/chimera/src/phonetics/australian.rs) asks the English reader for its
phrases, rewrites their phones in place, and plans them with the shared planner and the caller's
options — a rule set over the English reader, not a front end of its own. Every word boundary, the
dictionary, the lexical stress, the flaps and dark L come from English unchanged.

The rules are two tables and one pass:

1. **`VOWELS`**, the segmental quality map: DRESS → [e], STRUT → [a], LOT → [ɔ], THOUGHT/FORCE → [o],
   GOOSE → [ʉ], FLEECE → [ɪi] when stressed, FACE → [æɪ], PRICE → [ɑe], CHOICE → [oɪ], GOAT → [əʉ],
   MOUTH → [æɔ], NURSE → a long schwa. KIT, FOOT and TRAP are left as they are.
2. **`RHOTIC`**, what a /r/ makes of the vowel before it: START → [a], NORTH → [o], NEAR → [ɪə],
   SQUARE → [eə], CURE → [ʊə].
3. **The pass** drops a **coda** /r/ (so that its vowel says it) and keeps one before a vowel, which
   is both an onset and the linking /r/ of “far away”.

New phones have to be plannable, not just printable: `ʉ` is added to the postures as a blend of the
calibrated [u] and [y] ([`vowel_blend`](../crates/chimera/src/phonetics/planner.rs)), the
diphthongs to the trajectory table ([`expand`](../crates/chimera/src/phonetics/planner.rs)), and
every one of them to the Klatt duration table
([`durations::table`](../crates/chimera/src/phonetics/durations.rs)) as long as the English phone it
replaces. Without the durations a rewritten vowel would have fallen back to an 80 ms default, a
silent timing change. `crates/chimera/src/phonetics/australian.rs`'s tests fail if a target has no
posture or no duration.

`Segment.length` gives NURSE its length: the shared table's schwa is 120 ms where the r-coloured
NURSE it replaces is 180 ms.

## What is not modelled yet

- **Rhythm and melody** (stage 2): Australian timing, its narrower pitch range and the high rising
  terminal. This is where the accent will stop being a rule set and get a module of its own, as
  California has.
- **/l/ vocalisation** ("milk" [mɪʊk]), the **bad–lad split** ([æː] in *bad*, *glad*, *mad*), the
  **salary–celery merger** before /l/, yod-coalescence ("dune" [dʒʉːn]) and weak-form reductions
  of their own. TRAP is deliberately left as [æ]: broad Australian says [aː], general and
  cultivated [æ], and that is a choice for the tuning stage.
- **Measured targets.** [ʉ] is a blend of two calibrated postures, and the diphthong offglides are
  the shared ones; a formant study of one speaker of this accent would replace them.

Sources for the shape of the rules: Mitchell & Delbridge (1965), *The Pronunciation of English in
Australia* (broad / general / cultivated); Harrington, Cox & Evans (1997), "An acoustic phonetic
study of broad, general, and cultivated Australian English vowels", *Australian Journal of
Linguistics*; Cox & Fletcher (2017), *Australian English Pronunciation and Transcription*; Cox &
Palethorpe (2007) on /æ/ and the bad–lad split. These decide *which* vowels move and roughly where;
they are not a fit to this instrument, which is what the tuning stage is for.
