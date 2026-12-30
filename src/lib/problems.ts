// Turns what Rust answers when something fails into a phrase.
import { t } from "./i18n/index.svelte";
import type { Notice, Problem } from "./types";

export function problemText(problem: Problem): string {
  switch (problem.code) {
    case "failed": {
      const { action, file, detail } = problem;
      const done = file ? t.problemsWith.file(t.actions[action], file) : t.actions[action];
      return t.problemsWith.failed(done, detail);
    }
    case "device":
      return t.problemsWith.device(t.actions[problem.action], t.deviceProblems[problem.reason]);
    case "imports":
      return problem.failures
        .map(({ name, error }) => `${name}: ${problemText(error)}`)
        .join("\n");
    case "unknownFormat":
      return t.problemsWith.unknownFormat(problem.format);
    case "unknownSource":
      return t.problemsWith.unknownSource(problem.name);
    case "keysUnavailable":
    case "providerFailed":
      return t.problemsWith[problem.code](problem.detail);
    case "unknownPeakLevel":
      return t.problemsWith.unexpected(problem.code);
    default:
      // A code without a phrase is still better than silence.
      return t.problems[problem.code] ?? t.problemsWith.unexpected(problem.code);
  }
}

export function noticeText(notice: Notice): string {
  switch (notice.code) {
    case "problem":
      return problemText(notice.error);
    case "takeNotRecovered":
      return t.notices.takeNotRecovered(problemText(notice.error));
    case "sourceMissing":
      return t.notices.sourceMissing(notice.name);
    default:
      return t.notices[notice.code] ?? t.problemsWith.unexpected(notice.code);
  }
}

/** For anything that was thrown, by Rust or by the interface. */
export function errorText(error: unknown): string {
  if (typeof error === "object" && error !== null && "code" in error) {
    return problemText(error as Problem);
  }
  return t.problemsWith.unexpected(error instanceof Error ? error.message : String(error));
}
