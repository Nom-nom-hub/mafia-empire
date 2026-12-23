import { HashRouter, Navigate, Route, Routes } from "react-router-dom";

import { SystemPage } from "./SystemPage";

/** Routes. Phase 0 has one screen: the System check. The 42 game screens arrive in Phase 5. */
export function App() {
  return (
    <HashRouter>
      <Routes>
        <Route path="/" element={<SystemPage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </HashRouter>
  );
}
