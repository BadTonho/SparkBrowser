/** A completed upload only acknowledges changes included in its own snapshot. */
export class CloudQueue {
  private revision = 0;
  private saved = 0;
  private generation = 0;
  private gate: "ready" | "checking" | "review" | "failed" = "ready";
  private sending = false;
  get pending() { return this.revision !== this.saved; }
  get blocked() { return this.gate !== "ready"; }
  get needsRead() { return this.gate === "checking" || this.gate === "failed"; }
  changed() { ++this.revision; }
  configure(readFirst: boolean) {
    this.generation++;
    this.gate = readFirst ? "checking" : "ready";
  }
  snapshot() { return { revision: this.revision, generation: this.generation }; }
  current(snapshot: { generation: number }) { return snapshot.generation === this.generation; }
  checked(result: "review" | "failed" | "ready") { this.gate = result; }
  begin() {
    if (this.blocked || this.sending) return false;
    this.sending = true;
    return true;
  }
  finish() { this.sending = false; }
  acknowledge(snapshot: { revision: number; generation: number }) {
    if (this.current(snapshot)) this.saved = Math.max(this.saved, snapshot.revision);
  }
}

export class LocalRetry {
  private retryAt = 0;
  get waiting() { return Date.now() < this.retryAt; }
  failed() { this.retryAt = Date.now() + 15 * 60_000; }
  succeeded() { this.retryAt = 0; }
}
