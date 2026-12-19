//! Pure text logic: dice, Wordle parsing and dad jokes. No Discord types here,
//! so it is all plain functions that are easy to unit-test.

use std::sync::LazyLock;

use regex::Regex;

/// The result of rolling `count` dice.
#[derive(Debug)]
pub struct Roll {
    pub rolls: Vec<u32>,
    pub total: u32,
}

/// Rolls `count` dice with `sides` sides each.
pub fn roll(count: u32, sides: u32) -> Roll {
    let rolls: Vec<u32> = (0..count).map(|_| rand::random_range(1..=sides)).collect();
    let total = rolls.iter().sum();
    Roll { rolls, total }
}

impl std::fmt::Display for Roll {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<String> = self.rolls.iter().map(u32::to_string).collect();
        write!(f, "{} = {}", parts.join(" + "), self.total)
    }
}

/// A shared Wordle result such as "Wordle 1,234 4/6".
#[derive(Debug, PartialEq, Eq)]
pub struct WordleResult {
    pub puzzle: i64,
    /// `None` when the puzzle was failed (X/6).
    pub guesses: Option<u8>,
}

impl WordleResult {
    /// 1 guess = 6 points, ..., 6 guesses = 1 point, a fail = 0.
    pub fn points(&self) -> i64 {
        self.guesses.map_or(0, |g| 7 - i64::from(g))
    }
}

static WORDLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^Wordle\s+([\d,.\s]*\d)\s+([1-6X])/6").unwrap());

/// Parses the first line of a pasted Wordle share, if the message is one.
pub fn parse_wordle(text: &str) -> Option<WordleResult> {
    let caps = WORDLE_RE.captures(text.trim_start())?;
    // Puzzle numbers can have separators: "1,234", "1.234" or "1 234".
    let digits: String = caps[1].chars().filter(char::is_ascii_digit).collect();
    let puzzle = digits.parse().ok()?;
    let guesses = caps[2].parse().ok(); // "X" fails to parse: a failed puzzle
    Some(WordleResult { puzzle, guesses })
}

// Whole word only, so "time" or "swimming" don't count. Also accepts the
// curly apostrophe that phone keyboards insert.
static DAD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bi['’]?m\s+(.+)").unwrap());

/// "i'm hungry" -> "Hi hungry, I'm dad!"
pub fn dad_joke(text: &str) -> Option<String> {
    let caps = DAD_RE.captures(text)?;
    // Cut on a char boundary so multi-byte text can't panic.
    let name: String = caps[1].trim().chars().take(200).collect();
    Some(format!("Hi {name}, I'm dad!"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_stay_in_range() {
        let r = roll(100, 6);
        assert_eq!(r.rolls.len(), 100);
        assert!(r.rolls.iter().all(|&n| (1..=6).contains(&n)));
        assert_eq!(r.total, r.rolls.iter().sum::<u32>());
    }

    #[test]
    fn roll_display() {
        let r = Roll {
            rolls: vec![3, 2, 1],
            total: 6,
        };
        assert_eq!(r.to_string(), "3 + 2 + 1 = 6");
    }

    #[test]
    fn parses_wordle_shares() {
        let ok = |s, puzzle, guesses| {
            assert_eq!(
                parse_wordle(s),
                Some(WordleResult { puzzle, guesses }),
                "{s}"
            );
        };
        ok("Wordle 1,234 4/6\n\n⬛🟩🟨⬛⬛", 1234, Some(4));
        ok("Wordle 950 X/6", 950, None);
        ok("wordle 1.234 1/6*", 1234, Some(1));
        ok("Wordle 1 234 6/6", 1234, Some(6));

        for bad in [
            "Wordle",
            "Wordle is fun",
            "Wordle 12 7/6",
            "I got Wordle 12 3/6",
        ] {
            assert_eq!(parse_wordle(bad), None, "{bad}");
        }
    }

    #[test]
    fn wordle_points() {
        let p = |guesses| WordleResult { puzzle: 1, guesses }.points();
        assert_eq!(p(Some(1)), 6);
        assert_eq!(p(Some(6)), 1);
        assert_eq!(p(None), 0);
    }

    #[test]
    fn dad_jokes() {
        assert_eq!(
            dad_joke("im so tired").as_deref(),
            Some("Hi so tired, I'm dad!")
        );
        assert_eq!(
            dad_joke("ok I'm hungry").as_deref(),
            Some("Hi hungry, I'm dad!")
        );
        assert_eq!(
            dad_joke("I’m on my phone").as_deref(),
            Some("Hi on my phone, I'm dad!")
        );
        assert_eq!(dad_joke("what time is it"), None);
        assert_eq!(dad_joke("swimming with him"), None);
        assert_eq!(
            dad_joke(&format!("im {}", "é".repeat(500)))
                .unwrap()
                .chars()
                .count(),
            213 // "Hi " + 200 chars + ", I'm dad!"
        );
    }
}
