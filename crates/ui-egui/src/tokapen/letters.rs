//! One-glyph tools. Only explicit favorites persist. The artwork stores ordinary pixels.
mod ink;
pub(super) use ink::paint;

use super::model::Pen;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Alphabet {
    #[default]
    Hiragana,
    Katakana,
    Latin,
    Digits,
    Symbols,
}

impl Alphabet {
    pub const ALL: [Self; 5] = [Self::Hiragana, Self::Katakana, Self::Latin, Self::Digits, Self::Symbols];
    pub fn tab(self) -> &'static str {
        ["あい", "アイ", "ABC", "123", "!?"][self as usize]
    }

    pub fn name(self, kana: bool) -> &'static str {
        if kana {
            ["ひらがな", "カタカナ", "アルファベット", "すうじ", "きごう"][self as usize]
        } else {
            ["ひらがな", "カタカナ", "英字", "数字", "記号"][self as usize]
        }
    }

    pub fn chars(self) -> &'static str {
        match self {
            Self::Hiragana => concat!(
                "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをん",
                "がぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽゔぁぃぅぇぉっゃゅょゎゕゖー"
            ),
            Self::Katakana => concat!(
                "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲン",
                "ガギグゲゴザジズゼゾダヂヅデドバビブベボパピプペポヴァィゥェォッャュョヮヵヶー"
            ),
            Self::Latin => "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
            Self::Digits => "0123456789",
            Self::Symbols => "！？。、・ー-＋＝×÷％★☆♡♥♪○●◎△▲□■→←↑↓〜…「」（）#&@/:.,",
        }
    }

    pub fn accepts(ch: char) -> bool {
        Self::ALL.iter().any(|a| a.chars().contains(ch))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Brush(Pen),
    Letter(char),
}

#[cfg(test)]
mod tests;
