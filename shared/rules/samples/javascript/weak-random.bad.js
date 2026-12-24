export function newSession() {
  const token = Math.random().toString(36).slice(2); // flagged
  return { token, inviteCode: String(Math.random()).slice(2, 8) }; // flagged
}
