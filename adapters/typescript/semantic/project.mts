// The open project of one compiler service.
import { tsconfig } from "./compiler.mjs";
import { isNodeModulesPath } from "./modules.mts";

export type Refresh = { refresh?: { changed: string[] } | { invalidateAll: true } | null };
type Project = { program: any; checker: import("typescript/sync").Checker };
// The two supported API generations expose different snapshot handles.
function configuredProject(snapshotValue: any, config: string): Project | undefined {
  if (typeof snapshotValue?.getConfiguredProject === "function") {
    return snapshotValue.getConfiguredProject(config);
  }
  if (typeof snapshotValue?.getProject === "function") return snapshotValue.getProject(config);
  throw Error("compiler snapshot does not expose getConfiguredProject or getProject");
}

/** The compiler's current snapshot of a project; a request may tell which files changed. */
export class ProjectSession {
  #api: any;
  #snapshot: any;
  #project?: Project;
  #openedExtraFiles = new Set<string>();

  constructor(api: unknown) {
    this.#api = api;
  }

  close() {
    this.#api.close?.();
  }

  open({ refresh }: Refresh) {
    if (this.#project && !refresh) return this.#project;
    const next = this.#project
      ? this.#update({ fileChanges: refresh })
      : this.#create({ openProjects: [tsconfig] });
    const project = configuredProject(next, tsconfig);
    if (!project) throw Error("compiler did not open " + tsconfig);
    this.#replace(next);
    this.#project = project;
    return project;
  }

  /** Opens files the project's own program does not have. */
  openExtraFiles(files: string[]) {
    const missing = files.filter(
      (file) =>
        !this.#openedExtraFiles.has(file) &&
        !isNodeModulesPath(file) &&
        !this.#project?.program.getSourceFile(file),
    );
    if (!missing.length) return;
    const next = this.#update({ openFiles: missing });
    const project = configuredProject(next, tsconfig);
    this.#replace(next);
    if (project) this.#project = project;
    for (const file of missing) this.#openedExtraFiles.add(file);
  }

  projectForFile(file: string): Project | undefined {
    return this.#project?.program?.getSourceFile(file)
      ? this.#project
      : this.#snapshot.getDefaultProjectForFile?.(file);
  }

  #replace(next: any) {
    const previous = this.#snapshot;
    if (previous && previous !== next && typeof previous.dispose === "function") previous.dispose();
    this.#snapshot = next;
  }

  #create(params: { openProjects: string[] }) {
    if (typeof this.#api.createSnapshot === "function") return this.#api.createSnapshot(params);
    if (typeof this.#api.updateSnapshot === "function") return this.#api.updateSnapshot(params);
    throw Error("compiler API does not expose createSnapshot or updateSnapshot");
  }

  #update(params: { fileChanges?: Refresh["refresh"]; openFiles?: string[] }) {
    if (typeof this.#snapshot.update === "function") {
      const { fileChanges, ...rest } = params;
      return this.#snapshot.update(
        fileChanges ? { ...rest, fileNotifications: fileChanges, ensurePrograms: true } : rest,
      );
    }
    if (typeof this.#api.createSnapshot === "function") {
      throw Error("compiler snapshot does not expose update");
    }
    if (typeof this.#api.updateSnapshot === "function") return this.#api.updateSnapshot(params);
    throw Error("compiler API does not expose createSnapshot or updateSnapshot");
  }
}
