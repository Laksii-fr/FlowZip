
## Which file do I need?

| System | Download |
|---|---|
| **Windows** 10 or 11 | `FlowZip-VERSION-windows-x64-setup.exe` |
| **Mac** (Apple silicon or Intel) | `FlowZip-VERSION-macos-universal.dmg` |
| **Linux**, any | `FlowZip-VERSION-linux-x64.AppImage` |
| **Debian, Ubuntu** | `FlowZip-VERSION-linux-x64.deb` |
| **Fedora, openSUSE** | `FlowZip-VERSION-linux-x64.rpm` |

`linux-arm64` is for ARM computers, such as a Raspberry Pi. `flowzip-cli` is the command line alone.

**The first time you open it**, your system warns that it doesn't know FlowZip's maker, because the
app isn't signed with a paid certificate yet:

- **Windows:** choose **More info**, then **Run anyway**.
- **Mac:** open it once, then go to **System Settings → Privacy & Security** and choose **Open Anyway**.
- **Linux AppImage:** make it executable first: `chmod +x FlowZip-*.AppImage`.

**The browser extension** isn't in the stores yet:
[how to install it](https://github.com/Laksii-fr/FlowZip/blob/master/extension/README.md#install-it).

`SHA256SUMS.txt` has each file's checksum. [Code signing policy](https://github.com/Laksii-fr/FlowZip#code-signing-policy)
