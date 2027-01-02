import type { Metadata, Viewport } from "next";
import "@ordchaos/sarasa-ui-sc/400.css";
import "@ordchaos/sarasa-ui-sc/600.css";
import "@ordchaos/sarasa-ui-sc/700.css";
import "./globals.css";
import { LOCALE_META } from "@/i18n/config";
import { getRequestLocale } from "@/i18n/server";

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: "#1a1b1d",
};

export const metadata: Metadata = {
  title: "PiLauncher Portal",
  description: "PiLauncher 官方网站、下载分发与更新日志平台",
  icons: {
    icon: "/logo.png",
    apple: "/logo.png",
  },
};

export default async function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  const locale = await getRequestLocale();

  return (
    <html lang={LOCALE_META[locale].htmlLang} data-ore-theme="dark">
      <body className="min-h-screen ore-pixel-backdrop antialiased selection:bg-[#1452cc] selection:text-white">
        {children}
      </body>
    </html>
  );
}
