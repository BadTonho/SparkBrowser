# Taskbar icon menu

[Português](../../pt-BR/features/taskbar-menu.md)

Right-clicking the Spark icon on the Windows taskbar (running or pinned) shows a jump list:

| Section | What it shows | Clicking it |
| --- | --- | --- |
| **Most visited** | Up to 5 web addresses visited most in the last 90 days | Opens the page in a new tab |
| **Recently closed** | Up to 3 of the latest [closed tabs](./closed-tabs.md) | Opens the address in a new tab |
| **Tasks** | **New window** and **New private window** | Opens the window |

When Spark is already running, the page or window opens in it. When it is closed:

- **New window** and a site start Spark normally; a site then opens in a new tab.
- **New private window** opens only the [private window](./private-window.md). If the profile has an [app lock](./app-lock.md), Spark starts with the lock screen first and opens the private window after it is answered.

Requests that arrive while the profile is locked wait until it is unlocked.

Texts follow the interface language (English or Portuguese). Windows decides how many entries fit, and entries removed with **Remove from this list** stay removed. If recently opened items are turned off in Windows settings, only the tasks appear.

## Privacy

Sites in this menu are visible without opening Spark, so they are left out when:

- **Settings > Privacy and security > Sites in the taskbar icon menu** is off (it is on by default);
- the profile has an app lock, even while it is unlocked;
- history retention is set to **Never save**.

The tasks always stay. Clearing or deleting history and clearing closed tabs rebuild the menu. Only the **Default** profile publishes sites, and the shortcuts always open that profile. [Other profiles](./profiles.md), private windows and the profile picker never change the menu. Private and ephemeral tabs never reach it.

## Linux

Linux has no common standard for lists that change, so the `deb` and `rpm` packages only add the static desktop actions **New window** and **New private window** (`src-tauri/resources/linux/spark.desktop`). Whether they appear depends on the desktop environment. An AppImage does not register them.

## Implementation

- Launch arguments: `--new-window`, `--new-private-window` and `--open-url <url>` (`launch_action.rs`). Only `http` and `https` addresses without credentials are accepted, both on the command line and when received from a second process.
- A second process sends the request to the running one through the [instance link](./windows.md) (`instance_link.rs`), authenticated by its token.
- Every Spark process sets the same Application User Model ID (the bundle identifier, which the installer also writes on its shortcuts), so all windows group under one icon. Development builds add `.dev`, so they keep a separate menu.
- `taskbar/` builds the list on its own thread with its own COM apartment, never on the interface thread. It copies the data, releases the database lock and then calls `ICustomDestinationList`. Changes are grouped for two seconds, and an unchanged menu is not rebuilt. Failures are written to the [error log](./error-log.md) under `taskbar`.
- Site icons come from the local icon cache and are written as `.ico` files in `jump-list-icons` inside the data folder. Only the icons in use are kept.
- Removed entries are remembered as digests of their shortcut arguments, so no address is stored for them.

## Limits

- A change made less than two seconds before Spark closes reaches the menu on the next start.
- Native tests never publish a menu.
