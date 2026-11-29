import { get, writable } from "svelte/store";
import { onOverlayOpening, setOverlayVisibility } from "../services/bridge/overlays";
import { logIgnored } from "../services/ignored-error";

export const isQrCodeOpen = writable(false);

onOverlayOpening((opening) => {
  if (opening !== "qr-code" && get(isQrCodeOpen)) {
    void closeQrCode();
  }
});

export async function openQrCode(): Promise<void> {
  isQrCodeOpen.set(true);
  await setOverlayVisibility(true, "qr-code").catch(logIgnored);
}

export async function closeQrCode(): Promise<void> {
  if (!get(isQrCodeOpen)) return;
  isQrCodeOpen.set(false);
  await setOverlayVisibility(false, "qr-code").catch(logIgnored);
}
