// A comment that says ids.forEach(async (id) => save(id)) is not a finding.
export const HELP = "ids.forEach(async (id) => save(id)) does not wait";

export async function saveAll(ids: string[], save: (id: string) => Promise<void>): Promise<void> {
  for (const id of ids) {
    await save(id);
  }
}

export async function closeAll(ids: string[], close: (id: string) => Promise<void>): Promise<void> {
  await Promise.all(ids.map(async (id) => close(id)));
}

export function print(asyncIds: string[], show: (id: string) => void): void {
  asyncIds.forEach((asyncId) => show(asyncId));
}
