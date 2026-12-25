declare module "widget-rs" {
  export interface WidgetThemeSnapshot {
    skin_id: string;
    is_dark: boolean;
    surface_mode: "solid" | "blurred" | "pure_transparent";
    bg_base: string;
    bg_card: string;
    border: string;
    accent: string;
    text_primary: string;
    text_secondary: string;
    text_muted: string;
    radius_card: number;
    radius_control: number;
    font_family: string;
  }

  export interface SystemStatsSnapshot {
    cpu_percent: number;
    memory_used_mb: number;
    memory_total_mb: number;
    memory_percent: number;
    uptime_secs: number;
  }

  /** 基础宿主信息（无需权限） */
  export function version(): string;
  export function app_name(): string;

  /** 获取当前小组件语义色板（联动 16 套皮肤与纯透明浮空态） */
  export function get_theme(): WidgetThemeSnapshot;

  /** 当前插件私有 config.json 读写（防路径穿越、限制 256 KB、原子替换写盘） */
  export function read_config(plugin_id?: string): string;
  export function write_config(arg0: string, arg1?: string): boolean;

  /** 受控桌面能力（需在 manifest.json permissions 显式声明） */
  export function open_url(url: string): boolean; // 需 "desktop:open_url"，仅允许 http/https
  export function write_clipboard(text: string): boolean; // 需 "desktop:clipboard_write"
  export function notify(title: string, body: string): boolean; // 需 "desktop:notify"
  export function get_system_stats(): SystemStatsSnapshot | null; // 需 "system:stats"
}
