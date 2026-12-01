function sparkPrototypeProbe(constantName, constantValue) {
  // Test scriptlet written for the injection prototype. It records when and where it ran, and does
  // in a small way what filter list scriptlets do: sets a constant and prunes parsed JSON.
  const key = '__sparkScriptletProbe';
  if (window[key]) { window[key].runs += 1; return; }
  const record = {
    runs: 1,
    host: location.hostname,
    top: window === window.top,
    readyState: document.readyState,
    scriptsInDocument: document.scripts.length,
    // Whether the page's own data has a value yet. The property alone proves nothing: Spark's shield
    // defines it on YouTube, to prune the value when the page assigns it.
    pageDataDefined: window.ytInitialPlayerResponse !== undefined,
  };
  Object.defineProperty(window, key, { value: record });
  Object.defineProperty(window, constantName, { value: constantValue });
  const parse = JSON.parse;
  JSON.parse = function (...args) {
    const result = parse.apply(this, args);
    if (result && typeof result === 'object') delete result.sparkPrototypeAd;
    return result;
  };
}
