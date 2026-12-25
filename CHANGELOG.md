# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]
## [0.17.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.17.0) - 2026-12-25

### Added

- 支持多引擎 OCR 切换、UIA 取词、离线词典管理、Anki 导出并优化高亮与浮层排版

## [0.16.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.16.0) - 2026-12-25

### Added

- implement PROP-004 plugin system v2 unified settings and JS sandbox

## [0.15.2](https://github.com/tierlabx/widget-rs/releases/tag/v0.15.2) - 2026-12-22

### Fixed

- 修复了这个 Z-order 严重 Bug，原因来自此前引入的前台切换下沉逻辑（zorder.rs）和桌面宿主锚点逻辑中的三个 Win32 底层缺陷

## [0.15.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.15.1) - 2026-12-21

### Fixed

- 修复切换外观桌面小组件实时刷新、Z序隐身窗口过滤、OCR测试与多屏DPI拓扑布局

## [0.15.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.15.0) - 2026-12-20

### Added

- 新用户首次启动默认关闭所有小组件仅打开控制面板

### Fixed

- 引入前台切换事件钩子根治非置顶小组件Z序遮挡并修复外观页滚动与主题同步
- 修复非置顶小组件Z序遮挡与屏幕查词代理/OCR识别问题

## [0.14.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.14.0) - 2026-12-18

### Added

- 升级主题圆角字体与氛围装饰并支持便签待办标签随色
- 实现全局主题皮肤系统并修复设置页默认入口

## [0.13.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.13.0) - 2026-12-17

### Added

- add screen pointer OCR translate plugin

### Fixed

- 新提安及功能
- 增加主题提案

## [0.12.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.12.1) - 2026-12-08

### Fixed

- 全面优化常驻内存回收、网络栈及 UI 与插件渲染性能
- 更换截图
- 崩溃bug回复

## [0.12.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.12.0) - 2026-12-07

### Added

- 完成在线插件市场全生命周期与自动质检体系

## [0.11.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.11.0) - 2026-12-07

### Added

- 升级 Abyss Glass 2.2 晶莹玻璃与外置耳签、接入高德免Key天气并修复专注尺寸持久化

## [0.10.6](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.6) - 2026-12-02

### Fixed

- 升级核心依赖、优化运行性能与按需窗口常驻内存

## [0.10.5](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.5) - 2026-11-27

### Fixed

- 修复 Win+D 后小组件被桌面遮挡的回归问题并补充防回归测试
- 遗漏提交
- 优化便签与待办内存占用并修复侧边栏 Tab 滚动问题

## [0.10.4](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.4) - 2026-09-24

### Fixed

- 修复JS扩展小组件打包后图标丢失问题并补充类型声明
- 修复软件更新重启后小部件变成卸载状态的问题
- 修复代办回车添加多个bug

## [0.10.3](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.3) - 2026-09-23

### Fixed

- 将更新弹窗重构为独立窗口解决静默启动不可见问题

## [0.10.2](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.2) - 2026-09-23

### Fixed

- 优化多显示器自适应与 GPUI DisplayId 目标屏幕定位

## [0.10.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.1) - 2026-09-15

### Fixed

- 修复静止内存持续泄漏并实现 JS 脚本引擎按需懒加载

## [0.10.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.10.0) - 2026-09-15

### Added

- add 3-day weather forecast, full-color icons and animated dashboard
- replace system status badge with gpui-fps monitor in sidebar
- add gpui-fps monitor to dashboard with default enable

### Fixed

- optimize fps monitor overhead and disable heavy resource polling
- 修复穿透没立即生效问题

## [0.9.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.9.0) - 2026-09-14

### Added

- add visual animation feedback on item click
- 接入官方 gpui-shell 脚本引擎并支持 ES Module 小组件开发
- 实现包括显现、运行和声明式 UI 模型在内的 JS 插件基础设施
- 集成 GPUI Shell 架构与 JavaScript 扩展插件系统

### Fixed

- resolve garbled text when adding folders with Chinese characters
- 修复侧边栏标签绝对定位导致的留白过大与内容窗口尺寸失衡问题
- 修复控制面板与小组件关闭失效及小部件库布局溢出问题

## [0.8.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.8.1) - 2026-09-10

### Added

- 优化侧边栏标签交互与布局（自适应宽度/拖拽排序/向左浮动延伸）
- implement sticky note widget with pagination, theme support, and image drag-and-drop capability

### Fixed

- 增加复制按钮
- 待办优化
- 允许拖拽排序待办

### Changed

- 将 src 平铺结构重构为 model/ui/settings/tests 子模块

## [0.8.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.8.0) - 2026-09-04

### Added

- 升级至 gpui-kit 0.6.0 生态系统

### Fixed

- 修复透明背景bug

## [0.7.8](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.8) - 2026-09-04

### Fixed

- 修复小组件置顶失效及无法立即升至顶层的问题
- 修复同宿主窗口Z序联动导致聚焦不独立

## [0.7.7](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.7) - 2026-09-03

### Added

- 添加 Fences 插件的初始结构，包含 URL 书签模态框和系统实用工具

## [0.7.6](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.6) - 2026-09-03

### Added

- 添加 Fences 插件的初始结构，包含 URL 书签模态框和系统实用工具

## [0.7.6](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.6) - 2026-09-02

### Fixed

- 修复便签bug

## [0.7.5](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.5) - 2026-09-02

### Added

- 控制面板小部件库页面美化与原生入场动效支持

## [0.7.4](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.4) - 2026-09-02

### Added

- 实现独立 Updater Helper 架构与免安装无缝重启更新
- 待办事项设置面板增加保存并关闭按钮与发送测试通知功能

### Fixed

- 系统通知支持应用Logo与待办设置修改实时同步至桌面组件
- 注册 Windows 原生 AUMID 消除系统通知显示为 PowerShell 的问题
- 精简 SQLite 缓存参数与优化桌面整理图标容量管理
- 修复内存剧烈抖动与小部件库无法获取安装的缺陷

## [0.7.3](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.3) - 2026-09-01

### Added

- 抽象通用设置弹窗组件、重构待办与休息提醒设置并修复Win+D桌面常驻与取消置顶逻辑

## [0.7.2](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.2) - 2026-09-01

### Added

- 程序栏目添加文件对话框默认定位到开始菜单目录
- 增加静默启动设置功能并优化启动无闪烁隐藏逻辑
- 设置菜单支持实时栏目搜索与平滑折叠展开动画
- 控制面板新增运行日志栏目支持快速打开并清理关于页面冗余更新卡片
- 增加崩溃日志捕获与本地持久化记录机制

### Fixed

- 修复待办项内容过多时右侧操作按钮被挤出的布局问题
- 优化 fences 文件名悬浮完整显示与 todo 标签对比度颜色
- 修复点击打开文件夹或程序导致的应用崩溃

### Changed

- 将配置持久化从 JSON 文件迁移至 SQLite 数据库

## [0.7.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.1) - 2026-08-31

### Added

- 支持手风琴平滑折叠动画、文件类型识别及原生应用图标提取渲染

## [0.7.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.7.0) - 2026-08-31

### Added

- 支持启动自动检查更新、分块下载进度反馈、更新弹窗并重构设置页面布局

### Fixed

- 修复fences 组件终端bug

## [0.6.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.6.1) - 2026-08-31

### Fixed

- 优化自适应心跳机制降低能耗，重构模块化架构并补充单元测试

## [0.6.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.6.0) - 2026-08-31

### Added

- 优化多屏显示准确度、无缝边缘吸附与网格相同高度自动对齐
- 支持卡片拖拽排序、紧凑化布局及悬停显示关闭按钮
- 添加分类标签编辑与删除功能并完成模块化重构

### Fixed

- 修复多屏DPI副屏窗口反复放大Bug并实现Stretchly展开高度自适应
- 修复系统托盘切换控制面板失效问题并支持双击与状态动态同步
- fences 高度适应修复
- 在 release 发布流程中自动刷新 Cargo.lock 并纳入版本提交，杜绝遗漏

## [0.5.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.5.0) - 2026-08-28

### Added

- 将分类标签重构为左侧纵向突出吸附 Tab 侧边栏，支持胶囊状态高亮与一键添加标签
- 推出精准定时与周期循环提醒引擎，新增横向分类标签导航与聚焦过滤
- 支持项目管理甘特色系，待办列表与通知提醒新增移入展开更多详情面板
- 重构为程序、文件夹、文件三栏可折叠桌面收纳盒架构，支持智能拖拽归类与独立快速添加
- 默认内容清空为纯净初始态，并全面支持桌面文件/文件夹拖拽收纳与新分类创建
- 桌面小组件全面升级，新增 Fences 收纳、Sticky 多便签、Todo 悬浮胶囊及透明白底修复

### Fixed

- 移除默认写死的示例待办，初始状态干净清爽并增加空状态提示
- 在删除按钮的 on_mouse_down 与 on_click 均添加 stop_propagation，彻底阻断事件冒泡打开文件
- 优化条目卡片删除按钮视觉显色，并将启动触发区与删除操作彻底解耦，防止误触打开
- 修复便签输入文字颜色为深墨水黑，并移除右上角冗余的文件按钮（支持直接拖拽图片）
- 切换为深色模式全局主题，解决 Input 输入框文字在深色背景下呈黑色看不见的问题

### Changed

- remove legacy design and architecture generation scripts

## [0.4.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.4.1) - 2026-08-13

### Fixed

- lock
- 修复 BreakOverlay 监听全局状态时的严重内存泄漏

## [0.4.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.4.0) - 2026-08-13

### Added

- 增加允许跳过和推迟的设置项
- add pre-commit git hook for automated code checks

### Fixed

- 彻底修复多屏幕下休息遮罩在边缘的几像素漏光缝隙
- 修复跨分辨率和缩放显示器切换时的窗口大小恢复与主屏幕识别
- 修复没设置置顶，还经常压不下去的问题

### Changed

- 重构底层应用架构并按功能域拆分目录结构

## [0.3.2](https://github.com/tierlabx/widget-rs/releases/tag/v0.3.2) - 2026-08-12

### Fixed

- 修复便签md预览模式下无法滚动的bug

## [0.3.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.3.1) - 2026-08-12

### Fixed

- skip destination folder selection dialog on upgrade

## [0.3.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.3.0) - 2026-08-12

### Added

- 增加自动更新功能

### Changed

- 重构控制面板布局

## [0.2.2](https://github.com/tierlabx/widget-rs/releases/tag/v0.2.2) - 2026-08-12

### Fixed

- use repeated -f flag for cargo-packager multi-format args

### Changed

- 窗口能力封装，消除样板代码

## [0.2.2](https://github.com/tierlabx/widget-rs/releases/tag/v0.2.2) - 2026-08-12

### Fixed

- use repeated -f flag for cargo-packager multi-format args

### Changed

- 窗口能力封装，消除样板代码

## [0.2.1](https://github.com/tierlabx/widget-rs/releases/tag/v0.2.1) - 2026-08-07

### Fixed

- 修复action 发布

## [0.2.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.2.0) - 2026-08-07

### Added

- implement automated release management tools for version bumping, CHANGELOG generation, and Cargo.toml updates
- 修复窗口漂移
- add stretchly plugin with full-screen break overlay and native window hook support

### Fixed

- ci 发布工具
- 修复多屏，及内存优化
- 修复内存泄漏问题
- 修复stretchly 遮罩问题
- 修复便签主题

### Changed

- remove dist-workspace.toml and update contribution guidelines


## [0.1.0](https://github.com/tierlabx/widget-rs/releases/tag/v0.1.0) - 2026-07-31

### Added

- 小组件持久化
- 自动重新聚焦了一次,系统托盘切换显示隐藏
- 数据持久化

### Fixed

- 修复fmt错误
- 修复release
- 修复顶部缩放问题
- 修复鼠标穿透，等问题
- 修复开机启动功能bug
- 修复启动项问题
- 修改设置
- 小部件设备修改
- 修复位置像素偏移
- 完成排版时保存
- 优化logo
- 防止win+d最下化组件
- 增加打包脚本
- 修复warning
- 实现大部分功能
- 增加编辑模式
- 更新目录结构

### Other

- release v0.1.0
- 更新文档，规则，修复warning
- 增加注释
