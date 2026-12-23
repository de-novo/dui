// The Pages archive does not ship the font files of the demo projects: each has a licence of
// its own, and the archive carries only the project's. The published model keeps where a page
// takes a font from and drops the archived bytes, so the viewer names the font as missing
// and does not ask for the file.
type FontSource = {
  kind: string;
  path?: string;
  url?: string;
  format?: string;
  tech?: string[];
  license?: string;
};
type FontFace = { family?: string; location?: unknown; sources?: FontSource[] };

const shipped = (source: FontSource) => "asset" in source;

/** The source without its archived bytes: a project file as `unavailable` with its path. */
function declared({ kind, path, url, format, tech, license }: FontSource): FontSource {
  return {
    ...(kind === "asset" ? { kind: "unavailable", path } : { kind, url }),
    ...(format === undefined ? {} : { format }),
    ...(tech === undefined ? {} : { tech }),
    ...(license === undefined ? {} : { license }),
  };
}

export function projectArchiveFonts(model: {
  documentStyle?: { fontFaces?: FontFace[] };
  diagnostics?: unknown[];
}) {
  for (const face of model.documentStyle?.fontFaces ?? []) {
    if (!face.sources?.some(shipped)) continue;
    face.sources = face.sources.map((source) => (shipped(source) ? declared(source) : source));
    (model.diagnostics ??= []).push({
      code: "archive-font-unavailable",
      message: "Font unavailable because this archive does not ship the file.",
      ...(face.location === undefined ? {} : { location: face.location }),
    });
  }
}
