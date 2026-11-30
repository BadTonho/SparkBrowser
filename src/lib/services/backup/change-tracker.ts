/**
 * Tracks persistent store mutations only after startup hydration completes, ignoring initial
 * database loads, identical re-emissions, and unpinned blank New Tabs.
 */

export interface Subscribable<T> {
  subscribe(run: (value: T) => void): () => void;
}

export interface PersistentTabLike {
  id: string;
  url: string;
  workspace_id: string;
  is_pinned?: boolean;
  is_ephemeral?: boolean;
  container_id?: string | null;
}

export function isBlankNewTabUrl(rawUrl: string): boolean {
  const url = rawUrl.trim();
  return (
    url === "" ||
    url === "about:blank" ||
    url === "spark://newtab" ||
    url === "veloce://newtab"
  );
}

export function serializePersistentTabs(items: readonly PersistentTabLike[]): string {
  return items
    .filter((tab) => !tab.is_ephemeral && (tab.is_pinned || !isBlankNewTabUrl(tab.url)))
    .map((tab) => `${tab.id}|${tab.url}|${tab.workspace_id}|${tab.is_pinned ? 1 : 0}|${tab.container_id ?? ""}`)
    .join("\n");
}

export function createBackupChangeTracker(onChange: () => void) {
  let syncStateLoaded = false;
  let storesHydrated = false;

  const isReady = () => syncStateLoaded && storesHydrated;

  return {
    markSyncStateLoaded(): void {
      syncStateLoaded = true;
    },
    markStoresHydrated(): void {
      storesHydrated = true;
    },
    reset(): void {
      syncStateLoaded = false;
      storesHydrated = false;
    },
    get ready(): boolean {
      return isReady();
    },
    watch<T>(
      store: Subscribable<T>,
      serialize: (value: T) => string = (value) => JSON.stringify(value),
      sideEffect?: (value: T) => void,
    ): () => void {
      let previous: string | undefined;
      return store.subscribe((value) => {
        sideEffect?.(value);
        const next = serialize(value);
        if (!isReady() || previous === undefined) {
          previous = next;
          return;
        }
        if (next === previous) return;
        previous = next;
        onChange();
      });
    },
  };
}
