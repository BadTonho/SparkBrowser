import { readFileSync } from 'node:fs';
import ts from 'typescript';
import { get, writable } from 'svelte/store';
import { createSharedLifecycle } from '../../src/lib/services/lifecycle.js';

export const turn = () => new Promise(resolve => setImmediate(resolve));

// Compile the checked-in stores with explicit clocks and bridge doubles. Each test owns its module state.
export function runtime(stubs, globals = {}) {
  const modules = new Map();
  function load(name) {
    if (modules.has(name)) return modules.get(name);
    const source = readFileSync(new URL('../../src/lib/' + name + '.ts', import.meta.url), 'utf8');
    const code = ts.transpileModule(source, { compilerOptions: {
      module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022,
    }}).outputText;
    const exports = {};
    modules.set(name, exports);
    function resolve(id) {
      if (id === 'svelte/store') return { get, writable };
      if (id.endsWith('/lifecycle.js')) return { createSharedLifecycle };
      const path = new URL(id, 'file:///' + name).pathname.slice(1);
      if (path === 'stores/backup/windows') return stubs;
      if (path.startsWith('stores/backup/') || /backup\/(change-tracker|sync-schedule)$/.test(path)) return load(path);
      return stubs;
    }
    new Function('exports', 'require', ...Object.keys(globals), code)(exports, resolve, ...Object.values(globals));
    return exports;
  }
  return load;
}
