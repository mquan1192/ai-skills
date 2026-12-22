export function dueDate(issued: Date, months: number): Date {
  const due = new Date(issued);
  due.setMonth(due.getMonth() + months); // flagged
  return due;
}

export function previousMonth(day: Date): Date {
  const before = new Date(day);
  before.setUTCMonth(before.getUTCMonth() - 1); // flagged
  return before;
}
