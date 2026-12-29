// The installed API may expose either snapshot generation. The live project
// and checker handles never cross the JSON-lines boundary.
type Project = { program: any; checker: import("typescript/sync").Checker };
export class ProjectSession {
  constructor(api: unknown);
  close(): void;
  open(request: unknown): Project;
  openExtraFiles(files: string[]): void;
  projectForFile(file: string): Project | undefined;
}
