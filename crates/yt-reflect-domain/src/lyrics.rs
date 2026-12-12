use std::fs::File;
use std::io::{self, Read};
use std::ops::Range;
use std::path::Path;

const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub at_ms: u64,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at_ms: Option<u64>,
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, Default)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    cues: Vec<(u64, usize)>,
}

impl Lyrics {
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut text = String::new();
        File::open(path)?
            .take((MAX_BYTES + 1) as u64)
            .read_to_string(&mut text)?;
        if text.len() > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Lyrics exceed 256 KiB",
            ));
        }
        Ok(Self::parse(&text))
    }

    pub fn parse(text: &str) -> Self {
        let mut lines = Vec::new();
        let mut plain = Vec::new();
        let mut offset = 0_i64;
        for raw in text.trim_start_matches('\u{feff}').lines() {
            let raw = raw.trim();
            if let Some(value) = raw
                .strip_prefix("[offset:")
                .and_then(|s| s.strip_suffix(']'))
            {
                if let Ok(value) = value.trim().parse::<i64>() {
                    offset = value;
                }
                continue;
            }
            let mut tail = raw;
            let mut starts = Vec::new();
            while let Some((time, rest)) = leading_stamp(tail, '[', ']') {
                starts.push(time);
                tail = rest;
            }
            if let Some(&first) = starts.first() {
                let (text, words) = parse_words(tail.trim(), first);
                for time in starts {
                    let words = words
                        .iter()
                        .map(|word| Word {
                            at_ms: time.saturating_add(word.at_ms.saturating_sub(first)),
                            range: word.range.clone(),
                        })
                        .collect();
                    lines.push(Line {
                        at_ms: Some(time),
                        text: text.clone(),
                        words,
                    });
                }
            } else if !raw.is_empty() && !(raw.starts_with('[') && raw.ends_with(']')) {
                plain.push(Line {
                    at_ms: None,
                    text: raw.to_owned(),
                    words: Vec::new(),
                });
            }
        }
        if lines.is_empty() {
            return Self {
                lines: plain,
                cues: Vec::new(),
            };
        }
        for line in &mut lines {
            line.at_ms = line.at_ms.map(|time| time.saturating_add_signed(offset));
            for word in &mut line.words {
                word.at_ms = word.at_ms.saturating_add_signed(offset);
            }
        }
        lines.sort_by_key(|line| line.at_ms);
        let mut cues = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if let Some(time) = line.at_ms
                && !line.text.trim().is_empty()
                && cues.last().is_none_or(|&(last, _)| last != time)
            {
                cues.push((time, index));
            }
        }
        Self { lines, cues }
    }

    pub fn active(&self, position_ms: u64) -> Option<usize> {
        let after = self.cues.partition_point(|&(time, _)| time <= position_ms);
        self.cues
            .get(after.checked_sub(1)?)
            .map(|&(_, index)| index)
    }
}

fn leading_stamp(text: &str, open: char, close: char) -> Option<(u64, &str)> {
    let (stamp, rest) = text.strip_prefix(open)?.split_once(close)?;
    Some((timestamp(stamp)?, rest))
}

fn timestamp(stamp: &str) -> Option<u64> {
    let (min, rest) = stamp.split_once(':')?;
    let (sec, fraction) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    if min.is_empty()
        || sec.is_empty()
        || fraction.len() > 3
        || !min
            .bytes()
            .chain(sec.bytes())
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let min = min.parse::<u64>().ok()?;
    let sec = sec.parse::<u64>().ok()?;
    if sec >= 60 {
        return None;
    }
    let sub = fraction.parse::<u64>().unwrap_or(0) * 10_u64.pow(3 - fraction.len() as u32);
    min.checked_mul(60_000)?.checked_add(sec * 1000 + sub)
}

fn parse_words(raw: &str, starting_at: u64) -> (String, Vec<Word>) {
    let mut result = String::with_capacity(raw.len());
    let mut words = Vec::new();
    let mut start = 0;
    let mut at = starting_at;
    let mut cursor = raw;
    let mut stamped = false;
    while let Some(index) = cursor.find('<') {
        let (before, rest) = cursor.split_at(index);
        result.push_str(before);
        if let Some((time, tail)) = leading_stamp(rest, '<', '>') {
            if start < result.len() && !result[start..].trim().is_empty() {
                words.push(Word {
                    at_ms: at,
                    range: start..result.len(),
                });
            }
            at = at.max(time);
            start = result.len();
            cursor = tail;
            stamped = true;
        } else {
            result.push('<');
            cursor = &rest[1..];
        }
    }
    result.push_str(cursor);
    if stamped && start < result.len() && !result[start..].trim().is_empty() {
        words.push(Word {
            at_ms: at,
            range: start..result.len(),
        });
    }
    if !stamped {
        words.clear();
    }
    (result, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enhanced_lrc_preserves_unicode_boundaries_and_duplicate_stamps() {
        let lyrics =
            Lyrics::parse("[offset:50]\n[00:01.0][00:02.00]<00:01.05>d\u{00e9}<00:01.40>j\u{00e0}");
        let first = &lyrics.lines[0];
        assert_eq!(first.at_ms, Some(1050));
        assert_eq!(&first.text[first.words[1].range.clone()], "j\u{00e0}");
        assert_eq!(lyrics.lines[1].words[1].at_ms, 2450);
        assert_eq!(lyrics.active(2050), Some(1));
    }

    #[test]
    fn ignores_empty_cue_and_uses_first_lyric_when_timestamp_is_shared() {
        let lyrics = Lyrics::parse("[00:01]one\n[00:01]two\n[00:02]\n[00:03]three");
        assert_eq!(lyrics.active(900), None);
        assert_eq!(lyrics.active(1100), Some(0));
        assert_eq!(lyrics.active(2200), Some(0));
        assert_eq!(lyrics.active(3500), Some(3));
    }
}
