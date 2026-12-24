import { HashRouter, Navigate, Route, Routes } from "react-router-dom";

import { BusinessesPage } from "./dashboard/BusinessesPage";
import { CrewPage } from "./dashboard/CrewPage";
import { DashboardPage } from "./dashboard/DashboardPage";
import { EventsPage } from "./dashboard/EventsPage";
import { HelpPage } from "./dashboard/HelpPage";
import { ProgressionPage } from "./dashboard/ProgressionPage";
import { JobsPage } from "./dashboard/JobsPage";
import { PolicePage } from "./dashboard/PolicePage";
import { PropertiesPage } from "./dashboard/PropertiesPage";
import { SystemPage } from "./SystemPage";
import { DistrictDetailPage } from "./dashboard/DistrictDetailPage";
import { TerritoryPage } from "./dashboard/TerritoryPage";
import { WarsPage } from "./dashboard/WarsPage";

/** Routes: Home, Start a Job, Manage Business, Crew, Properties, Districts and the `/system` check. */
export function App() {
  return (
    <HashRouter>
      <Routes>
        <Route path="/" element={<DashboardPage />} />
        <Route path="/crimes" element={<JobsPage />} />
        <Route path="/businesses" element={<BusinessesPage />} />
        <Route path="/crew" element={<CrewPage />} />
        <Route path="/properties" element={<PropertiesPage />} />
        <Route path="/territory" element={<TerritoryPage />} />
        <Route path="/territory/:districtId" element={<DistrictDetailPage />} />
        <Route path="/wars" element={<WarsPage />} />
        <Route path="/police" element={<PolicePage />} />
        <Route path="/events" element={<EventsPage />} />
        <Route path="/progression" element={<ProgressionPage />} />
        <Route path="/help" element={<HelpPage />} />
        <Route path="/system" element={<SystemPage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </HashRouter>
  );
}
