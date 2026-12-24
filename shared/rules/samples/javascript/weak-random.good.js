import { randomBytes } from "node:crypto";

export const newToken = () => randomBytes(32).toString("base64url");
export const jitter = (ms) => ms * (0.5 + Math.random());
export const dotProduct = (a) => a * Math.random();
export const tokenIndex = Math.floor(Math.random() * 10);
