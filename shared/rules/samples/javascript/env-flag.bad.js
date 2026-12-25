export function start(mail) {
  if (process.env.MAIL_ENABLED) mail.open(); // flagged
  return process.env.DEBUG ? "debug" : "info"; // flagged
}

export const beta = Boolean(process.env.FEATURE_BETA); // flagged
