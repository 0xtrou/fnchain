// The signed-in hint for prerendered pages (MEM-059): read in the browser after load. The server render and the
// first browser render say "signed out", so hydration agrees; the next render shows the real state.
import { useSyncExternalStore } from "react";
import { SIGNED_IN_HINT_COOKIE } from "./api/session";

export const hasSignedInHint = (cookieHeader: string): boolean =>
  cookieHeader.split(";").some((part) => part.trim() === `${SIGNED_IN_HINT_COOKIE}=1`);

const subscribe = (notify: () => void) => {
  // Sign-in and sign-out happen on other pages or tabs: read the cookie again when the tab comes back.
  document.addEventListener("visibilitychange", notify);
  return () => document.removeEventListener("visibilitychange", notify);
};

export function useSignedIn(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => hasSignedInHint(document.cookie),
    () => false,
  );
}
