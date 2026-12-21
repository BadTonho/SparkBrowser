import {writable} from "svelte/store";
import {safeStorage} from "../services/storage.js";
import {createPipShadowPreference, PIP_SHADOW_STORAGE_KEY, readPipShadow} from "../services/pip-shadow-preference.js";
import {setNativePipWindowShadow} from "../services/bridge/media";
import {isTauriRuntime} from "../services/bridge/runtime";
import {describeError,errorDetails} from "../services/user-errors.js";

export const pipWindowShadow=writable(false);
export const PIP_NATIVE_STORAGE_KEY="spark.pip.preferNative";
function readPreferNativePip():boolean {
  try { return safeStorage.getItem(PIP_NATIVE_STORAGE_KEY)==="true"; } catch { return false; }
}
export const preferNativePip=writable(readPreferNativePip());

export const pipShadowBusy=writable(false);
export const pipShadowError=writable("");
const preference=createPipShadowPreference({
  storage:safeStorage,apply:setNativePipWindowShadow,runtime:isTauriRuntime(),
  changed:(state:{value:boolean;available:boolean;busy:boolean})=>{pipWindowShadow.set(state.value);pipShadowBusy.set(state.busy);},
  failed:(error:unknown)=>pipShadowError.set(describeError(error)),
  unavailable:(error:unknown)=>errorDetails(error).code==="media.unavailable",
});

// The controller publishes local edits. Other windows receive the saved profile value.
if (typeof window !== "undefined") {
  pipWindowShadow.subscribe(enabled => {
    document.documentElement.dataset.windowShadows = enabled ? "on" : "off";
  });
  window.addEventListener("storage", event => {
    if (event.key === null || event.key === PIP_SHADOW_STORAGE_KEY) {
      pipWindowShadow.set(readPipShadow(safeStorage));
    }
    if (event.key === null || event.key === PIP_NATIVE_STORAGE_KEY) {
      preferNativePip.set(readPreferNativePip());
    }
  });
}

export const initializePipAppearance=()=>preference.initialize();
export async function setPipWindowShadow(enabled:boolean):Promise<void> {
  pipShadowError.set("");await preference.set(enabled);
}
export function setPreferNativePip(enabled:boolean):void {
  preferNativePip.set(enabled);
  try { safeStorage.setItem(PIP_NATIVE_STORAGE_KEY, enabled ? "true" : "false"); } catch { /* ignore storage failure */ }
}
