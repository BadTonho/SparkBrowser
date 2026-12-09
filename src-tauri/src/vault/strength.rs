//! A rough estimate of how hard a master password is to guess. It judges the characters (how many
//! kinds are used, how many are not a repeat or the next letter or digit of the one before), a password
//! made of one piece repeated (`passwordpassword`), and words from a short list of the most common
//! passwords and words in them, also written with digits for letters (`p4ssw0rd`). It still cannot see
//! a famous quote or every word: it is a nudge, not a guarantee. The same rules and the same list run in
//! the interface (`src/lib/services/vault/password-strength.ts`) to show the meter while the password is
//! typed; keep both in step (`tests/password-strength.test.mjs` checks the lists are equal).
use super::crypto::MIN_MASTER_PASSWORD_CHARS;

/// Below this many bits a password counts as weak, whatever its length.
pub const WEAK_BELOW_BITS: f64 = 50.0;

/// What a common word found in the password is worth, instead of its letters one by one.
const WORD_BITS: f64 = 10.0;

/// Common passwords and words in them (English and Portuguese), lowercase, four letters or more.
pub const COMMON_WORDS: &[&str] = &[
    "password",
    "senha",
    "qwerty",
    "qwertyuiop",
    "asdfgh",
    "asdf",
    "zxcvbn",
    "admin",
    "administrator",
    "welcome",
    "letmein",
    "iloveyou",
    "teamo",
    "amor",
    "monkey",
    "dragon",
    "master",
    "sunshine",
    "princess",
    "princesa",
    "football",
    "futebol",
    "baseball",
    "soccer",
    "shadow",
    "superman",
    "batman",
    "michael",
    "jesus",
    "deus",
    "flamengo",
    "corinthians",
    "palmeiras",
    "brasil",
    "brazil",
    "gremio",
    "santos",
    "vasco",
    "cruzeiro",
    "trustno",
    "login",
    "secret",
    "segredo",
    "access",
    "acesso",
    "hello",
    "freedom",
    "whatever",
    "starwars",
    "pokemon",
    "minecraft",
    "naruto",
    "charlie",
    "computer",
    "internet",
    "spark",
    "default",
    "changeme",
    "mudar",
    "trocar",
    "familia",
    "family",
    "love",
    "loveyou",
    "lovely",
    "summer",
    "winter",
    "spring",
    "autumn",
    "pass",
    "test",
    "teste",
    "user",
    "usuario",
    "guest",
    "root",
    "mustang",
    "harley",
    "ranger",
    "hunter",
    "killer",
    "jordan",
    "ashley",
    "jennifer",
    "joshua",
    "maria",
    "joao",
    "jose",
    "pedro",
    "lucas",
    "gabriel",
    "mateus",
    "rafael",
    "beatriz",
    "juliana",
    "fernanda",
    "camila",
    "amanda",
    "bruna",
    "carlos",
    "paulo",
    "marcos",
    "daniel",
    "felipe",
    "bruno",
    "thiago",
    "rodrigo",
    "eduardo",
    "flower",
    "orange",
    "banana",
    "chocolate",
    "cookie",
    "cheese",
    "pepper",
    "ginger",
    "purple",
    "matrix",
    "thunder",
    "tigger",
    "silver",
    "golden",
    "diamond",
    "angel",
    "anjo",
    "baby",
    "bebe",
    "querida",
    "querido",
    "linda",
    "lindo",
    "gatinha",
    "gatinho",
    "cachorro",
    "estrela",
    "felicidade",
    "saudade",
    "vida",
    "minhavida",
    "meuamor",
    "amorzinho",
    "princesinha",
    "mamae",
    "papai",
    "batata",
    "abacaxi",
    "morango",
    "january",
    "february",
    "march",
    "april",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "janeiro",
    "fevereiro",
    "marco",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
    "monday",
    "friday",
    "sunday",
    "segunda",
    "sexta",
    "domingo",
];

fn class_size(c: char) -> u32 {
    match c {
        'a'..='z' => 26,
        'A'..='Z' => 26,
        '0'..='9' => 10,
        ' '..='~' => 33,
        _ => 100,
    }
}

fn class_id(c: char) -> usize {
    match c {
        'a'..='z' => 0,
        'A'..='Z' => 1,
        '0'..='9' => 2,
        ' '..='~' => 3,
        _ => 4,
    }
}

/// The letter a character stands for when only case or digits for letters tell them apart.
fn plain(code: u32) -> u32 {
    let lower = if (65..=90).contains(&code) {
        code + 32
    } else {
        code
    };
    match char::from_u32(lower) {
        Some('0') => 'o' as u32,
        Some('1') | Some('!') => 'i' as u32,
        Some('3') => 'e' as u32,
        Some('4') | Some('@') => 'a' as u32,
        Some('5') | Some('$') => 's' as u32,
        Some('7') => 't' as u32,
        _ => lower,
    }
}

/// The length of the piece the password repeats (`3` for `abcabcab`), or its whole length.
fn period(plain: &[u32]) -> usize {
    let length = plain.len();
    (1..=length / 2)
        .find(|&p| (p..length).all(|i| plain[i] == plain[i - p]))
        .unwrap_or(length)
}

/// Marks the common words found in the first `limit` characters, longest words first, and returns
/// how many were found.
fn mark_words(plain: &[u32], limit: usize, covered: &mut [bool]) -> u32 {
    let mut words: Vec<&str> = COMMON_WORDS.to_vec();
    words.sort_by_key(|word| std::cmp::Reverse(word.len()));
    let mut found = 0;
    for word in words {
        let letters: Vec<u32> = word.chars().map(|c| c as u32).collect();
        let mut start = 0;
        while start + letters.len() <= limit {
            let end = start + letters.len();
            if plain[start..end] == letters[..] && !covered[start..end].iter().any(|c| *c) {
                covered[start..end].iter_mut().for_each(|c| *c = true);
                found += 1;
                start = end;
            } else {
                start += 1;
            }
        }
    }
    found
}

/// Estimated bits of a password: the characters of the piece it repeats (all of it, when it repeats
/// nothing) that are not part of a common word nor a repeat or a neighbour (`aa`, `ab`, `ba`, `12`)
/// of the one before, times the bits of the set of character kinds used; plus [`WORD_BITS`] per
/// common word.
pub fn bits(password: &str) -> f64 {
    let codes: Vec<u32> = password.chars().map(|c| c as u32).collect();
    let mut used = [0u32; 5];
    for c in password.chars() {
        used[class_id(c)] = class_size(c);
    }
    let pool: u32 = used.iter().sum();
    if pool == 0 {
        return 0.0;
    }
    let plain: Vec<u32> = codes.iter().map(|code| plain(*code)).collect();
    let limit = period(&plain);
    let mut covered = vec![false; codes.len()];
    let words = mark_words(&plain, limit, &mut covered);
    let mut effective = 0u32;
    let mut previous: Option<u32> = None;
    for (index, code) in codes.iter().take(limit).enumerate() {
        let predictable = previous.is_some_and(|p| *code == p || *code == p + 1 || code + 1 == p);
        if !covered[index] && !predictable {
            effective += 1;
        }
        previous = Some(*code);
    }
    f64::from(effective) * f64::from(pool).log2() + f64::from(words) * WORD_BITS
}

/// A password shorter than today's minimum (vaults made before it rose to 12 characters) or with an
/// estimate below [`WEAK_BELOW_BITS`].
pub fn is_weak(password: &str) -> bool {
    password.chars().count() < MIN_MASTER_PASSWORD_CHARS || bits(password) < WEAK_BELOW_BITS
}

#[cfg(test)]
mod tests {
    use super::*;

    // The interface runs the same vectors in `tests/password-strength.test.mjs`.
    #[test]
    fn the_estimate_follows_length_kinds_and_predictable_runs() {
        for (password, weak) in [
            ("password", true),
            ("Tr0ub4dor&3", true),
            ("aaaaaaaaaaaaaaaa", true),
            ("abcdefghijklmnop", true),
            ("123456789012", true),
            ("correct horse battery", false),
            ("kQ7#mZ2!pL9x", false),
            ("passwordpassword", true),
            ("iloveyouiloveyou", true),
            ("P4ssw0rd2024!!", true),
            ("senhasenha12", true),
            ("abcabcabcabcabc", true),
            ("Flamengo1981", true),
        ] {
            assert_eq!(is_weak(password), weak, "{password}: {}", bits(password));
        }
        assert!(bits("") == 0.0);
        assert!(bits("correct horse battery") > bits("kQ7#mZ2!pL9x"));
    }
}
