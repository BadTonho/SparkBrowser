# Autofill

[Português](../../pt-BR/features/autofill.md)

Open **Settings → Autofill & Passwords**. The section opens on a list, like other browsers: **Password manager** (the [vault of logins](./password-manager.md)), **Payments** and **Contact info**.

Everything here lives in the same encrypted vault as the passwords. You create and unlock it once; [password-manager.md](./password-manager.md) explains how.

## Payments

Save cards to fill in at checkout (see [Filling in pages](#filling-in-pages)). A card has a number, the name on it, month and year of expiry and an optional nickname.

- **The security code (CVV/CVC) is never saved.** You type it on the site each time.
- The list shows only the nickname (or the brand) and the **last four digits**, never the whole number.
- **Opening a card asks who you are**, every time: your master password or Windows Hello, like opening a password. The backend checks the proof. A card left open for five minutes without using the window closes itself.
- The number must be 12 to 19 digits and pass the card checksum (Luhn); spaces and dashes are ignored. Month and year are required.
- Up to 200 cards.

## Contact info

Save names, emails, phones and addresses. Every field is optional but at least one must be filled, and an email must look like one. Contact details open with the vault (no extra confirmation), because they are far less sensitive than a card or a password. Up to 200.

## Filling in pages

Click a login, card or contact field and Spark lists what fits under it. Pick an item with the mouse (or ArrowDown and Enter) and the form fills in.

The list, and the question that asks whether to save what you typed, are **drawn by Spark over the page, not inside it**. The site cannot read them, draw over them, hide them or click them for you. A click on them only counts once they have been visible, in the same place, for half a second, so a list that just appeared or moved under the pointer cannot catch a click meant for the page.

- **Logins** are offered on the address they were saved for (`www.` counts as the same address). Logins saved for another address of the same site (one saved for `example.com` on `login.example.com`, or the other way round) come last, under **Saved for other addresses of this site**, each marked **Saved for example.com**, so filling one of them is a choice you make knowingly: a subdomain taken over by someone else does not get the site's passwords unnoticed. Logins are never offered on look-alike addresses, never on other sites that only share a public suffix such as `github.io` or `co.uk` (Spark uses the Public Suffix List), and never on the plain `http://` version of a site saved with `https://`. Click the username or password field.
- **Cards** are offered under card number, name and expiry fields. The security code is never filled: type it yourself. Month and year fill selects and `MM/YY` or `MM/YYYY` fields alike.
- **Contact info** is offered under name, email, phone and address fields.
- **Only fields you can see are filled.** Besides the field you clicked, Spark fills only the fields of the same form that are on screen: big enough, inside the window, not hidden or transparent, and not covered by anything else at their middle. A site cannot add invisible fields named like a phone or an address and receive data you never saw being filled. A field further down the form that is outside the window stays empty: scroll to it and pick again.
- The list only shows titles (an email, `Visa •••• 4242`), never a password or a whole card number, and the site never receives them. What fills the form comes from Spark after you pick, and Spark only fills an item that was in the list it just showed for that page. The script in the page only tells Spark which field is focused, where it is and which keys you press in it; it cannot pick an item, unlock the vault or answer the save question. It keeps its secret, its handlers and the functions that tell whether a field is visible and write into it away from the site's own code, which cannot replace them to make a hidden field look visible or to see a value before it reaches the field.
- With the keyboard, ArrowDown and ArrowUp move through the list and Enter picks the highlighted item (also only after the list has been visible for half a second). Escape closes it.
- With **Use Windows Hello when showing or copying passwords** on (see [password manager](./password-manager.md)), filling a login or a card asks for Windows Hello each time. Contact info never asks.
- **Locked vault:** the list says so. With Windows Hello it offers **Unlock with Windows Hello**; otherwise unlock it in Settings.
- **Idle lock:** preparing the list and looking at a submitted form do not count as using the vault (a page can focus its fields or submit a form by itself), so no page can keep the vault from locking after the idle time. Picking an item in the list does count.
- Search boxes, other frames inside a page (such as payment iframes) and Spark's own pages are not filled. Only the page you are on is: if you move to another site before picking, nothing is filled.
- The list text follows the language of your system, not the language chosen in Spark.

### Saving what you type

Submit a sign-up, a login, a payment or an address form and Spark may ask, in a bar it draws at the top right of the page: **Save the password for example.com?**, **Update the password for example.com?**, **Save the card Visa •••• 4242?** or **Save this contact info?**. Nothing is saved until you click **Save** (or **Update**).

- It asks only with the vault **unlocked**, never in a private window, and not when the same login or card is already saved. A changed password offers **Update**, but only for a login saved for this same address: a password changed on `login.example.com` is offered as a new login there, and the one saved for `example.com` is never overwritten from another address.
- A card is offered only with a valid number (checksum) and an expiry date; its security code is never read. Contact info needs an address or phone and at least three filled fields.
- If the submit sends you to another page of the same site, the question is asked there (for up to 90 seconds). It closes when you go to another site, and after 90 seconds.
- **Not now** stops that same question for that site until Spark restarts.

### The switches

Under the list in Settings:

- **Offer to fill in forms** (on by default) turns all of this on or off.
- **Allow autofill in private windows** (off by default). When on, a **new** private window carries a **read-only copy** of the encrypted vault: you unlock it there (Windows Hello from the list, or the master password in its Settings) and can fill, but never add, edit or delete. The copy disappears with the window. Windows already open do not change.

## Not included

- **Email aliases** (addresses that forward to your email) need an online service Spark does not run, so they are not offered.

## Tests

```
node tools/testing/native-smoke.mjs --case autofill
node --test tests/autofill-roles.test.mjs
```

`autofill` fills a login, a card and a contact in a real page by clicking Spark's own list, and checks the cases above (other site, search box, locked vault, Escape, switch off, hidden, covered, clipped and transparent fields left empty even when the page fakes their visibility), that nothing is drawn inside the page, and the save questions (save, already saved, Not now). `autofill-roles` covers how fields are recognised and `autofill-hardening` what the page script may and may not do.

## Storage

Cards and contact details are stored in the `vault_records` table, encrypted one by one with the vault key (AES-GCM, as logins). They go wherever the vault goes: the vault leaves the computer only when you choose it and only inside an encrypted backup: backup files and GitHub backups carry it with **Include passwords, cards and contacts** on (off by default), and sync only while its **Passwords and vault** group is on (off by default); both need backup encryption with its own password, so a copy outside the computer is locked twice. Local backups in Spark's own data folder keep it, still encrypted with the master password. A private window gets them only with **Allow autofill in private windows**, as a read-only copy. Details: [password manager](./password-manager.md) and the [security review](../security/account-containers-vault-review.md).
