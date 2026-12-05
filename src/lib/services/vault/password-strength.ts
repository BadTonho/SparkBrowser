// A rough estimate of how hard a master password is to guess, shown as a meter while it is typed.
// The same rules run in the backend (`src-tauri/src/vault/strength.rs`), which uses them to warn when
// a vault with a weak password is synced; keep both in step. It only judges the characters (kinds
// used, and how many are not a repeat or the neighbour of the one before), so it is a nudge, not a
// guarantee.

/** The shortest master password a vault accepts when one is set or changed. */
export const MIN_MASTER_PASSWORD_CHARS = 12;
/** Below this many bits a password counts as weak, whatever its length. */
export const WEAK_BELOW_BITS = 50;

export type PasswordStrength = "weak" | "fair" | "good" | "strong";

function kind(code: number): [number, number] {
  if (code >= 97 && code <= 122) return [0, 26];
  if (code >= 65 && code <= 90) return [1, 26];
  if (code >= 48 && code <= 57) return [2, 10];
  if (code >= 32 && code <= 126) return [3, 33];
  return [4, 100];
}

/** Estimated bits: characters that are not a repeat or neighbour of the one before, times the bits of the kinds used. */
export function passwordBits(password: string): number {
  const used = [0, 0, 0, 0, 0];
  let effective = 0;
  let previous: number | null = null;
  for (const char of password) {
    const code = char.codePointAt(0) ?? 0;
    const [id, size] = kind(code);
    used[id] = size;
    const predictable = previous !== null && (code === previous || code === previous + 1 || code + 1 === previous);
    if (!predictable) effective += 1;
    previous = code;
  }
  const pool = used.reduce((sum, size) => sum + size, 0);
  return pool === 0 ? 0 : effective * Math.log2(pool);
}

export function passwordStrength(password: string): PasswordStrength {
  const bits = passwordBits(password);
  if ([...password].length < MIN_MASTER_PASSWORD_CHARS || bits < WEAK_BELOW_BITS) return "weak";
  if (bits < 70) return "fair";
  if (bits < 90) return "good";
  return "strong";
}
