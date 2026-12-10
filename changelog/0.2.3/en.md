# Spark 0.2.3

## Improvements

- The **Discord widget** no longer keeps a whole Discord client (a few hundred megabytes) loaded all the time: the hidden Discord page is loaded only while a card is on screen (the vertical-tabs sidebar, or a visible new tab), and closed after 2 minutes out of sight. When a card comes back, it fills in again within a few seconds. A Discord panel you opened yourself stays connected, as before.

## Fixes

- Fixed turning the **Discord widget** off leaving the hidden Discord page loaded, using a few hundred megabytes of memory, until Spark was restarted. It is now closed right away.
