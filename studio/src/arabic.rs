//! Arabic for a hand that can only write one letter at a time.

use std::borrow::Cow;

/// Arabic letters look different beside each other. Each of their
/// looks has a place of its own: alone, joined to the one before, to the one after, or to both. What cannot be joined to
/// what follows has only two.
const LOOKS: [(char, u32, bool); 49] = [
    ('ء', 0xfe80, false),
    ('آ', 0xfe81, false),
    ('أ', 0xfe83, false),
    ('ؤ', 0xfe85, false),
    ('إ', 0xfe87, false),
    ('ئ', 0xfe89, true),
    ('ا', 0xfe8d, false),
    ('ب', 0xfe8f, true),
    ('ة', 0xfe93, false),
    ('ت', 0xfe95, true),
    ('ث', 0xfe99, true),
    ('ج', 0xfe9d, true),
    ('ح', 0xfea1, true),
    ('خ', 0xfea5, true),
    ('د', 0xfea9, false),
    ('ذ', 0xfeab, false),
    ('ر', 0xfead, false),
    ('ز', 0xfeaf, false),
    ('س', 0xfeb1, true),
    ('ش', 0xfeb5, true),
    ('ص', 0xfeb9, true),
    ('ض', 0xfebd, true),
    ('ط', 0xfec1, true),
    ('ظ', 0xfec5, true),
    ('ع', 0xfec9, true),
    ('غ', 0xfecd, true),
    ('ف', 0xfed1, true),
    ('ق', 0xfed5, true),
    ('ك', 0xfed9, true),
    ('ل', 0xfedd, true),
    ('م', 0xfee1, true),
    ('ن', 0xfee5, true),
    ('ه', 0xfee9, true),
    ('و', 0xfeed, false),
    ('ى', 0xfeef, false),
    ('ي', 0xfef1, true),
    // Persian and Urdu
    ('پ', 0xfb56, true),
    ('ٹ', 0xfb66, true),
    ('چ', 0xfb7a, true),
    ('ڈ', 0xfb88, false),
    ('ژ', 0xfb8a, false),
    ('ڑ', 0xfb8c, false),
    ('ک', 0xfb8e, true),
    ('گ', 0xfb92, true),
    ('ں', 0xfb9e, false),
    ('ہ', 0xfba6, true),
    ('ھ', 0xfbaa, true),
    ('ے', 0xfbae, false),
    ('ی', 0xfbfc, true),
];

/// The same words, with every letter in the look it has between its neighbours.
pub fn join(text: &str) -> Cow<'_, str> {
    // Small marks for vowels, which songs hardly ever have, and what joins nothing.
    let extra = |letter: char| matches!(letter, '\u{591}'..='\u{5c7}' | '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6ed}' | '\u{200c}' | '\u{200d}');
    if !text.chars().any(|letter| matches!(letter, '\u{590}'..='\u{6ff}')) {
        return text.into();
    }
    let looks = |letter: char| LOOKS.iter().find(|(own, ..)| *own == letter).copied();
    let letters: Vec<char> = text.chars().filter(|letter| !extra(*letter) || *letter == '\u{200c}').collect();
    let (mut said, mut before, mut i) = (String::with_capacity(text.len() * 2), false, 0);
    while let Some(letter) = letters.get(i).copied() {
        i += 1;
        let Some((_, first, follows)) = looks(letter) else {
            before = false;
            if letter != '\u{200c}' {
                said.push(letter);
            }
            continue;
        };
        let next = letters.get(i).copied();
        // These two become one.
        let one = next.filter(|_| letter == 'ل').and_then(|next| ['آ', 'أ', 'إ', 'ا'].iter().position(|own| *own == next));
        let after = follows && one.is_none() && next.is_some_and(|next| next != 'ء' && looks(next).is_some());
        let joined = before && letter != 'ء';
        let first = one.map_or(first, |which| 0xfef5 + 2 * which as u32);
        said.extend(char::from_u32(first + u32::from(joined) + 2 * u32::from(after)));
        i += usize::from(one.is_some());
        before = after;
    }
    said.into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn arabic_letters_join() {
        assert_eq!(super::join("Low Sun"), "Low Sun");
        assert_eq!(super::join("الليل"), "\u{fe8d}\u{fedf}\u{fee0}\u{fef4}\u{fede}");
        assert_eq!(super::join("سلام"), "\u{feb3}\u{fefc}\u{fee1}");
    }
}
