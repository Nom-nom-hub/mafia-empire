import { useCallback, useEffect, useState } from "react";

/** Toast state shared by the dashboard screens: sets a notice that clears itself. */
export function useNotice(): [string | null, (message: string) => void] {
  const [notice, setNotice] = useState<string | null>(null);
  useEffect(() => {
    if (!notice) {
      return;
    }
    const timer = window.setTimeout(() => setNotice(null), 4500);
    return () => window.clearTimeout(timer);
  }, [notice]);
  const show = useCallback((message: string) => setNotice(message), []);
  return [notice, show];
}
