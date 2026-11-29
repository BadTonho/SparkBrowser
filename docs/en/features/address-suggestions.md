# Address bar suggestions

Clicking the address bar, or typing in it, shows a list of suggestions right below it.

The address bar list unfolds downward with a small rebound and springs back up when dismissed. Results can update as you type without replaying the animation. With reduced motion enabled, the list opens and closes immediately.

## What the list shows

- **Just focused (nothing typed):** the sites visited most recently, one row per address, so it is one click to go back.
- **While typing:** the first row is always what **Enter** does with the text as typed: *Search with* your default engine for words, or *Go to address* when the text looks like one (`example.com`, `localhost:1420`, `https://…`). Below it come your **bookmarks** that match, then **visited pages** from the history that match, best first.
- A page is listed once, whatever its scheme, `www.` or trailing slash. Every typed word has to appear in the title or the address.
- Pages that start with what you typed and pages you visit often rank higher; recent visits count a little more.
- **Search suggestions from the search engine** (optional, see below) are added last, up to four.

## New tab search field

The field in the middle of the [new tab page](new-tab.md) shows the same list: the same rows, order, keys and **Search suggestions** setting. What differs is when it opens: on a click in the field, on typing or on the down arrow. The automatic focus of a new tab does not open it, so the page appears clean. The list covers the recent-site cards without moving them.

The page is isolated from the rest of the app, so it asks the native side for data over the authenticated new tab bridge (`/suggest` for history and bookmarks, `/terms` for the engine's terms, refused in a private window). The ranking is the address bar's own code: `public/new-tab/suggestions-core.js` is generated from `src/lib/services/address-suggestions.js` with `npm run build:suggestions`, and a test fails when it is out of date.

## Using it

| Key / action | Result |
| --- | --- |
| Up / Down arrow | Move the highlight; past either end it returns to "nothing highlighted" |
| Enter | Open the highlighted row, or do what the typed text asks when none is highlighted |
| Esc | Close the list and restore the address bar |
| Click a row | Open it; the address bar keeps focus until the page starts loading |

## How it is drawn

The list is a popover over the page, right below the address bar and as wide as it. The page is not resized or moved, and the address bar and the toolbar stay clickable.

- **Typing carries on in the address bar.** The popover never takes the keyboard; the arrow keys, Enter and Esc are handled by the address bar. Clicking a row moves the focus to the popover for that click only.
- **Clicking anywhere else on the page closes it**, as does Esc, moving the focus to another part of the interface, opening another panel, or switching to another window.
- It is created ahead of time when the pointer reaches the address bar, so the first list does not wait for it.
- Outside the app (the interface previewed in a plain browser) there is no native layer, so the list sits in the page layout and pushes the page down instead.

## Search suggestions from the search engine

**Settings → Search & Navigation → Search suggestions** adds the terms your search engine proposes for what you type. It is **on by default** and can be turned off there. It is the one place where text leaves the computer before you press Enter, so the setting says what it does.

- Works with **Google, DuckDuckGo, Bing and Brave Search**. The other engines have no public suggestion service, so nothing is requested for them and the settings page says so.
- Only the text typed in the address bar is sent, with the generic client name `Spark`; no cookies, no account, no redirects followed, and the request gives up after 3 seconds.
- It is **never used in a private window**, nor when the text looks like an address (`example.com`), nor over 100 characters or with control characters.
- A request is made after a short pause in typing (150 ms), not on every key, and repeated text reuses the earlier answer for the rest of that focus session.
- If the request fails, the list simply has no engine terms; nothing is shown to the user.
- The requests are made by the native side, not by the page: the app keeps blocking direct connections from its interface.

## Notes

- With the option off, everything comes from the local history and bookmarks and nothing is sent anywhere. See [Privacy & Security settings](privacy-security-settings.md) for the history retention.
- The history is searched with the same matching as the History panel, but grouped by address: the latest 2,000 matching visits are collapsed into one row per address (its latest visit and how many of those visits it had), and the 60 most recent addresses are ranked. A site you visit often no longer fills the list, and its visit count reaches the ranking.
