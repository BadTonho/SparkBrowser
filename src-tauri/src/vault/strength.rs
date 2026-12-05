//! A rough estimate of how hard a master password is to guess. It only judges the characters
//! themselves (how many kinds are used, how many are not a repeat or the next letter or digit of the
//! one before), so it cannot see a famous quote or a word followed by a year: it is a nudge, not a
//! guarantee. The same rules run in the interface (`src/lib/services/vault/password-strength.ts`) to show
//! the meter while the password is typed; keep both in step.
use super::crypto::MIN_MASTER_PASSWORD_CHARS;

/// Below this many bits a password counts as weak, whatever its length.
pub const WEAK_BELOW_BITS: f64 = 50.0;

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

/// Estimated bits of a password: characters that are not a repeat or a neighbour (`aa`, `ab`, `ba`,
/// `12`) of the one before, times the bits of the set of character kinds used.
pub fn bits(password: &str) -> f64 {
    let mut used = [0u32; 5];
    let mut effective = 0u32;
    let mut previous: Option<u32> = None;
    for c in password.chars() {
        used[class_id(c)] = class_size(c);
        let code = c as u32;
        let predictable = previous.is_some_and(|p| code == p || code == p + 1 || code + 1 == p);
        if !predictable {
            effective += 1;
        }
        previous = Some(code);
    }
    let pool: u32 = used.iter().sum();
    if pool == 0 {
        return 0.0;
    }
    f64::from(effective) * f64::from(pool).log2()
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
        ] {
            assert_eq!(is_weak(password), weak, "{password}: {}", bits(password));
        }
        assert!(bits("") == 0.0);
        assert!(bits("correct horse battery") > bits("kQ7#mZ2!pL9x"));
    }
}
