// A comment that says due.setMonth(due.getMonth() + 1) is not a finding.
export const HELP = "due.setMonth(due.getMonth() + 1) can skip a month";

export function firstOfNextMonth(day: Date): Date {
  const next = new Date(day);
  next.setMonth(next.getMonth() + 1, 1);
  return next;
}

export function nextMonthPage(day: Date): Date {
  const page = new Date(day);
  page.setDate(1);
  page.setMonth(page.getMonth() + 1);
  return page;
}

export function dueDate(issued: Date, months: number): Date {
  const due = new Date(issued);
  const day = due.getDate();
  due.setMonth(due.getMonth() + months);
  if (due.getDate() !== day) due.setDate(0);
  return due;
}

export function firstDays(count: number): Date[] {
  const days: Date[] = [];
  const month = new Date(2026, 0, 1);
  while (days.length < count) {
    days.push(new Date(month));
    month.setMonth(month.getMonth() + 1);
  }
  return days;
}

export function january(day: Date): Date {
  const start = new Date(day);
  start.setMonth(0);
  return start;
}
