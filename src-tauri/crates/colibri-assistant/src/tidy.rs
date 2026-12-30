//! Small mistakes in what the model writes. Counting sixteenths is what it does
//! worst, and asking again takes longer than correcting them here.
//!
//! Only what is almost right is touched. The rest goes back to the model.

/// How much of a bar can be added or taken away.
const TOLERANCE: u64 = 4;

/// Each bar of a melody, with a rest at the end if it is a little short or
/// without its end if it is a little long.
pub fn melody(text: &str, bar: u64) -> String {
    let voices: Vec<_> = text
        .split('/')
        .map(|voice| tidy_voice(voice, bar))
        .collect();
    voices.join(" / ")
}

fn tidy_voice(text: &str, bar: u64) -> String {
    let bars = text.split('|').filter(|part| !part.trim().is_empty());
    let bars: Vec<_> = bars.map(|part| tidy_bar(part, bar)).collect();
    bars.join(" | ")
}

fn tidy_bar(text: &str, bar: u64) -> String {
    let mut tokens = Vec::new();
    for token in text.split_whitespace() {
        // `-4` is a rest that lost its colon.
        let rest = token
            .strip_prefix('-')
            .filter(|rest| !rest.starts_with(':'));
        let parts = match rest {
            Some(length) => Some(("-", length)),
            None => token.split_once(':'),
        };
        let parts = parts.and_then(|(names, length)| Some((names, length.parse::<u16>().ok()?)));
        let Some((names, length)) = parts else {
            // The mistake is another one, and the studio will say it.
            return text.trim().into();
        };
        tokens.push((names, u64::from(length)));
    }

    let length: u64 = tokens.iter().map(|(_, length)| length).sum();
    let wanted = nearest(length, bar);
    if length < wanted {
        tokens.push(("-", wanted - length));
    }
    let mut extra = length.saturating_sub(wanted);
    while let Some((_, last)) = tokens.last_mut().filter(|_| extra > 0) {
        let cut = extra.min(*last);
        *last -= cut;
        extra -= cut;
        if *last == 0 {
            tokens.pop();
        }
    }
    let tokens: Vec<_> = tokens
        .iter()
        .map(|(names, length)| format!("{names}:{length}"))
        .collect();
    tokens.join(" ")
}

/// The complete bars that are closest to a length, or the same length if none
/// is close.
fn nearest(length: u64, bar: u64) -> u64 {
    let bars = ((length + bar / 2) / bar).max(1) * bar;
    match bars.abs_diff(length) <= bar / TOLERANCE {
        true => bars,
        false => length,
    }
}

/// The rows of a rhythm and how many bars they last. The ones that are shorter
/// are repeated until they last the same. An empty row lasts what the others do.
pub fn rhythm(rows: &[&str], bar: u64) -> (u32, Vec<String>) {
    let mut rows: Vec<Vec<char>> = rows
        .iter()
        .map(|row| {
            let marks = row.chars().filter(|mark| !matches!(mark, ' ' | '|'));
            let mut marks: Vec<_> = marks.collect();
            marks.resize(nearest(marks.len() as u64, bar) as usize, '.');
            marks
        })
        .collect();
    let silent = |row: &Vec<char>| row.iter().all(|mark| *mark == '.');
    if !rows.iter().all(silent) {
        rows.iter_mut()
            .filter(|row| silent(row))
            .for_each(Vec::clear);
    }
    let longest = rows.iter().map(Vec::len).max().unwrap_or(0);
    let longest = longest.next_multiple_of(bar as usize);
    for row in &mut rows {
        if row.is_empty() {
            row.resize(longest, '.');
        } else if longest.is_multiple_of(row.len()) {
            *row = row.repeat(longest / row.len());
        }
    }
    let bars = (longest as u64 / bar) as u32;
    (bars, rows.into_iter().map(String::from_iter).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_that_is_almost_right_is_completed_or_cut() {
        let text = "A3:8 C4:8 | A3:8 C4:4 | A3:8 -4 C4:4 E4:1 G4:1 |";
        let expected = "A3:8 C4:8 | A3:8 C4:4 -:4 | A3:8 -:4 C4:4";
        assert_eq!(melody(text, 16), expected);
        assert_eq!(melody("A3:32", 16), "A3:32");
        assert_eq!(melody("A3:15 / C4:18", 16), "A3:15 -:1 / C4:16");
    }

    #[test]
    fn what_is_far_from_right_is_left_as_it_was() {
        assert_eq!(melody("A3:8", 16), "A3:8");
        assert_eq!(melody("A3:8 H | A3:16", 16), "A3:8 H | A3:16");
    }

    #[test]
    fn the_rows_of_a_rhythm_last_the_same() {
        let rows = [
            "X... .... x... .... | X... .... x... ....",
            "x.x. x.x. x.x. x.",
            "x...",
        ];
        let (bars, rows) = rhythm(&rows, 16);
        assert_eq!(bars, 2);
        assert_eq!(rows[0], "X.......x.......X.......x.......");
        assert_eq!(rows[1], "x.x.x.x.x.x.x...x.x.x.x.x.x.x...");
        assert_eq!(rows[2], "x...".repeat(8));
        assert_eq!(rhythm(&["x..."], 16), (1, vec!["x...".repeat(4)]));
        assert_eq!(rhythm(&[], 16).0, 0);
    }
}
