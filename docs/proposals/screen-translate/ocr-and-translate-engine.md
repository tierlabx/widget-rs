# OCR 识别与双轨翻译引擎设计

本文档详细定义 `PROP-002`（`screen_translate`）从“按下热键”到“输出释义”的后端核心流水线、数据结构、算法边界与内存控制策略。

---

## 1. 端到端查词流水线

```text
[全局热键触发 (Alt+D)]
        │
        ▼
1. 采集上下文 (主控后台线程, < 1ms)
   - GetCursorPos() -> 光标物理坐标 (cx, cy)
   - GetForegroundWindow() -> 来源窗口标题 / 进程名
   - widget_core::monitor::enumerate_monitors() -> 所在显示器与 DPI scale
        │
        ▼
2. 局部内存截屏 (GDI BitBlt, ~1-4ms)
   - 以 (cx, cy) 为中心计算物理裁切框 (默认逻辑 640x180 * scale)
   - 边界裁切至当前显示器物理矩形内 (clamp)
   - 输出 BGRA32 内存缓冲 (无临时文件落盘)
        │
        ▼
3. 端侧 WinRT OCR + 单词命中 (~15-60ms)
   - BGRA32 -> SoftwareBitmap -> OcrEngine::RecognizeAsync
   - 遍历 OcrLine / OcrWord，转换 BoundingRect 为屏幕物理坐标
   - 命中光标正下方单词 target_word + 提取整行 context_line
        │
        ├──(并行路径 A, < 10ms)──▶ 4A. 本地 SQLite 离线词库 (ECDICT)
        │                              -> 立刻更新 Overlay 显示音标与基础释义
        │
        └──(并行路径 B, 异步)────▶ 4B. WinHTTP AI Context / 在线翻译
                                       -> 结合 {target_word, context_line}
                                       -> 返回语境解释并增量刷新 Overlay
        │
        ▼
5. 记录历史与内存回收
   - 写入本地历史 SQLite（仅存文本与元数据，V1 不存截图）
   - 释放截屏缓冲与 SoftwareBitmap；浮层关闭后触发 trim_process_memory()
```

---

## 2. 全局热键与多屏高 DPI 坐标换算

### 2.1 全局热键监听
- 在专用轻量后台线程中创建消息循环，使用 `windows-sys` 的 `RegisterHotKey` / `UnregisterHotKey`（无需额外引入低级键盘钩子 `WH_KEYBOARD_LL`，避免杀软误报与输入卡顿）。
- 线程通过 `std::sync::mpsc` 或原子事件将触发请求投递给插件的查词调度器；`on_unload` 或修改热键时向该线程发送 `WM_QUIT` / 重注册消息，确保零资源泄漏。
- **防抖与重入保护**：若上一次查词仍在进行中，记录递增的 `lookup_seq: u64`，旧请求的异步翻译回调在写回 UI 前校验 `seq == current_seq`，丢弃过期结果。

### 2.2 物理像素与逻辑像素统一
`widget-rs` 已经在 `crates/core/src/monitor/` 中维护了显示器物理边界与缩放比，查词链路严格遵循以下口径：
- **截屏与 OCR 内部一律使用物理像素**：
  - `GetCursorPos` 返回物理坐标 `(cx, cy)`；
  - 截屏逻辑框默认 `640 x 180`，按目标显示器 `scale` 换算为物理尺寸 `(w_phys, h_phys)`；
  - 裁切矩形 `capture_rect` 以 `(cx, cy)` 为中心并 clamp 到目标显示器物理 `bounds` 内，记录光标在裁切图内的相对偏移 `(local_x, local_y) = (cx - capture_rect.left, cy - capture_rect.top)`。
- **GPUI 浮层定位使用物理锚点 + 显示器工作区回弹**：
  - 命中单词的 `BoundingRect` 加上 `(capture_rect.left, capture_rect.top)` 即得该词的精确屏幕物理框，传给 Overlay 进行边缘防溢出定位。

---

## 3. 局部截屏层 (`capture.rs`)

### 3.1 V1 实现：GDI `BitBlt` 局部捕获
- 仅截取光标周围一小块（例如 `125%` DPI 下约 `800x225` 像素，约 `700KB` BGRA 缓冲），而非整屏（4K 全屏单帧高达 `33MB`），内存峰值与拷贝耗时降低 **40 倍以上**。
- 使用 `GetDC(NULL)` → `CreateCompatibleDC` → `CreateDIBSection`（32-bit top-down BGRA，`biHeight = -height`）→ `BitBlt(..., SRCCOPY)`，完成后在 `Drop` guard 中严格释放 `HBITMAP` / `HDC`。
- **已知边界说明**：GDI `BitBlt` 可正常截取桌面应用、浏览器、PDF 阅读器及绝大多数“无边框窗口化”游戏；对传统 DirectX 独占全屏（Exclusive Fullscreen）可能出现黑屏，在文档与设置页中明确提示切换无边框窗口化，V2 视需求评估 Windows Graphics Capture (WGC)。

---

## 4. 端侧 OCR 与光标命中算法 (`ocr.rs`)

### 4.1 为什么 V1 选 Windows 原生 WinRT OCR
| 维度 | WinRT `Windows.Media.Ocr`（V1 方案） | 内嵌 `ort` + PaddleOCR | 外部 Sidecar 进程（V2 可选） |
| :--- | :--- | :--- | :--- |
| 安装包增量 | **~0 MB**（系统内置） | +40 ~ 100 MB | 主包 +0 MB（按需下载） |
| 宿主常驻内存影响 | **< 5 MB**（按需调用可回收） | +150 ~ 400 MB（击穿 50MB 红线） | 0 MB（空闲 30s 自动退出） |
| 离线可用性 | 完全离线 | 完全离线 | 完全离线 |
| 词框精度 | 原生 `OcrWord.BoundingRect` | 高（需自行后处理切词） | 高（适合游戏艺术字） |
| 语言支持 | 依赖 Windows 已安装语言包 | 随模型打包 | 随模型打包 |

> 结论：V1 仅实现 `WinRtOcrEngine`；通过抽象 `pub trait OcrBackend: Send + Sync` 预留 `SidecarOcrEngine` 扩展点，严禁将 ONNX Runtime 直接静态链接进 `widget-rs` 主二进制。

### 4.2 `windows` Crate 最小化依赖约束
- 仅在 `plugins/screen_translate/Cargo.toml` 中引入 `windows` crate，且只开启最小必要特性：
  `Media_Ocr`、`Graphics_Imaging`、`Storage_Streams`、`Globalization`、`Foundation_Collections`。
- 启动或打开设置页时调用 `OcrEngine::AvailableRecognizerLanguages()` 缓存已安装语言列表；若用户选择英文/日文但系统未安装对应语言包，给出可操作的系统设置引导提示，不静默失败。

### 4.3 光标命中取词算法
WinRT OCR 对英语按空格输出 `OcrWord`，对中日文可能按单字或短词输出，算法按以下 3 步处理：

1. **精确包含命中**：在所有 `OcrLine` 的 `OcrWord` 中，查找 `BoundingRect` 包含光标相对点 `(local_x, local_y)` 的词（对框四周放宽 `2px` 容差）。
2. **最近邻回退**：若光标落在词间距或略偏上/下，计算 `(local_x, local_y)` 到每个词框的矩形外欧氏距离，取最小距离词；若最小距离超过阈值（逻辑 `24px * scale`），则判定“光标处无文字”，提示未识别到文本。
3. **词形清洗与上下文提取**：
   - 剥离首尾标点（如 `.,!?;:"'()[]`），保留内部连字符/撇号（如 `state-of-the-art`、`don't`）；
   - 若命中结果处于中文/日文整句中且单字框过短，可向左右相邻词框合并上下文片段供 AI 语境解析；
   - 将命中词所属 `OcrLine` 的完整文本作为 `context_line` 一并输出。

---

## 5. 双轨翻译与词典层 (`translator.rs`)

### 5.1 统一数据模型
```rust
pub struct LookupQuery {
    pub seq: u64,
    pub word: String,
    pub context_line: String,
    pub source_app: String,
    pub anchor_phys_rect: widget_core::Rect,
}

pub struct DictEntry {
    pub word: String,
    pub phonetic: Option<String>,
    pub translation: String,
    pub definition: Option<String>,
}

pub struct ContextExplain {
    pub meaning_in_context: String,
    pub line_translation: Option<String>,
    pub provider_name: String,
}
```

### 5.2 本地离线词典（快速路径）
- 使用 `rusqlite` 只读模式打开本地词库文件（存放于 `widget_core::get_data_dir()/screen_translate/dict.db`，由用户通过设置页一键下载或导入标准 ECDICT SQLite，不打包进主安装包）。
- 查询逻辑：原词精确匹配 → 小写匹配 → 简单词形还原回退（去 `s/es/ed/ing` 查词根），单次查询耗时 `< 5ms`。

### 5.3 AI Context / 在线翻译（异步补全路径）
- **网络栈复用**：严格复用 `widget_core::http`（基于 WinHTTP），**不引入 `reqwest` 或 `tokio` 运行时**，避免增加二进制体积和常驻线程。
- **能力补齐评估**：当前 `crates/core/src/http.rs` 已封装 GET/下载与超时管理；实施阶段需在 `widget_core::http` 补充一个轻量的 `post_json(url, headers, body, timeouts)` 同步辅助函数（放入后台线程池 `std::thread` 或 `cx.background_executor()` 调用），同时惠及其他需要 POST 的插件。
- **Prompt 约束**：要求模型返回精简结构化 JSON（`{"meaning": "词在当前句中的准确释义", "sentence": "整句自然翻译"}`），限制最大输出 token（如 `256`），保证响应快、浮层不冗长。
- **凭据安全**：API Key 存储在本地插件配置中，UI 展示时做掩码脱敏，绝不写入崩溃日志或普通调试日志。

---

## 6. 内存控制与防泄漏设计

- **零常驻大图**：截屏缓冲与 `SoftwareBitmap` 严格限定在单次查词作用域内，OCR 完成后立即 drop。
- **延迟初始化**：`OcrEngine` 与本地词库 `Connection` 仅在首次触发查词时初始化；浮层关闭超过 60 秒后可释放词库连接缓存并调用 `widget_core::trim_process_memory()`。
- **历史存储克制**：历史记录仅存 `word`、`context_line`、`summary`、`source_app`、`created_at` 与 `starred` 标记，V1 不保存截图缩略图，避免 SQLite 体积和读取内存膨胀。
