//! Idioma de la app. Cada texto se escribe en español y en inglés en el mismo lugar donde se usa:
//!
//! - [`t!`] para textos fijos: `t!("Cerrar", "Close")`.
//! - [`tf!`] para textos con datos (como `format!`): `tf!("Nota {n}", "Grade {n}")`.
//!
//! El idioma es uno solo para todo el proceso. En la app nativa hay dos (la interfaz y la app):
//! la interfaz le avisa a la app con el comando `set_language`.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Es,
    En,
}

impl Lang {
    /// Código del idioma ("es", "en").
    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
        }
    }

    /// Lee un código como "es", "en" o "en-US". `None` si es otro idioma.
    pub fn from_code(code: &str) -> Option<Self> {
        match code.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "es" => Some(Self::Es),
            "en" => Some(Self::En),
            _ => None,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

/// El idioma actual (español si no se eligió otro).
pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::En,
        _ => Lang::Es,
    }
}

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

/// Texto fijo en el idioma actual: español, inglés.
#[macro_export]
macro_rules! t {
    ($es:literal, $en:literal $(,)?) => {
        match $crate::lang() {
            $crate::Lang::Es => $es,
            $crate::Lang::En => $en,
        }
    };
}

/// Como `format!`, en el idioma actual: español, inglés y los argumentos (comunes a los dos).
#[macro_export]
macro_rules! tf {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::lang() {
            $crate::Lang::Es => format!($es $(, $arg)*),
            $crate::Lang::En => format!($en $(, $arg)*),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // Una sola prueba: el idioma es global y las pruebas corren en paralelo.
    #[test]
    fn picks_the_current_language() {
        let n = 3;
        assert_eq!(t!("Cerrar", "Close"), "Cerrar");
        set_lang(Lang::En);
        assert_eq!(lang(), Lang::En);
        assert_eq!(t!("Cerrar", "Close"), "Close");
        assert_eq!(tf!("{n} de {}", "{n} of {}", 5), "3 of 5");
        set_lang(Lang::Es);
        assert_eq!(tf!("{n} de {}", "{n} of {}", 5), "3 de 5");

        assert_eq!(Lang::from_code("en-US"), Some(Lang::En));
        assert_eq!(Lang::from_code("ES"), Some(Lang::Es));
        assert_eq!(Lang::from_code("fr"), None);
    }
}
