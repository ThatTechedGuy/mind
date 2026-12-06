//! The direction of a sort operation, for a table column and for a database view.

/// The direction of a sort operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortDirection {
    /// The smallest value comes first: A before Z, 1 before 2.
    Ascending,
    /// The largest value comes first: Z before A, 2 before 1.
    Descending,
}
