// A rough estimate of how hard a master password is to guess, shown as a meter while it is typed.
// The same rules and the same word list run in the backend (`src-tauri/src/vault/strength.rs`), which
// uses them to warn when a vault with a weak password is synced; keep both in step
// (`tests/password-strength.test.mjs` checks the lists are equal). It judges the characters (kinds
// used, and how many are not a repeat or the neighbour of the one before), a password made of one piece
// repeated, and words from a short list of common passwords (also with digits for letters), so it is a
// nudge, not a guarantee.

/** The shortest master password a vault accepts when one is set or changed. */
export const MIN_MASTER_PASSWORD_CHARS = 12;
/** Below this many bits a password counts as weak, whatever its length. */
export const WEAK_BELOW_BITS = 50;
/** What a common word found in the password is worth, instead of its letters one by one. */
const WORD_BITS = 10;

/** Common passwords and words in them (English and Portuguese), lowercase, four letters or more. */
export const COMMON_WORDS: readonly string[] = [
  "password", "senha", "qwerty", "qwertyuiop", "asdfgh", "asdf", "zxcvbn", "admin", "administrator",
  "welcome", "letmein", "iloveyou", "teamo", "amor", "monkey", "dragon", "master", "sunshine", "princess",
  "princesa", "football", "futebol", "baseball", "soccer", "shadow", "superman", "batman", "michael",
  "jesus", "deus", "flamengo", "corinthians", "palmeiras", "brasil", "brazil", "gremio", "santos", "vasco",
  "cruzeiro", "trustno", "login", "secret", "segredo", "access", "acesso", "hello", "freedom", "whatever",
  "starwars", "pokemon", "minecraft", "naruto", "charlie", "computer", "internet", "spark", "default",
  "changeme", "mudar", "trocar", "familia", "family", "love", "loveyou", "lovely", "summer", "winter",
  "spring", "autumn", "pass", "test", "teste", "user", "usuario", "guest", "root", "mustang", "harley",
  "ranger", "hunter", "killer", "jordan", "ashley", "jennifer", "joshua", "maria", "joao", "jose", "pedro",
  "lucas", "gabriel", "mateus", "rafael", "beatriz", "juliana", "fernanda", "camila", "amanda", "bruna",
  "carlos", "paulo", "marcos", "daniel", "felipe", "bruno", "thiago", "rodrigo", "eduardo", "flower",
  "orange", "banana", "chocolate", "cookie", "cheese", "pepper", "ginger", "purple", "matrix", "thunder",
  "tigger", "silver", "golden", "diamond", "angel", "anjo", "baby", "bebe", "querida", "querido", "linda",
  "lindo", "gatinha", "gatinho", "cachorro", "estrela", "felicidade", "saudade", "vida", "minhavida",
  "meuamor", "amorzinho", "princesinha", "mamae", "papai", "batata", "abacaxi", "morango", "january",
  "february", "march", "april", "june", "july", "august", "september", "october", "november", "december",
  "janeiro", "fevereiro", "marco", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro",
  "novembro", "dezembro", "monday", "friday", "sunday", "segunda", "sexta", "domingo",
];

export type PasswordStrength = "weak" | "fair" | "good" | "strong";

function kind(code: number): [number, number] {
  if (code >= 97 && code <= 122) return [0, 26];
  if (code >= 65 && code <= 90) return [1, 26];
  if (code >= 48 && code <= 57) return [2, 10];
  if (code >= 32 && code <= 126) return [3, 33];
  return [4, 100];
}

const LOOK_ALIKES: Record<string, string> = { "0": "o", "1": "i", "!": "i", "3": "e", "4": "a", "@": "a", "5": "s", "$": "s", "7": "t" };

/** The letter a character stands for when only case or digits for letters tell them apart. */
function plain(code: number): number {
  const lower = code >= 65 && code <= 90 ? code + 32 : code;
  const letter = LOOK_ALIKES[String.fromCodePoint(lower)];
  return letter === undefined ? lower : letter.charCodeAt(0);
}

/** The length of the piece the password repeats (3 for "abcabcab"), or its whole length. */
function period(codes: number[]): number {
  const length = codes.length;
  for (let p = 1; p <= Math.floor(length / 2); p++) {
    let repeats = true;
    for (let i = p; i < length && repeats; i++) repeats = codes[i] === codes[i - p];
    if (repeats) return p;
  }
  return length;
}

/** Marks the common words found in the first `limit` characters, longest first; returns how many. */
function markWords(codes: number[], limit: number, covered: boolean[]): number {
  const words = [...COMMON_WORDS].sort((a, b) => b.length - a.length);
  let found = 0;
  for (const word of words) {
    const letters = [...word].map(c => c.codePointAt(0) ?? 0);
    let start = 0;
    while (start + letters.length <= limit) {
      const end = start + letters.length;
      let match = true;
      for (let i = 0; i < letters.length && match; i++) match = codes[start + i] === letters[i] && !covered[start + i];
      if (match) {
        for (let i = start; i < end; i++) covered[i] = true;
        found += 1;
        start = end;
      } else start += 1;
    }
  }
  return found;
}

/**
 * Estimated bits: the characters of the piece the password repeats that are not part of a common word
 * nor a repeat or neighbour of the one before, times the bits of the kinds used; plus WORD_BITS per word.
 */
export function passwordBits(password: string): number {
  const codes = [...password].map(char => char.codePointAt(0) ?? 0);
  const used = [0, 0, 0, 0, 0];
  for (const code of codes) {
    const [id, size] = kind(code);
    used[id] = size;
  }
  const pool = used.reduce((sum, size) => sum + size, 0);
  if (pool === 0) return 0;
  const plainCodes = codes.map(plain);
  const limit = period(plainCodes);
  const covered = codes.map(() => false);
  const words = markWords(plainCodes, limit, covered);
  let effective = 0;
  let previous: number | null = null;
  for (let index = 0; index < limit; index++) {
    const code = codes[index];
    const predictable = previous !== null && (code === previous || code === previous + 1 || code + 1 === previous);
    if (!covered[index] && !predictable) effective += 1;
    previous = code;
  }
  return effective * Math.log2(pool) + words * WORD_BITS;
}

export function passwordStrength(password: string): PasswordStrength {
  const bits = passwordBits(password);
  if ([...password].length < MIN_MASTER_PASSWORD_CHARS || bits < WEAK_BELOW_BITS) return "weak";
  if (bits < 70) return "fair";
  if (bits < 90) return "good";
  return "strong";
}
