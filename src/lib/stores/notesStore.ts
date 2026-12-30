import { UserError } from "../services/user-errors.js";
import { writable } from "svelte/store";
import { logIgnored } from "../services/ignored-error";
import { createNoteWriter } from "../services/note-writer.js";
import { savePageNote, deletePageNote } from "../services/bridge/notes";
export const notesRevision = writable(0);
export const noteWriter = createNoteWriter({ logIgnored, save: savePageNote, remove: deletePageNote, changed: () => notesRevision.update(value => value + 1) });
export const notesRestored = writable(0);
export function invalidateSavedNotes() {
  noteWriter.invalidateSaved();
  notesRestored.update(value => value + 1);
}
export function noteUrl(raw: string): string {
  const url = new URL(raw);
  if (!["http:", "https:"].includes(url.protocol)) throw new UserError("notes.page_required", "Notes require an HTTP/HTTPS page");
  url.hash = ""; return url.href;
}
