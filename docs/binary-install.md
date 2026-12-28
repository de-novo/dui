# Install a local dui archive

The [source installer](https://github.com/de-novo/dui/blob/main/scripts/install) builds dui from source. For an existing local package, place `install.sh`, the archive and its checksum in one directory. Run `sh install.sh` there or follow the manual steps below.

## Manual installation

Choose the archive for your operating system and CPU. For example, `aarch64-apple-darwin` is macOS on Apple silicon. Place the archive and its matching `.sha256` file in the same directory. Set `archive` to the downloaded filename.

```sh
archive=dui-VERSION-aarch64-apple-darwin.tar.gz
shasum -a 256 -c "$archive.sha256"
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/dui" "$HOME/.local/bin/dui"
"$HOME/.local/bin/dui" --version
```

On Linux, use `sha256sum -c "$archive.sha256"` to verify the checksum. Add `$HOME/.local/bin` to your shell's `PATH` to invoke the binary as `dui`. On macOS, release archives also bundle `dui-desktop`; `install.sh` installs it beside `dui` automatically, and manual installs can copy `${archive%.tar.gz}/dui-desktop` into the same directory so `dui desktop` finds it directly.
