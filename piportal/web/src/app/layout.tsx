import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "PiLauncher Portal",
  description: "PiLauncher 官方网站、下载分发、硬件统计与客户端云端管理平台",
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
