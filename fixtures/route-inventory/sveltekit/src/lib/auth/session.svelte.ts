import { sessionConfig } from "$lib/session-config";

export interface SessionUser {
  id: string;
  name: string;
  nick?: string;
}

const SESSION_KEY = sessionConfig.access.key;
const currentUser = $state<SessionUser>({ id: "", name: "" });

export function writeSession() {
  localStorage.setItem(SESSION_KEY, JSON.stringify(currentUser));
}

function isSessionUser(value: unknown): value is SessionUser {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as SessionUser).id === "string" &&
    typeof (value as SessionUser).name === "string"
  );
}

export function readSession() {
  const raw = localStorage.getItem(SESSION_KEY);
  if (!raw) return null;
  const parsed: unknown = JSON.parse(raw);
  if (!isSessionUser(parsed)) {
    localStorage.removeItem(SESSION_KEY);
    return null;
  }
  return parsed;
}
