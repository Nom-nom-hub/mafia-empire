import type { Plugin } from "vite";

/** Dev-only middleware that forwards `/__engine` calls to the real engine binary. */
export function engineBridge(): Plugin;
