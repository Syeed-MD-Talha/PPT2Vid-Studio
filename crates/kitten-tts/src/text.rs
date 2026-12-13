//! English text chunking and the Kitten 0.8 phoneme vocabulary.

use std::collections::HashMap;

pub const MAX_CHARS: usize = 350;

pub fn chunks(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        // Even an unusually long word must not produce an unbounded model input.
        let letters: Vec<char> = word.chars().collect();
        for part in letters.chunks(MAX_CHARS) {
            let part: String = part.iter().collect();
            if !current.is_empty() && current.chars().count() + 1 + part.chars().count() > MAX_CHARS
            {
                flush(&mut current, &mut result);
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&part);
            let abbreviation = ["mr.", "mrs.", "ms.", "dr.", "prof.", "st.", "e.g.", "i.e."]
                .contains(&part.to_lowercase().as_str());
            if part.ends_with(['.', '!', '?']) && !abbreviation {
                flush(&mut current, &mut result);
            }
        }
    }
    flush(&mut current, &mut result);
    result
}

fn flush(current: &mut String, result: &mut Vec<String>) {
    if !current.is_empty() {
        if !current.ends_with(['.', '!', '?', ';', ':', ',']) {
            current.push(',');
        }
        result.push(std::mem::take(current));
    }
}

pub fn tokens(phonemes: &str) -> Vec<i64> {
    // This is the model's serialized vocabulary, including duplicate symbols.
    // Later occurrences must win, as they do in the upstream token map.
    let symbols = concat!(
        "$", ";:,.!?¡¿—…\"«»\"\" ",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
        "ɑɐɒæɓʙβɔɕçɗɖðʤəɘɚɛɜɝɞɟʄɡɠɢʛɦɧħɥʜɨɪʝɭɬɫɮʟɱɯɰŋɳɲɴøɵɸθœɶʘɹɺɾɻʀʁɽʂʃʈʧʉʊʋⱱʌɣɤʍχʎʏʑʐʒʔʡʕʢǀǁǂǃˈˌːˑʼʴʰʱʲʷˠˤ˞↓↑→↗↘'̩'ᵻ"
    );
    let vocabulary: HashMap<char, i64> = symbols
        .chars()
        .enumerate()
        .map(|(i, c)| (c, i as i64))
        .collect();
    // Equivalent to the Python model's word-or-punctuation tokenizer. Preserve
    // stress marks; insert spaces between punctuation and phoneme word groups.
    let mut groups: Vec<String> = Vec::new();
    let mut word = String::new();
    for c in phonemes.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            if !word.is_empty() {
                groups.push(std::mem::take(&mut word));
            }
            if !c.is_whitespace() {
                groups.push(c.to_string());
            }
        }
    }
    if !word.is_empty() {
        groups.push(word);
    }
    let mut ids = vec![0];
    ids.extend(
        groups
            .join(" ")
            .chars()
            .filter_map(|c| vocabulary.get(&c).copied()),
    );
    // Kitten 0.8 ONNX2 appends token 10 and a final padding token.
    ids.extend([10, 0]);
    ids
}

pub fn punctuation(c: char) -> bool {
    ";:,.!?¡¿—…\"«»“”()[]{}".contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_preserve_sentences_and_abbreviations() {
        assert_eq!(
            chunks("Dr. Smith speaks. Next slide!"),
            ["Dr. Smith speaks.", "Next slide!"]
        );
        assert!(chunks(" \n ").is_empty());
    }

    #[test]
    fn unicode_and_long_words_stay_bounded_without_losing_characters() {
        let input = "é".repeat(900);
        let output = chunks(&input);
        assert!(output
            .iter()
            .all(|part| part.chars().count() <= MAX_CHARS + 1));
        assert_eq!(output.concat().replace([',', ' '], ""), input);
    }

    #[test]
    fn model_token_boundaries_and_duplicate_quotes_are_correct() {
        assert_eq!(tokens(""), [0, 10, 0]);
        let ids = tokens("a\"b");
        assert_eq!(ids, [0, 43, 16, 15, 16, 44, 10, 0]);
        assert_eq!(tokens("💖"), tokens(""));
    }
}
