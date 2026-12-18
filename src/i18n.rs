//! Internationalisation: an external TOML dictionary embedded at compile time,
//! looked up transparently at the text-rendering and tray boundaries so the UI
//! layout code stays untouched.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::Deserialize;

const ZH_CN_TOML: &str = include_str!("../locales/zh-CN.toml");

/// User-selected language stored in `[tray] language`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Language {
    #[default]
    En = 0,
    ZhCn = 1,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::En, Language::ZhCn];

    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::ZhCn => "zh-CN",
        }
    }

    pub fn from_code(s: &str) -> Language {
        match s.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh_cn" | "zh-hans" | "chinese" => Language::ZhCn,
            _ => Language::En,
        }
    }

    pub fn is_valid_code(s: &str) -> bool {
        matches!(s.trim().to_ascii_lowercase().as_str(), "" | "en" | "zh-cn" | "zh")
    }

    pub fn from_index(i: usize) -> Language {
        Self::ALL.get(i).copied().unwrap_or(Language::En)
    }

    fn from_u8(v: u8) -> Language {
        match v {
            1 => Language::ZhCn,
            _ => Language::En,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Language::En as u8);

/// Set the active language preference.
pub fn set(lang: Language) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Set the active language preference from a config value (`"en"`, `"zh-CN"`).
pub fn set_from_config(code: &str) {
    set(Language::from_code(code));
}

/// The currently configured language preference.
pub fn current() -> Language {
    Language::from_u8(CURRENT.load(Ordering::Relaxed))
}

#[derive(Deserialize)]
struct DictFile {
    exact: HashMap<String, String>,
}

fn zh_dict() -> &'static HashMap<String, String> {
    static DICT: OnceLock<HashMap<String, String>> = OnceLock::new();
    DICT.get_or_init(|| toml::from_str::<DictFile>(ZH_CN_TOML).map(|d| d.exact).unwrap_or_default())
}

/// Translate `s` into the active language. In English mode this is a zero-cost borrow.
pub fn tr(s: &str) -> Cow<'_, str> {
    if s.is_empty() || current() == Language::En {
        return Cow::Borrowed(s);
    }
    tr_zh(s)
}

fn tr_zh(s: &str) -> Cow<'_, str> {
    if let Some(hit) = zh_dict().get(s) {
        return Cow::Borrowed(hit.as_str());
    }
    // User-supplied text payloads may contain newlines; keep them verbatim.
    if let Some(t) = s.strip_prefix("Text: ") {
        return Cow::Owned(format!("文本：{t}"));
    }
    // Multi-line strings (e.g. tray tooltips) translate line by line unless matched above.
    if s.contains('\n') {
        if let Some(dialog) = tr_unverified_dialog(s) {
            return Cow::Owned(dialog);
        }
        let mut changed = false;
        let lines: Vec<Cow<'_, str>> = s
            .split('\n')
            .map(|line| {
                let t = tr_zh_single(line);
                if t.as_ref() != line {
                    changed = true;
                }
                t
            })
            .collect();
        if changed {
            return Cow::Owned(lines.join("\n"));
        }
        return Cow::Borrowed(s);
    }
    tr_zh_single(s)
}

fn tr_zh_single(s: &str) -> Cow<'_, str> {
    if let Some(hit) = zh_dict().get(s) {
        return Cow::Borrowed(hit.as_str());
    }
    if let Some(out) = tr_dynamic_zh(s) {
        return Cow::Owned(out);
    }
    Cow::Borrowed(s)
}

fn tr_unverified_dialog(s: &str) -> Option<String> {
    let rest = s.strip_prefix("Nobody has confirmed writes on the ")?;
    let (model, rest) = rest.split_once(" (product id ")?;
    let (pid, _) = rest.split_once(") yet.")?;
    Some(format!(
        "目前尚未有人确认 {model}（产品 ID {pid}）的写入支持。\n\n\
         继续操作后，freenapse 会将你的更改写入该鼠标。若鼠标对某项设置响应异常，可能需要使用雷云（Razer Synapse）恢复。\n\n\
         确定要自行承担风险并允许写入此鼠标吗？"
    ))
}

fn tr_dynamic_zh(s: &str) -> Option<String> {
    // Link descriptions in Settings -> About ("  ·  ...").
    if let Some(rest) = s.strip_prefix("  \u{b7}  ") {
        let translated = match rest {
            "every mouse and how far freenapse goes with it" => "所有已知鼠标型号及支持程度",
            "downloads, changelog and guides" => "下载、更新日志与使用指南",
            _ => return None,
        };
        return Some(format!("  \u{b7}  {translated}"));
    }

    // Inherited game button suffix: "<spec> · from Normal".
    if let Some(base) = s.strip_suffix(" \u{b7} from Normal") {
        return Some(format!("{} \u{b7} 沿用常规", tr_zh_single(base)));
    }

    // Default button label: "<name> (default)".
    if let Some(base) = s.strip_suffix(" (default)") {
        return Some(format!("{}（默认）", tr_zh_single(base)));
    }

    // Turbo button label: "<spec> · turbo <n>/s".
    if let Some((base, rate)) = s.rsplit_once(" \u{b7} turbo ") {
        if let Some(n) = rate.strip_suffix("/s") {
            return Some(format!("{} \u{b7} 连发 {n} 次/秒", tr_zh_single(base)));
        }
    }

    // Stage row titles: "Stage 1", "Stage 1 (800)", "Stage 1  ·  X  ·  Active", "Sensitivity  ·  X".
    if let Some(rest) = s.strip_prefix("Stage ") {
        if rest.as_bytes().first().is_some_and(|b| b.is_ascii_digit()) {
            if let Some((num, tail)) = rest.split_once("  \u{b7}  ") {
                let tail = tail.replace("Active", "当前");
                return Some(format!("档位 {num}  \u{b7}  {tail}"));
            }
            return Some(format!("档位 {rest}"));
        }
    }
    if let Some(rest) = s.strip_prefix("Sensitivity  \u{b7}  ") {
        return Some(format!("灵敏度  \u{b7}  {rest}"));
    }

    // DPI range notes.
    if let Some(rest) = s.strip_prefix("Select the stage to use now. Range 100 to ") {
        if let Some(max) = rest.strip_suffix(" DPI in steps of 50; type an exact value in the box.") {
            return Some(format!("选择当前使用的档位。范围 100 至 {max} DPI（步进 50），可在右侧输入框填写精确数值。"));
        }
    }
    if let Some(rest) = s.strip_prefix("Range 100 to ") {
        if let Some(max) = rest.strip_suffix(" DPI in steps of 50; type an exact value in the box.") {
            return Some(format!("范围 100 至 {max} DPI（步进 50），可在右侧输入框填写精确数值。"));
        }
    }

    // Units & battery labels.
    if let Some(n) = s.strip_suffix(" minutes") {
        return Some(format!("{n} 分钟"));
    }
    if let Some(n) = s.strip_suffix(" s") {
        if n.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("{n} 秒"));
        }
    }
    if let Some(n) = s.strip_suffix(" / s") {
        return Some(format!("{n} 次/秒"));
    }
    if let Some(n) = s.strip_suffix(" x") {
        if n.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("{n} 次"));
        }
    }
    if let Some(pct) = s.strip_suffix("% charging") {
        return Some(format!("{pct}% 充电中"));
    }
    if let Some(rest) = s.strip_prefix("Battery ") {
        if let Some(pct) = rest.strip_suffix("% (charging)") {
            return Some(format!("电量 {pct}%（充电中）"));
        }
        if let Some(pct) = rest.strip_suffix('%') {
            return Some(format!("电量 {pct}%"));
        }
    }

    // Sidebar device status line.
    if let Some(rest) = s.strip_prefix("Testing  \u{b7}  ") {
        return Some(format!("测试中  \u{b7}  {}", tr_zh_single(rest)));
    }
    if let Some(rest) = s.strip_prefix("Read-only  \u{b7}  ") {
        return Some(format!("只读  \u{b7}  {}", tr_zh_single(rest)));
    }
    if let Some(rest) = s.strip_prefix("fw ") {
        if let Some((a, b)) = rest.split_once("  \u{b7}  dongle ") {
            return Some(format!("固件 {a}  \u{b7}  接收器 {b}"));
        }
    }
    if let Some(ver) = s.strip_prefix("Firmware ") {
        return Some(format!("固件 {ver}"));
    }

    // Tray updates & notifications.
    if let Some(rest) = s.strip_prefix("Update to freenapse ") {
        if let Some(v) = rest.strip_suffix("...") {
            return Some(format!("更新至 freenapse {v}..."));
        }
    }
    if let Some(rest) = s.strip_prefix("Update ") {
        if let Some(v) = rest.strip_suffix(" available") {
            return Some(format!("有新版本 {v} 可用"));
        }
    }
    if let Some(rest) = s.strip_prefix("Version ") {
        if let Some(v) = rest.strip_suffix(" is available. The tray menu has the link.") {
            return Some(format!("新版本 {v} 已发布，可在托盘菜单中打开下载链接。"));
        }
    }
    if let Some(rest) = s.strip_prefix("Applied ") {
        if let Some(n) = rest.strip_suffix(" setting(s) to the mouse") {
            return Some(format!("已向鼠标应用 {n} 项设置"));
        }
    }
    if let Some((name, rest)) = s.split_once(" at ") {
        if let Some(pct) = rest.strip_suffix("%. Plug it in.") {
            return Some(format!("{name} 电量剩余 {pct}%，请及时充电。"));
        }
    }
    if let Some(name) = s.strip_prefix("Game profile: ") {
        return Some(format!("游戏配置：{name}"));
    }

    // Games page dynamic labels.
    if let Some(name) = s.strip_prefix("Profile: ") {
        return Some(format!("配置：{name}"));
    }
    if let Some(rest) = s.strip_prefix("DPI kept  \u{b7}  ") {
        return Some(format!("保持 DPI  \u{b7}  {rest}"));
    }
    if let Some(rest) = s.strip_prefix("In-game rate (") {
        if let Some(rate) = rest.strip_suffix(')') {
            return Some(format!("游戏内轮询率 ({rate})"));
        }
    }
    if let Some(n) = s.strip_suffix(" games found. Click one to create its profile.") {
        return Some(format!("找到 {n} 款已安装游戏，点击任意一款即可创建配置。"));
    }
    if let Some(n) = s.strip_prefix("All ") {
        if n.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("全部 {n}"));
        }
    }
    if let Some(rest) = s.strip_suffix(" of its own, the rest as in the Normal layout") {
        if let Some(n) = rest.strip_suffix(" assignments").or_else(|| rest.strip_suffix(" assignment")) {
            return Some(format!("自定义了 {n} 个按键，其余沿用常规布局"));
        }
    }
    if let Some(rest) = s.strip_prefix("Found ") {
        if let Some(n) = rest.strip_suffix(" installed games").or_else(|| rest.strip_suffix(" installed game")) {
            return Some(format!("已发现 {n} 款安装的游戏"));
        }
    }
    if let Some(rest) = s.strip_prefix("Profile created for ") {
        if let Some(name) = rest.strip_suffix(": pick its DPI stage and polling rate") {
            return Some(format!("已为 {name} 创建配置：请选择其 DPI 档位与轮询率"));
        }
    }
    if let Some(exe) = s.strip_suffix(" already has a profile") {
        return Some(format!("{exe} 已有对应配置"));
    }
    if let Some(rest) = s.strip_prefix("Profile of ") {
        if let Some(name) = rest.strip_suffix(" removed") {
            return Some(format!("已移除 {name} 的配置"));
        }
    }

    // Customize page: button assignment header & specs.
    if let Some(rest) = s.strip_prefix("Assign ") {
        if let Some((btn, layer)) = rest.split_once(" (") {
            if let Some(layer_name) = layer.strip_suffix(')') {
                return Some(format!("分配：{} ({layer_name})", tr_zh_single(btn)));
            }
        }
        return Some(format!("分配：{}", tr_zh_single(rest)));
    }
    if let Some(n) = s.strip_prefix("DPI stage ") {
        return Some(format!("DPI 档位 {n}"));
    }
    if let Some(rest) = s.strip_prefix("Sensitivity clutch ") {
        if let Some(val) = rest.strip_suffix(" DPI") {
            return Some(format!("狙击键 {val} DPI"));
        }
    }
    if let Some(p) = s.strip_prefix("Program: ") {
        return Some(format!("程序：{p}"));
    }
    if let Some(t) = s.strip_prefix("Text: ") {
        return Some(format!("文本：{t}"));
    }
    if let Some(k) = s.strip_prefix("Key: ") {
        return Some(format!("按键：{k}"));
    }
    if let Some(rest) = s.strip_prefix("Macro: ") {
        if let Some((name, play)) = rest.rsplit_once(" (") {
            if let Some(play_raw) = play.strip_suffix(')') {
                let play_zh = match play_raw {
                    "once" | "play once" => "播放一次",
                    "while held" => "按住时循环",
                    "toggle" => "切换启停",
                    "sequence" => "按步执行",
                    other => other,
                };
                return Some(format!("宏：{name}（{play_zh}）"));
            }
        }
        return Some(format!("宏：{rest}"));
    }
    if let Some(rest) = s.strip_prefix("Starts ") {
        if let Some(p) = rest.strip_suffix(" when the button is pressed. Click Program again to choose another one.") {
            return Some(format!("按下此键时启动 {p}。再次点击“程序”可重新选择。"));
        }
    }
    if let Some(rest) = s.strip_prefix("Layout used while ") {
        if let Some(exe) = rest.strip_suffix(
            " is in the foreground: the tray app writes it to the mouse when the game starts and restores the Normal layout when it ends. Buttons set to Default keep their Normal assignment.",
        ) {
            return Some(format!("当 {exe} 位于前台时使用此布局：游戏启动时由托盘写入鼠标，退出后恢复常规布局。设为“默认”的按键将沿用常规分配。"));
        }
    }

    // Macros section dynamic lines.
    if let Some(rest) = s.strip_prefix("Recording for ") {
        if let Some((secs, rest)) = rest.split_once(" s: ") {
            if let Some((events, _)) = rest.split_once(" events so far.") {
                return Some(format!("已录制 {secs} 秒：共 {events} 个事件。请按下键盘或鼠标按键（含间隔时间），完成后点击停止或按 Esc。"));
            }
        }
    }
    if let Some((name, rest)) = s.split_once("  \u{b7}  id ") {
        if let Some((id, rest)) = rest.split_once("  \u{b7}  ") {
            if let Some(bytes) = rest.strip_suffix(" bytes") {
                return Some(format!("{name}  \u{b7}  编号 {id}  \u{b7}  {bytes} 字节"));
            }
        }
    }
    if let Some(steps) = s.strip_prefix("Steps: ") {
        return Some(format!("步骤：{steps}"));
    }
    if let Some(rest) = s.strip_prefix("Macro memory in the mouse: ") {
        if let Some((avail, rest)) = rest.split_once(" of ") {
            if let Some((total, _)) = rest.split_once(" bytes free.") {
                return Some(format!("鼠标板载宏空间：剩余 {avail} / {total} 字节。也可在配置文件 [[macros]] 段中编辑步骤。"));
            }
        }
    }
    if let Some(rest) = s.strip_prefix("This mouse has no macro memory, so macros are played by the tray app (like Synapse does for it); up to ") {
        if let Some((n, _)) = rest.split_once(" different bindings.") {
            return Some(format!("此鼠标无板载宏存储，宏由托盘程序代为执行（与雷云相同），最多支持 {n} 组不同绑定。也可在配置文件 [[macros]] 段中编辑步骤。"));
        }
    }

    // Profiles, pairing & device info dynamic lines.
    if let Some(rest) = s.strip_prefix("The mouse holds ") {
        if let Some((stored, rest)) = rest.split_once(" of ") {
            if let Some((max, _)) = rest.split_once(" profiles.") {
                return Some(format!("此鼠标当前存有 {stored} / {max} 组板载配置。选择空槽位将自动创建并写入当前配置。"));
            }
        }
    }
    if let Some(rest) = s.strip_prefix("product id ") {
        if let Some((pid, state)) = rest.split_once("  \u{b7}  ") {
            let state_zh = match state {
                "not connected" => "未连接",
                "connected" => "已连接",
                "state unknown" => "状态未知",
                other => other,
            };
            return Some(format!("产品 ID {pid}  \u{b7}  {state_zh}"));
        }
    }
    if s.contains("(product id 0x") {
        let out = s
            .replace(", via its wireless dongle (product id ", "，无线接收器连接（产品 ID ")
            .replace(", wired (product id ", "，有线连接（产品 ID ")
            .replace(" (product id ", "（产品 ID ")
            .replace(")  \u{b7}  verified, every setting is written", "）  \u{b7}  已验证，支持全部设置写入")
            .replace(")  \u{b7}  not verified: writes allowed by you, for testing", "）  \u{b7}  未验证：已由你允许写入以供测试")
            .replace(")  \u{b7}  not verified: read-only", "）  \u{b7}  未验证：只读")
            .replace(")  \u{b7}  unverified, writes allowed on the Devices page", "）  \u{b7}  未验证，已在“设备”页允许写入")
            .replace(")  \u{b7}  unverified: read-only until writes are allowed on the Devices page", "）  \u{b7}  未验证：当前只读，可在“设备”页允许写入")
            .replace(')', "）");
        if out != s {
            return Some(out);
        }
    }

    // Device table notes: "0x00C0 wired, 0x00C1 wireless  ·  35000 DPI  ·  125-8000 Hz  ·  7 buttons".
    if s.starts_with("0x") && s.contains(" DPI") {
        let out = s
            .replace(" wireless", " 无线")
            .replace(" wired", " 有线")
            .replace(" buttons", " 个按键")
            .replace("  \u{b7}  lighting", "  \u{b7}  支持灯光")
            .replace("  \u{b7}  no battery", "  \u{b7}  无电池")
            .replace("  \u{b7}  connected", "  \u{b7}  已连接");
        if out != s {
            return Some(out);
        }
    }

    // Error & status messages with dynamic `{e}`.
    if let Some(e) = s.strip_prefix("Config file error: ") {
        return Some(format!("配置文件错误：{e}"));
    }
    if let Some(e) = s.strip_prefix("Config error: ") {
        return Some(format!("配置错误：{e}"));
    }
    if let Some(e) = s.strip_suffix(". Showing defaults; fix the file or press \"Re-import from mouse\" in Settings.") {
        return Some(format!("{e}。当前显示默认设置；请修复配置文件或在“设置”中点击“从鼠标重新导入”。"));
    }
    if let Some(e) = s.strip_prefix("Not changed: ") {
        return Some(format!("未更改：{e}"));
    }
    if let Some(e) = s.strip_prefix("Not applied to the mouse: ") {
        return Some(format!("未能应用到鼠标：{e}"));
    }
    if let Some(e) = s.strip_prefix("Could not read the mouse: ") {
        return Some(format!("无法读取鼠标：{e}"));
    }
    if let Some(rest) = s.strip_prefix("The mouse rejected the change: ") {
        if let Some(e) = rest.strip_suffix(". It is in the config file only.") {
            return Some(format!("鼠标拒绝了此更改：{e}。目前仅保存在配置文件中。"));
        }
    }
    if let Some(e) = s.strip_prefix("The change is in the config file, but writing it to the mouse failed: ") {
        return Some(format!("更改已写入配置文件，但写入鼠标失败：{e}"));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zh_dictionary_parses_and_has_no_empty_values() {
        let dict = zh_dict();
        assert!(dict.len() > 150, "expected full zh-CN dictionary, got {} entries", dict.len());
        for (k, v) in dict {
            assert!(!k.is_empty(), "empty key in zh-CN.toml");
            assert!(!v.is_empty(), "empty translation for key {k:?}");
        }
    }

    #[test]
    fn language_codes_round_trip() {
        assert_eq!(Language::default(), Language::En);
        for lang in Language::ALL {
            assert_eq!(Language::from_code(lang.code()), lang);
            assert!(Language::is_valid_code(lang.code()));
        }
        assert_eq!(Language::from_code("zh"), Language::ZhCn);
        assert_eq!(Language::from_code("unknown"), Language::En);
    }

    #[test]
    fn translations_cover_static_and_dynamic_strings() {
        assert_eq!(tr_zh("Performance"), "性能");
        assert_eq!(tr_zh("Power"), "电源");
        assert_eq!(tr_zh("Enable DPI stages"), "启用 DPI 档位");
        assert_eq!(tr_zh("Battery 85% (charging)"), "电量 85%（充电中）");
        assert_eq!(tr_zh("Battery 42%"), "电量 42%");
        assert_eq!(tr_zh("Stage 2  \u{b7}  Active"), "档位 2  \u{b7}  当前");
        assert_eq!(tr_zh("Stage 1 (800)"), "档位 1 (800)");
        assert_eq!(tr_zh("Left click (default)"), "左键（默认）");
        assert_eq!(tr_zh("Left click \u{b7} turbo 10/s"), "左键 \u{b7} 连发 10 次/秒");
        assert_eq!(tr_zh("5 minutes"), "5 分钟");
        assert_eq!(tr_zh("Found 12 installed games"), "已发现 12 款安装的游戏");
        assert_eq!(tr_zh("Update to freenapse 0.6.0..."), "更新至 freenapse 0.6.0...");
        assert_eq!(tr_zh("freenapse 0.5.5\nBattery 80%\nDPI 1600\n1000 Hz"), "freenapse 0.5.5\n电量 80%\nDPI 1600\n1000 Hz");
    }

    #[test]
    fn user_provided_names_are_preserved() {
        // Non-numeric "Stage ..." strings (e.g. a game titled "Stage Fright") do not hit the stage rule.
        assert_eq!(tr_zh("Stage Fright"), "Stage Fright");
        assert_eq!(tr_zh("Counter-Strike 2"), "Counter-Strike 2");
        // User macro / game / program / text names inside formatted UI strings stay verbatim.
        assert_eq!(tr_zh("Macro: Power (once)"), "宏：Power（播放一次）");
        assert_eq!(tr_zh("Macro: Stage Fright (while held)"), "宏：Stage Fright（按住时循环）");
        assert_eq!(tr_zh("Power  \u{b7}  id 1  \u{b7}  12 bytes"), "Power  \u{b7}  编号 1  \u{b7}  12 字节");
        assert_eq!(tr_zh("Profile: Stage Fright"), "配置：Stage Fright");
        assert_eq!(tr_zh("Game profile: Power"), "游戏配置：Power");
        assert_eq!(tr_zh("Assign Back (Stage Fright)"), "分配：后退 (Stage Fright)");
        assert_eq!(tr_zh("Assign Back (Power (Deluxe))"), "分配：后退 (Power (Deluxe))");
        assert_eq!(tr_zh("Text: Power\nBattery"), "文本：Power\nBattery");
        assert_eq!(tr_zh("Program: Power.exe"), "程序：Power.exe");
    }
}
