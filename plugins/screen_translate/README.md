# 屏幕查词插件 (`screen_translate_plugin`)

面向 `widget-rs` 的原生屏幕指词翻译小组件（对标 NearWord 的“指哪翻哪、不抢焦点、目标词高亮”体验），采用 **Rust + GPUI + Windows 原生 WinRT OCR** 架构，零模型体积、低常驻内存，适合在游戏、扫描版 PDF、图片文档、客户端软件和视频字幕中即时查词。

## 核心特性

- **目标词屏幕高亮框**：OCR 命中后在原词物理位置上方叠加半透明蓝色高亮框（无焦点且鼠标完全穿透），与查词浮层同生共灭，直观确认识别范围。
- **2x 高清放大 + 对比度增强 OCR**：仅截取光标周围局部区域，先做 2x 双线性放大与 `1.15×` 轻度对比度增强再送入 Windows 原生 WinRT OCR，显著提升小字与深色字幕识别率；中日文单字框自动合并相邻词组。
- **三轨查词，开箱即用**：
  1. **本地离线词典（优先，`< 5ms`）**：支持只读查询 ECDICT SQLite（`stardict` 表），内置不规则动词与规则词形还原。
  2. **免费在线双语快译 + 本地缓存（零配置兜底）**：未配置本地词典时自动判别中↔英快译并写入 `online_cache.db`，查过一次永久毫秒级命中。
  3. **AI 语境精译（可选异步补全）**：复用 `widget_core::http_post`（原生 WinHTTP）调用任意 OpenAI 兼容接口或本地 Ollama，结合 OCR 整行上下文输出精准语境义与整句翻译。
- **不抢焦点的悬浮交互**：采用 `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW` 置顶弹出，不切出游戏或阅读器；同时支持 **`Esc` 关闭、点击外部关闭、鼠标移出延时关闭、Pin 钉住、静默语音朗读、复制单词/释义、生词收藏与 AI 重试**。
- **桌面常驻卡片与生词本**：通过 `WidgetWindow<T>` 挂载桌面（`Win+D` 常驻），支持手动输入查词、历史记录展开语境、生词筛选与独立设置弹窗。

## 识别与翻译技术栈

| 环节 | 采用方案 | 说明 |
| :--- | :--- | :--- |
| **局部截屏** | Win32 GDI `BitBlt` + `CreateDIBSection` | 仅截光标周围区域，零落盘，RAII 自动释放句柄 |
| **文字识别 (OCR)** | Windows 10/11 原生 WinRT `Windows.Media.Ocr.OcrEngine` | 系统内置、离线可用、自带 Word 级 `BoundingRect`，安装包增量 ~0 MB |
| **本地离线词典** | `rusqlite` 只读查询 ECDICT (`dict.db`) | 可选配置，不打包进主程序 |
| **免费在线快译** | `widget_core::http` (WinHTTP) + `online_cache.db` | 自动中↔英互译并附带词性释义，结果本地持久化缓存 |
| **AI 语境精译** | `widget_core::http_post` (WinHTTP) + OpenAI `/chat/completions` | 支持 OpenAI 兼容云端模型或本地 Ollama |
| **单词发音** | Windows 原生 `System.Speech.Synthesis.SpeechSynthesizer` | 点击“读”按钮时后台无窗口静默朗读，闲置 0 内存 |

## 使用方法

1. 在 `widget-rs` 控制面板中开启 **屏幕查词** 插件。
2. 将鼠标悬停在屏幕上任意文字上方，按下全局热键（默认 **`Alt+D`**）：
   - 原词位置出现蓝色高亮框，正下方/正上方就近弹出释义卡片；
   - 按 **`Esc`** 或点击卡片外任意区域即可收起，点击 **钉住** 可锁定卡片对照阅读。
3. 在桌面卡片顶部输入框可直接输入单词回车查词，点击历史条目可展开当时的原句语境。

## 配置与数据目录

数据统一存放在 `widget_core::get_data_dir()/screen_translate/`：

- `history.db`：查词历史与生词星标记录
- `online_cache.db`：在线快译本地持久化缓存
- `dict.db`（可选）：将标准 ECDICT SQLite 词库放到此路径，或在设置弹窗中指定自定义路径即可启用离线秒查

AI 语境精译可在插件设置弹窗中开启，填入 OpenAI 兼容的 `Base URL`、`Model` 与 `API Key`（本地 Ollama 的 `API Key` 可留空），点击 **保存配置** 立即生效。

## 已知系统边界

- **OCR 语言包**：WinRT OCR 依赖 Windows 已安装的语言包。若需识别英文/日文但系统未安装，请前往 **Windows 设置 → 时间和语言 → 语言和区域** 添加对应语言包，随后在插件设置页切换识别语言。
- **全屏游戏**：GDI 局部截屏完整支持无边框窗口化游戏；DirectX 独占全屏可能出现黑屏，建议将游戏显示模式切换为“无边框窗口”。
- **权限隔离 (UIPI)**：若前台窗口以管理员权限运行，普通权限下的全局热键与取词可能被系统拦截，需保持权限一致。
