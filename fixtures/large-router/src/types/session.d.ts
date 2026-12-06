export interface SessionState {
  signedIn: boolean;
  role: "member" | "admin";
  tenantId: string;
}

export type SessionRole = SessionState["role"];
