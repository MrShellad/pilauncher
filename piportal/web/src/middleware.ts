import { NextRequest, NextResponse } from "next/server";

const API_UPSTREAM =
  process.env.PIPORTAL_INTERNAL_API_URL || "http://127.0.0.1:4100";
const ENV_ENTRY_CODE = process.env.PIPORTAL_ADMIN_ENTRY_CODE?.trim() || "";

// Short-lived per-process verification cache (15s) for zero-latency admin navigation
const verifyCache = new Map<string, { valid: boolean; expiresAt: number }>();

function constantTimeEq(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

async function verifyEntryCode(code: string): Promise<boolean> {
  if (!code || code.length < 8 || code.length > 64) return false;

  if (ENV_ENTRY_CODE.length >= 8) {
    return constantTimeEq(code, ENV_ENTRY_CODE);
  }

  const now = Date.now();
  const cached = verifyCache.get(code);
  if (cached && cached.expiresAt > now) {
    return cached.valid;
  }

  try {
    const res = await fetch(
      `${API_UPSTREAM}/api/internal/verify-entry?code=${encodeURIComponent(code)}`,
      { cache: "no-store" }
    );
    if (!res.ok) return false;
    const data = (await res.json()) as { valid?: boolean };
    const valid = Boolean(data.valid);
    if (verifyCache.size > 64) {
      verifyCache.clear();
    }
    verifyCache.set(code, { valid, expiresAt: now + 15_000 });
    return valid;
  } catch {
    return false;
  }
}

export async function middleware(request: NextRequest) {
  const { pathname } = request.nextUrl;

  // 1. Block all direct /admin access with 404 so admin routes are never discoverable
  if (pathname === "/admin" || pathname.startsWith("/admin/")) {
    return NextResponse.rewrite(new URL("/not-found", request.url), { status: 404 });
  }

  // 2. Hidden randomized management entry: /m/<random-code>[/<subpath>]
  const match = pathname.match(/^\/m\/([A-Za-z0-9_-]{8,64})(\/.*)?$/);
  if (match) {
    const code = match[1];
    const subPath = match[2] || "";
    const ok = await verifyEntryCode(code);
    if (!ok) {
      return NextResponse.rewrite(new URL("/not-found", request.url), { status: 404 });
    }

    const internalUrl = request.nextUrl.clone();
    internalUrl.pathname = `/admin${subPath === "/" ? "" : subPath}`;

    const requestHeaders = new Headers(request.headers);
    requestHeaders.set("x-piportal-admin-base", `/m/${code}`);

    const response = NextResponse.rewrite(internalUrl, {
      request: { headers: requestHeaders },
    });
    response.cookies.set("piportal_admin_base", `/m/${code}`, {
      path: "/",
      sameSite: "lax",
      httpOnly: false,
    });
    return response;
  }

  // Any malformed /m or /m/* path returns 404
  if (pathname === "/m" || pathname.startsWith("/m/")) {
    return NextResponse.rewrite(new URL("/not-found", request.url), { status: 404 });
  }

  return NextResponse.next();
}

export const config = {
  matcher: ["/admin", "/admin/:path*", "/m", "/m/:path*"],
};
