<p align="center">
  <img src="design/logo/loop/png/jot-horizontal.png" alt="Jot" width="240">
</p>

# Jot

你和 AI 应用共用的 macOS 速记本。

[官网](https://madcodelife.github.io/jot/?lang=zh) · [下载](https://github.com/madcodelife/jot/releases/latest) · [安装](#安装) · [English](README.md)

在任何地方连按两下 ⌥，就会弹出一个浮窗。浮窗里只有一个输入框，它既是搜索框，也是新笔记的标题：打几个字，要么找到以前
记过的，要么按回车新建一条。笔记是你选定的文件夹里的普通 Markdown 文件，你的 AI 应用（Claude、Cursor、Codex……）也能
搜索、读取、追加同一批笔记，你和它们共用一个本子。

<p align="center">
  <img src="design/screenshots/light.png" alt="浅色模式下的 Jot 浮窗：今天的待办卡片在上，下面是今天改过的笔记，其中几条由 Claude 和 Claude Code 写下" width="49%" align="top">
  <img src="design/screenshots/dark.png" alt="深色模式、Tokyo Night 主题下的 Jot 待办视图：未完成的待办按过期、今天、明天、以后分组，每条带着所在笔记和提醒时间" width="49%" align="top">
</p>

- **随处呼出** — 连按两下 ⌥，搜索和新建都在同一个输入框里，按 Esc 就收起。
- **Markdown 实时预览** — 像 Typora 那样，光标所在处才显示 Markdown 符号。边写边保存。
- **待办长在笔记里** — `- [ ] 交房租 明天 9:00` 就成了一条提醒，到点弹通知；写 `每月1号` 就每月重复。中文、英文、日文的时间说法都认。
- **和 AI 应用共用** — 一键连接 Claude Code、Claude、Cursor、VS Code、Windsurf、Codex 或 Gemini CLI；应用写的笔记
  带着它的名字。
- **普通文件，归你所有** — 一条笔记一个 `.md` 文件，放在 iCloud 云盘或任何文件夹里。不用注册账号，没有服务器，不做数据统计。

## 安装

在 Mac 上（Apple 芯片或 Intel）：

```sh
curl -fsSL https://madcodelife.github.io/jot/install.sh | sh
```

它会下载适合这台 Mac 的最新版，把 `Jot.app` 放进 `/Applications`（没有写权限时放进 `~/Applications`），然后打开。
笔记不受影响。

之后 Jot 会自己更新：在后台检查并下载新版本，面板底栏和菜单栏菜单里会出现「重启」入口（退出 Jot 时也会自动装上）。
在「设置 → 关于」里可以立即检查。再跑一次安装命令同样可以更新。

也可以从 [Releases](https://github.com/madcodelife/jot/releases) 下载 `Jot-<版本>-macos-arm64.zip`（Apple 芯片）或
`Jot-<版本>-macos-x86_64.zip`（Intel），解压后把 `Jot.app` 拖进「应用程序」。Jot 没有经过 Apple 公证，第一次打开前先运行一次
`xattr -dr com.apple.quarantine /Applications/Jot.app`。

## 使用

- **打开浮窗**：连按两下 ⌥。第一次 macOS 会请求辅助功能权限，连按 ⌥ 需要它；没授权时用 ⌃⌥J 打开。
- **查找或新建**：什么都没输入时，今天的待办在最上面，下面是按天分组的最近笔记。边输入边按标题和正文过滤；搜不到时按回车，
  就以输入内容为标题新建。
- **操作笔记**：在一行上按 ⌘K，可以打开、重命名、加个 emoji、复制、在访达中显示、锁定或移到废纸篓（可撤销）。
- **版本历史**：⌘K →「版本历史…」列出一条笔记近 30 天里更早的内容（每次改动前留在这台 Mac 上），可以恢复其中一版。
- **笔记互链**：`[[标题]]` 链到另一条笔记，按住 ⌘ 点它（或光标在里面时按 ⌘↩）就打开那条笔记。输入 `[[` 会列出笔记标题，
  重命名笔记时指向它的链接一起更新。
- **待办**：输入「待办」（或 `/todo`）列出所有未完成的待办，按时间分组；⇧⌘D 改提醒时间。
- **图片**：在笔记里粘贴截图（⌘V）或拖进一张图片，它会存进笔记文件夹的 `attachments` 文件夹，用普通 Markdown 链接；
  每张图片显示在链接它的那一行下面。
- **语音输入**：按住 ⌥ 说话，写进搜索框或笔记；在任何 App 里连按两下 ⌥ 并按住，记一条速记。
- **不打开笔记也能记**：在搜索框里打字后按 ⌥↩，记进收件箱（带时间的变成待办），可以撤销。在「设置 → 呼出与快捷键」录一个快捷键，
  就能把任何 App 里选中的文字连同 App 名记进收件箱。
- **锁定笔记**：⌘K →「锁定」让笔记只读，Jot、你的 AI 应用和其他任何程序都改不了它（访达里的「已锁定」）。
- **导入「备忘录」**：设置 → 通用 →「导入」，把「备忘录」里所有账户、所有文件夹的笔记导入 Jot，转成 Markdown 并保留
  日期。再次导入只会加上新的。上锁的备忘录、图片和附件留在「备忘录」里。
- **连接 AI 应用**：设置 → AI 应用，每个点一下。然后就可以对它们说「把这个命令记到 Jot」「提醒我周五交周报」
  「我今天有什么要做的」。

深浅色外观各选各的浮窗主题（比如浅色用 GitHub、深色用 Dracula），有默认的 macOS 系统蓝、GitHub、One、Dracula、Tokyo
Night、Catppuccin、Gruvbox 和高对比。界面支持简体中文、繁体中文、英文和日文。

## 你的笔记

- 一条笔记就是笔记文件夹里的一个 `.md` 文件，文件名就是标题。打开了 iCloud 云盘时文件夹默认是 `iCloud 云盘/Jot`，
  否则是 `~/Documents/Jot`；可以在设置里改。
- 提醒在笔记里写成普通的时间：`- [ ] 交房租 ⏰ 2026-11-14 09:00`（重复的再加上 `🔁 every month`）；勾选完成的待办会记下日期：`- [x] 交房租 ✅ 2026-11-14`。
- AI 应用新建的笔记开头有 frontmatter 记下是谁写的（`source: claude`）；你自己写的笔记没有。笔记的 emoji 也记在
  frontmatter 里（`icon: "🍜"`）。
- 粘贴或拖进来的图片是笔记文件夹里 `attachments/` 中的文件，笔记里以 `![](attachments/…)` 链接。
- Jot 自己不做同步：把文件夹放进 iCloud 云盘、Dropbox 或 Syncthing 即可。

详见 [docs/storage.md](docs/storage.md)（英文）。

## 隐私

- 笔记是你选的文件夹里的普通文件。Jot 没有账号、没有服务器、不做任何数据统计，也不会把你的笔记发到任何地方。
- 它只在一件事上联网：每 6 小时去 GitHub 看一次有没有新版本，不带任何笔记内容。
- 从「备忘录」导入只在本机读取，而且只在你按下「导入」时才读（macOS 会先征得你同意）。
- 语音输入用的是 Apple 的语音识别，视 Mac 和语言而定，你的声音可能会在 Apple 的服务器上处理。
- 你连接的 AI 应用通过 `jot-mcp` 读取笔记，并按它们各自的规则把读到的内容发给自己的模型服务。
- 笔记文件夹放在 iCloud 云盘、Dropbox 或 Syncthing 里时，由这些服务负责同步，不经过 Jot。

## AI 应用与 MCP

Jot.app 里自带 `jot-mcp`（`Jot.app/Contents/MacOS/jot-mcp`），一个 MCP 服务器，Jot 开不开都能读写笔记文件夹。
设置 → AI 应用会连接这台 Mac 上找到的应用。其他 MCP 应用，复制那一页给出的条目，或者手写：

```json
{
  "mcpServers": {
    "jot": {
      "command": "/Applications/Jot.app/Contents/MacOS/jot-mcp",
      "args": ["--dir", "~/Documents/Jot"]
    }
  }
}
```

| 工具 | 作用 |
|---|---|
| `search_notes(query, limit?)` | 按标题和正文搜索 |
| `read_note(title)` | 读出一条笔记的全文 |
| `recent_notes(limit?)` | 最近修改的笔记 |
| `create_note(title, body)` | 新建笔记，标上应用的名字 |
| `append_note(title, text)` | 往笔记末尾追加 |
| `add_todo(text, due?, note?, repeat?)` | 加一条待办；`due` 是 ISO 本地时间，或 `明天 9点`、`tomorrow 3pm` 这类说法；`repeat` 让它重复 |
| `list_todos(range?)` | 未完成的待办：`overdue`、`today`、`upcoming` 或 `all`（默认今天的和已过期的） |
| `complete_todo(note, text)` | 勾选完成一条待办 |
| `reschedule_todo(note, text, due)` | 改一条待办的提醒时间；`null` 移除提醒 |
| `trash_note(title)` | 把笔记移到废纸篓（需要你允许） |
| `replace_note(title, body)` | 改写整条笔记，改写前的版本留在它的版本历史里（需要你允许） |

移走和改写默认关闭，要在设置 → AI 应用 → 「允许 AI 应用把笔记移到废纸篓和改写笔记」里打开；应用移走的笔记在废纸篓里，
改写前的内容在笔记的版本历史里，都可以找回。没有哪个工具能改锁定的笔记。连接、这个开关和锁定的细节见 [docs/mcp.md](docs/mcp.md) 和
[docs/locks.md](docs/locks.md)（英文）。

## 构建

Jot 用 [NSH](https://github.com/longbridge/nsh) 构建：界面是 TSX，笔记存储、提醒和平台相关的代码是 Rust。
[CONTRIBUTING.md](CONTRIBUTING.md)（英文）讲怎么搭环境和常用命令，[docs/architecture.md](docs/architecture.md) 是代码总览。

## 致谢

主题配色参考以下 VS Code 主题，均为 MIT 许可证：
[GitHub Theme](https://github.com/primer/github-vscode-theme)、
[One Dark Pro](https://github.com/Binaryify/OneDark-Pro) 与 [Atom One Light](https://github.com/akamud/vscode-theme-onelight)、
[Dracula](https://github.com/dracula/visual-studio-code)（浅色版 Alucard 取自
[Dracula 规范](https://github.com/dracula/dracula-theme)）、
[Tokyo Night](https://github.com/enkia/tokyo-night-vscode-theme)、
[Catppuccin](https://github.com/catppuccin/vscode) 和 [Gruvbox](https://github.com/jdinhify/vscode-theme-gruvbox)。
Jot 按笔记浮窗而不是代码编辑器挑选颜色，部分颜色为达到 WCAG AA 对比度做了微调。

## 许可证

[MIT](LICENSE)
