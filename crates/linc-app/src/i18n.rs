use cpui::Ui;
use cpui::i18n::Translations;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    System,
    ZhCn,
    EnUs,
    JaJp,
    KoKr,
}

impl Language {
    pub fn install(self) {
        translations().install();
        if let Some(tag) = self.tag() {
            cpui::i18n::set_language(tag);
        }
    }

    pub fn apply(self, ui: &mut Ui<'_>) {
        match self.tag() {
            Some(tag) => {
                ui.set_language(tag);
            }
            None => translations().install(),
        }
    }

    fn tag(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::ZhCn => Some("zh-CN"),
            Self::EnUs => Some("en-US"),
            Self::JaJp => Some("ja-JP"),
            Self::KoKr => Some("ko-KR"),
        }
    }
}

pub fn translations() -> Translations {
    Translations::new()
        .add("en-US", include_str!("../locales/en-US.ftl"))
        .add("zh-CN", include_str!("../locales/zh-CN.ftl"))
        .add("ja-JP", include_str!("../locales/ja-JP.ftl"))
        .add("ko-KR", include_str!("../locales/ko-KR.ftl"))
}
