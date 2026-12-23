import type { ReactNode } from "react";

import { LeftSidebar } from "./LeftSidebar";
import { ResourceBar } from "./ResourceBar";
import { RightSidebar } from "./RightSidebar";
import type { RightSidebarProps } from "./RightSidebar";
import { TopNav } from "./TopNav";

export interface ShellProps {
  right: RightSidebarProps;
  children: ReactNode;
}

/** The application frame: top nav, resource bar, left column, main, right column. */
export function Shell({ right, children }: ShellProps) {
  return (
    <div className="flex h-full min-w-[1100px] flex-col bg-void">
      <TopNav />
      <ResourceBar />
      <div className="flex min-h-0 flex-1 gap-[10px] p-[10px]">
        <LeftSidebar />
        <main className="min-w-0 flex-1 overflow-y-auto pr-0.5">{children}</main>
        <RightSidebar {...right} />
      </div>
    </div>
  );
}
