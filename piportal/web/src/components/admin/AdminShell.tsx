"use client";

import React, { useEffect } from "react";
import { Box, Stack, Typography } from "@mui/material";
import { useAdminContext } from "./AdminPersistentFrame";

export function AdminShell({
  title,
  subtitle,
  actions,
  children,
}: {
  title: string;
  subtitle?: string;
  actions?: React.ReactNode;
  children: React.ReactNode;
}) {
  const { setHeaderMeta } = useAdminContext();

  useEffect(() => {
    setHeaderMeta({ title, subtitle });
  }, [title, subtitle, setHeaderMeta]);

  return (
    <Stack spacing={3}>
      <Stack
        direction={{ xs: "column", sm: "row" }}
        spacing={2}
        sx={{
          alignItems: { xs: "flex-start", sm: "center" },
          justifyContent: "space-between",
        }}
      >
        <Box>
          <Typography variant="h5" color="text.primary">
            {title}
          </Typography>
          {subtitle && (
            <Typography variant="body2" color="text.secondary" sx={{ mt: 0.5 }}>
              {subtitle}
            </Typography>
          )}
        </Box>
        {actions && (
          <Stack
            direction="row"
            spacing={1.5}
            useFlexGap
            sx={{ alignItems: "center", flexWrap: "wrap" }}
          >
            {actions}
          </Stack>
        )}
      </Stack>
      {children}
    </Stack>
  );
}
