# Discord widget

[Português](../../pt-BR/features/discord-widget.md)

A card with your Discord **call** and **unread messages**, on the new tab page and at the bottom of the vertical-tabs sidebar. Windows only. It is off by default: turn it on in **Customize new tab → Discord**, with **Show on the new tab** and **Show in the vertical tabs sidebar**.

> **This is not an official Discord feature.** Discord offers no interface for it, so Spark reads the page of its [Discord panel](./web-apps.md) and clicks that page's own buttons when you click the card. Discord's terms restrict modifying or automating its app, and a Discord update can break the card.

## What it shows

| Part | Contents |
| --- | --- |
| Shared screen | While you are watching someone's screen share, a picture of it at the top of the card, with a **LIVE** mark and the name Discord shows. It is refreshed about once a second (it is not a smooth video, and it has no sound). Clicking it opens the panel |
| Call | Channel and server, up to 8 people with their profile pictures (the one speaking has a green ring) and the buttons **mute microphone**, **deafen** and **leave call** |
| Unread | The total of mentions and direct messages, and up to 5 conversations or servers with their counters. Clicking one opens the panel on it |
| Other states | Connecting, "Sign in to Discord", "Spark could not read Discord", or "Nothing new" |

The Discord logo on the card opens the panel. The people in a call are listed only while the call's server is the one selected in Discord; otherwise the card shows the channel alone.

## Connection

While a card is on screen, Spark loads the Discord panel hidden (a few seconds after it starts), so the card works without opening the panel. A Discord client takes a few hundred megabytes, and Discord shows you as online while it is loaded. It does not happen in a private window or while the [app lock](./app-lock.md) is closed. If the panel's page dies, it is loaded again at most once a minute.

- **On screen** means: **Show in the vertical tabs sidebar** is on, or a new tab page with the card is visible in a window that is not minimized.
- After **2 minutes** with no card on screen, the hidden page is closed to give its memory back. When a card comes back, it starts empty and fills in as the page reconnects, which takes a few seconds.
- **Turning the widget off** closes the hidden page right away.
- A panel **you opened** yourself (its toolbar button) is never closed by the widget: it stays connected until Spark closes, as before.

The page is read every 2 seconds during a call and every 5 seconds otherwise.

## Privacy

- **Names, counters and profile pictures** are read. Message text is never read.
- Profile pictures are fetched by Spark, without cookies, only from the hosts Discord serves them from, and only when they are small images. Message attachments are never fetched.
- The shared screen is captured only while you watch it and only while a card that shows it is on screen. Anyone looking at your screen can see it on the new tab page or in the sidebar.
- What is read stays in memory. It is not saved, logged or included in backups.
- Names appear on the new tab page and in the sidebar, so they are visible to anyone looking at your screen.
- The Discord page gets no access to browser commands and no bridge to Spark: Spark asks and reads the answer. The answer is treated as untrusted: it is size-limited, unknown fields are refused, texts and lists are bounded, and the interface shows them as plain text.
- The only value from the page that is ever sent back to it is the numeric id of an unread entry.

## Troubleshooting

If you are signed in and the card says that Spark could not read Discord, the [error log](./error-log.md) has a `discord-widget` entry saying which parts of the page were found (as true or false only). The selectors are in `src-tauri/src/window/new_tab/widgets/discord_page.js`. Button labels are recognized in English and Portuguese: with Discord in another language the call buttons are hidden.

## Limits

- A hidden page may update more slowly than a visible one. If Discord stops the video while its panel is hidden, the picture freezes or disappears.
- A screen share is recognized by Discord's live mark or its "Stop Watching" button, so cameras are not shown.
- The card does not answer incoming calls and does not send messages.
- Controls act on Discord's own buttons, so they follow what Discord allows at that moment.

## Implementation

`widgets/discord.rs` runs the loop, checks the answers and applies the actions; `discord_page.js` is the only code that runs in the page, through `eval_with_callback`; `web_apps::preload` loads the panel; `public/new-tab/discord.js` and `DiscordCard.svelte` draw the card. Opening the panel goes through the interface (`services/web-app-panel.ts`), the same path as its toolbar button.
