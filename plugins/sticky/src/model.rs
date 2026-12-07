use gpui::*;
use serde::{Deserialize, Serialize};
use widget_core::AppConfig;

/// 单张便签的数据
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StickyNote {
    pub content: String,
    pub color_index: usize,
    #[serde(default)]
    pub images: Vec<String>,
    /// 便签标题，用于侧边栏 Tab 显示；为空时退回到内容前缀
    #[serde(default)]
    pub title: String,
}

impl StickyNote {
    /// 返回侧边栏 Tab 上显示的短标签文字
    pub fn tab_label(&self, index: usize) -> String {
        if !self.title.is_empty() {
            // 最多取 4 个字符
            self.title.chars().take(4).collect()
        } else {
            let snippet: String = self.content.trim().chars().take(4).collect();
            if snippet.is_empty() {
                format!("#{}", index + 1)
            } else {
                snippet
            }
        }
    }
}

/// 所有便签的持久化数据
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StickyData {
    /// 所有便签列表，至少保证有一张
    pub notes: Vec<StickyNote>,
    /// 当前正在显示的便签索引
    pub current_index: usize,
}

impl Default for StickyData {
    fn default() -> Self {
        Self {
            notes: vec![StickyNote::default()],
            current_index: 0,
        }
    }
}

impl StickyData {
    /// 获取当前便签（不可变引用）
    pub fn current(&self) -> &StickyNote {
        let idx = self.current_index.min(self.notes.len().saturating_sub(1));
        &self.notes[idx]
    }

    /// 获取当前便签（可变引用）
    pub fn current_mut(&mut self) -> &mut StickyNote {
        let idx = self.current_index.min(self.notes.len().saturating_sub(1));
        &mut self.notes[idx]
    }

    /// 新建一张便签，并切换到最后一张
    pub fn new_note(&mut self) {
        let color_index = self.current().color_index; // 继承当前颜色
        self.notes.push(StickyNote {
            color_index,
            ..Default::default()
        });
        self.current_index = self.notes.len() - 1;
    }

    /// 向前翻页（保留备用）
    #[allow(dead_code)]
    pub fn prev(&mut self) {
        if self.current_index > 0 {
            self.current_index -= 1;
        }
    }

    /// 向后翻页（保留备用）
    #[allow(dead_code)]
    pub fn next(&mut self) {
        if self.current_index + 1 < self.notes.len() {
            self.current_index += 1;
        }
    }

    /// 直接切换到指定索引
    pub fn switch_to(&mut self, idx: usize) {
        if idx < self.notes.len() {
            self.current_index = idx;
        }
    }

    /// 拖拽排序：将 from_idx 处的便签移动到 to_idx 位置，current_index 跟随
    pub fn reorder_note(&mut self, from_idx: usize, to_idx: usize) -> bool {
        if from_idx == to_idx || from_idx >= self.notes.len() || to_idx >= self.notes.len() {
            return false;
        }
        let note = self.notes.remove(from_idx);
        let adjusted = if to_idx > from_idx {
            to_idx - 1
        } else {
            to_idx
        };
        self.notes.insert(adjusted, note);
        // 让 current_index 跟随被移动的便签
        if self.current_index == from_idx {
            self.current_index = adjusted;
        }
        true
    }

    /// 删除当前便签（至少保留一张）
    pub fn delete_current(&mut self) {
        if self.notes.len() > 1 {
            self.notes.remove(self.current_index);
            if self.current_index >= self.notes.len() {
                self.current_index = self.notes.len() - 1;
            }
        } else {
            // 只剩一张时清空内容
            self.notes[0] = StickyNote::default();
        }
    }
}

#[allow(dead_code)]
pub struct StickyTheme {
    pub name: &'static str,
    pub bg_hex: u32,
    pub header_hex: u32,
    pub text_hex: u32,
    pub muted_text_hex: u32,
    pub border_hex: u32,
    pub btn_hover_hex: u32,
    /// 是否为深色主题（影响光标与选区颜色）
    pub is_dark: bool,
}

pub const STICKY_THEMES: [StickyTheme; 8] = [
    // 0: 和纸 Ivory
    StickyTheme {
        name: "和纸",
        bg_hex: 0xf4ecd8,
        header_hex: 0xeae0c5,
        text_hex: 0x241f16,
        muted_text_hex: 0x5f533e,
        border_hex: 0xddd0ae,
        btn_hover_hex: 0xdfd3b4,
        is_dark: false,
    },
    // 1: 青瓷 Celadon
    StickyTheme {
        name: "青瓷",
        bg_hex: 0xe5efe7,
        header_hex: 0xd8e7dc,
        text_hex: 0x19281e,
        muted_text_hex: 0x46614f,
        border_hex: 0xc5dacb,
        btn_hover_hex: 0xcadcc8,
        is_dark: false,
    },
    // 2: 樱雾 Sakura
    StickyTheme {
        name: "樱雾",
        bg_hex: 0xf5e7e6,
        header_hex: 0xecd9d8,
        text_hex: 0x2d1b1c,
        muted_text_hex: 0x6b4c4e,
        border_hex: 0xdfc6c5,
        btn_hover_hex: 0xe2ccca,
        is_dark: false,
    },
    // 3: 藤紫 Wisteria
    StickyTheme {
        name: "藤紫",
        bg_hex: 0xece6f6,
        header_hex: 0xe0d8ee,
        text_hex: 0x231c30,
        muted_text_hex: 0x584c6e,
        border_hex: 0xcfc4e3,
        btn_hover_hex: 0xd5c9e8,
        is_dark: false,
    },
    // 4: 晴空 Mist
    StickyTheme {
        name: "晴空",
        bg_hex: 0xe3eef6,
        header_hex: 0xd5e4ef,
        text_hex: 0x182633,
        muted_text_hex: 0x465e73,
        border_hex: 0xc0d5e4,
        btn_hover_hex: 0xc8dae8,
        is_dark: false,
    },
    // 5: 松烟 Slate Ink
    StickyTheme {
        name: "松烟",
        bg_hex: 0x1c2230,
        header_hex: 0x161b26,
        text_hex: 0xedf2f8,
        muted_text_hex: 0x94a3b8,
        border_hex: 0x2b3345,
        btn_hover_hex: 0x283044,
        is_dark: true,
    },
    // 6: 墨蓝 Abyss Ink
    StickyTheme {
        name: "墨蓝",
        bg_hex: 0x121a2b,
        header_hex: 0x0d1422,
        text_hex: 0xedf2f8,
        muted_text_hex: 0x8fa3be,
        border_hex: 0x222e46,
        btn_hover_hex: 0x1b263d,
        is_dark: true,
    },
    // 7: 亚麻 Linen
    StickyTheme {
        name: "亚麻",
        bg_hex: 0xefe9e0,
        header_hex: 0xe4ddd1,
        text_hex: 0x28231c,
        muted_text_hex: 0x61574b,
        border_hex: 0xd4cbbf,
        btn_hover_hex: 0xdad0c3,
        is_dark: false,
    },
];

pub struct StickyModel;

impl StickyModel {
    pub fn load(cx: &mut App) -> StickyData {
        if let Some(cfg) = cx.try_global::<AppConfig>() {
            // 先尝试新格式
            if let Some(data) = cfg.get_plugin_data::<StickyData>("sticky_widget") {
                // 确保至少有一张便签
                if !data.notes.is_empty() {
                    return data;
                }
            }
            // 兼容旧格式（单便签 content 字符串）
            if let Some(content) = cfg.get_plugin_data::<String>("sticky_widget") {
                return StickyData {
                    notes: vec![StickyNote {
                        content,
                        color_index: 0,
                        images: Vec::new(),
                        title: String::new(),
                    }],
                    current_index: 0,
                };
            }
        }
        StickyData::default()
    }

    pub fn save(data: &StickyData, cx: &mut App) {
        cx.update_global::<AppConfig, _>(|config, _| {
            config.set_plugin_data("sticky_widget", data);
        });
        widget_core::save_config_now(cx);
    }
}
