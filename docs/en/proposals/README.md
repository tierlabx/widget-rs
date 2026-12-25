# Plugin Proposals & Incubation System

<p align="center">
  <strong>English</strong> | <a href="../../proposals/README.md">简体中文</a>
</p>

This directory contains functional design specifications, architectural research, and implementation roadmaps for new `widget-rs` plugins and widgets, serving as the central design hub from concept to production.

---

## 1. Proposal Lifecycle

Each new widget or refactoring proposal progresses through the following stages:

```
[ 1. Concept & Draft ] 
       ↓ 
[ 2. RFC & Architecture Review ] 
       ↓ 
[ 3. Core Prototype ] 
       ↓ 
[ 4. Plugin Implementation (in plugins/) ] 
       ↓ 
[ 5. Stable Release ]
```

- **Draft**: Defines motivation, user pain points, interaction models, and planned capabilities.
- **Review / RFC**: Details technical architecture, rendering pipeline, data flows, state machines, and `widget-core` integration contracts.
- **Prototype**: Validates critical feasibility hurdles (e.g. Win32 hooks, GPUI custom paint paths, or shaders) in isolated modules.
- **Implementation**: Formally scaffolds a crate in `plugins/` via `widget-cli` and integrates into the app.
- **Release**: Published in general releases.

---

## 2. Directory Structure Conventions

Each new widget proposal creates an isolated subdirectory under `docs/proposals/<plugin-slug>/` (and mirrored in `docs/en/proposals/<plugin-slug>/`), registered in the index table below.

```text
docs/en/proposals/<plugin-slug>/
├── README.md                          # Overview, positioning, and milestones
├── architecture-and-rendering.md      # UI & GPUI rendering pipeline / animation design
├── core-engine.md                     # Core business engine & protocol integration (if applicable)
└── window-and-integration.md          # Window hosting, persistence, and spec compliance
```

---

## 3. Strict Design Redlines

All proposals must satisfy these non-negotiable architectural constraints:

1. **Desktop Persistence (`Win+D` Resident)**:
   - Must mount to system `Progman` on creation so widgets remain on the desktop when the user invokes `Win+D`.
2. **Standard Container Wrapping**:
   - Must be wrapped inside `widget_core::WidgetWindow<T>`. Never manually implement drag bars or edit borders.
3. **Embedded Settings Standard**:
   - Settings views implement `Plugin::has_settings` + `Plugin::build_settings_view`, reuse `settings_page_header`, `settings_section_header`, `settings_card`, and `settings_row`, and auto-register under Settings -> Widgets in the control panel.
4. **File Length & Performance**:
   - No single `.rs` file may exceed **400 lines**.
   - Must sustain 60Hz/120Hz V-Sync with base memory usage kept within 50MB.
5. **UI Emojis Prohibited**:
   - User-facing widget UIs must not use raw emoji icons; use vector paths or geometric symbols.

---

## 4. Active Proposals

| Proposal ID | Name | Directory Link | Current Phase | Key Highlights |
| :--- | :--- | :--- | :--- | :--- |
| _None currently._ | | | | |

---

## 5. Released Proposals

> Completed and shipped proposals are retained here as Architecture Decision Records (ADRs) for historical context and future maintenance.

| Proposal ID | Name | Directory Link | Current Phase | Key Highlights |
| :--- | :--- | :--- | :--- | :--- |
| **PROP-002** | **Screen Translate Widget** | [screen-translate](../../proposals/screen-translate/README.md) | **Released** | NearWord-inspired global hotkey + high-DPI region capture + native Windows WinRT OCR + word highlight + non-activating floating card |
| **PROP-003** | **Global Theme & Skin System** | [theme-system](../../proposals/theme-system/README.md) | **Released** | 16 built-in skins + true pure-transparent desktop surface (dynamic DWM blur toggle) + dashboard/widget surface split + JS plugin theme passthrough |
| **PROP-004** | **Plugin System V2: Unified Settings Center & JS Sandbox** | [plugin-system-v2](../../proposals/plugin-system-v2/README.md) | **Implemented** | Embedded Settings -> Widgets auto-registration, JS `settings_schema` auto-forms, per-plugin `Policy` sandbox, `get_theme`/`write_config`/`system:stats` SDK, and Dev Link hot reload |
