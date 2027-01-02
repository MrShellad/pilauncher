import { readFile } from "node:fs/promises";
import path from "node:path";
import { NextResponse } from "next/server";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

/**
 * Serves the official signed Flatpak custom repository subscription file (`pilauncher.flatpakrepo`).
 * Double-clicking on Steam Deck (Discover) or Linux desktop (GNOME Software) subscribes automatically.
 */
export async function GET(request: Request) {
  const { searchParams } = new URL(request.url);
  const inline = searchParams.get("inline") === "1";

  const filePath = path.join(process.cwd(), "public", "flatpak", "pilauncher.flatpakrepo");
  try {
    const content = await readFile(filePath, "utf-8");
    return new NextResponse(content, {
      status: 200,
      headers: {
        "Content-Type": "application/vnd.flatpak.repo; charset=utf-8",
        "Content-Disposition": inline
          ? 'inline; filename="pilauncher.flatpakrepo"'
          : 'attachment; filename="pilauncher.flatpakrepo"',
        "Cache-Control": "public, max-age=3600, stale-while-revalidate=86400",
        "X-Content-Type-Options": "nosniff",
      },
    });
  } catch {
    return NextResponse.json(
      { error: "Flatpak repository config file not found" },
      { status: 404 }
    );
  }
}
