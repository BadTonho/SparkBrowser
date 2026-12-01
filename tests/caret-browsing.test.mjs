import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';

// Spark's own caret browsing on Windows: who may switch it, and how the state reaches frames.
// Caret movement and drawing need a real engine and are covered by the native scenario.
const source = readFileSync('src-tauri/src/window/caret_browsing.js', 'utf8').replace('__CARET_TOKEN__', '"secret"');

/** One frame running the script, with just enough of a page for the state to move around. */
function frame({ parent, children = [] } = {}) {
  const listeners = {}, sent = [];
  class EventTarget { addEventListener(type, handler) { (listeners[type] ??= []).push(handler); } }
  const accessor = (Type, ...names) => {
    for (const name of names) Object.defineProperty(Type.prototype, name, { get() { return this.values[name]; } });
    return Type;
  };
  class Event { constructor(values) { this.values = values; } preventDefault() {} stopImmediatePropagation() { this.values.stopped = true; } }
  const KeyboardEvent = accessor(class extends Event {}, 'key', 'ctrlKey', 'altKey', 'shiftKey', 'metaKey');
  const MouseEvent = accessor(class extends Event {}, 'button', 'clientX', 'clientY');
  const MessageEvent = accessor(class extends Event {}, 'source', 'data');
  accessor(Event, 'defaultPrevented');

  const window = new EventTarget();
  const document = Object.assign(new EventTarget(), { activeElement: null, hasFocus: () => false });
  Object.defineProperty(window, 'length', { get: () => children.length });
  children.forEach((child, index) => { window[index] = child; });
  Object.assign(window, {
    top: parent ? {} : window, parent: parent ?? window, setTimeout, getSelection: () => null,
    requestAnimationFrame: () => 0, postMessage: message => sent.push(message),
  });
  vm.runInNewContext(source, {
    window, document, EventTarget, Event, KeyboardEvent, MouseEvent, MessageEvent,
    Node: { ELEMENT_NODE: 1, TEXT_NODE: 3 },
  });
  const receive = (from, data) => {
    const event = new MessageEvent({ source: from, data });
    for (const handler of listeners.message) handler(event);
    return !!event.values.stopped;
  };
  return { window, receive, sent };
}

const child = () => { const messages = []; return { messages, postMessage: data => messages.push({ ...data }) }; };
const state = enabled => ({ sparkCaretBrowsing: 'state', enabled });

test('only the token switches the top frame, which passes the state to its frames', () => {
  const inner = child();
  const top = frame({ children: [inner] });
  top.window.__sparkSetCaretBrowsing('guess', true);
  assert.deepEqual(inner.messages, []);
  top.window.__sparkSetCaretBrowsing('secret', true);
  top.window.__sparkSetCaretBrowsing('secret', false);
  assert.deepEqual(inner.messages, [state(true), state(false)]);
  const setter = Object.getOwnPropertyDescriptor(top.window, '__sparkSetCaretBrowsing');
  assert.equal(setter.writable, false);
  assert.equal(setter.configurable, false);
});

test('the top frame ignores state sent by a page and answers only its own frames', () => {
  const inner = child(), stranger = child();
  const top = frame({ children: [inner] });
  assert.equal(top.receive(top.window, state(true)), false);
  assert.deepEqual(inner.messages, []);
  assert.equal(top.receive(stranger, { sparkCaretBrowsing: 'hello' }), false);
  assert.deepEqual(stranger.messages, []);
  assert.equal(top.receive(inner, { sparkCaretBrowsing: 'hello' }), true);
  assert.deepEqual(inner.messages, [state(false)]);
});

test('a frame asks for the state, takes it from its parent only and hands it down', () => {
  const asked = [];
  const parent = { postMessage: data => asked.push({ ...data }) };
  const inner = child();
  const nested = frame({ parent, children: [inner] });
  assert.deepEqual(asked, [{ sparkCaretBrowsing: 'hello' }]);
  assert.equal(nested.window.__sparkSetCaretBrowsing, undefined);
  assert.equal(nested.receive(inner, state(true)), false);
  assert.deepEqual(inner.messages, []);
  // Messages that are not Spark's stay with the page.
  assert.equal(nested.receive(parent, { type: 'page-message' }), false);
  assert.equal(nested.receive(parent, state(true)), true);
  assert.deepEqual(inner.messages, [state(true)]);
});

test('every frame gets the script on Windows and F7 is taken from the host accelerator', () => {
  const read = path => readFileSync(path, 'utf8').replace(/\r\n/g, '\n');
  assert.match(read('src-tauri/src/window/content_factory.rs'), /initialization_script_for_all_frames\(\s*super::caret_browsing::initializer/);
  assert.match(read('src-tauri/src/window/keyboard_bridge.rs'), /virtual_key == 0x76 && no_modifier_is_down\(\)/);
  // WebKitGTK keeps its native setting.
  assert.match(read('src-tauri/src/window/caret_browsing.rs'), /set_enable_caret_browsing\(enabled\)/);
});
