# Linux 桌面图标

解压后可直接运行 ./hdr-lumex-2。要在应用菜单或 Wayland 桌面显示图标，可把解压目录留在固定位置，在该目录运行下面的命令。请确保 ~/.local/bin 在桌面会话的 PATH 中。命令会更新当前用户同名的图标和启动项。

```sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/bin"
ln -sfn "$PWD/hdr-lumex-2" "$HOME/.local/bin/hdr-lumex-2"
install -Dm644 share/icons/hicolor/512x512/apps/hdr-lumex-2.png "$data/icons/hicolor/512x512/apps/hdr-lumex-2.png"
install -Dm644 share/applications/hdr-lumex-2.desktop "$data/applications/hdr-lumex-2.desktop"
```

部分桌面环境需要重新登录才刷新菜单。移动解压目录后请重新创建符号链接。
