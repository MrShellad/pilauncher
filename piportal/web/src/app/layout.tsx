import type { Metadata, Viewport } from "next";
import "@ordchaos/sarasa-ui-sc/400.css";
import "@ordchaos/sarasa-ui-sc/600.css";
import "@ordchaos/sarasa-ui-sc/700.css";
import "./globals.css";

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: "#1a1b1d",
};

export const metadata: Metadata = {
  title: "PiLauncher Portal",
  description: "PiLauncher 官方网站、下载分发与更新日志平台",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="zh-CN" data-ore-theme="dark">
      <body className="min-h-screen ore-pixel-backdrop antialiased selection:bg-[#1452cc] selection:text-white">
        {children}
      </body>
    </html>
  );
}
