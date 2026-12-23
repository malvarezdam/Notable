//! Orden con que se muestra una lista. Es solo visual: no cambia el orden guardado.

use std::cmp::Ordering;

use crate::Item;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortBy {
    /// El orden que puso el usuario.
    #[default]
    Manual,
    Name,
    /// De la nota más alta a la más baja.
    Highest,
    /// De la nota más baja a la más alta.
    Lowest,
    /// Primero lo que más pesa (o tiene más créditos).
    Weight,
    /// Primero lo que le faltan notas.
    Pending,
}

impl SortBy {
    pub const ALL: [Self; 6] = [
        Self::Manual,
        Self::Name,
        Self::Highest,
        Self::Lowest,
        Self::Weight,
        Self::Pending,
    ];

    /// Código para guardar la preferencia.
    pub fn code(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Name => "name",
            Self::Highest => "highest",
            Self::Lowest => "lowest",
            Self::Weight => "weight",
            Self::Pending => "pending",
        }
    }

    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|s| s.code() == code)
            .unwrap_or_default()
    }
}

/// Texto en minúsculas y sin tildes, para buscar y ordenar.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

/// Parte un nombre en textos y números, para que "Certamen 2" vaya antes que "Certamen 10".
/// La ñ va después de la n.
fn name_key(name: &str) -> Vec<(u64, String)> {
    let mut parts: Vec<(u64, String)> = Vec::new();
    let mut digits = String::new();
    let mut text = String::new();
    for c in fold(name).chars() {
        if c.is_ascii_digit() {
            if !text.is_empty() {
                parts.push((u64::MAX, std::mem::take(&mut text)));
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                parts.push((digits.parse().unwrap_or(u64::MAX - 1), String::new()));
                digits.clear();
            }
            match c {
                'ñ' => text.push_str("n\u{10FFFF}"),
                c => text.push(c),
            }
        }
    }
    if !digits.is_empty() {
        parts.push((digits.parse().unwrap_or(u64::MAX - 1), String::new()));
    }
    if !text.is_empty() {
        parts.push((u64::MAX, text));
    }
    parts
}

/// Lugar de la nota en su escala (0–1), para comparar notas de escalas distintas.
fn relative(item: &Item) -> Option<f64> {
    let range = item.scale.max - item.scale.min;
    item.value
        .filter(|_| range > 0.0)
        .map(|v| (v - item.scale.min) / range)
}

/// De mayor a menor; lo que no tiene valor va al final.
fn descending(a: Option<f64>, b: Option<f64>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => b.total_cmp(&a),
        (a, b) => b.is_some().cmp(&a.is_some()),
    }
}

/// Ordena los elementos. Los empates conservan el orden del usuario.
pub fn sort_items(items: &mut [Item], by: SortBy) {
    match by {
        SortBy::Manual => {}
        SortBy::Name => items.sort_by_cached_key(|i| name_key(&i.name)),
        SortBy::Highest => items.sort_by(|a, b| descending(relative(a), relative(b))),
        SortBy::Lowest => items.sort_by(|a, b| {
            // Al revés, pero dejando igual al final lo que no tiene nota.
            descending(relative(a).map(|v| -v), relative(b).map(|v| -v))
        }),
        SortBy::Weight => items.sort_by(|a, b| {
            let weight = |i: &Item| (!i.is_factor).then_some(i.share);
            descending(weight(a), weight(b))
        }),
        SortBy::Pending => items.sort_by_key(|i| i.complete),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scale;

    fn item(name: &str, value: Option<f64>, max: f64, share: f64) -> Item {
        Item {
            id: name.to_owned(),
            name: name.to_owned(),
            is_leaf: true,
            grade: value,
            value,
            display: String::new(),
            complete: value.is_some(),
            passed: None,
            children: 0,
            scale: Scale {
                min: 0.0,
                max,
                decimals: 1,
            },
            weight: None,
            weight_base: None,
            weight_note: None,
            credits: None,
            is_factor: false,
            excluded: false,
            share,
            effect: None,
            badges: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn sorted(by: SortBy) -> Vec<String> {
        let mut items = vec![
            item("Certamen 10", Some(5.0), 10.0, 20.0),
            item("certamen 2", None, 10.0, 50.0),
            item("Álgebra", Some(90.0), 100.0, 10.0),
            item("Zoología", Some(2.0), 10.0, 20.0),
        ];
        sort_items(&mut items, by);
        items.into_iter().map(|i| i.name).collect()
    }

    #[test]
    fn sorts_by_each_criterion() {
        let manual = ["Certamen 10", "certamen 2", "Álgebra", "Zoología"];
        assert_eq!(sorted(SortBy::Manual), manual);
        assert_eq!(
            sorted(SortBy::Name),
            ["Álgebra", "certamen 2", "Certamen 10", "Zoología"]
        );
        // 90/100 es más alto que 5/10; sin nota va al final en los dos sentidos.
        assert_eq!(
            sorted(SortBy::Highest),
            ["Álgebra", "Certamen 10", "Zoología", "certamen 2"]
        );
        assert_eq!(
            sorted(SortBy::Lowest),
            ["Zoología", "Certamen 10", "Álgebra", "certamen 2"]
        );
        assert_eq!(
            sorted(SortBy::Weight),
            ["certamen 2", "Certamen 10", "Zoología", "Álgebra"]
        );
        assert_eq!(
            sorted(SortBy::Pending),
            ["certamen 2", "Certamen 10", "Álgebra", "Zoología"]
        );
    }

    #[test]
    fn spanish_letters() {
        assert_eq!(fold("Cálculo Ñandú"), "calculo ñandu");
        assert!(name_key("Ñandú") > name_key("Nube"));
        assert!(name_key("Ñandú") < name_key("Oso"));
    }

    #[test]
    fn codes_round_trip() {
        for by in SortBy::ALL {
            assert_eq!(SortBy::from_code(by.code()), by);
        }
        assert_eq!(SortBy::from_code("otro"), SortBy::Manual);
    }
}
