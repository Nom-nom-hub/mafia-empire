import { HashRouter, Navigate, Route, Routes } from "react-router-dom";

import { DashboardPage } from "./dashboard/DashboardPage";
import { SystemPage } from "./SystemPage";

/** Routes: the dashboard is Home; `/system` keeps the Phase 0 engine check. */
export function App() {
  return (
    <HashRouter>
      <Routes>
        <Route path="/" element={<DashboardPage />} />
        <Route path="/system" element={<SystemPage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </HashRouter>
  );
}
