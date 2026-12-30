import { logIgnored } from "./ignored-error";

/** Attempt every independent initializer even if a sibling throws synchronously. */
export async function startIndependentServices(start: Array<() => unknown>): Promise<boolean> {
  const results = await Promise.allSettled(start.map(work => Promise.resolve().then(work)));
  for (const result of results) if (result.status === "rejected") logIgnored(result.reason);
  return results.every(result => result.status === "fulfilled");
}
