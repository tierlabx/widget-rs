import { View, div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { get_system_stats, get_theme, read_config } from "widget-rs";

function loadConfig() {
  const defaults = { title: "系统状态", show_uptime: true };
  try {
    const raw = read_config("starter_widget");
    return raw ? { ...defaults, ...JSON.parse(raw) } : defaults;
  } catch (_e) {
    return defaults;
  }
}

export default class StarterWidget extends View {
  init(_props, cx) {
    this.stats = get_system_stats();
    this.timer = cx.timer.every(2000, () => {
      this.stats = get_system_stats();
      cx.notify();
    });
  }

  render(_cx) {
    const cfg = loadConfig();
    const theme = get_theme();
    const isPure = theme.surface_mode === "pure_transparent";
    const bg = isPure ? "#00000000" : `${theme.bg_card}dd`;
    const border = isPure ? "#00000000" : `${theme.border}cc`;
    const stats = this.stats || { cpu_percent: 0, memory_percent: 0, uptime_secs: 0 };
    const hours = Math.floor(stats.uptime_secs / 3600);
    const mins = Math.floor((stats.uptime_secs % 3600) / 60);

    return v_flex()
      .w_full()
      .h_full()
      .p(14)
      .gap(8)
      .justify_between()
      .bg(bg)
      .rounded(theme.radius_card)
      .border(1)
      .border_color(border)
      .child(
        h_flex()
          .w_full()
          .items_center()
          .justify_between()
          .child(div().text_size(12).font_bold().text_color(theme.text_primary).child(cfg.title))
          .child(
            cfg.show_uptime
              ? div().text_size(10).text_color(theme.text_muted).child(`运行 ${hours}h ${mins}m`)
              : div()
          )
      )
      .child(
        h_flex()
          .w_full()
          .gap(12)
          .child(
            v_flex()
              .flex_1()
              .gap(2)
              .child(div().text_size(10).text_color(theme.text_secondary).child("CPU"))
              .child(div().text_size(18).font_bold().text_color(theme.accent).child(`${stats.cpu_percent.toFixed(1)}%`))
          )
          .child(
            v_flex()
              .flex_1()
              .gap(2)
              .child(div().text_size(10).text_color(theme.text_secondary).child("内存"))
              .child(div().text_size(18).font_bold().text_color(theme.text_primary).child(`${stats.memory_percent.toFixed(0)}%`))
          )
      );
  }
}
