import React from "react";
import { AppRouterCacheProvider } from "@mui/material-nextjs/v15-appRouter";
import { AdminPersistentFrame } from "@/components/admin/AdminPersistentFrame";

export default function AdminLayout({ children }: { children: React.ReactNode }) {
  return (
    <AppRouterCacheProvider options={{ key: "mui-admin" }}>
      <AdminPersistentFrame>{children}</AdminPersistentFrame>
    </AppRouterCacheProvider>
  );
}
