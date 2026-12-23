// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * filters.rs
 *
 * Description: What You Meant.
 *              Model write down every uh. Good model. Bad letter. Between model
 *              and cursor words pass here: sounds go, stutters go, words you
 *              listed go. No AI, only a list. Nothing to take out? Same string
 *              come back, not even copied.
 *
 * Author: Magnus Leatti (layer07)
 */

//   filter     takes out                                 leaves alone
//   ─────────  ────────────────────────────────────────  ──────────────────────────
//   sounds     uh, uhm, erm, euh · um and er in English  "uh" in quotes, uh-huh, UM
//   stutters   the the, I I, it's it's                   many many, no no, that that
//   padding    ", you know," ", I mean," ", like,"       you know him, I like it
//   words      whatever you put on the list              everything else
//
// "um" is a word in Portuguese ("um cachorro") and in German. It only goes when
// the rest of what you said is English.

use std::borrow::Cow;

#[derive(Clone, Debug, Default)]
pub struct Filters { pub sounds: bool, pub stutters: bool, pub padding: bool, pub words: Vec<String>, /** "auto", or what the model was told. */ pub language: String }

impl Filters {
    /// None: switched off, don't even look.
    pub fn of(c: &crate::config::Config) -> Option<Filters> {
        c.filters.then(|| Filters { sounds: c.filter_sounds, stutters: c.filter_stutters, padding: c.filter_padding, words: c.filter_words.clone(), language: c.language.clone() })
    }
}

/// A word with its punctuation taken apart. Slices of the text, nothing copied.
#[derive(Clone, Copy)]
struct Tok<'a> { gap: &'a str, lead: &'a str, core: &'a str, trail: &'a str, /** Starts the sentence now. */ up: bool }

fn split(text: &str) -> Vec<Tok<'_>> {
    let mut v = vec![];
    let mut rest = text;
    while !rest.is_empty() {
        let a = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        let (gap, r) = rest.split_at(a);
        let (w, r) = r.split_at(r.find(char::is_whitespace).unwrap_or(r.len()));
        rest = r;
        if w.is_empty() { break; }
        let i = w.find(char::is_alphanumeric).unwrap_or(w.len());
        let j = w.char_indices().rev().find(|c| c.1.is_alphanumeric()).map_or(i, |(j, c)| j + c.len_utf8());
        v.push(Tok { gap, lead: &w[..i], core: &w[i..j], trail: &w[j..], up: false });
    }
    v
}

fn is(a: &str, b: &str) -> bool { a.len() == b.len() && a.eq_ignore_ascii_case(b) || !a.is_ascii() && a.to_lowercase() == b.to_lowercase() }
fn any(a: &str, l: &[&str]) -> bool { l.iter().any(|b| is(&plain(a), b)) }
/// it’s and it's are the same word.
fn plain(a: &str) -> Cow<'_, str> { if a.contains('\u{2019}') { a.replace('\u{2019}', "'").into() } else { a.into() } }
fn stops(s: &str) -> bool { s.contains(['.', '?', '!', '\u{2026}']) }
fn quoted(t: &Tok) -> bool { let q = ['"', '\'', '\u{201c}', '\u{201d}', '\u{2018}', '\u{ab}', '\u{bb}', '`']; t.lead.contains(q) || t.trail.contains(q) }

/// More English than anything else in it?
fn english(v: &[Tok], language: &str) -> bool {
    if language != "auto" { return language.starts_with("en"); }
    const EN: [&str; 36] = ["the", "and", "is", "it", "you", "to", "of", "that", "i", "we", "what", "this", "for", "have", "with", "my", "just", "not", "but", "are", "was", "be", "it's", "i'm", "don't", "like", "yeah", "yes", "okay", "well", "they", "there", "can", "so", "if", "how"];
    const NOT: [&str; 40] = ["que", "não", "uma", "de", "da", "é", "o", "os", "eu", "e", "com", "para", "pra", "isso", "está", "tem", "mais", "na", "der", "die", "das", "und", "ist", "ich", "nicht", "ein", "eine", "wir", "el", "la", "los", "y", "es", "en", "por", "le", "les", "het", "een", "van"];
    let n = |l: &[&str]| v.iter().filter(|t| any(t.core, l)).count();
    n(&EN) > n(&NOT)
}

fn sound(t: &Tok, next: Option<&Tok>, en: bool) -> bool {
    // UM is a university, ER is a hospital, and somebody quoting an uh wants the uh.
    if t.core.is_empty() || t.core.len() > 8 || !t.core.is_ascii() || quoted(t) || (t.core.len() > 1 && t.core.bytes().all(|b| b.is_ascii_uppercase())) { return false; }
    if next.is_some_and(|n| any(n.core, &["huh", "oh"])) && t.trail.is_empty() { return false; }
    // uhhh is uh.
    let mut s = t.core.to_ascii_lowercase().into_bytes();
    s.dedup();
    matches!(&s[..], b"uh" | b"uhm" | b"erm" | b"euh") || en && matches!(&s[..], b"um" | b"er") && !t.core.eq_ignore_ascii_case("err")
}

/// Small words nobody says twice on purpose. Not here: that, had, is, was, you, in
/// ("what it is is", "told you you were"), and nothing that's said twice to mean more.
const TWICE: [&str; 46] = ["the", "a", "an", "i", "i'm", "i've", "i'll", "i'd", "it", "it's", "we", "we're", "he", "he's", "she", "she's", "they", "they're", "my", "your", "to", "of", "and", "but", "if", "or", "for", "with", "from", "are", "can", "that's", "there's", "what's", "o", "os", "um", "uma", "eu", "e", "de", "da", "em", "com", "ele", "ela"];
/// These even with a comma in between: "the, the lake".
const TWICE_COMMA: [&str; 9] = ["the", "a", "an", "i", "i'm", "to", "of", "and", "we"];

fn padding(t: &[Tok]) -> usize {
    const P: [&[&str]; 4] = [&["you", "know"], &["i", "mean"], &["like"], &["tipo"]];
    P.iter().find(|p| t.len() >= p.len() && p.iter().zip(t).all(|(a, t)| is(t.core, a))).map_or(0, |p| p.len())
}

/// What stays, and which of the words that came in went out.
fn run<'a>(v: &[Tok<'a>], f: &Filters) -> (Vec<Tok<'a>>, Vec<bool>) {
    let mut out: Vec<Tok> = Vec::with_capacity(v.len());
    let mut gone = vec![false; v.len()];
    let en = f.sounds && english(v, &f.language);
    let own: Vec<Vec<&str>> = f.words.iter().map(|w| w.split_whitespace().collect()).filter(|w: &Vec<_>| !w.is_empty()).collect();
    let mut up = false; // whoever comes next starts the sentence
    let mut i = 0;
    while i < v.len() {
        let t = v[i];
        let fresh = out.last().is_none_or(|l| stops(l.trail));
        let mut n = 0;
        if f.sounds && sound(&t, v.get(i + 1), en) { n = 1; }
        if n == 0 { n = own.iter().filter(|w| v.len() - i >= w.len() && w.iter().zip(&v[i..]).all(|(a, t)| is(&plain(t.core), &plain(a)))).map(Vec::len).max().unwrap_or(0); }
        if n == 0 && f.padding && (fresh || out.last().is_some_and(|l| l.trail == ",")) {
            let k = padding(&v[i..]);
            // Only with a comma after it, or closing the sentence. "You know him" is not padding.
            if k > 0 && v[i..i + k - 1].iter().all(|t| t.trail.is_empty()) { let end = v[i + k - 1].trail; if end == "," || (end == "." && !fresh) { n = k; } }
        }
        if n > 0 {
            gone[i..i + n].fill(true);
            up |= fresh && t.core.chars().next().is_some_and(char::is_uppercase);
            // It closed the sentence: the word before does that now.
            let end = v[i + n - 1].trail;
            if let Some(l) = out.last_mut().filter(|l| stops(end) && !stops(l.trail) && l.trail.chars().all(|c| matches!(c, ',' | ';' | ':' | '-' | '\u{2013}' | '\u{2014}'))) { l.trail = end; }
            i += n;
            continue;
        }
        if f.stutters && t.lead.is_empty() {
            if let Some(l) = out.last().copied().filter(|l| is(&plain(l.core), &plain(t.core)) && (l.trail.is_empty() && any(t.core, &TWICE) || l.trail == "," && any(t.core, &TWICE_COMMA))) {
                // The second one stays: it's the one that went somewhere.
                if let Some(k) = (0..i).rev().find(|k| !gone[*k]) { gone[k] = true; }
                out.pop();
                out.push(Tok { gap: l.gap, lead: l.lead, up: l.up || l.core.chars().next().is_some_and(char::is_uppercase), ..t });
                i += 1;
                continue;
            }
        }
        out.push(Tok { up: std::mem::take(&mut up), ..t });
        i += 1;
    }
    // "Well, uh" and then nothing: no comma hanging off the end.
    if gone.last() == Some(&true) { if let Some(l) = out.last_mut().filter(|l| l.trail == ",") { l.trail = ""; } }
    (out, gone)
}

pub fn clean<'a>(text: &'a str, f: &Filters) -> Cow<'a, str> {
    let v = split(text);
    let (out, gone) = run(&v, f);
    if !gone.contains(&true) { return text.into(); }
    let mut s = String::with_capacity(text.len());
    for (i, t) in out.iter().enumerate() {
        if i > 0 { s.push_str(t.gap); }
        s.push_str(t.lead);
        let mut c = t.core.chars();
        match c.next().filter(|_| t.up) { Some(a) => { s.extend(a.to_uppercase()); s.push_str(c.as_str()); } None => s.push_str(t.core) }
        s.push_str(t.trail);
    }
    s.into()
}

/// Every word, and whether it goes. The Filters page crosses them out with this.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn marks<'a>(text: &'a str, f: &Filters) -> Vec<(&'a str, bool)> {
    let gone = run(&split(text), f).1;
    text.split_whitespace().zip(gone).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    /// Bytes this thread asked for and hasn't given back.
    struct Count;
    thread_local! { static LIVE: Cell<isize> = const { Cell::new(0) }; }
    // SAFETY: hands everything to the system's allocator and only counts.
    unsafe impl GlobalAlloc for Count {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 { let _ = LIVE.try_with(|n| n.set(n.get() + l.size() as isize)); unsafe { System.alloc(l) } }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) { let _ = LIVE.try_with(|n| n.set(n.get() - l.size() as isize)); unsafe { System.dealloc(p, l) } }
    }
    #[global_allocator]
    static COUNT: Count = Count;

    fn all() -> Filters { Filters { sounds: true, stutters: true, padding: true, words: vec![], language: "auto".into() } }
    fn eq(a: &str, b: &str) { assert_eq!(clean(a, &all()), b, "from {a:?}"); }

    #[test]
    fn sounds_go_and_the_sentence_closes_behind_them() {
        eq("the safety to uh swim, right?", "the safety to swim, right?");
        eq("So, uh, we ship it.", "So, we ship it.");
        eq("Uh, what is it?", "What is it?");
        eq("Uh. I think so.", "I think so.");
        eq("Uh, um, what is this?", "What is this?");
        eq("it is near your uh place.", "it is near your place.");
        eq("I went to the lake, uh.", "I went to the lake.");
        eq("I went to the lake uhhh. Then home.", "I went to the lake. Then home.");
        eq("Well, uh", "Well");
        eq("Uh.", "");
        eq("so it's, uh, of course, just gonna go", "so it's, of course, just gonna go");
    }

    #[test]
    fn um_is_a_word_elsewhere() {
        eq("I um think it is fine", "I think it is fine");
        eq("Eu vi um cachorro na rua", "Eu vi um cachorro na rua");
        eq("Eu vi uh um cachorro na rua", "Eu vi um cachorro na rua");
        eq("Comprei um carro", "Comprei um carro");
        eq("Er ist um acht Uhr da", "Er ist um acht Uhr da");
        let pt = Filters { language: "pt".into(), ..all() };
        assert_eq!(clean("the um and the is", &pt), "the um and the is");
    }

    #[test]
    fn not_every_uh_is_one() {
        for s in ["\"uh\" is what I get a lot", "uh-huh, it is", "uh huh", "uh oh", "the UM and the ER", "to err is human", "Uhr", "it is 5 mm", "Hmm, that is it"] { eq(s, s); }
    }

    #[test]
    fn stutters_go_and_emphasis_stays() {
        eq("about the the like feeling", "about the like feeling");
        eq("I I I think", "I think");
        eq("The the lake", "The lake");
        eq("I, I think it's it's cold", "I think it's cold");
        eq("the uh the lake is cold", "the lake is cold");
        eq("eu eu acho que sim", "eu acho que sim");
        for s in ["many, many people", "many many people", "no no no", "Yeah, yeah, we were", "maybe, maybe why?", "I know that that is", "he had had it", "what it is is this", "I told you you were", "I like it, it works", "o que que é isso", "We go. We go."] { eq(s, s); }
    }

    #[test]
    fn padding_only_between_commas() {
        eq("It's, you know, cold.", "It's, cold.");
        eq("You know, the lake is cold.", "The lake is cold.");
        eq("It's cold, you know.", "It's cold.");
        eq("I mean, it is.", "It is.");
        for s in ["You know him, right?", "I mean it.", "I like it", "It's cold, you know?", "do you know, or not"] { eq(s, s); }
    }

    #[test]
    fn your_own_list() {
        let f = Filters { words: vec!["basically".into(), "of course".into(), "  ".into()], ..Default::default() };
        assert_eq!(clean("Basically, it is of course done.", &f), "It is done.");
        assert_eq!(clean("uh the the", &f), "uh the the", "the others are off");
    }

    #[test]
    fn his_own_words() {
        eq("Yeah, yeah, we were just talking about the the like feeling and the safety to uh swim, right? I'm not talking about like uh the other dangers. Many, many people have died near your uh place.",
           "Yeah, yeah, we were just talking about the like feeling and the safety to swim, right? I'm not talking about like the other dangers. Many, many people have died near your place.");
    }

    #[test]
    fn nothing_to_do_is_not_even_a_copy() {
        for s in ["Deploy it to staging.", "", "  two  spaces\nand a line ", "天气很好。", "🦊 ok"] { assert!(matches!(clean(s, &all()), Cow::Borrowed(b) if b == s), "{s:?}"); }
    }

    /// Anything at all goes in: no panic, never longer, and every byte handed back.
    #[test]
    fn it_never_breaks_and_never_leaks() {
        let bits = ["uh", "Uh,", "um.", "the", "the,", "I", "\"uh\"", "é", "você", "…", "—", "“uh”", "uh…", "天气", "🦊", "\n", "  ", "you", "know,", "like,", "I'm", "I’m", "(the", "the)", "?!", "ß", "İ", "of", "course"];
        let f = Filters { words: vec!["of course".into(), "é".into()], ..all() };
        let mut n = 7_u32;
        let before = LIVE.get();
        for _ in 0..20_000 {
            let mut s = String::new();
            for _ in 0..n % 17 { n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); s.push_str(bits[(n >> 16) as usize % bits.len()]); if n & 64 == 0 { s.push(' '); } }
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let c = clean(&s, &f);
            assert!(c.len() <= s.len() + 2, "{s:?} became {c:?}");
            assert_eq!(marks(&s, &f).len(), s.split_whitespace().count());
        }
        assert_eq!(LIVE.get(), before, "bytes left behind");
    }
}
