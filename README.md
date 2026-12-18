# ime-shift

一个 Windows 小工具：**单独按一下 Shift** 在 **中文 (0804) ↔ 英文 ENG (0409)** 之间切换输入布局；
切换到别的窗口时保持当前布局不变。

A tiny Windows utility: a **lone Shift tap** switches the input layout between
**Chinese (0804)** and **English / ENG (0409)**, and the chosen layout is kept
when you alt-tab between applications.

> 适用场景：Windows 会在切换应用 / 打开终端时自动改中英文，这个工具让状态只由你控制。
> 组合键（Shift+2、Shift+O、Shift+[ 等）不会触发切换。

## Features

- 单独轻按 Shift（≤1.5 秒、期间没按其它键）→ 在 `中` 和 `ENG` 之间切换
- **桌面 / 任务栏 / 开始菜单**上按 Shift 也能切换；桌面等 shell 界面下用 `HWND_BROADCAST` 广播布局
- **每次启动默认锁定 ENG**（开机默认英文），按 Shift 才切到中文
- 切换应用（前台窗口变化）时自动把布局压回锁定值（立即 + 100ms + 350ms 三次）
- 同时监听 `EVENT_OBJECT_FOCUS`，切到新的输入框也会立刻重新压一次
- 中文状态下，每 150ms 通过 `ImmGetDefaultIMEWnd` + `WM_IME_CONTROL` 强制微软拼音保持
  **中文子模式**（`IME_CMODE_NATIVE`），应用偷偷切到英文会被弹回
- 托盘图标：蓝色 `中` / 灰色 `EN`，实时反映当前锁定状态（悬停有提示）
- 托盘左键：切换 中/ENG；右键菜单：切换到 ENG/中文、开机自启（勾选）、暂停锁定、退出
- 开机自启：写入 `HKCU\...\Run`，在菜单里取消后会记住，不再自动加回
- 单实例运行，不会出现两个互相竞争的进程
- 不注入进程、不修改注册表（除自启项）、不需要管理员权限
- 只有一个 exe，无控制台窗口，双击即用

## 原理

与 [Rpeng666/IME-Controller](https://github.com/Rpeng666/IME-Controller) 相同：

1. `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` 监听前台窗口切换；
2. `ActivateKeyboardLayout(target, KLF_SETFORPROCESS)` + `PostMessage(HWND_BROADCAST, WM_INPUTLANGCHANGEREQUEST)` 广播布局；
3. 目标布局：中文 `00000804`、英文 `00000409`（由 `LoadKeyboardLayout` 按需加载，无需事先安装英文输入法）；
4. Shift 检测使用 `WH_KEYBOARD_LL` 低级键盘钩子，并加 `GetAsyncKeyState` 轮询兜底。

## 使用

1. 下载 `ime-shift.exe`，双击运行（无窗口，托盘出现 `中` 图标）。
2. 单独按一下 Shift：中文 ↔ ENG。
3. 托盘左键：切换；右键菜单：切换到 ENG/中文、开机自启、暂停锁定、退出。
4. 新图标默认在任务栏 `^` 折叠区里，把它拖到任务栏即可常显。

注意：**请在「微软拼音 → 按键」里取消勾选 Shift 切换中英文**，否则按 Shift 会同时触发拼音内部的切换。

## 构建

需要 Rust 工具链（rustc / cargo）：

```powershell
cargo build --release
# 产物：target\release\ime-shift.exe
```

或直接运行仓库里的 `build.ps1`（会复制到 `dist\ime-shift.exe`）。

## 项目结构

```
assets/
  cn.ico / en.ico      托盘图标（make_icons.py 生成）
src/
  main.rs              入口：单实例、初始化、消息循环、Shift 回调
  win32.rs             Win32 FFI 声明（无第三方依赖）
  ime.rs               布局加载/切换/读取；强制微软拼音中文子模式
  keyboard.rs          Shift 检测（低级钩子 + 轮询，组合键去重）
  events.rs            前台窗口 + 焦点变化监听，延迟重压
  tray.rs              托盘图标、右键菜单、状态刷新
  autostart.rs         HKCU Run 开机自启 + “用户已关闭”标记
  log.rs               本地日志
```

## 配置与命令行

首次运行会在 exe 同目录生成 `ime-shift.ini`（改完重启生效）：

```ini
mode = eng            ; 启动锁定：eng | cn
tap_max_ms = 1500     ; 按住 Shift 超过这个时长不算轻按
debounce_ms = 250     ; 两次切换的最小间隔
poll_ms = 150         ; 布局漂移巡检间隔
layout_cn = 00000804  ; 中文布局 KLID
layout_en = 00000409  ; 英文布局 KLID
skip_fullscreen = 1   ; 全屏窗口前台时不打扰（不巡检/不切换）
log = 1               ; 是否写 ime-shift.log
```

命令行参数：

```text
ime-shift.exe --mode=cn      启动锁定中文（覆盖 ini）
ime-shift.exe --mode=eng     启动锁定英文
ime-shift.exe --version      在日志里写版本号后退出
```

托盘右键菜单额外提供：编辑配置… / 打开日志 / 关于（显示版本、配置与日志路径）。

## 项目结构（v0.2）

```
src/config.rs   读取/生成 ime-shift.ini，参数默认值
src/tray.rs     托盘图标、菜单、配置/日志/关于；explorer 重启后自动补回图标
```

## 常见问题

- **双击后按 Shift 没反应？** 如果 exe 所在目录被打上了「低完整性标签」（某些沙箱工作区会这样），Windows 会以低权限启动它，低级键盘钩子收不到按键。程序会在启动时弹窗提示。把 exe 复制到普通目录（例如 `D:\Tools\ime-shift\`）再运行即可。
- **Shift+2 / Shift+O 会切换吗？** 不会，按住 Shift 期间按了别的键就判定为组合键。
- **EN 状态需要装英文输入法吗？** 不需要。`00000409` 是 Windows 自带的英文(美国)布局，由 `LoadKeyboardLayout` 按需加载。
- **怎么退出？** 托盘右键 → 退出（或任务管理器结束 `ime-shift.exe`）。
- **怎么开机自启？** 默认首次运行就会写入开机自启；托盘右键取消勾选后会被记住。
- 日志：exe 同目录的 `ime-shift.log`。

## License

MIT
