export function saveAll(ids: string[], save: (id: string) => Promise<void>): void {
  ids.forEach(async (id) => { // flagged
    await save(id);
  });
}

export function closeAll(ids: Set<string>, close: (id: string) => Promise<void>): void {
  ids.forEach(async function (id) { // flagged
    await close(id);
  });
}
