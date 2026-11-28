# Android framebuffer

No emulator framebuffer was captured. There is no pixel score in this directory.

The software-canvas study measured a 672-pixel loss of child ink on the negative-origin case (`android-clip-isolation`). That count is a hypothesis for a real SDK emulator. This run did not test it. Robolectric was not run under an emulator label.

## Blocker

The dedicated forms VM can open `/dev/kvm`, and it has disk space. It does not have an accepted Android SDK license, and it does not have an emulator binary. `sdkmanager --install emulator` printed the license, took a closed stdin as no, and skipped the package. No license hash was written.

Without that package, `emulator -accel-check` cannot run. Acceleration of an emulator process was not observed. KVM on the guest is openable, which is a separate fact.

## Host

Resumed only `bx_b2433yv3` (`dui-render-forms`) at 2026-11-28T19:24:44Z. The shared start log was locked first. Counts of create, fork, and resume were 0 in the last minute, 39 in the last hour, and 139 in the last 24 hours. Caps used were 8, 45, and 150. `planIncluded.vmHoursRemaining` was 302.98 of 555.56, above the 10% floor of 55.56. `nextStartDollars` was 0.

Resume flags were `--no-env --ttl 1800`. No environment variables, no named environment, no machine-size change. Inbound stayed `boat-only`. `url` and `desktopUrl` stayed null. `boat host` was not called.

Stop `stop_be79a9eebfcdbb8a` completed unforced at 2026-11-28T19:30:33.720Z. `stoppedAt` is 2026-11-28T19:30:33.692Z. This resume ran about 349 seconds. Boat reports the sandbox lifetime usage, from creation at 18:55:23Z through 19:31:01Z, as 867 seconds, billing multiplier 0.5, and $0.00867 at 100000 seconds per dollar. `running` was false. The snapshot Boat marks completed and verified is 2026-11-28T19:29:46.707Z, which is earlier than this stop. `lastSnapshotStatus` is `completed`, `snapshotAvailable` is true, and the stop error is null.

`boat info` after resume: type `small`, 2 vCPU, 4 GB, `billingMultiplier` 0.5, state reached `idle` before the checks. `uname` is `Linux box-node-ef4c8f814b4dbb33 6.8.0-117-generic`. `systemd-detect-virt` is `kvm`. CPU is AMD EPYC with `svm` and `npt`. Disk was 79G with 55G free before the downloads and 54G free after. Memory was 3.8 GiB with about 3.1 GiB available.

## Checks

Command output is in [evidence/checks.txt](evidence/checks.txt). The lines that decide the result:

| check | observed |
| --- | --- |
| `/dev/kvm` | `crw-rw----+ 1 user kvm`. `os.open` with `O_RDWR` succeeded. `kvm_amd` is loaded. The user is not in group `kvm`. An ACL grants this user `rw`. |
| Installed SDK | `/usr/lib/android-sdk` contains only Debian `platform-tools`. `source.properties` says `Pkg.Revision=28.0.2` and `Debian=true`. `adb` is `1.0.41` / `34.0.4-debian`. No platforms, build-tools, system images, emulator, or cmdline-tools were installed. |
| License files before download | `/usr/lib/android-sdk/licenses`, `/home/user/android-sdk/licenses`, and `/home/user/.android` were absent. |
| JDK at probe | Only OpenJDK `11.0.31`. `sdkmanager` 20.0 exited 1: `This tool requires JDK 17 or later. Your version was detected as 11.0.31.` `SKIP_JDK_VERSION_CHECK` was not set. |
| JDK used for sdkmanager | `sudo -n apt-get install -y openjdk-17-jdk-headless` exited 0. Package `17.0.21.1+2-1~24.04.1` from Ubuntu noble-updates. `apt-get update` exited 100 on an unrelated PHP mirror size mismatch and still left the JDK install able to run. |
| Command-line tools | Official zip `commandlinetools-linux-14742923_latest.zip`, 172789259 bytes, sha256 `04453066b540409d975c676d781da1477479dde3761310f1a7eb92a1dfb15af7`. Placed at `/home/user/android-sdk/cmdline-tools/latest`. `sdkmanager --version` printed `20.0`. `sdkmanager --list` exited 0. No installed packages were listed. |
| `sdkmanager --install emulator` | Stdin closed. The tool printed the license and `Accept? (y/N):`. It then printed `Skipping following packages as the license is not accepted:` and `The following packages can not be installed since their licenses or those of the packages they depend on were not accepted:` followed by `emulator`. A repeat to capture the status returned `install_exit=0` with empty stderr. The emulator binary was still absent. Exit 0 means the process finished, not that the package installed. |
| License files after the refusal | `/home/user/android-sdk/licenses` was still missing. No `android-sdk-license` file was written. |
| `emulator -accel-check` | `/home/user/android-sdk/emulator/emulator` and `/usr/lib/android-sdk/emulator/emulator` were missing. Both invocations exited 127. `command -v emulator` exited 1. |

`/home/user/.android/cache` received SDK repository XML caches. Those files are not license acceptances.

## Not measured

No AVD, no emulator process, no `adb` screen capture, no debug APK, no Compose or View framebuffer, no paired plates, and no pixel counts at 390×844 or 1440×920. Density was not configured. The 672-pixel figure was not recomputed.

The owned viewport host, the frozen `childClip` values, and the positive, negative-origin, nested-mixed, blanket, and default controls stay where the software-canvas study left them. This directory does not add a second opinion from a display pipeline.
