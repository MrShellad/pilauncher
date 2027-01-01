import React from "react";
import { headers } from "next/headers";
import { AppRouterCacheProvider } from "@mui/material-nextjs/v15-appRouter";
import { AdminPersistentFrame } from "@/components/admin/AdminPersistentFrame";

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  const h = await headers();
  const initialBasePath = h.get("x-piportal-admin-base") || undefined;

  return (
    <AppRouterCacheProvider options={{ key: "mui-admin" }}>
      <AdminPersistentFrame initialBasePath={initialBasePath}>
        {children}
      </AdminPersistentFrame>
    </AppRouterCacheProvider>
  );
}
