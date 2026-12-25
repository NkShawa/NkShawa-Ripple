use super::*;
use slint::ComponentHandle;
use std::sync::OnceLock;

struct Language {
    code: &'static str,
    name: &'static str,
    english: &'static str,
    dictionary: &'static str,
    flag: &'static [u8],
}
const LANGUAGES: &[Language] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));
type Catalog = HashMap<String, String>;

fn language(code: &str) -> &'static Language {
    LANGUAGES
        .iter()
        .find(|l| l.code == code)
        .unwrap_or(&LANGUAGES[0])
}

#[derive(Default)]
struct Translator {
    code: String,
    text: Catalog,
}
impl Translator {
    fn lookup(&mut self, code: &str, key: &str) -> slint::SharedString {
        if self.code != code || self.text.is_empty() {
            let locale = language(code);
            self.text = serde_json::from_str(locale.dictionary).unwrap_or_default();
            self.code = code.into();
        }
        // The catalog worker and older UI states still use Ukrainian status messages.
        static ALIASES: OnceLock<Catalog> = OnceLock::new();
        let aliases = ALIASES
            .get_or_init(|| serde_json::from_str(include_str!("../locales/status.json")).unwrap());
        let original = aliases.get(key).map(String::as_str).unwrap_or(key);
        if let Some(value) = self.text.get(original) {
            return value.as_str().into();
        }
        if !key.is_ascii() && key.len() < 450 {
            for (pattern, original) in aliases.iter().filter(|(s, _)| s.contains('{')) {
                let (Some(open), Some(close)) = (pattern.find('{'), pattern.find('}')) else {
                    continue;
                };
                let Some(part) = key
                    .strip_prefix(&pattern[..open])
                    .and_then(|v| v.strip_suffix(&pattern[close + 1..]))
                else {
                    continue;
                };
                if let Some(target) = self.text.get(original) {
                    return target.replacen(&pattern[open..=close], part, 1).into();
                }
            }
        }
        if let Some((prefix, tail)) = key.split_once(" · ") {
            if let Some(base) = aliases.get(prefix).and_then(|k| self.text.get(k)) {
                return format!("{base} · {tail}").into();
            }
        }
        key.into()
    }
}

fn attach<'a>(words: Words<'a>, code: &str) {
    let catalog = RefCell::new(Translator::default());
    words.on_lookup(move |lang, key| catalog.borrow_mut().lookup(lang.as_str(), key.as_str()));
    words.on_station_description(|lang, value| {
        broadcast::description(value.as_str(), lang.as_str()).into()
    });
    words.set_code(language(code).code.into());
}

fn options() -> Vec<LanguageOption> {
    LANGUAGES
        .iter()
        .map(|l| LanguageOption {
            code: l.code.into(),
            native_name: l.name.into(),
            english: l.english.into(),
            flag: Image::load_from_svg_data(l.flag).unwrap_or_default(),
        })
        .collect()
}
pub(super) fn text(w: &App, key: &str) -> String {
    w.global::<Words>()
        .invoke_lookup(w.global::<Words>().get_code(), key.into())
        .to_string()
}

pub(super) fn install(w: &App, captions: &CaptionWindow, cfg: &Pref) {
    let code = language(&cfg.language);
    attach(w.global::<Words>(), code.code);
    attach(captions.global::<Words>(), code.code);
    w.set_language_name(code.name.into());
    let all = options();
    w.set_languages(ModelRc::new(VecModel::from(all.clone())));
    let weak = w.as_weak();
    w.on_language_filter(move |q| {
        if let Some(w) = weak.upgrade() {
            let query = q.trim().to_lowercase();
            let matches = all
                .iter()
                .filter(|entry| {
                    let alias = match entry.code.as_str() {
                        "uk" => "українська українською",
                        "be" => "білоруська беларуская білоруською",
                        "crh" | "crh-Latn" => {
                            "кримськотатарська кримська къырымтатар qırımtatarca crimean tatar"
                        }
                        "en" => "англійська англійською english",
                        "pl" => "польська польською",
                        "de" => "німецька",
                        "fr" => "французька",
                        "es" => "іспанська",
                        _ => "",
                    };
                    query.is_empty()
                        || entry.code.eq_ignore_ascii_case(&query)
                        || entry.native_name.to_lowercase().contains(&query)
                        || entry.english.to_lowercase().contains(&query)
                        || alias.contains(&query)
                })
                .cloned()
                .collect::<Vec<_>>();
            w.set_languages(ModelRc::new(VecModel::from(matches)));
        }
    });
    if !cfg.welcomed && !cfg!(feature = "lab") {
        w.set_welcome(0);
    }
}
impl Player {
    pub(super) fn set_language(&mut self, w: &App, captions: &CaptionWindow, code: &str) {
        let lang = language(code);
        self.cfg.language = lang.code.to_string();
        w.global::<Words>().set_code(lang.code.into());
        captions.global::<Words>().set_code(lang.code.into());
        w.set_language_name(lang.name.into());
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fields(value: &str) -> Vec<&str> {
        value
            .split('{')
            .skip(1)
            .map(|s| s.split_once('}').expect("unclosed format field").0)
            .collect()
    }

    #[test]
    fn dictionaries_and_flags() {
        let english: Catalog = serde_json::from_str(language("en").dictionary).unwrap();
        assert_eq!(language("missing").code, "en");
        for lang in LANGUAGES {
            let catalog: Catalog = serde_json::from_str(lang.dictionary).unwrap();
            assert!(
                english
                    .keys()
                    .all(|k| catalog.get(k).is_some_and(|v| !v.trim().is_empty())),
                "{}",
                lang.code
            );
            for (key, source) in &english {
                assert_eq!(
                    fields(source),
                    fields(&catalog[key]),
                    "invalid placeholders in {} for {key}",
                    lang.code
                );
            }
            assert!(lang.flag.len() > 70);
        }
        for code in ["uk", "be", "crh", "crh-Latn", "de", "fr", "pl"] {
            assert_eq!(language(code).code, code);
            assert_ne!(Translator::default().lookup(code, "Settings"), "Settings");
        }
    }
}

pub(super) fn translation_language(code:&str)->&'static str {language(code).english}
