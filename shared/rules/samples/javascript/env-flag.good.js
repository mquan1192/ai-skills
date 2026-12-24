export const mail = process.env.MAIL_ENABLED === "true";
export const port = Number(process.env.PORT ?? 3000);
if (!process.env.DATABASE_URL) throw new Error("DATABASE_URL is not set");
