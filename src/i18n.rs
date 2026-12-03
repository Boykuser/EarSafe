// Локализация: строки 1:1 перенесены из C#-версии (Program.cs / Localization).
#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
    Zh,
    Hi,
    Es,
    De,
    Fr,
    Pt,
    Id,
}

impl Lang {
    pub const ALL: [Lang; 9] = [
        Lang::Ru,
        Lang::En,
        Lang::Zh,
        Lang::Hi,
        Lang::Es,
        Lang::De,
        Lang::Fr,
        Lang::Pt,
        Lang::Id,
    ];

    /// Название языка всегда на родном языке.
    pub fn native(self) -> &'static str {
        match self {
            Lang::Ru => "Русский",
            Lang::En => "English",
            Lang::Zh => "中文",
            Lang::Hi => "हिन्दी",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::Pt => "Português",
            Lang::Id => "Bahasa Indonesia",
        }
    }

    /// Ключ локализации для названия языка (для строки-состояния).
    pub fn key(self) -> &'static str {
        match self {
            Lang::Ru => "Russian",
            Lang::En => "English",
            Lang::Zh => "Chinese",
            Lang::Hi => "Hindi",
            Lang::Es => "Spanish",
            Lang::De => "German",
            Lang::Fr => "French",
            Lang::Pt => "Portuguese",
            Lang::Id => "Indonesian",
        }
    }

    /// Перевод строки `key` на текущий язык. Неизвестный ключ возвращается как
    /// есть — так забытый перевод виден в интерфейсе, а не превращается в пустоту.
    pub fn t(self, key: &str) -> String {
        table(self)
            .iter()
            .find(|entry| entry.0 == key)
            .map(|entry| entry.1.to_string())
            .unwrap_or_else(|| key.to_string())
    }
}

/// Пары «ключ → перевод» одного языка.
type Table = &'static [(&'static str, &'static str)];

/// Таблица переводов для языка. Один общий источник данных и для интерфейса, и
/// для тестов полноты локализации.
fn table(lang: Lang) -> Table {
    match lang {
        Lang::Ru => RU,
        Lang::En => EN,
        Lang::Zh => ZH,
        Lang::Hi => HI,
        Lang::Es => ES,
        Lang::De => DE,
        Lang::Fr => FR,
        Lang::Pt => PT,
        Lang::Id => ID,
    }
}

const RU: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Лимитер включён"),
    ("Enable", "Включить"),
    ("Disable", "Отключить"),
    ("Threshold", "Порог, dBFS"),
    ("Release", "Возврат, мс"),
    ("Show", "Показать"),
    ("Exit", "Выход"),
    ("Language", "Язык (language)"),
    ("About", "О программе"),
    ("AboutTitle", "О программе"),
    (
        "AboutIntro",
        "Бесплатная программа для ограничения громкости\n\nВарианты применения:\n\n– Фильмы: тихие разговоры сменяются громкой рекламой, музыкой, звуковыми эффектами\n– Игры: когда нельзя гибко настроить громкость звуков, которые плохо сведены\n– Просмотр видео, стримов: так же можно попытаться уменьшить громкие звуки и выровнять динамику",
    ),
    ("AboutAuthor", "Вайбкодер: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "История уровня"),
];

const EN: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Limiter enabled"),
    ("Enable", "Enable"),
    ("Disable", "Disable"),
    ("Threshold", "Threshold, dBFS"),
    ("Release", "Release, ms"),
    ("Show", "Show"),
    ("Exit", "Exit"),
    ("Language", "Language"),
    ("About", "About"),
    ("AboutTitle", "About"),
    (
        "AboutIntro",
        "Free volume limiter\n\nUse cases:\n\n– Movies: quiet dialogue interrupted by loud ads, music, sound effects\n– Games: when you can't finely adjust the volume of poorly mixed sounds\n– Watching videos and streams: you can also try to reduce loud sounds and even out the dynamics",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "Level history"),
];

const ZH: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "限制器已开启"),
    ("Enable", "启用"),
    ("Disable", "禁用"),
    ("Threshold", "阈值, dBFS"),
    ("Release", "释放, 毫秒"),
    ("Show", "显示"),
    ("Exit", "退出"),
    ("Language", "语言 (language)"),
    ("About", "关于"),
    ("AboutTitle", "关于"),
    (
        "AboutIntro",
        "免费的音量限制程序\n\n使用场景：\n\n– 电影：安静的对白突然被响亮的广告、音乐和音效打断\n– 游戏：无法细致调节混音不佳的声音时\n– 观看视频和直播：也可以尝试减弱响亮的声音并平衡动态",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "音量历史"),
];

const HI: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "लिमिटर चालू है"),
    ("Enable", "चालू करें"),
    ("Disable", "बंद करें"),
    ("Threshold", "सीमा, dBFS"),
    ("Release", "वापसी, मि.से."),
    ("Show", "दिखाएँ"),
    ("Exit", "बाहर निकलें"),
    ("Language", "भाषा"),
    ("About", "के बारे में"),
    ("AboutTitle", "के बारे में"),
    (
        "AboutIntro",
        "मुफ़्त वॉल्यूम लिमिटर\n\nउपयोग के उदाहरण:\n\n– फ़िल्में: शांत संवाद के बीच तेज़ विज्ञापन, संगीत, ध्वनि प्रभाव\n– गेम: जब खराब मिक्स की गई ध्वनियों की आवाज़ को बारीकी से नियंत्रित नहीं किया जा सकता\n– वीडियो और स्ट्रीम देखना: तेज़ आवाज़ों को कम करने और गतिकी को संतुलित करने का प्रयास भी किया जा सकता है",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "स्तर का इतिहास"),
];

const ES: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Limitador activado"),
    ("Enable", "Activar"),
    ("Disable", "Desactivar"),
    ("Threshold", "Umbral, dBFS"),
    ("Release", "Retorno, ms"),
    ("Show", "Mostrar"),
    ("Exit", "Salir"),
    ("Language", "Idioma"),
    ("About", "Acerca de"),
    ("AboutTitle", "Acerca de"),
    (
        "AboutIntro",
        "Limitador de volumen gratuito\n\nCasos de uso:\n\n– Películas: diálogos tranquilos interrumpidos por anuncios, música y efectos de sonido fuertes\n– Juegos: cuando no se puede ajustar con precisión el volumen de sonidos mal mezclados\n– Ver vídeos y directos: también se puede intentar reducir los sonidos fuertes y equilibrar la dinámica",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "Historial de nivel"),
];

const DE: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Limiter aktiviert"),
    ("Enable", "Aktivieren"),
    ("Disable", "Deaktivieren"),
    ("Threshold", "Schwelle, dBFS"),
    ("Release", "Rücklauf, ms"),
    ("Show", "Anzeigen"),
    ("Exit", "Beenden"),
    ("Language", "Sprache"),
    ("About", "Über"),
    ("AboutTitle", "Über"),
    (
        "AboutIntro",
        "Kostenloser Lautstärkebegrenzer\n\nAnwendungsfälle:\n\n– Filme: leise Gespräche werden von lauter Werbung, Musik und Soundeffekten unterbrochen\n– Spiele: wenn die Lautstärke schlecht abgemischter Klänge nicht fein eingestellt werden kann\n– Videos und Streams ansehen: ebenso kann man versuchen, laute Geräusche zu verringern und die Dynamik auszugleichen",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "Pegelverlauf"),
];

const FR: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Limiteur activé"),
    ("Enable", "Activer"),
    ("Disable", "Désactiver"),
    ("Threshold", "Seuil, dBFS"),
    ("Release", "Retour, ms"),
    ("Show", "Afficher"),
    ("Exit", "Quitter"),
    ("Language", "Langue"),
    ("About", "À propos"),
    ("AboutTitle", "À propos"),
    (
        "AboutIntro",
        "Limiteur de volume gratuit\n\nCas d'usage :\n\n– Films : des dialogues calmes interrompus par des publicités, musiques et effets sonores forts\n– Jeux : quand on ne peut pas régler finement le volume de sons mal mixés\n– Regarder des vidéos et des streams : on peut aussi tenter de réduire les sons forts et d'égaliser la dynamique",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "Historique du niveau"),
];

const PT: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Limitador ativado"),
    ("Enable", "Ativar"),
    ("Disable", "Desativar"),
    ("Threshold", "Limite, dBFS"),
    ("Release", "Retorno, ms"),
    ("Show", "Mostrar"),
    ("Exit", "Sair"),
    ("Language", "Idioma"),
    ("About", "Sobre"),
    ("AboutTitle", "Sobre"),
    (
        "AboutIntro",
        "Limitador de volume gratuito\n\nCasos de uso:\n\n– Filmes: diálogos calmos interrompidos por anúncios, música e efeitos sonoros altos\n– Jogos: quando não é possível ajustar com precisão o volume de sons mal mixados\n– Assistir a vídeos e streams: também é possível tentar reduzir sons altos e equilibrar a dinâmica",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "Histórico de nível"),
];

const ID: Table = &[
    ("Title", "EarSafe"),
    ("LimiterOn", "Limiter aktif"),
    ("Enable", "Aktifkan"),
    ("Disable", "Nonaktifkan"),
    ("Threshold", "Ambang, dBFS"),
    ("Release", "Kembali, ms"),
    ("Show", "Tampilkan"),
    ("Exit", "Keluar"),
    ("Language", "Bahasa"),
    ("About", "Tentang"),
    ("AboutTitle", "Tentang"),
    (
        "AboutIntro",
        "Pembatas volume gratis\n\nContoh penggunaan:\n\n– Film: dialog tenang disela oleh iklan, musik, dan efek suara yang keras\n– Game: ketika volume suara yang kurang rapi tidak bisa diatur dengan halus\n– Menonton video dan streaming: juga bisa mencoba mengurangi suara keras dan meratakan dinamika",
    ),
    ("AboutAuthor", "Vibecoder: tg @Boykovid · vk @Boykuser"),
    ("TrayText", "EarSafe"),
    ("Version", "v1.0"),
    ("LevelHistory", "Riwayat level"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Эталонный список ключей интерфейса. Тест следит, чтобы у КАЖДОГО языка
    /// были ровно эти ключи (без пропусков и без лишних), с непустым переводом.
    const KEYS: &[&str] = &[
        "Title",
        "LimiterOn",
        "Enable",
        "Disable",
        "Threshold",
        "Release",
        "Show",
        "Exit",
        "Language",
        "About",
        "AboutTitle",
        "AboutIntro",
        "AboutAuthor",
        "TrayText",
        "Version",
        "LevelHistory",
    ];

    #[test]
    fn every_language_has_every_key() {
        for &lang in &Lang::ALL {
            let tbl = table(lang);
            for &key in KEYS {
                assert!(
                    tbl.iter().any(|(k, _)| *k == key),
                    "{lang:?}: отсутствует ключ `{key}`"
                );
                assert!(
                    !lang.t(key).trim().is_empty(),
                    "{lang:?}: пустой перевод ключа `{key}`"
                );
            }
        }
    }

    #[test]
    fn no_extra_keys_in_any_language() {
        for &lang in &Lang::ALL {
            for (key, _) in table(lang) {
                assert!(
                    KEYS.contains(key),
                    "{lang:?}: лишний ключ `{key}`, отсутствующий в эталонном списке"
                );
            }
        }
    }

    #[test]
    fn language_names_and_keys_are_unique_and_nonempty() {
        let mut natives = Vec::new();
        let mut keys = Vec::new();
        for &lang in &Lang::ALL {
            let native = lang.native();
            let key = lang.key();
            assert!(!native.trim().is_empty(), "{lang:?}: пустое название языка");
            assert!(!key.trim().is_empty(), "{lang:?}: пустой ключ языка");
            assert!(
                !natives.contains(&native),
                "дубликат названия языка: {native}"
            );
            assert!(!keys.contains(&key), "дубликат ключа языка: {key}");
            natives.push(native);
            keys.push(key);
        }
        assert_eq!(Lang::ALL.len(), 9, "должно быть ровно 9 языков");
    }

    #[test]
    fn unknown_key_falls_back_to_key_itself() {
        for &lang in &Lang::ALL {
            assert_eq!(lang.t("NoSuchKey"), "NoSuchKey");
        }
    }
}
