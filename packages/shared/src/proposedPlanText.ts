import remarkParse from "remark-parse";
import { unified } from "unified";

const planParser = unified().use(remarkParse).freeze();

function headingText(line: string): string | null {
  const heading = line.match(/^ {0,3}#{1,6}([ \t].*)?$/s);
  if (!heading) return null;
  const text = heading[1] ?? "";
  return text.replace(/[ \t]#+[ \t]*$/, "").trim();
}

function findPlanTitle(lines: readonly string[]) {
  for (const node of planParser.parse(lines.join("\n")).children) {
    if (node.type !== "heading" || !node.position) continue;
    const index = node.position.start.line - 1;
    const end = node.position.end.line - 1;
    const heading =
      end > index
        ? lines
            .slice(index, end)
            .map((line) => line.trim())
            .filter(Boolean)
            .join(" ")
        : headingText(lines[index] ?? "");
    if (heading) return { index, end, text: heading };
  }
  return null;
}

export function proposedPlanTitle(planMarkdown: string): string | null {
  return findPlanTitle(planMarkdown.replace(/^\uFEFF/, "").split(/\r\n?|\n/))?.text ?? null;
}

/** The separator line is a zero-based index into the returned Markdown. */
export function displayedPlanMarkdown(planMarkdown: string): {
  markdown: string;
  separatorLine?: number;
} {
  const source = planMarkdown.replace(/^\uFEFF/, "");
  const lines = source.trimEnd().split(/\r\n?|\n/);
  const title = findPlanTitle(source.split(/\r\n?|\n/));
  let start = 0;
  let commentStart = -1;
  const preambleBlocks: Array<{ start: number; end: number }> = [];
  for (const line of lines) {
    if (commentStart < 0 && /^ {0,3}<!--/.test(line)) commentStart = start;
    if (commentStart < 0 && line.trim().length > 0 && headingText(line) !== "") break;
    const end = commentStart >= 0 ? line.indexOf("-->") : -1;
    if (end >= 0) {
      if (preambleBlocks.length > 0 || line.slice(end + 3).trim()) {
        preambleBlocks.push({ start: commentStart, end: start + 1 });
      }
      commentStart = -1;
    }
    start += 1;
  }
  const firstPreambleBlock = preambleBlocks[0];
  if (!title && firstPreambleBlock) {
    return { markdown: lines.slice(firstPreambleBlock.start).join("\n") };
  }
  const contentStart = start;
  if (title) start = title.end + 1;
  while (lines[start]?.trim().length === 0) {
    start += 1;
  }
  if (headingText(lines[start] ?? "")?.toLowerCase() === "summary") {
    start += 1;
    while (lines[start]?.trim().length === 0) {
      start += 1;
    }
  }
  const body = lines.slice(start).join("\n");
  if (title && title.index > contentStart) {
    const before = lines
      .slice(firstPreambleBlock?.start ?? contentStart, title.index)
      .join("\n")
      .trimEnd();
    if (!body) return { markdown: before };
    // A link definition keeps adjacent lists separate even when mobile strips HTML comments.
    // Use a label absent from the plan so the definition cannot resolve an authored reference.
    const usedLabels = new Set(`${before}\n${body}`.match(/\d+/g));
    let label = 0;
    while (usedLabels.has(String(label))) label += 1;
    return {
      markdown: `${before}\n\n[${label}]: <>\n\n${body}`,
      separatorLine: before.split("\n").length + 1,
    };
  }
  if (!firstPreambleBlock) return { markdown: body };
  const preamble = preambleBlocks
    .map(({ start, end }) => lines.slice(start, end).join("\n"))
    .join("\n");
  return { markdown: body ? `${preamble}\n\n${body}` : preamble };
}

export function stripDisplayedPlanMarkdown(planMarkdown: string): string {
  return displayedPlanMarkdown(planMarkdown).markdown;
}

export function proposedPlanBodyStart(planMarkdown: string): number {
  const markdown = planMarkdown.trimEnd();
  let at = 0;
  let end = markdown.indexOf("\n");
  const line = () => markdown.slice(at, end < 0 ? markdown.length : end).replace(/\r$/, "");
  const advance = () => {
    at = end < 0 ? markdown.length : end + 1;
    end = markdown.indexOf("\n", at);
  };
  const skipBlank = () => {
    while (at < markdown.length && !line().trim()) advance();
  };
  if (/^\s{0,3}#{1,6}\s+/.test(line())) advance();
  skipBlank();
  if (
    line()
      .match(/^\s{0,3}#{1,6}\s+(.+)$/)?.[1]
      ?.trim()
      .toLowerCase() === "summary"
  ) {
    advance();
    skipBlank();
  }
  return at;
}

export function proposedPlanCanCollapse(markdown: string): boolean {
  return markdown.length > 900 || markdown.split("\n").length > 20;
}

export function proposedPlanPreviewEnd(markdown: string, maxLines: number): number | undefined {
  let visible = 0;
  for (const line of markdown.matchAll(/[^\n]+/g)) {
    if (line[0].trim().length && ++visible > maxLines) return line.index;
  }
  return undefined;
}

function sanitizePlanFileSegment(input: string): string {
  const sanitized = input
    .toLowerCase()
    .replace(/[`'".,!?()[\]{}]+/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return sanitized.length > 0 ? sanitized : "plan";
}

export function buildProposedPlanMarkdownFilename(planMarkdown: string): string {
  const title = proposedPlanTitle(planMarkdown);
  return `${sanitizePlanFileSegment(title ?? "plan")}.md`;
}

export function normalizePlanMarkdownForExport(planMarkdown: string): string {
  return `${planMarkdown.trimEnd()}\n`;
}
