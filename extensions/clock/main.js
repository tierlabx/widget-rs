import { View, div, image } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { get_theme, read_config } from "widget-rs";

/**
 * 根据高德天气代码或中文描述匹配对应的图标文件路径
 * @param {string} code
 * @param {string} text
 * @returns {string}
 */
function getWeatherIconPath(code, text = "") {
  const c = String(code || "").trim();
  const desc = String(text || "").trim();

  // 优先匹配复合天气（多云/少云/晴间多云）
  if (c === "01" || desc.includes("多云") || desc.includes("少云")) return "icons/partly-cloudy.png";
  if (c === "00" || desc === "晴") return "icons/sunny.png";
  if (c === "02" || desc.includes("阴")) return "icons/cloudy.png";
  if (c === "04" || c === "05" || desc.includes("雷")) return "icons/thunder.png";
  if (desc.includes("雪") || desc.includes("冰雹") || desc.includes("冻")) return "icons/snowy.png";
  if (desc.includes("雨")) return "icons/rainy.png";
  if (/雾|霾|风|沙|尘/.test(desc)) return "icons/fog.png";
  return "icons/partly-cloudy.png";
}

/**
 * 读取时钟天气配置（免 API Key，支持手动指定城市名 / 6位 adcode / auto）
 */
function loadWeatherConfig() {
  const defaults = {
    location: "auto",
    updateIntervalMs: 20 * 60 * 1000,
  };

  try {
    const raw = read_config("clock");
    if (raw && raw.trim() !== "" && raw !== "{}") {
      /** @type {any} */
      const userConfig = JSON.parse(raw);
      const merged = { ...defaults, ...userConfig };
      const interval = Number(merged.updateIntervalMs);
      merged.updateIntervalMs = Number.isFinite(interval) && interval >= 60000 ? interval : defaults.updateIntervalMs;
      return merged;
    }
  } catch (err) {
    console.error("[时钟插件] 读取外部配置失败:", err);
  }
  return defaults;
}

/**
 * 时钟与高德免 Key 天气扩展小组件 (Abyss Glass 2.2)
 */
export default class Clock extends View {
  init(_props, cx) {
    this.config = loadWeatherConfig();
    this.lastConfigKey = `${this.config.location}|${this.config.updateIntervalMs}`;
    this.hours = "--";
    this.minutes = "--";
    this.seconds = "00s";
    this.ampm = "AM";
    this.colonVisible = true;
    this.weekday = "周--";
    this.monthDay = "--/--";
    this.weather = "获取天气中...";
    this.weatherIcon = "";
    this.tempRange = "";
    this.forecast = [];
    this.isRefreshing = false;
    /** @type {{ key: string, adcode: string, city: string } | null} */
    this.resolvedLocation = null;

    this.updateTime();

    this.timer = cx.timer.every(1000, () => {
      if (this.updateTime()) {
        cx.notify();
      }
    });

    cx.spawn(async (taskCx) => {
      await this.updateWeather();
      taskCx.notify();
    });

    this.weatherTimer = cx.timer.every(this.config.updateIntervalMs || 1200000, (timerCx) => {
      timerCx.spawn(async (taskCx) => {
        await this.updateWeather();
        taskCx.notify();
      });
    });
  }

  updateTime() {
    const now = new Date();
    const pad = (n) => String(n).padStart(2, "0");
    const h = now.getHours();
    const nextHours = pad(h);
    const nextMinutes = pad(now.getMinutes());
    const nextSeconds = `${pad(now.getSeconds())}s`;
    const nextAmpm = h >= 12 ? "PM" : "AM";
    const nextColonVisible = now.getSeconds() % 2 === 0;

    const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    const nextWeekday = weekdays[now.getDay()];
    const nextMonthDay = `${pad(now.getMonth() + 1)}/${pad(now.getDate())}`;

    const changed =
      this.hours !== nextHours ||
      this.minutes !== nextMinutes ||
      this.seconds !== nextSeconds ||
      this.ampm !== nextAmpm ||
      this.colonVisible !== nextColonVisible ||
      this.weekday !== nextWeekday ||
      this.monthDay !== nextMonthDay;

    this.hours = nextHours;
    this.minutes = nextMinutes;
    this.seconds = nextSeconds;
    this.ampm = nextAmpm;
    this.colonVisible = nextColonVisible;
    this.weekday = nextWeekday;
    this.monthDay = nextMonthDay;
    return changed;
  }

  /**
   * 规范化城市名用于匹配高德行政区划映射表
   * @param {string} name
   * @returns {string}
   */
  normalizeCityName(name) {
    return String(name || "")
      .trim()
      .replace(/(特别行政区|自治州|地区|市|区|县)$/u, "");
  }

  /**
   * 临时加载高德全量城市编码表（仅按需解析单城市后即释放，不在实例内常驻保留）
   */
  async loadCityList() {
    const codeToName = {
      "110000": "北京",
      "310000": "上海",
      "120000": "天津",
      "500000": "重庆",
    };
    const nameToCode = {
      "北京": "110000",
      "上海": "310000",
      "天津": "120000",
      "重庆": "500000",
    };

    try {
      const res = await fetch("https://www.amap.com/service/cityList?version=2020");
      if (res && res.ok) {
        /** @type {any} */
        const json = await res.json();
        const byLetter = json?.data?.cityByLetter || {};
        for (const list of Object.values(byLetter)) {
          if (!Array.isArray(list)) continue;
          for (const item of list) {
            if (!item || !item.adcode || !item.name) continue;
            const code = String(item.adcode).trim();
            const rawName = String(item.name).trim();
            const norm = this.normalizeCityName(rawName);
            codeToName[code] = norm || rawName;
            nameToCode[rawName] = code;
            if (norm) nameToCode[norm] = code;
          }
        }
      }
    } catch (err) {
      console.error("[时钟插件] 加载高德城市表失败:", err);
    }
    return { codeToName, nameToCode };
  }

  /**
   * 通过国内 IP 定位优先解析当前城市 adcode（提取纯 ASCII 数字避免 GBK 乱码）
   */
  async detectAutoAdcode(cityMap) {
    // 1. 首选国内 PConline IP 定位，直接返回标准 6 位行政区划 code
    try {
      const res = await fetch("https://whois.pconline.com.cn/ipJson.jsp?json=true");
      if (res && res.ok) {
        const raw = await res.text();
        const cityMatch = raw.match(/"cityCode"\s*:\s*"(\d{6})"/);
        const proMatch = raw.match(/"proCode"\s*:\s*"(\d{6})"/);
        const adcode = (cityMatch && cityMatch[1] !== "000000" ? cityMatch[1] : null)
          || (proMatch && proMatch[1] !== "000000" ? proMatch[1] : null);
        if (adcode) {
          return { adcode, city: cityMap.codeToName[adcode] || "" };
        }
      }
    } catch (_e) {
      // 回退至国际 GeoIP 接口
    }

    // 2. 备选 GeoIP 定位接口，匹配中文城市名
    const fallbacks = [
      { url: "http://ip-api.com/json/?lang=zh-CN", pick: (d) => d?.status === "success" ? d.city || d.regionName : "" },
      { url: "https://ipwho.is/", pick: (d) => d?.success ? d.city : "" },
      { url: "https://api.ip.sb/geoip", pick: (d) => d?.city || "" },
    ];
    for (const { url, pick } of fallbacks) {
      try {
        const res = await fetch(url);
        if (res && res.ok) {
          /** @type {any} */
          const data = await res.json();
          const rawCity = String(pick(data) || "").trim();
          const norm = this.normalizeCityName(rawCity);
          const matchedCode = cityMap.nameToCode[rawCity] || cityMap.nameToCode[norm];
          if (matchedCode) {
            return { adcode: matchedCode, city: cityMap.codeToName[matchedCode] || norm };
          }
        }
      } catch (_e) {
        // 尝试下一个
      }
    }

    return { adcode: "110000", city: "北京" };
  }

  /**
   * 将配置项 location 解析为 { adcode, city }（按配置值缓存单城市结果，释放全量城市表）
   */
  async resolveTargetLocation(location) {
    const raw = String(location || "auto").trim();
    const cacheKey = raw === "" ? "auto" : raw.toLowerCase();
    if (this.resolvedLocation && this.resolvedLocation.key === cacheKey) {
      return {
        adcode: this.resolvedLocation.adcode,
        city: this.resolvedLocation.city,
      };
    }

    const cityMap = await this.loadCityList();
    let resolved;

    if (/^\d{6}$/.test(raw)) {
      resolved = { adcode: raw, city: cityMap.codeToName[raw] || "" };
    } else if (raw !== "" && cacheKey !== "auto") {
      const norm = this.normalizeCityName(raw);
      const matched = cityMap.nameToCode[raw] || cityMap.nameToCode[norm];
      if (matched) {
        resolved = { adcode: matched, city: cityMap.codeToName[matched] || norm };
      } else {
        resolved = await this.detectAutoAdcode(cityMap);
      }
    } else {
      resolved = await this.detectAutoAdcode(cityMap);
    }

    this.resolvedLocation = { key: cacheKey, ...resolved };
    return resolved;
  }

  /**
   * 异步调用高德免 Key 免费天气接口，解析实时天气与多天预报
   */
  async updateWeather() {
    this.config = loadWeatherConfig();

    try {
      const target = await this.resolveTargetLocation(this.config.location);
      const weatherUrl = `https://www.amap.com/service/weather?adcode=${encodeURIComponent(target.adcode)}`;
      const res = await fetch(weatherUrl);
      if (!res || !res.ok) {
        throw new Error(`HTTP ${res ? res.status : "ERR"}`);
      }

      /** @type {any} */
      const json = await res.json();
      const days = json?.data?.data;
      if (json?.status !== "1" || !Array.isArray(days) || days.length === 0) {
        throw new Error(json?.data?.message || "天气数据为空");
      }

      const today = days[0];
      const live = today?.live;
      if (live && live.weather_name) {
        const cityPrefix = target.city ? `${target.city} ` : "";
        const tempStr = live.temperature !== undefined && live.temperature !== "" ? ` ${live.temperature}°C` : "";
        this.weather = `${cityPrefix}${live.weather_name}${tempStr}`;
        this.weatherIcon = getWeatherIconPath(live.weather_code, live.weather_name);
      } else {
        this.weather = target.city ? `${target.city} 暂无实况` : "暂无天气数据";
        this.weatherIcon = "";
      }

      const labels = ["今天", "明天", "后天"];
      const parsedForecast = [];
      for (let i = 0; i < Math.min(days.length, 3); i++) {
        const dayObj = days[i];
        const fList = Array.isArray(dayObj?.forecast_data) ? dayObj.forecast_data : [];
        const dayPart = fList.find((item) => item?.daynight === 0) || fList[0];
        if (!dayPart) continue;
        parsedForecast.push({
          label: labels[i] || String(dayObj.forecast_date || "").slice(5),
          text: dayPart.weather_name || "",
          tempMin: `${dayPart.min_temp}°`,
          tempMax: `${dayPart.max_temp}°`,
          icon: getWeatherIconPath(dayPart.weather_code, dayPart.weather_name),
        });
      }

      if (parsedForecast.length > 0) {
        this.forecast = parsedForecast;
        this.tempRange = `${parsedForecast[0].tempMin}~${parsedForecast[0].tempMax}`;
      }
    } catch (err) {
      console.error("[时钟插件] 获取高德天气失败:", err);
      const errMsg = err instanceof Error ? err.message : String(err || "获取失败");
      this.weather = errMsg.length > 12 ? errMsg.slice(0, 12) : errMsg;
      this.weatherIcon = "";
    } finally {
      this.isRefreshing = false;
    }
  }

  render(_cx) {
    const latest = loadWeatherConfig();
    const latestKey = `${latest.location}|${latest.updateIntervalMs}`;
    if (this.lastConfigKey && latestKey !== this.lastConfigKey) {
      this.lastConfigKey = latestKey;
      this.config = latest;
      this.resolvedLocation = null;
    }

    const theme = (() => {
      try {
        return get_theme();
      } catch (_e) {
        return null;
      }
    })();
    const isPure = theme?.surface_mode === "pure_transparent";
    const isLight = theme ? !theme.is_dark : false;
    const cardBg = isPure ? "#00000000" : isLight ? `${theme.bg_card}e0` : "#070d18a8";
    const cardBorder = isPure ? "#00000000" : isLight ? `${theme.border}cc` : "#a8dcff38";
    const textMain = theme ? theme.text_primary : "#f5f8fc";
    const textSub = theme ? theme.text_secondary : "#cbd5e1";
    const accent = theme ? theme.accent : "#3ed69a";
    const chipBg = isPure ? "#00000018" : isLight ? "#0000000c" : "#ffffff12";
    const chipBorder = isPure ? "#ffffff20" : isLight ? "#00000016" : "#ffffff18";
    const dividerBg = isPure ? "#ffffff18" : isLight ? "#00000016" : "#d6e2f218";
    const forecastBg = isPure ? "#00000018" : isLight ? "#00000008" : "#04091238";
    const hoverBorder = theme ? `${theme.accent}70` : "#a8dcff66";
    const liveBg = theme ? `${theme.accent}18` : "#56ccf218";
    const liveBorder = theme ? `${theme.accent}42` : "#56ccf238";

    return h_flex()
      .w_full().h_full().px(14).py(10).gap(12)
      .items_center().justify_between()
      .bg(cardBg).rounded(theme ? theme.radius_card : 16).border(1).border_color(cardBorder)
      .hover((el) => el.border_color(hoverBorder))
      .child(
        // 左侧：时钟核心区
        v_flex().gap(4).justify_center().child(
          h_flex().items_center()
            .child(div().text_size(34).font_bold().text_color(textMain).child(this.hours))
            .child(div().text_size(26).font_bold().text_color(textSub)
              .opacity(this.colonVisible ? 1.0 : 0.25).mx(1).child(":"))
            .child(div().text_size(34).font_bold().text_color(textMain).child(this.minutes))
            .child(div().ml(4).mb(14).px(4).py(1).rounded(4).bg(chipBg)
              .border(1).border_color(chipBorder).text_size(9).font_bold().text_color(textSub).child(this.ampm))
        ).child(
          h_flex().gap(5).items_center()
            .child(div().px(4).py(1).rounded(4).bg(chipBg).border(1).border_color(chipBorder)
              .text_size(10).font_bold().text_color(textMain).child(this.weekday))
            .child(div().text_size(10).text_color(textSub).child(this.monthDay))
            .child(
              h_flex().px(4).py(1).gap(3).rounded(4).bg(liveBg).border(1).border_color(liveBorder).items_center()
                .child(div().size(4).rounded(99).bg(accent).opacity(this.colonVisible ? 1.0 : 0.35))
                .child(div().text_size(10).font_bold().text_color(accent).child(this.seconds))
            )
        )
      )
      .child(
        div().w(1).h(64).bg(dividerBg).rounded(1)
      )
      .child(
        // 右侧：高德实时天气与预报看板
        (() => {
          const weatherPanel = v_flex().gap(5).justify_center().flex_1().cursor_pointer()
            .on_click((_, clickCx) => {
              this.isRefreshing = true;
              this.weather = "刷新中...";
              clickCx.notify();
              clickCx.spawn(async (taskCx) => {
                await this.updateWeather();
                taskCx.notify();
              });
            });

          const liveRow = h_flex().w_full().items_center().justify_between().px(6).py(2)
            .rounded(7).bg(liveBg).border(1).border_color(liveBorder)
            .hover((el) => el.border_color(hoverBorder));

          const liveLeft = h_flex().gap(5).items_center();
          if (this.weatherIcon) {
            liveLeft.child(image(this.weatherIcon).size(15).flex_shrink_0());
          }
          liveLeft.child(div().text_size(11).font_bold().text_color(accent)
            .opacity(this.isRefreshing ? 0.5 : 1.0).transition("opacity", 250).child(this.weather));
          liveRow.child(liveLeft);

          if (this.tempRange) {
            liveRow.child(div().px(4).py(1).rounded(4).bg(chipBg)
              .text_size(9).font_bold().text_color(accent).child(this.tempRange));
          }
          weatherPanel.child(liveRow);

          const forecastRow = h_flex().w_full().gap(4).items_center().justify_between();
          const items = this.forecast.length > 0 ? this.forecast : [
            { label: "今天", tempMin: "--", tempMax: "--", icon: "icons/sunny.png" },
            { label: "明天", tempMin: "--", tempMax: "--", icon: "icons/partly-cloudy.png" },
          ];

          for (const item of items) {
            forecastRow.child(
              h_flex().flex_1().px(6).py(2).gap(3).rounded(6).bg(forecastBg).border(1).border_color(chipBorder)
                .items_center().justify_between()
                .hover((el) => el.border_color(hoverBorder))
                .child(div().text_size(10).text_color(textSub).child(item.label))
                .child(image(item.icon).size(12).flex_shrink_0())
                .child(div().text_size(10).font_bold().text_color(textMain).child(`${item.tempMin}/${item.tempMax}`))
            );
          }
          weatherPanel.child(forecastRow);

          return weatherPanel;
        })()
      );
  }
}
