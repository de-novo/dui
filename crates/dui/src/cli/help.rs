//! Owns the help text of the command line.

pub(super) const VIEW_HELP: &str = "\
Usage: dui open [RUN_DIR...] [OPTIONS]
       dui serve [RUN_DIR...] [OPTIONS]

Open the screen-map viewer. Without RUN_DIR it lists every saved run in ~/.dui.
A RUN_DIR is a run's output directory (it contains graph.json).

Options:
  --port PORT   Bind a fixed port (default: any free port)
  --server ORIGIN  Follow the running local server of the project: the shown screen is
                redrawn after every change the server sends (for example http://localhost:5173)
  --viewer gpui  Use the GPUI viewer (overrides DUI_VIEWER)
  --no-browser  Alias for --no-open
  --no-open     Print the URL without launching a browser (the default for dui serve)
  --no-execute  Keep source-model cards static; do not start background browserless execution
                Cannot be combined with --server
  -h, --help    Print this help
";

pub(super) fn cli_help() -> String {
    #[cfg(feature = "source-edit")]
    let (editing, update) = (
        "SOURCE EDIT
  dui source-edit REQUEST_JSON           Preview or explicitly apply one TSX text literal and verify it from disk

",
        "dui update [--check] [--tag TAG]        Check or apply tagged source updates",
    );
    #[cfg(not(feature = "source-edit"))]
    let (editing, update) = (
        "",
        "dui update --check                      Check for updates to the viewer-only build",
    );
    format!("\
dui — real UI state capture, screen map, and diff

{editing}CAPTURE
  dui map [PROJECT] [--entry ENTRY.tsx | --url URL | --build-dir DIR] [--capture]   Map source, a running app or built web pages without a browser (--capture captures every cell)
  dui map attach SOURCE_RUN RECORDINGS_JSON  Attach identified runtime PNGs to native source cards
  dui run [PROJECT] [MANIFEST] [OUTPUT]   Capture with dui.json (or auto-discover if omitted)
      --force | --no-cache                Bypass content-addressed cache
      --changed-since REF                 Report screens affected since Git ref
  dui recheck RUN [PROJECT [MANIFEST]]    Re-render unsuccessful cells with current project conditions
  dui message-source PROJECT MODEL NODE --locale LOCALE [--preview TEXT]  Trace a mapped JSX message without writing
  dui model PROJECT ENTRY.tsx [--built-css FILE [--viewport-width PX] [--root-attribute NAME=VALUE]]  Print the TSX source model as JSON
  dui expand --all-screens MODEL --width PX --height PX --out FILE [--scrollbar overlay|classic] [--execute | --no-execute] [--execute-timeout-ms N]  Web screens execute offline by default, with labelled static fallback
  dui expand MODEL --component ID --execute --explore --width PX --height PX --out GRAPH [--server ORIGIN] [--follow] [--inputs FILE] [--state NAME] [--explore-depth N] [--explore-runs N]  Explore a local build or served page. Add --follow to refresh on changes
  dui expand MODEL --component ID --execute --replay GRAPH --replay-id ID [--replay-revision SHA --replay-visit INDEX [--replay-view [--replay-source]]] --width PX --height PX --out FILE [--server ORIGIN] [--inputs FILE] [--state NAME]  Reproduce a verified path
      --replay-view                       Save verified visit models to a separate DIR/graph.json for both viewers
      --replay-source                     Include the verified input component's first source line locally
  dui show FILE | RUN_DIR FILE            Print a stored JSON artifact in human-readable form
  dui scan [PROJECT] [MANIFEST]           Print compiler facts, controls, and auto-mocks (no browser)
  dui transitions PROJECT MANIFEST [RUN]  Replay actions and verify screen transitions

AUTH
  dui auth login URL [OPTIONS]            Open Chromium to sign in and save storageState.json
      --out FILE                          Destination path (default: .dui-auth-state.json, 0600)
      --wait-url PATTERN                  Auto-save once URL contains PATTERN
      --timeout SECS                      Wait timeout in seconds (default: 300)
      --headless                          Run headless for redirect/automated login flows

VIEW
  dui open [RUN_DIR...] [OPTIONS]         Open the screen-map viewer in a browser
      --viewer gpui                        Use GPUI (overrides DUI_VIEWER)
      --server ORIGIN                      Follow a local server. Incompatible with --no-execute
      --port PORT | --no-open | --no-execute
                                           Bind port / skip browser / keep cards static
  dui serve [RUN_DIR...] [OPTIONS]        Same as `dui open --no-open`
  dui desktop [ARGS...]                   Open native GPUI desktop viewer (--theme, --lang, --no-execute)
      --replay-view DIR                   Open a saved visit archive without running the application
      --server ORIGIN                      Follow the project's running local server, as `dui open`

DIFF & QUALITY
  dui diff BEFORE AFTER [--markdown]      Compare two runs (element renderDiff + lazy pixel overlay)
  dui diff --base BRANCH [--markdown]     Compare current worktree run against a base branch
      --regressions-only                  Report newly failing verification checks (exit 5 if any)
  dui audit RUN_DIR [--goal PERCENT] [--design MANIFEST]  Audit coverage and optional project design rules
  dui comment <add|list|resolve|reopen>   Manage review comments anchored to screens/cells

TOOLS
  dui history                             List archived runs under ~/.dui/
  dui prune [--max-bytes BYTES]           Prune old evidence-free map runs and cache entries
  dui toolchains                          Probe installed official compilers (tsc, rustc, go, swiftc, kotlinc, dart)
  {update}
  dui mcp                                 Start MCP stdio server for AI agents
  dui --version                           Print version and release tag

GLOBAL OPTIONS
  --offline                               Read remote resources only from the cache
                                          (~/.dui/cache/remote-resources/v1 or $DUI_REMOTE_CACHE);
                                          DUI_OFFLINE=1 does the same
")
}
