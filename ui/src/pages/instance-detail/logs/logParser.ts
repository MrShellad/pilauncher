import type { GameLogLineDto } from "ore/launcher";

export type LogLevel = "error" | "warn" | "info" | "debug" | "launcher";
export type LogFilterTab = "all" | "error" | "warn" | "info" | "launcher";

export interface FormattedLogEntry {
  seq: number;
  time: string;
  level: LogLevel;
  thread: string;
  message: string;
  isStackFrame: boolean;
  raw: string;
}

export interface LogLevelVisual {
  badgeLabel: string;
  rowBg: string | null;
  railColor: string;
  badgeBg: string;
  badgeBorder: string;
  badgeText: string;
  messageText: string;
}

export const LOG_LEVEL_VISUALS: Record<LogLevel, LogLevelVisual> = {
  error: {
    badgeLabel: "ERR",
    rowBg: "rgba(201, 74, 74, 0.14)",
    railColor: "#E55353",
    badgeBg: "#5C1F1F",
    badgeBorder: "#C94A4A",
    badgeText: "#FF9C9C",
    messageText: "#FFD2CE",
  },
  warn: {
    badgeLabel: "WARN",
    rowBg: "rgba(245, 196, 61, 0.11)",
    railColor: "#F5C43D",
    badgeBg: "#4E3B10",
    badgeBorder: "#C9A227",
    badgeText: "#FFE066",
    messageText: "#FFF0C2",
  },
  launcher: {
    badgeLabel: "ORE",
    rowBg: "rgba(60, 133, 39, 0.12)",
    railColor: "#6CC349",
    badgeBg: "#1E4623",
    badgeBorder: "#3C8527",
    badgeText: "#7EE05A",
    messageText: "#D8F5CC",
  },
  info: {
    badgeLabel: "INFO",
    rowBg: null,
    railColor: "transparent",
    badgeBg: "#243040",
    badgeBorder: "#457B9D",
    badgeText: "#8ECAE6",
    messageText: "#E4E7EC",
  },
  debug: {
    badgeLabel: "DBG",
    rowBg: null,
    railColor: "transparent",
    badgeBg: "#26272A",
    badgeBorder: "#48494A",
    badgeText: "#9A9CA1",
    messageText: "#9A9CA1",
  },
};

// Matches standard Minecraft / Log4j2 text lines:
// `[12:34:56] [Render thread/INFO]: message`
// `[12:34:56] [main/WARN] [mixin/]: message`
// `[12:34:56.123] [Worker-Main-1/ERROR]: message`
const MC_LOG4J_PATTERN =
  /^\[(\d{2}:\d{2}:\d{2})(?:\.\d+)?\]\s+\[([^/\]]+)\/([A-Za-z]+)\](?:\s+\[([^\]]+)\])?:?\s*(.*)$/;

function normalizeLevel(raw: string): LogLevel | null {
  switch (raw.trim().toUpperCase()) {
    case "FATAL":
    case "ERROR":
    case "SEVERE":
      return "error";
    case "WARN":
    case "WARNING":
      return "warn";
    case "DEBUG":
    case "TRACE":
      return "debug";
    case "INFO":
      return "info";
    default:
      return null;
  }
}

function compactThreadName(rawThread: string, logger?: string): string {
  const cleaned = rawThread.trim();
  const base =
    cleaned === "Render thread"
      ? "Render"
      : cleaned === "Server thread"
        ? "Server"
        : cleaned;
  if (logger) {
    const shortLogger = logger
      .trim()
      .replace(/\/+$/, "")
      .split(".")
      .pop();
    if (shortLogger && shortLogger.length > 0 && shortLogger !== base) {
      return `${base}/${shortLogger}`;
    }
  }
  return base || "JVM";
}

function isJavaStackLine(line: string): boolean {
  const trimmed = line.trimStart();
  return (
    trimmed.startsWith("at ") ||
    trimmed.startsWith("Caused by:") ||
    trimmed.startsWith("Suppressed:") ||
    /^\.\.\.\s+\d+\s+more\b/.test(trimmed)
  );
}

function inferFallbackLevel(
  stream: string,
  line: string,
  previousLevel: LogLevel | null,
): LogLevel {
  if (stream === "launcher") return "launcher";
  if (isJavaStackLine(line)) {
    return previousLevel === "warn" ? "warn" : "error";
  }
  const upper = line.trimStart().toUpperCase();
  if (upper.startsWith("WARNING:") || upper.startsWith("WARN:") || upper.includes("[WARN]")) {
    return "warn";
  }
  if (stream === "stderr") return "error";
  if (
    upper.includes("EXCEPTION") ||
    upper.includes("ERROR:") ||
    upper.includes("FATAL") ||
    upper.includes("OUTOFMEMORYERROR")
  ) {
    return "error";
  }
  if (upper.includes("[DEBUG]") || upper.includes("[TRACE]")) {
    return "debug";
  }
  return "info";
}

function decodeXmlEntities(text: string): string {
  return text
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, "&");
}

function unwrapCdata(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed.startsWith("<![CDATA[") && trimmed.endsWith("]]>")) {
    return trimmed.slice(9, -3);
  }
  return decodeXmlEntities(trimmed);
}

function readXmlAttr(tag: string, name: string): string | undefined {
  const re = new RegExp(`\\b${name}="([^"]*)"`);
  const m = re.exec(tag);
  return m ? decodeXmlEntities(m[1] ?? "") : undefined;
}

function formatEpochMsToTime(rawMs: string | undefined, fallback: string): string {
  if (!rawMs) return fallback;
  const ms = Number.parseInt(rawMs, 10);
  if (!Number.isFinite(ms) || ms <= 0) return fallback;
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return fallback;
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const ss = String(d.getSeconds()).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

function extractXmlTagContent(block: string, tagName: string): string | null {
  const openToken = `<${tagName}>`;
  const closeToken = `</${tagName}>`;
  const start = block.indexOf(openToken);
  if (start === -1) return null;
  const contentStart = start + openToken.length;
  const end = block.indexOf(closeToken, contentStart);
  if (end === -1) {
    return unwrapCdata(block.slice(contentStart));
  }
  return unwrapCdata(block.slice(contentStart, end));
}

function pushEntry(
  out: FormattedLogEntry[],
  time: string,
  level: LogLevel,
  thread: string,
  message: string,
  isStackFrame: boolean,
): void {
  out.push({
    seq: out.length + 1,
    time,
    level,
    thread,
    message,
    isStackFrame,
    raw: `[${time}] [${LOG_LEVEL_VISUALS[level].badgeLabel}] [${thread}] ${message}`,
  });
}

/**
 * Pure parser transforming raw captured `GameLogLineDto[]` into structured,
 * column-aligned, severity-classified entries:
 * - Parses standard Log4j2 text lines (`[HH:MM:SS] [Thread/LEVEL]: msg`);
 * - Parses Minecraft Log4j2 XML `<log4j:Event>...</log4j:Event>` blocks (including
 *   `<log4j:Message><![CDATA[...]]>` and `<log4j:Throwable>` stack traces);
 * - Classifies Java 25 `WARNING:` lines on stderr as `WARN` and drops empty blank lines.
 */
export function formatCapturedLogs(
  lines: readonly GameLogLineDto[],
): FormattedLogEntry[] {
  const out: FormattedLogEntry[] = [];
  let prevLevel: LogLevel | null = null;
  let i = 0;

  while (i < lines.length) {
    const item = lines[i]!;
    const rawLine = item.line.replace(/\r$/, "");
    const trimmed = rawLine.trim();

    // Skip blank lines outside multi-line XML events.
    if (trimmed.length === 0) {
      i += 1;
      continue;
    }

    // 1. Log4j2 XML `<log4j:Event ...> ... </log4j:Event>` block (Minecraft 1.17+ / 26.x default)
    if (trimmed.startsWith("<log4j:Event")) {
      let block = rawLine;
      const fallbackTime = item.timestamp;
      while (!block.includes("</log4j:Event>") && i + 1 < lines.length) {
        i += 1;
        block += `\n${lines[i]!.line.replace(/\r$/, "")}`;
      }
      i += 1;

      const logger = readXmlAttr(block, "logger");
      const threadAttr = readXmlAttr(block, "thread") ?? "main";
      const levelAttr = readXmlAttr(block, "level") ?? "INFO";
      const time = formatEpochMsToTime(
        readXmlAttr(block, "timestamp"),
        fallbackTime,
      );
      const level = normalizeLevel(levelAttr) ?? "info";
      const thread = compactThreadName(threadAttr, logger);
      prevLevel = level;

      const msgText = extractXmlTagContent(block, "log4j:Message");
      if (msgText !== null) {
        const msgLines = msgText.split(/\r?\n/);
        for (let m = 0; m < msgLines.length; m++) {
          const part = msgLines[m]!.trimEnd();
          if (part.trim().length === 0) continue;
          const stack = m > 0 && isJavaStackLine(part);
          pushEntry(out, time, level, thread, stack ? part.trim() : part, stack);
        }
      }

      const throwableText = extractXmlTagContent(block, "log4j:Throwable");
      if (throwableText !== null) {
        for (const tLine of throwableText.split(/\r?\n/)) {
          const clean = tLine.trim();
          if (clean.length === 0) continue;
          pushEntry(out, time, "error", thread, clean, true);
        }
      }
      continue;
    }

    // 2. Orphaned Log4j2 XML fragments left at the head of a ring buffer after eviction
    if (trimmed === "</log4j:Event>") {
      i += 1;
      continue;
    }
    if (trimmed.startsWith("<log4j:Message>")) {
      const msgText = extractXmlTagContent(trimmed, "log4j:Message");
      i += 1;
      if (msgText && msgText.trim().length > 0) {
        const level = prevLevel ?? "info";
        pushEntry(out, item.timestamp, level, "Minecraft", msgText.trim(), false);
      }
      continue;
    }

    // 3. Standard Log4j2 plain-text line
    const match = MC_LOG4J_PATTERN.exec(rawLine);
    if (match) {
      const time = match[1] || item.timestamp;
      const thread = compactThreadName(match[2] ?? "", match[4]);
      const parsedLevel =
        normalizeLevel(match[3] ?? "") ??
        inferFallbackLevel(item.stream, rawLine, prevLevel);
      const message = (match[5] ?? "").trim();
      prevLevel = parsedLevel;
      pushEntry(
        out,
        time,
        parsedLevel,
        thread,
        message.length > 0 ? message : rawLine,
        false,
      );
      i += 1;
      continue;
    }

    // 4. Plain launcher / JVM stdout / stderr / stack frame line
    const stack = isJavaStackLine(rawLine);
    const level = inferFallbackLevel(item.stream, rawLine, prevLevel);
    prevLevel = level;
    const thread =
      item.stream === "launcher"
        ? "OreLauncher"
        : item.stream === "stderr"
          ? "JVM"
          : stack
            ? "Stack"
            : "stdout";

    pushEntry(
      out,
      item.timestamp,
      level,
      thread,
      stack ? rawLine.trim() : rawLine,
      stack,
    );
    i += 1;
  }

  return out;
}

export interface HighlightSegment {
  text: string;
  matched: boolean;
}

/**
 * Splits `text` into plain & matched segments for case-insensitive search highlighting.
 */
export function splitHighlightSegments(
  text: string,
  query: string,
): HighlightSegment[] {
  const needle = query.trim();
  if (needle.length === 0) {
    return [{ text, matched: false }];
  }
  const lowerText = text.toLowerCase();
  const lowerNeedle = needle.toLowerCase();
  const segments: HighlightSegment[] = [];
  let cursor = 0;

  while (cursor < text.length) {
    const idx = lowerText.indexOf(lowerNeedle, cursor);
    if (idx === -1) {
      segments.push({ text: text.slice(cursor), matched: false });
      break;
    }
    if (idx > cursor) {
      segments.push({ text: text.slice(cursor, idx), matched: false });
    }
    segments.push({
      text: text.slice(idx, idx + needle.length),
      matched: true,
    });
    cursor = idx + needle.length;
  }

  return segments.length > 0 ? segments : [{ text, matched: false }];
}

export function formatExportBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
