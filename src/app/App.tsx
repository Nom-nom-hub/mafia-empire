import { HashRouter, Navigate, Route, Routes } from "react-router-dom";

import { BusinessesPage } from "./dashboard/BusinessesPage";
import { DashboardPage } from "./dashboard/DashboardPage";
import { JobsPage } from "./dashboard/JobsPage";
import { SystemPage } from "./SystemPage";

/** Routes: Home, Start a Job, Manage Business, and the Phase 0 `/system` check. */
export function App() {
  return (
    <HashRouter>
      <Routes>
        <Route path="/" element={<DashboardPage />} />
        <Route path="/crimes" element={<JobsPage />} />
        <Route path="/businesses" element={<BusinessesPage />} />
        <Route path="/system" element={<SystemPage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </HashRouter>
  );
}
