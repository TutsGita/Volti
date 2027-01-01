// SPDX-License-Identifier: AGPL-3.0-only
//! Everything the program says, in its three languages.
use crate::{
    battery::{Kind, Reading, Step},
    forecast::{Read, When},
    phrase::Urgency,
};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Pt,
    Zh,
}

pub const LANGS: [Lang; 3] = [Lang::Pt, Lang::En, Lang::Zh];

/// Fixed texts.
pub struct Words {
    pub settings: &'static str,
    pub back: &'static str,
    pub searching: &'static str,
    pub all_good: &'static str,
    pub none_on: &'static str,
    pub none_found: &'static str,
    pub empty_help: &'static str,
    pub missing: &'static str,
    pub options_open: &'static str,
    pub warn_at: &'static str,
    pub red_at: &'static str,
    pub show_in_tray: &'static str,
    pub name: &'static str,
    pub startup: &'static str,
    pub startup_failed: &'static str,
    pub startup_blocked: &'static str,
    pub startup_elsewhere: &'static str,
    pub alerts: &'static str,
    pub tray: &'static str,
    /// One drawing for each device, its number, or only the lowest level.
    pub tray_options: [&'static str; 3],
    pub theme: &'static str,
    pub like_windows: &'static str,
    pub copper: &'static str,
    pub white: &'static str,
    pub language: &'static str,
    pub version: &'static str,
    pub charging: &'static str,
    pub never_read: &'static str,
    pub cannot_read: &'static str,
    pub about: &'static str,
    pub learning: &'static str,
    pub open: &'static str,
    pub search: &'static str,
    pub quit: &'static str,
    pub charge_now: &'static str,
    pub plug_in: &'static str,
    pub runs_out_today: &'static str,
    pub almost_out: &'static str,
    pub check_now: &'static str,
    pub checking: &'static str,
    pub up_to_date: &'static str,
    pub downloading: &'static str,
    pub try_again: &'static str,
    pub other_version: &'static str,
}

const PT: Words = Words {
    settings: "Ajustes",
    back: "Voltar",
    searching: "Procurando aparelhos…",
    all_good: "Tudo certo",
    none_on: "Nenhum aparelho ligado",
    none_found: "Nenhum aparelho encontrado",
    empty_help: "Ligue um aparelho sem fio ou conecte o receptor dele. Ele aparece aqui sozinho.",
    missing: "Meu aparelho não aparece",
    options_open: "Opções abertas",
    warn_at: "Avisar com",
    red_at: "Vermelho com",
    show_in_tray: "Mostrar perto do relógio",
    name: "Nome",
    startup: "Iniciar com o Windows",
    startup_failed:
        "O Windows não aceitou a mudança. Confira em Configurações, Aplicativos, Inicialização.",
    startup_blocked: "Desligado pelo Windows. Ligue aqui para liberar.",
    startup_elsewhere: "Outra cópia do Volti está marcada. Ligue aqui para usar esta.",
    alerts: "Avisar quando a bateria baixar",
    tray: "Perto do relógio",
    tray_options: ["Aparelho", "Número", "Só o mais baixo"],
    theme: "Tema",
    like_windows: "Igual ao Windows",
    copper: "Cobre",
    white: "Branco",
    language: "Idioma",
    version: "Versão",
    charging: "carregando",
    never_read: "sem leitura ainda",
    cannot_read: "o Volti ainda não lê a bateria dele",
    about: "nível aproximado",
    learning: "previsão após 1 dia de uso",
    open: "Abrir",
    search: "Procurar aparelhos",
    quit: "Sair",
    charge_now: "Carregue agora.",
    plug_in: "Coloque para carregar.",
    runs_out_today: "Acaba hoje no seu ritmo.",
    almost_out: "Bateria no fim",
    check_now: "Procurar atualização",
    checking: "Procurando…",
    up_to_date: "Em dia",
    downloading: "Baixando…",
    try_again: "Falhou. Tente de novo",
    other_version:
        "Outra versão do Volti está aberta. Feche pelo ícone perto do relógio e abra de novo.",
};

const EN: Words = Words {
    settings: "Settings",
    back: "Back",
    searching: "Looking for devices…",
    all_good: "All good",
    none_on: "No device is on",
    none_found: "No device found",
    empty_help: "Turn on a wireless device or plug in its receiver. It shows up here by itself.",
    missing: "My device is missing",
    options_open: "Options open",
    warn_at: "Warn at",
    red_at: "Red at",
    show_in_tray: "Show beside the clock",
    name: "Name",
    startup: "Start with Windows",
    startup_failed: "Windows refused the change. Check Settings, Apps, Startup.",
    startup_blocked: "Switched off by Windows. Turn it on here to allow it.",
    startup_elsewhere: "Another copy of Volti is set to start. Turn it on here to use this one.",
    alerts: "Warn when a battery is low",
    tray: "Beside the clock",
    tray_options: ["Device", "Number", "Lowest only"],
    theme: "Theme",
    like_windows: "Same as Windows",
    copper: "Copper",
    white: "White",
    language: "Language",
    version: "Version",
    charging: "charging",
    never_read: "no reading yet",
    cannot_read: "Volti cannot read its battery yet",
    about: "approximate level",
    learning: "forecast after 1 day of use",
    open: "Open",
    search: "Look for devices",
    quit: "Quit",
    charge_now: "Charge it now.",
    plug_in: "Plug it in.",
    runs_out_today: "Runs out today at your pace.",
    almost_out: "Battery almost out",
    check_now: "Check for updates",
    checking: "Checking…",
    up_to_date: "Up to date",
    downloading: "Downloading…",
    try_again: "Failed. Try again",
    other_version: "Another version of Volti is open. Close it from its icon and try again.",
};

const ZH: Words = Words {
    settings: "设置",
    back: "返回",
    searching: "正在查找设备…",
    all_good: "一切正常",
    none_on: "没有已开启的设备",
    none_found: "未找到设备",
    empty_help: "打开无线设备或插入接收器，设备会自动显示在这里。",
    missing: "我的设备没有显示",
    options_open: "选项已展开",
    warn_at: "提醒电量",
    red_at: "变红电量",
    show_in_tray: "在时钟旁显示",
    name: "名称",
    startup: "随 Windows 启动",
    startup_failed: "Windows 未接受更改。请查看“设置”>“应用”>“启动”。",
    startup_blocked: "已被 Windows 关闭。在此打开即可允许。",
    startup_elsewhere: "已设置启动另一份 Volti。在此打开即可改用本程序。",
    alerts: "电量低时提醒",
    tray: "时钟旁",
    tray_options: ["设备", "数字", "仅最低电量"],
    theme: "主题",
    like_windows: "与 Windows 相同",
    copper: "铜色",
    white: "白色",
    language: "语言",
    version: "版本",
    charging: "正在充电",
    never_read: "尚无读数",
    cannot_read: "Volti 暂时无法读取其电量",
    about: "大致电量",
    learning: "使用 1 天后可预测",
    open: "打开",
    search: "查找设备",
    quit: "退出",
    charge_now: "请立即充电。",
    plug_in: "请充电。",
    runs_out_today: "按当前用量，今天用完。",
    almost_out: "电量即将耗尽",
    check_now: "检查更新",
    checking: "正在检查…",
    up_to_date: "已是最新",
    downloading: "正在下载…",
    try_again: "失败，请重试",
    other_version: "另一个版本的 Volti 正在运行。请通过时钟旁的图标将其关闭，然后重试。",
};

impl Lang {
    /// Code used in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Pt => "pt-BR",
            Self::Zh => "zh-CN",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        LANGS.into_iter().find(|l| l.code() == code)
    }

    /// Its own name, the same in every language.
    pub fn own_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Pt => "Português",
            Self::Zh => "简体中文",
        }
    }

    /// The language of Windows, or English.
    pub fn of_windows() -> Self {
        // The low ten bits tell the language and the others the country.
        match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
            0x16 => Self::Pt,
            0x04 => Self::Zh,
            _ => Self::En,
        }
    }

    pub fn words(self) -> &'static Words {
        match self {
            Self::En => &EN,
            Self::Pt => &PT,
            Self::Zh => &ZH,
        }
    }

    pub fn kind(self, kind: Kind) -> &'static str {
        let names = match self {
            Self::En => [
                "Mouse",
                "Headset",
                "Keyboard",
                "Controller",
                "Speaker",
                "Earbuds",
                "Watch",
                "Device",
            ],
            Self::Pt => [
                "Mouse",
                "Headset",
                "Teclado",
                "Controle",
                "Caixa de som",
                "Fones",
                "Relógio",
                "Aparelho",
            ],
            Self::Zh => ["鼠标", "耳机", "键盘", "手柄", "音箱", "耳塞", "手表", "设备"],
        };
        names[kind as usize]
    }

    pub fn step(self, step: Step) -> &'static str {
        let names = match self {
            Self::En => ["Empty", "Low", "Medium", "Full"],
            Self::Pt => ["Vazio", "Baixo", "Médio", "Cheio"],
            Self::Zh => ["空", "低", "中", "满"],
        };
        names[step as usize]
    }

    pub fn level(self, reading: Reading) -> String {
        match reading {
            Reading::Percent(level) => format!("{}%", level.percent),
            Reading::About(step) => self.step(step).into(),
        }
    }

    /// "o G915 TKL", "the G915 TKL". Without a name, "o teclado".
    pub fn the(self, kind: Kind, name: Option<&str>) -> String {
        let common = self.kind(kind).to_lowercase();
        let name = name.unwrap_or(&common);
        match self {
            Self::En => format!("the {name}"),
            Self::Pt => {
                let article = match kind {
                    Kind::Speaker => "a",
                    Kind::Earbuds => "os",
                    _ => "o",
                };
                format!("{article} {name}")
            }
            Self::Zh => name.into(),
        }
    }

    pub fn devices(self, n: usize) -> String {
        match self {
            Self::En => format!("{n} devices"),
            Self::Pt => format!("{n} aparelhos"),
            Self::Zh => format!("{n} 台设备"),
        }
    }

    fn weekday(self, day: u8) -> &'static str {
        let names = match self {
            Self::En => {
                ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
            }
            Self::Pt => ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"],
            Self::Zh => ["周日", "周一", "周二", "周三", "周四", "周五", "周六"],
        };
        names[day as usize % 7]
    }

    /// The top line: what to charge and by when.
    pub fn charge(self, who: &str, when: Urgency) -> String {
        match self {
            Self::En => match when {
                Urgency::Now => format!("Charge {who} now"),
                Urgency::Today => format!("Charge {who} today"),
                Urgency::Before(_, day) => format!("Charge {who} by {}", self.weekday(day)),
                Urgency::Soon => format!("Charge {who} soon"),
            },
            Self::Pt => match when {
                Urgency::Now => format!("Carregue {who} agora"),
                Urgency::Today => format!("Carregue {who} hoje"),
                Urgency::Before(_, day) => format!("Carregue {who} até {}", self.weekday(day)),
                Urgency::Soon => format!("Carregue {who} nos próximos dias"),
            },
            Self::Zh => match when {
                Urgency::Now => format!("请立即给 {who} 充电"),
                Urgency::Today => format!("今天请给 {who} 充电"),
                Urgency::Before(_, day) => format!("请在{}前给 {who} 充电", self.weekday(day)),
                Urgency::Soon => format!("近期请给 {who} 充电"),
            },
        }
    }

    /// How long the battery lasts.
    pub fn until(self, when: When) -> String {
        match self {
            Self::En => match when {
                When::Today => "runs out today".into(),
                When::Tomorrow => "until tomorrow".into(),
                When::Day(day) => format!("until {}", self.weekday(day)),
                When::Weeks(1) => "about 1 week".into(),
                When::Weeks(n) => format!("about {n} weeks"),
                When::Months(n) => format!("about {n} months"),
                When::Long => "more than 6 months".into(),
            },
            Self::Pt => match when {
                When::Today => "acaba hoje".into(),
                When::Tomorrow => "até amanhã".into(),
                When::Day(day) => format!("até {}", self.weekday(day)),
                When::Weeks(1) => "cerca de 1 semana".into(),
                When::Weeks(n) => format!("cerca de {n} semanas"),
                When::Months(n) => format!("cerca de {n} meses"),
                When::Long => "mais de 6 meses".into(),
            },
            Self::Zh => match when {
                When::Today => "今天用完".into(),
                When::Tomorrow => "可用到明天".into(),
                When::Day(day) => format!("可用到{}", self.weekday(day)),
                When::Weeks(n) => format!("约 {n} 周"),
                When::Months(n) => format!("约 {n} 个月"),
                When::Long => "6 个月以上".into(),
            },
        }
    }

    /// When an old level was read.
    pub fn read(self, read: Read) -> String {
        const MONTHS: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let Read { days_ago, day, month, hour, minute } = read;
        let time = format!("{hour:02}:{minute:02}");
        match (self, days_ago) {
            (Self::En, 0) => format!("read at {time}"),
            (Self::En, 1) => format!("read yesterday, {time}"),
            (Self::En, _) => format!("read {} {day}, {time}", MONTHS[(month as usize + 11) % 12]),
            (Self::Pt, 0) => format!("lido às {time}"),
            (Self::Pt, 1) => format!("lido ontem, {time}"),
            (Self::Pt, _) => format!("lido {day:02}/{month:02}, {time}"),
            (Self::Zh, 0) => format!("读取于 {time}"),
            (Self::Zh, 1) => format!("读取于昨天 {time}"),
            (Self::Zh, _) => format!("读取于 {month}月{day}日 {time}"),
        }
    }

    /// Title of a warning about one device.
    pub fn low(self, name: &str, reading: Reading) -> String {
        match (self, reading) {
            (Self::En, Reading::Percent(l)) => format!("{name} at {}%", l.percent),
            (Self::En, Reading::About(Step::Empty)) => format!("{name} is almost out of battery"),
            (Self::En, _) => format!("{name} is low on battery"),
            (Self::Pt, Reading::Percent(l)) => format!("{name} com {}%", l.percent),
            (Self::Pt, Reading::About(Step::Empty)) => format!("{name} quase sem bateria"),
            (Self::Pt, _) => format!("{name} com bateria baixa"),
            (Self::Zh, Reading::Percent(l)) => format!("{name} 剩余 {}%", l.percent),
            (Self::Zh, Reading::About(Step::Empty)) => format!("{name} 电量即将耗尽"),
            (Self::Zh, _) => format!("{name} 电量低"),
        }
    }

    /// "Update to 2.1.0".
    pub fn update_to(self, version: &str) -> String {
        match self {
            Self::En => format!("Update to {version}"),
            Self::Pt => format!("Atualizar para {version}"),
            Self::Zh => format!("更新到 {version}"),
        }
    }

    pub fn many_low(self, n: usize) -> String {
        match self {
            Self::En => format!("Low battery on {n} devices"),
            Self::Pt => format!("Bateria baixa em {n} aparelhos"),
            Self::Zh => format!("{n} 台设备电量低"),
        }
    }

    /// Body of a warning: how long the battery still lasts.
    pub fn lasts(self, when: Option<When>) -> String {
        match when {
            None => self.words().plug_in.into(),
            Some(When::Today) => self.words().runs_out_today.into(),
            Some(when) => match self {
                Self::En => format!("Lasts {}.", self.until(when)),
                Self::Pt => format!("Dura {}.", self.until(when)),
                Self::Zh => format!("{}。", self.until(when)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battery::Level;

    #[test]
    fn codes_of_the_first_version() {
        assert_eq!(LANGS.map(Lang::code), ["pt-BR", "en", "zh-CN"]);
        for lang in LANGS {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("fr"), None);
    }

    #[test]
    fn how_long_it_lasts() {
        let all = [
            When::Today,
            When::Tomorrow,
            When::Day(4),
            When::Weeks(1),
            When::Weeks(3),
            When::Months(3),
            When::Long,
        ];
        let say = |lang: Lang| all.map(|w| lang.until(w)).join("; ");
        assert_eq!(
            say(Lang::Pt),
            "acaba hoje; até amanhã; até quinta; cerca de 1 semana; cerca de 3 semanas; \
             cerca de 3 meses; mais de 6 meses"
        );
        assert_eq!(
            say(Lang::En),
            "runs out today; until tomorrow; until Thursday; about 1 week; about 3 weeks; \
             about 3 months; more than 6 months"
        );
        assert_eq!(
            say(Lang::Zh),
            "今天用完; 可用到明天; 可用到周四; 约 1 周; 约 3 周; 约 3 个月; 6 个月以上"
        );
    }

    #[test]
    fn when_it_was_read() {
        let read = |days_ago| Read { days_ago, day: 4, month: 12, hour: 8, minute: 5 };
        let say = |lang: Lang| [0, 1, 9].map(|n| lang.read(read(n))).join("; ");
        assert_eq!(say(Lang::Pt), "lido às 08:05; lido ontem, 08:05; lido 04/12, 08:05");
        assert_eq!(say(Lang::En), "read at 08:05; read yesterday, 08:05; read Dec 4, 08:05");
        assert_eq!(say(Lang::Zh), "读取于 08:05; 读取于昨天 08:05; 读取于 12月4日 08:05");
    }

    #[test]
    fn articles() {
        let pt = |kind, name| Lang::Pt.the(kind, name);
        assert_eq!(pt(Kind::Keyboard, Some("G915 TKL")), "o G915 TKL");
        assert_eq!(pt(Kind::Speaker, None), "a caixa de som");
        assert_eq!(pt(Kind::Earbuds, None), "os fones");
        assert_eq!(Lang::En.the(Kind::Mouse, None), "the mouse");
        assert_eq!(Lang::Zh.the(Kind::Mouse, None), "鼠标");
    }

    #[test]
    fn warnings() {
        let percent = Reading::Percent(Level { percent: 12, charging: false });
        assert_eq!(Lang::Pt.low("G915", percent), "G915 com 12%");
        assert_eq!(Lang::En.low("G915", percent), "G915 at 12%");
        assert_eq!(
            Lang::Pt.low("Controle", Reading::About(Step::Low)),
            "Controle com bateria baixa"
        );
        assert_eq!(Lang::Pt.lasts(Some(When::Day(4))), "Dura até quinta.");
        assert_eq!(Lang::En.lasts(Some(When::Weeks(3))), "Lasts about 3 weeks.");
        assert_eq!(Lang::En.lasts(Some(When::Today)), "Runs out today at your pace.");
        assert_eq!(Lang::Zh.lasts(None), "请充电。");
    }
}
