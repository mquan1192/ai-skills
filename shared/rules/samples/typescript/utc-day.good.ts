// A comment that says new Date().toISOString().slice(0, 10) is not a finding.
export const HELP = "new Date().toISOString() and slice(0, 10) give the UTC day";

export function stamp(at: Date): string {
  return at.toISOString();
}

export function seconds(): string | undefined {
  return new Date().toISOString().split(".")[0];
}

export function minutes(): string {
  return new Date().toISOString().slice(0, 16);
}

// Both dates were built in UTC, so the UTC day is the day that was meant.
export function pageDay(at: Date): string {
  return at.toISOString().slice(0, 10);
}

export function lastDay(year: number, month: number): string {
  return new Date(Date.UTC(year, month, 0)).toISOString().slice(0, 10);
}

export function dayIn(timeZone: string, at: Date): string {
  return new Intl.DateTimeFormat("ja-JP", { timeZone, dateStyle: "short" }).format(at);
}
