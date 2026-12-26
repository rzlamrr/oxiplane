# Packaging

Oxiplane packages target Windows and Linux. The recipes below build from
Oxiplane releases.

| Folder | What it is |
|---|---|
| `windows/` | `oxi.iss`, the Inno Setup script for `oxi-windows-x86_64-setup.exe` |
| `flatpak/` | The manifest for the x86_64 and arm64 bundles attached to each GitHub release |
| `aur/`, `chocolatey/` | Recipes for AUR and Chocolatey |

Releases ship the Windows x64 installer and ZIP. On Linux, choose the Flatpak
bundle or, if you don't have Flatpak, use the tarball for your CPU. Both formats
are available for x86_64 and arm64 (`aarch64` in the filenames). The tarball
requires glibc 2.35 or later, GTK 3, and a Vulkan driver. See the
[Flatpak setup](flatpak/README.md) for details on the bundles and the site repo.
