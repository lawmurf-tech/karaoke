//! Who sings what: turns singer labels into `Part`s and parenthesised text into backing vocals.

use crate::{
    text::{fold, is_han, is_kana, unit_count},
    types::{RawLine, RawLyrics},
};
use kara_core::Part;
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

const PARTS: [Part; 4] = [Part::A, Part::B, Part::C, Part::D];

// `label` in brackets, or followed by a colon.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:[\[【(（<〈＜]\s*([^\]】)）>〉＞:：]{1,24}?)\s*[\]】)）>〉＞]\s*[:：]?|([^\s:：\[\]()（）【】][^:：()（）]{0,23}?)\s*[:：])\s*").expect("label")
});
static INNER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\s　/／](?:[(（\[【]\s*(男|女|合|男女|合唱)\s*[)）\]】][:：]?|(男|女|合|男女|合唱)\s*[:：])\s*").expect("inner label")
});

fn known(label: &str) -> Option<Part> {
    Some(match fold(label).as_str() {
        "男" | "男声" | "男生" | "m" | "male" | "boy" | "남" | "남자" | "a" | "甲" | "v1" | "1"
        | "p1" | "男性" => Part::A,
        "女" | "女声" | "女生" | "f" | "female" | "girl" | "여" | "여자" | "b" | "乙" | "v2"
        | "2" | "p2" | "女性" => Part::B,
        "c" | "丙" | "v3" | "3" => Part::C,
        "d" | "丁" | "v4" | "4" => Part::D,
        "合" | "合唱" | "齐" | "齐唱" | "全" | "全员" | "全体" | "all" | "both" | "together"
        | "duet" | "everyone" | "男女" | "男女合" | "男女合唱" | "一起" | "两人" | "二人"
        | "ふたり" | "みんな" | "함께" | "모두" | "같이" | "둘" | "v1000" | "ab" | "a b"
        | "a和b" | "m f" | "f m" => Part::All,
        _ => return None,
    })
}

struct Roster {
    /// Folded singer name → part.
    names: HashMap<String, Part>,
    next: usize,
}

impl Roster {
    fn part(&mut self, label: &str) -> Part {
        if let Some(p) = known(label) {
            return p;
        }
        let f = fold(label);
        if let Some(&p) = self.names.get(&f) {
            return p;
        }
        let many: Vec<&str> = label
            .split(['&', '＆', '/', '／', '、', ',', '，', '+', '＋'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if many.len() > 1 {
            return Part::All;
        }
        let p = PARTS[self.next.min(3)];
        self.next += 1;
        self.names.insert(f, p);
        p
    }
}

fn split_names(artist: &str) -> Vec<String> {
    artist
        .split(['/', '&', ',', '、', '，', ';', '+', '×', '＆'])
        .flat_map(|s| s.split(" feat. "))
        .flat_map(|s| s.split(" x "))
        .map(fold)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Fills `part` and `background`. Parts already given by the source (TTML agents,
/// UltraStar P1/P2) are kept.
pub fn detect_parts(raw: &mut RawLyrics) {
    let artists = raw.artist.as_deref().map(split_names).unwrap_or_default();
    // "A", or "A & B" when both are credited.
    let credited = |label: &str| {
        let f = fold(label);
        artists.len() > 1
            && (artists.contains(&f)
                || (label.contains(['&', '＆', '/', '、', '+', ','])
                    && split_names(label).iter().all(|n| artists.contains(n))))
    };
    split_backing(raw, &|s| known(s).is_some() || credited(s));
    if raw.lines.iter().any(|l| l.part.is_some_and(|p| p != Part::A)) {
        return;
    }
    // An unknown word before a colon is a singer only if it keeps coming back.
    let mut seen: HashMap<String, usize> = HashMap::new();
    for l in &raw.lines {
        if let Some(c) = LABEL.captures(&l.text) {
            let l = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            *seen.entry(fold(l)).or_default() += 1;
        }
    }
    let distinct = seen.values().filter(|&&n| n >= 2).count();
    let mut roster = Roster { names: HashMap::new(), next: 0 };
    let mut current: Option<(String, Part)> = None;
    let mut any = false;
    let mut out = Vec::with_capacity(raw.lines.len());
    let accept = |label: &str, bracket: bool, round: bool| {
        let f = fold(label);
        let single = f.chars().count() == 1 && f.is_ascii();
        (known(label).is_some() && (!single || distinct >= 2 || seen.len() >= 2))
            || credited(label)
            || (!round
                && distinct >= 2
                && seen.get(&f).is_some_and(|&n| n >= 2)
                && unit_count(label) <= if bracket { 6 } else { 4 })
    };
    let mut moved = Vec::with_capacity(raw.lines.len() + 1);
    for line in std::mem::take(&mut raw.lines) {
        moved.push(out.len());
        for mut piece in split_inline(line) {
            let hit = LABEL.captures(&piece.text).and_then(|c| {
                let bracket = c.get(1).is_some();
                let label = c.get(1).or(c.get(2))?.as_str().trim().to_string();
                accept(&label, bracket, piece.text.trim_start().starts_with(['(', '（']))
                    .then(|| (label, piece.text[..c.get(0).map_or(0, |m| m.end())].chars().count()))
            });
            if let Some((label, n)) = hit {
                piece.remove(0, n);
                let p = roster.part(&label);
                current = Some((label, p));
                any = true;
            } else if let Some(s) = piece.singer.clone() {
                // Set by a section heading such as [Chorus: A & B].
                let p = roster.part(&s);
                current = Some((s, p));
                any = true;
            }
            piece.trim();
            if piece.text.is_empty() {
                continue;
            }
            if let Some((label, p)) = &current {
                piece.singer = Some(label.clone());
                piece.part = Some(*p);
            }
            out.push(piece);
        }
    }
    moved.push(out.len());
    for s in &mut raw.sections {
        s.line = moved.get(s.line).copied().unwrap_or(out.len());
    }
    raw.lines = out;
    if any {
        for l in &mut raw.lines {
            l.part.get_or_insert(Part::A);
        }
    }
}

/// Whether the lyrics say that more than one person sings.
pub fn has_singers(raw: &RawLyrics) -> bool {
    raw.lines.iter().any(|l| l.part.is_some_and(|p| p != Part::A))
}

/// Takes over who sings what from other lyrics of the same song, whose lines may be divided
/// differently. Nothing changes if `raw` already has singers or the words are not the same.
pub fn take_singers(raw: &mut RawLyrics, from: &RawLyrics) -> bool {
    if has_singers(raw) || !has_singers(from) {
        return false;
    }
    let words = |r: &RawLyrics| -> Vec<(usize, String)> {
        let lines = r.lines.iter().enumerate();
        lines.flat_map(|(i, l)| units(&l.text).into_iter().map(move |w| (i, w))).collect()
    };
    let (mine, theirs) = (words(raw), words(from));
    // Far longer than any song; the table below grows with the square.
    if mine.is_empty() || theirs.is_empty() || mine.len().max(theirs.len()) > 4000 {
        return false;
    }
    let pairs = common(&mine, &theirs);
    if pairs.len() * 10 < mine.len() * 7 {
        return false;
    }
    let mut votes: Vec<Vec<(Part, Option<&String>, usize)>> = vec![vec![]; raw.lines.len()];
    for (a, b) in pairs {
        let l = &from.lines[theirs[b].0];
        let part = l.part.unwrap_or_default();
        let v = &mut votes[mine[a].0];
        match v.iter_mut().find(|x| x.0 == part) {
            Some(x) => x.2 += 1,
            None => v.push((part, l.singer.as_ref(), 1)),
        }
    }
    let mut last = None;
    for (line, v) in raw.lines.iter_mut().zip(votes) {
        // A line the other lyrics do not have goes on with the same singer.
        last = v.into_iter().max_by_key(|x| x.2).map(|x| (x.0, x.1.cloned())).or(last);
        let (part, singer) = last.clone().unwrap_or_default();
        line.part = Some(part);
        if singer.is_some() {
            line.singer = singer;
        }
    }
    has_singers(raw)
}

/// Words, or single characters where there are no spaces between words.
fn units(text: &str) -> Vec<String> {
    let mut out = vec![];
    for w in fold(text).split_whitespace() {
        let mut word = String::new();
        for c in w.chars() {
            if is_han(c) || is_kana(c) {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                out.push(c.into());
            } else {
                word.push(c);
            }
        }
        if !word.is_empty() {
            out.push(word);
        }
    }
    out
}

/// Longest common subsequence, as pairs of positions.
fn common(a: &[(usize, String)], b: &[(usize, String)]) -> Vec<(usize, usize)> {
    let w = b.len() + 1;
    let mut t = vec![0u16; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            t[i * w + j] = if a[i].1 == b[j].1 {
                t[(i + 1) * w + j + 1] + 1
            } else {
                t[(i + 1) * w + j].max(t[i * w + j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < a.len() && j < b.len() {
        if a[i].1 == b[j].1 {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if t[(i + 1) * w + j] >= t[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// `男：… 女：…` on one row → one line per singer.
fn split_inline(line: RawLine) -> Vec<RawLine> {
    let cuts: Vec<usize> = INNER
        .find_iter(&line.text)
        .map(|m| line.text[..m.start()].chars().count() + 1)
        .filter(|&c| c > 1)
        .collect();
    // Two singers taking turns, not a row made of labels.
    if cuts.is_empty() || cuts.len() > 12 || LABEL.captures(&line.text).is_none() {
        return vec![line];
    }
    let n = line.text.chars().count();
    let mut from = 0;
    let mut out = Vec::new();
    for to in cuts.into_iter().chain([n]) {
        out.push(line.slice(from, to, true));
        from = to;
    }
    out
}

/// `正文 (和聲)` → main line plus a background line; a wholly parenthesised line becomes background.
fn split_backing(raw: &mut RawLyrics, is_label: &dyn Fn(&str) -> bool) {
    let mut out: Vec<RawLine> = Vec::with_capacity(raw.lines.len());
    let mut moved = Vec::with_capacity(raw.lines.len() + 1);
    for mut line in std::mem::take(&mut raw.lines) {
        moved.push(out.len());
        let cs: Vec<char> = line.text.trim_end().chars().collect();
        let open = |c: char| matches!(c, '(' | '（');
        let close = |c: char| matches!(c, ')' | '）');
        let n = cs.len();
        if line.background || n < 3 {
            if line.background && n >= 2 && open(cs[0]) && close(cs[n - 1]) {
                line.remove(n - 1, n);
                line.remove(0, 1);
            }
            out.push(line);
            continue;
        }
        if open(cs[0])
            && let Some(e) = cs.iter().position(|&c| close(c))
        {
            let inner: String = cs[1..e].iter().collect();
            if !is_label(&inner) && crate::clean::has_words(&inner) {
                if e == n - 1 {
                    line.remove(e, e + 1);
                    line.remove(0, 1);
                    line.background = true;
                    out.push(line);
                } else if unit_count(&inner) >= 2
                    || !cs[1..e].iter().any(|&c| crate::text::is_han(c))
                {
                    let mut bg = line.slice(1, e, true);
                    bg.background = true;
                    let mut main = line.slice(e + 1, n, true);
                    bg.trim();
                    main.trim();
                    out.push(bg);
                    out.push(main);
                } else {
                    out.push(line);
                }
                continue;
            }
        }
        if close(cs[n - 1])
            && let Some(s) = cs.iter().rposition(|&c| open(c))
            && s > 0
        {
            let inner: String = cs[s + 1..n - 1].iter().collect();
            if crate::clean::has_words(&inner) && !is_label(&inner) {
                let mut bg = line.slice(s + 1, n - 1, true);
                bg.background = true;
                bg.translations.clear();
                let mut main = line.slice(0, s, true);
                main.trim();
                bg.trim();
                out.push(main);
                out.push(bg);
                continue;
            }
        }
        out.push(line);
    }
    moved.push(out.len());
    for s in &mut raw.sections {
        s.line = moved.get(s.line).copied().unwrap_or(out.len());
    }
    raw.lines = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(text: &str, artist: &str) -> Vec<(String, Option<Part>, bool)> {
        let mut r = RawLyrics {
            artist: Some(artist.into()),
            lines: text.lines().map(RawLine::text).collect(),
            ..Default::default()
        };
        detect_parts(&mut r);
        r.lines.into_iter().map(|l| (l.text, l.part, l.background)).collect()
    }
    #[test]
    fn gender_labels_persist() {
        let r = run("男：走過這條街\n燈都暗了\n女：你還在等誰\n合：我們一起回家\n(啦啦啦)", "");
        assert_eq!(
            r.iter().map(|x| x.1.unwrap()).collect::<Vec<_>>(),
            [Part::A, Part::A, Part::B, Part::All, Part::All]
        );
        assert_eq!(r[0].0, "走過這條街");
        assert!(r[4].2 && r[4].0 == "啦啦啦");
    }
    #[test]
    fn named_singers() {
        let r = run("(小明) 今天下雨\n(小華) 我沒帶傘\n(小明&小華) 一起走", "小明 / 小華");
        assert_eq!(
            r.iter().map(|x| x.1.unwrap()).collect::<Vec<_>>(),
            [Part::A, Part::B, Part::All]
        );
        assert_eq!(r[2].0, "一起走");
    }
    #[test]
    fn inline_and_trailing() {
        let r = run("男：你好嗎 女：我很好\nhold me now (hold me now)", "");
        assert_eq!(r.len(), 4);
        assert_eq!((r[1].0.as_str(), r[1].1), ("我很好", Some(Part::B)));
        assert_eq!((r[3].0.as_str(), r[3].2), ("hold me now", true));
    }
    fn sung(lines: &[(&str, Option<Part>)]) -> RawLyrics {
        let line = |&(t, part): &(&str, Option<Part>)| RawLine { part, ..RawLine::text(t) };
        RawLyrics { lines: lines.iter().map(line).collect(), ..Default::default() }
    }
    #[test]
    fn singers_from_other_lyrics() {
        let (a, b, all) = (Some(Part::A), Some(Part::B), Some(Part::All));
        let known = sung(&[
            ("Tell me something, boy", b),
            ("Aren't you tired trying to fill that void", b),
            ("I'm falling", a),
            ("In the shallow, shallow", all),
            ("再見 我的愛", a),
        ]);
        // Divided differently, with a line of its own and other punctuation.
        let mut mine = sung(&[
            ("tell me something boy aren’t you tired", None),
            ("trying to fill that void", None),
            ("oh", None),
            ("I'm falling!", None),
            ("in the shallow shallow", None),
            ("再見我的愛", None),
        ]);
        assert!(take_singers(&mut mine, &known));
        assert_eq!(mine.lines.iter().map(|l| l.part).collect::<Vec<_>>(), [b, b, b, a, all, a]);
        // What is already known stays, and another song says nothing.
        assert!(!take_singers(&mut mine, &known));
        let mut other = sung(&[("Something else entirely", None), ("boy", None)]);
        assert!(!take_singers(&mut other, &known) && other.lines[1].part.is_none());
        let mut solo = sung(&[("I'm falling", None)]);
        assert!(!take_singers(&mut solo, &sung(&[("I'm falling", a)])));
    }
    #[test]
    fn speech_is_not_a_label() {
        let r = run("他說：別走\n我說：好\n一直走下去", "某人");
        assert!(r.iter().all(|x| x.1.is_none()));
        assert_eq!(r[0].0, "他說：別走");
    }
}
