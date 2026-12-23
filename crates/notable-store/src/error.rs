use std::fmt;

use notable_core::TreeError;
use notable_i18n::tf;

/// Error del guardado local.
#[derive(Debug)]
pub enum StoreError {
    /// Error de SQLite.
    #[cfg(not(target_arch = "wasm32"))]
    Sqlite(rusqlite::Error),
    /// El almacenamiento del navegador falló (lleno o bloqueado).
    Storage(String),
    /// Error al leer o escribir un archivo de respaldo.
    Io(std::io::Error),
    /// Una fila guardada no es un nodo válido.
    CorruptRow {
        id: String,
        error: serde_json::Error,
    },
    /// Una fila tiene un id que no es un UUID.
    InvalidId(String),
    /// Los nodos guardados (o importados) no forman un árbol válido.
    Tree(TreeError),
    /// La base de datos es de una versión más nueva de la app.
    NewerSchema { found: u32, supported: u32 },
    /// El respaldo no es un archivo de Notable, o es de una versión más nueva.
    InvalidBackup(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Sqlite(e) => f.write_str(&tf!(
                "error de la base de datos: {e}",
                "database error: {e}"
            )),
            Self::Storage(e) => f.write_str(&tf!(
                "no se pudo usar el almacenamiento del navegador: {e}",
                "could not use the browser storage: {e}"
            )),
            Self::Io(e) => f.write_str(&tf!("error de archivo: {e}", "file error: {e}")),
            Self::CorruptRow { id, error } => f.write_str(&tf!(
                "el nodo guardado {id} está dañado: {error}",
                "saved item {id} is damaged: {error}"
            )),
            Self::InvalidId(id) => {
                f.write_str(&tf!("id guardado inválido: {id}", "invalid saved id: {id}"))
            }
            Self::Tree(e) => f.write_str(&tf!(
                "los datos no forman un árbol válido: {e}",
                "the data is not a valid tree: {e}"
            )),
            Self::NewerSchema { found, supported } => f.write_str(&tf!(
                "la base de datos es de una versión más nueva de Notable (esquema {found}, esta \
                 versión entiende hasta {supported}); actualiza la app",
                "the database is from a newer version of Notable (schema {found}, this version \
                 supports up to {supported}); update the app"
            )),
            Self::InvalidBackup(msg) => {
                f.write_str(&tf!("respaldo inválido: {msg}", "invalid backup: {msg}"))
            }
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Sqlite(e) => Some(e),
            Self::Io(e) => Some(e),
            Self::CorruptRow { error, .. } => Some(error),
            Self::Tree(e) => Some(e),
            Self::NewerSchema { .. }
            | Self::InvalidBackup(_)
            | Self::InvalidId(_)
            | Self::Storage(_) => None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sqlite(e)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<TreeError> for StoreError {
    fn from(e: TreeError) -> Self {
        Self::Tree(e)
    }
}
