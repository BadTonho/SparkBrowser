# Privacy and security settings

The browser's **Privacy & Security** category brings together local browsing data, site permissions, pop-up behavior, the tracker shield, and available safe-browsing protection.

It is split into titled categories: **Network privacy** (DNS over HTTPS, HTTPS-only mode), **Local history** (clearing and retention), **Safe browsing** (SmartScreen), **Privacy shield** (the shield with its excluded sites, advanced lists, pop-ups) and **Tracking** (Global Privacy Control and tracking parameter removal, each with its excluded sites), followed by **Site permissions**. Every option is a card; excluded sites are added in a field inside their option's card and listed as removable chips.

## Local browsing history

**Clear local browsing history** removes the Spark profile's navigation history and the derived recent-site icon cache. It does not remove cookies, website storage, browser cache, or downloads.

Automatic history retention defaults to **3 months**. Choose 1, 3, 6, or 12 months, or **Always** to keep history without automatic expiration. Expired entries are removed when a visit is recorded, when the retention preference changes, and when the browser starts.

**Never save** stops recording new visits, including pending visits when the setting changes. Existing history remains available until it is cleared manually or another retention period expires it. The preference persists across restarts.

On Windows, the **Sites in the taskbar icon menu** setting (on by default, Default profile only) controls whether the [taskbar icon menu](./taskbar-menu.md) lists most visited sites and recently closed tabs. They are also left out with an app lock or with **Never save**.

## Safe browsing

On Windows, the setting for Microsoft Defender SmartScreen controls WebView2 reputation checking and is enabled by default when the runtime supports it. WebView2 may send URLs and related information to Microsoft to check a page's reputation. Windows or organization policies can override the browser setting. See Microsoft's [WebView2 data privacy documentation](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy?tabs=dotnetcsharp).

This control is unavailable on Linux and on Windows WebView2 runtimes that do not expose the required setting. Spark does not substitute or simulate this protection on unsupported platforms.

## Diagnostics

**Send error reports automatically** is off by default. What it sends, its limits and when it never sends are described in [Error log and error notifications](error-log.md#automatic-reports).

## Network privacy

HTTPS-only mode and DNS over HTTPS are off by default; the Tor session is deferred and not shown. See [Network privacy](network-privacy.md).

## Site protection

The pop-up setting controls whether web pages may open HTTP or HTTPS destinations as new Spark tabs. It is off by default, preserving the browser's existing blocked behavior. Spark's own picture-in-picture window is handled separately and remains available when web pop-ups are disabled.

The tracker shield and saved site permission decisions are managed in this category as well. Site permissions cover the permission types exposed by the current platform and browser runtime.

The **Protection** panel shows per-site protections for the active domain (shields on/off, per-site blocked counter, tracker & ad blocking, script blocking, fingerprinting protection, third-party/all cookie blocking, forget-me-on-close cookie cleanup, and YouTube **Auto skip ads**) plus direct links to **Filter lists** (EasyList, EasyPrivacy and NoCoin) and **Global settings**. All per-site and global choices persist across restarts.
