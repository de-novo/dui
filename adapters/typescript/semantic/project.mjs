// The open project of one compiler service.
import { tsconfig } from "./compiler.mjs";

function configuredProject(snapshotValue, config) {
  if (typeof snapshotValue?.getConfiguredProject === "function") {
    return snapshotValue.getConfiguredProject(config);
  }
  if (typeof snapshotValue?.getProject === "function") return snapshotValue.getProject(config);
  throw Error("compiler snapshot does not expose getConfiguredProject or getProject");
}

/** The compiler's current snapshot of a project; a request may tell which files changed. */
export class ProjectSession {
  #api;
  #snapshot = null;
  #project = null;

  constructor(api) {
    this.#api = api;
  }

  close() {
    this.#api.close?.();
  }

  open({ update }) {
    if (this.#project && !update) return this.#project;
    const next = this.#project
      ? this.#update(update)
      : this.#create({ openProjects: [tsconfig] });
    const project = configuredProject(next, tsconfig);
    if (!project) throw Error("compiler did not open " + tsconfig);
    this.#replace(next);
    this.#project = project;
    return project;
  }

  openExtraFiles(params) {
    const next = this.#update({ snapshot: params, api: params });
    const project = configuredProject(next, tsconfig);
    this.#replace(next);
    if (project) this.#project = project;
  }

  get configured() {
    return this.#project;
  }

  defaultProject(file) {
    return this.#snapshot.getDefaultProjectForFile?.(file);
  }

  #replace(next) {
    const previous = this.#snapshot;
    if (previous && previous !== next && typeof previous.dispose === "function") previous.dispose();
    this.#snapshot = next;
  }

  #create(params) {
    if (typeof this.#api.createSnapshot === "function") return this.#api.createSnapshot(params);
    if (typeof this.#api.updateSnapshot === "function") return this.#api.updateSnapshot(params);
    throw Error("compiler API does not expose createSnapshot or updateSnapshot");
  }

  #update({ snapshot, api }) {
    if (typeof this.#snapshot.update === "function") return this.#snapshot.update(snapshot);
    if (typeof this.#api.createSnapshot === "function") {
      throw Error("compiler snapshot does not expose update");
    }
    if (typeof this.#api.updateSnapshot === "function") return this.#api.updateSnapshot(api);
    throw Error("compiler API does not expose createSnapshot or updateSnapshot");
  }
}
