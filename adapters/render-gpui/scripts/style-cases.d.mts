type Text = { kind: "text"; id: string; location: object; parts: unknown[] };
export type FactElement = {
  kind: "element";
  id: string;
  location: object;
  style: {
    property: string;
    value: { kind: string; unit?: string; value?: unknown };
    when?: unknown;
  }[];
  children: (FactElement | Text)[];
  unresolvedStyle?: unknown[];
};

// Host data is decoded at the SDK boundary. Fact conversion returns a model
// tree, including unresolvedStyle when a declaration cannot be converted.
type Scene = { tree: unknown };
export function factTree(
  platform: "Flutter" | "GTK" | "Compose",
): (scene: Scene, scheme?: string) => FactElement;
export function factEnvironment(scene: Scene):
  | {
      language: "en-US";
      languageSource: "state";
      scrollbar: { type: "classic" };
    }
  | undefined;

type AndroidSystem = { scales?: number[] };
export function androidPictureDensity(
  system: AndroidSystem | undefined,
  pictureScale: number,
): number | undefined;
export function androidTree(
  one: { source: string; states: string[] },
  scheme: string,
  system?: AndroidSystem,
  pictureScale?: number,
): FactElement;
