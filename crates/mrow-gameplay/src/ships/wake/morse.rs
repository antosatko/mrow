//! What the monitor's lamp says, in Morse: the seconds after it began at which
//! it is lit.

/// Seconds a dot lasts.
const DOT: f32 = 0.17;

/// What she asks of the shore; the first is for when she wakes.
pub(super) const QUESTIONS: [&str; 3] = ["WHERE IS THE LIGHT", "WHERE", "LIGHT"];
/// What she says when she stops asking.
pub(super) const PLEA: &str = "HOME";

fn code(letter: char) -> &'static str {
    match letter {
        'E' => ".",
        'G' => "--.",
        'H' => "....",
        'I' => "..",
        'L' => ".-..",
        'M' => "--",
        'O' => "---",
        'R' => ".-.",
        'S' => "...",
        'T' => "-",
        'W' => ".--",
        _ => "",
    }
}

/// Whether the lamp is lit `clock` seconds into `text`; nothing once it is
/// all said.
pub(super) fn lit(text: &str, clock: f32) -> Option<bool> {
    let mut left = clock / DOT;
    for letter in text.chars() {
        // Between words, together with the gap after the last letter.
        let marks = code(letter);
        if marks.is_empty() {
            left -= 4.0;
        }
        for mark in marks.chars() {
            left -= if mark == '-' { 3.0 } else { 1.0 };
            if left < 0.0 {
                return Some(true);
            }
            left -= 1.0;
            if left < 0.0 {
                return Some(false);
            }
        }
        left -= 2.0;
        if left < 0.0 {
            return Some(false);
        }
    }
    None
}
