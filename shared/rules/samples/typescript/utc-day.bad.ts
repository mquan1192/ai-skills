export function today(): string {
  return new Date().toISOString().slice(0, 10); // flagged
}

export function dayOfEntry(): string | undefined {
  return new Date().toISOString().split("T")[0]; // flagged
}

export function fileName(kind: string): string {
  return kind + "-" + `${new Date(Date.now()).toISOString().substring(0, 10)}.csv`; // the UTC day: flagged
}
