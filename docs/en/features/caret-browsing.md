# Caret browsing

Press **F7** to toggle caret browsing. A text caret appears in the active page so you can move through text with the keyboard and select it. There is no confirmation prompt.

| Keys | Movement |
| --- | --- |
| Left, Right | One character; with **Ctrl**, one word |
| Up, Down | One line; with **Ctrl**, one paragraph |
| Home, End | Start or end of the line; with **Ctrl**, of the content |

Add **Shift** to any of them to select. Click on text to put the caret there. When the caret enters a link, the link takes the focus, so **Enter** opens it. The other keys, including Page Up, Page Down and Space, keep working as usual.

The mode starts off each time the app opens and applies to all content tabs for the current session. New tabs and newly loaded pages inherit the session state. Nothing is written to preferences or backups. If you assign **F7** to another action in the keyboard shortcuts, your shortcut wins and caret browsing stays off.

## Windows

WebView2 no longer acts on its own **F7** accelerator (observed with runtime 158) and offers no setting to switch its caret browsing on, so Spark does it:

- The key is taken from WebView2's host accelerator event. It works from any frame of the page, and a page cannot fake it. The page does not receive the **F7** key press.
- `src-tauri/src/window/caret_browsing.js` runs in every frame. It moves the selection with the engine's `Selection.modify` and draws the caret in the color of the surrounding text. The caret blinks unless the system asks for reduced motion.
- Only the browser can switch the top frame, with a token of its own channel. Each frame passes the on/off state to its child frames in a message with no secret. A page that fakes it can only change the caret inside its own frames.

Limits compared with an engine's own caret browsing:

- The caret does not cross from one frame to another. Click inside the frame to move there.
- Editable fields and controls that use the arrow keys (lists, sliders, menus and the like) keep their normal behavior. A page that handles an arrow key itself, and cancels it, also keeps it.
- Inside some web components (shadow DOM), and in pages with unusual layouts or transforms, the caret may be hidden or drawn out of place, even though selection still works.
- Frames that do not run scripts (sandboxed without `allow-scripts`) and the built-in PDF viewer are not covered.

## Linux

Linux uses WebKitGTK's native `enable-caret-browsing` setting. Spark draws no caret and adds no selection script there. Exact caret movement and focus behavior follow the installed engine.

## Testing

`tests/caret-browsing.test.mjs` covers who can switch the mode and how the state reaches frames. Run `npm run test:native:build:fast` and then `npm run test:native -- --case caret-browsing` to check F7, caret movement, selection, links, an embedded frame, editable fields, and state shared with new and existing tabs.
