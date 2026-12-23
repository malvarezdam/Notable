use std::fmt;

use notable_i18n::{t, tf};

use crate::NodeId;

/// Configuración de nota inválida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    NotFinite,
    EmptyScale,
    PassOutOfScale,
    TooManyDecimals,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::NotFinite => t!(
                "la escala tiene valores no numéricos",
                "the scale has non-numeric values"
            ),
            Self::EmptyScale => t!(
                "la nota mínima debe ser menor que la máxima",
                "the lowest grade must be below the highest"
            ),
            Self::PassOutOfScale => t!(
                "la nota de aprobación debe estar dentro de la escala",
                "the passing grade must be within the scale"
            ),
            Self::TooManyDecimals => t!("demasiados decimales", "too many decimals"),
        };
        f.write_str(msg)
    }
}

impl std::error::Error for ConfigError {}

/// Error de una operación sobre el árbol.
#[derive(Clone, Debug, PartialEq)]
pub enum TreeError {
    /// No existe un nodo con ese id.
    NotFound(NodeId),
    /// Ya existe un nodo con ese id (al cargar).
    DuplicateId(NodeId),
    /// El nodo apunta a un padre que no existe (al cargar).
    MissingParent { node: NodeId, parent: NodeId },
    /// El movimiento o la carga formaría un ciclo.
    Cycle(NodeId),
    /// La operación no se puede hacer sobre un nodo borrado (o dentro de uno).
    Deleted(NodeId),
    /// Solo las hojas (nodos sin hijos) tienen nota propia.
    NotALeaf(NodeId),
    /// El peso solo puede expresarse respecto a un ancestro del nodo.
    NotAnAncestor { node: NodeId, base: NodeId },
    /// El nombre está vacío.
    EmptyName,
    /// Nota o peso no numérico (NaN o infinito), o peso negativo.
    InvalidNumber,
    /// Configuración de nota inválida.
    Config(ConfigError),
    /// Regla opcional inválida (número no válido, reemplazo de sí mismo o de algo que no es un
    /// hermano, o reemplazo y eximición a la vez en el mismo nodo).
    InvalidRule,
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => {
                f.write_str(&tf!("no existe el nodo {id}", "item {id} does not exist"))
            }
            Self::DuplicateId(id) => f.write_str(&tf!("id repetido: {id}", "duplicate id: {id}")),
            Self::MissingParent { node, parent } => f.write_str(&tf!(
                "el nodo {node} apunta a un padre inexistente {parent}",
                "item {node} points to a missing parent {parent}"
            )),
            Self::Cycle(id) => f.write_str(&tf!(
                "el nodo {id} quedaría dentro de sí mismo",
                "item {id} would end up inside itself"
            )),
            Self::Deleted(id) => {
                f.write_str(&tf!("el nodo {id} está borrado", "item {id} is deleted"))
            }
            Self::NotALeaf(id) => f.write_str(&tf!(
                "el nodo {id} tiene hijos; su nota se calcula",
                "item {id} has contents; its grade is calculated"
            )),
            Self::NotAnAncestor { node, base } => f.write_str(&tf!(
                "{base} no es un ancestro de {node}",
                "{base} is not above {node}"
            )),
            Self::EmptyName => f.write_str(t!(
                "el nombre no puede estar vacío",
                "the name cannot be empty"
            )),
            Self::InvalidNumber => f.write_str(t!("número inválido", "invalid number")),
            Self::Config(e) => f.write_str(&tf!(
                "configuración de nota inválida: {e}",
                "invalid grade settings: {e}"
            )),
            Self::InvalidRule => f.write_str(t!("regla inválida", "invalid rule")),
        }
    }
}

impl std::error::Error for TreeError {}

impl From<ConfigError> for TreeError {
    fn from(e: ConfigError) -> Self {
        Self::Config(e)
    }
}
