//! The signatures of the database module: the schema, the views, and the queries of a database
//! (PRD D1, D2, D4).
//!
//! The keys of `_db.yml` are not in the contract. The owner decides them.

use std::error::Error;
use std::fmt;

use crate::contract::content_colours::ContentColour;
use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::page_properties::{PageProperty, PropertyName};
use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::sort_direction::SortDirection;
use crate::contract::vault_file_error::VaultFileError;

/// One option of a select property or of a multi-select property.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SelectOption {
    name: String,
    colour: Option<ContentColour>,
}

impl SelectOption {
    /// Makes an option. `None` is the default colour of the design standard.
    pub fn new(name: &str, colour: Option<ContentColour>) -> Self {
        Self {
            name: name.to_owned(),
            colour,
        }
    }

    /// Returns the name of the option. A row has this text as its value.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the colour of the option.
    pub fn colour(&self) -> Option<ContentColour> {
        self.colour
    }
}

/// The type of a database property (PRD D2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DatabasePropertyType {
    /// A text.
    Text,
    /// A number.
    Number,
    /// One option of a list.
    Select(Vec<SelectOption>),
    /// Zero or more options of a list.
    MultiSelect(Vec<SelectOption>),
    /// A date, as the text `YYYY-MM-DD`.
    Date,
    /// A checkbox.
    Checkbox,
    /// A web address.
    Url,
    /// Links to rows of a database. The value is the folder of that database.
    Relation(VaultPath),
}

/// One property of a database: one column of the table view.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DatabaseProperty {
    name: PropertyName,
    property_type: DatabasePropertyType,
}

impl DatabaseProperty {
    /// Makes a database property.
    pub fn new(name: PropertyName, property_type: DatabasePropertyType) -> Self {
        Self {
            name,
            property_type,
        }
    }

    /// Returns the name: the YAML key in each row page.
    pub fn name(&self) -> &PropertyName {
        &self.name
    }

    /// Returns the type of the property.
    pub fn property_type(&self) -> &DatabasePropertyType {
        &self.property_type
    }
}

/// The condition of a filter on one property.
///
/// A select property and a URL property use the text conditions. A multi-select property and
/// a relation property use the list conditions. A date is a text in the form `YYYY-MM-DD`.
#[derive(Debug, Clone, PartialEq)]
pub enum DatabaseFilterCondition {
    /// The row has no value.
    IsEmpty,
    /// The row has a value.
    IsNotEmpty,
    /// The text is equal to this text.
    TextIs(String),
    /// The text is not equal to this text.
    TextIsNot(String),
    /// The text contains this text.
    TextContains(String),
    /// The text does not contain this text.
    TextDoesNotContain(String),
    /// The number is equal to this number.
    NumberIs(f64),
    /// The number is not equal to this number.
    NumberIsNot(f64),
    /// The number is less than this number.
    NumberIsLessThan(f64),
    /// The number is greater than this number.
    NumberIsGreaterThan(f64),
    /// The date is this date.
    DateIs(String),
    /// The date is before this date.
    DateIsBefore(String),
    /// The date is after this date.
    DateIsAfter(String),
    /// The checkbox has this state.
    CheckboxIs(bool),
    /// The list contains this text.
    ListContains(String),
    /// The list does not contain this text.
    ListDoesNotContain(String),
}

/// One filter of a view: a property and a condition.
#[derive(Debug, Clone, PartialEq)]
pub struct DatabaseFilter {
    property: PropertyName,
    condition: DatabaseFilterCondition,
}

impl DatabaseFilter {
    /// Makes a filter.
    pub fn new(property: PropertyName, condition: DatabaseFilterCondition) -> Self {
        Self {
            property,
            condition,
        }
    }

    /// Returns the property that the filter examines.
    pub fn property(&self) -> &PropertyName {
        &self.property
    }

    /// Returns the condition.
    pub fn condition(&self) -> &DatabaseFilterCondition {
        &self.condition
    }
}

/// One sort of a view: a property and a direction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DatabaseSort {
    property: PropertyName,
    direction: SortDirection,
}

impl DatabaseSort {
    /// Makes a sort.
    pub fn new(property: PropertyName, direction: SortDirection) -> Self {
        Self {
            property,
            direction,
        }
    }

    /// Returns the property that gives the order.
    pub fn property(&self) -> &PropertyName {
        &self.property
    }

    /// Returns the direction.
    pub fn direction(&self) -> SortDirection {
        self.direction
    }
}

/// The layout of a view (PRD D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DatabaseViewLayout {
    /// One line for each row and one column for each property.
    #[default]
    Table,
    /// One card for each row, in one column for each group.
    Board,
}

/// One view of a database, with its filters, its sorts, and its group (PRD D4).
#[derive(Debug, Clone, PartialEq)]
pub struct DatabaseView {
    name: String,
    layout: DatabaseViewLayout,
    filters: Vec<DatabaseFilter>,
    sorts: Vec<DatabaseSort>,
    group_property: Option<PropertyName>,
}

impl DatabaseView {
    /// Makes a view. A row must pass each filter. The first sort has priority.
    pub fn new(
        name: &str,
        layout: DatabaseViewLayout,
        filters: Vec<DatabaseFilter>,
        sorts: Vec<DatabaseSort>,
        group_property: Option<PropertyName>,
    ) -> Self {
        Self {
            name: name.to_owned(),
            layout,
            filters,
            sorts,
            group_property,
        }
    }

    /// Returns the name of the view.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the layout.
    pub fn layout(&self) -> DatabaseViewLayout {
        self.layout
    }

    /// Returns the filters.
    pub fn filters(&self) -> &[DatabaseFilter] {
        &self.filters
    }

    /// Returns the sorts.
    pub fn sorts(&self) -> &[DatabaseSort] {
        &self.sorts
    }

    /// Returns the property that divides the rows into groups, if the view has one.
    pub fn group_property(&self) -> Option<&PropertyName> {
        self.group_property.as_ref()
    }
}

/// The content of the `_db.yml` file of a database: its properties and its views.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Database {
    properties: Vec<DatabaseProperty>,
    views: Vec<DatabaseView>,
}

impl Database {
    /// Makes a database. The order of the properties is the order of the table columns.
    pub fn new(properties: Vec<DatabaseProperty>, views: Vec<DatabaseView>) -> Self {
        Self { properties, views }
    }

    /// Returns the properties.
    pub fn properties(&self) -> &[DatabaseProperty] {
        &self.properties
    }

    /// Returns the views.
    pub fn views(&self) -> &[DatabaseView] {
        &self.views
    }
}

/// One row of a query result: a page of the database folder and its properties.
#[derive(Debug, Clone, PartialEq)]
pub struct DatabaseRow {
    page: PagePath,
    properties: Vec<PageProperty>,
}

impl DatabaseRow {
    /// Makes a row.
    pub fn new(page: PagePath, properties: Vec<PageProperty>) -> Self {
        Self { page, properties }
    }

    /// Returns the page of the row.
    pub fn page(&self) -> &PagePath {
        &self.page
    }

    /// Returns the properties that the page has.
    pub fn properties(&self) -> &[PageProperty] {
        &self.properties
    }
}

/// The rows of a query result that have one value of the group property.
#[derive(Debug, Clone, PartialEq)]
pub struct DatabaseRowGroup {
    group_value: Option<String>,
    rows: Vec<DatabaseRow>,
}

impl DatabaseRowGroup {
    /// Makes a group. `group_value` is `None` for the rows with no value, and for a view with
    /// no group property.
    pub fn new(group_value: Option<String>, rows: Vec<DatabaseRow>) -> Self {
        Self { group_value, rows }
    }

    /// Returns the value of the group property that each row of the group has.
    pub fn group_value(&self) -> Option<&str> {
        self.group_value.as_deref()
    }

    /// Returns the rows, in the order of the sorts.
    pub fn rows(&self) -> &[DatabaseRow] {
        &self.rows
    }
}

/// The error for a database that Mind cannot read, write, or query.
#[derive(Debug)]
pub enum DatabaseError {
    /// Mind cannot read or write the `_db.yml` file.
    VaultFile(VaultFileError),
    /// The `_db.yml` file is not a correct schema.
    InvalidSchema {
        /// The problem, in lower case.
        problem: String,
    },
    /// Mind cannot read the rows from `index.db`.
    Index(LocalDatabaseError),
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VaultFile(_) => formatter.write_str("the `_db.yml` file is not available"),
            Self::InvalidSchema { problem } => {
                write!(formatter, "the `_db.yml` file is not correct: {problem}")
            }
            Self::Index(_) => formatter.write_str("the rows of the database are not available"),
        }
    }
}

impl Error for DatabaseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::VaultFile(cause) => Some(cause),
            Self::InvalidSchema { .. } => None,
            Self::Index(cause) => Some(cause),
        }
    }
}

/// Reads and writes the `_db.yml` file of a database folder.
///
/// Each implementation must write the file through the write path ([`VaultWriter`]).
///
/// [`VaultWriter`]: crate::contract::vault_writes::VaultWriter
pub trait DatabaseFiles {
    /// Returns the properties and the views of the database in `folder`.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder has no `_db.yml` file, or if the file is not correct.
    fn read_database(&self, folder: &VaultPath) -> Result<Database, DatabaseError>;

    /// Writes the properties and the views of the database in `folder`. A folder with no
    /// `_db.yml` file becomes a database.
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot write the file.
    fn write_database(
        &mut self,
        folder: &VaultPath,
        database: &Database,
    ) -> Result<(), DatabaseError>;
}

/// Finds the rows of a view.
///
/// Each implementation must keep this behaviour:
/// - It reads `index.db`, not the row files.
/// - A filter on 10,000 rows takes less than 50 ms.
pub trait DatabaseQuery {
    /// Returns the rows of the database in `folder` that pass each filter of `view`.
    ///
    /// The rows are in groups, in the order of the sorts. A view with no group property gives
    /// one group.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails.
    fn query_database(
        &self,
        folder: &VaultPath,
        view: &DatabaseView,
    ) -> Result<Vec<DatabaseRowGroup>, DatabaseError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::page_properties::PropertyValue;

    #[test]
    fn database_keeps_its_properties_and_its_views() {
        let status = PropertyName::new("Status");
        let options = vec![
            SelectOption::new("To do", None),
            SelectOption::new("Done", Some(ContentColour::Green)),
        ];
        let view = DatabaseView::new(
            "Board",
            DatabaseViewLayout::Board,
            vec![DatabaseFilter::new(
                PropertyName::new("Price"),
                DatabaseFilterCondition::NumberIsLessThan(10.0),
            )],
            vec![DatabaseSort::new(status.clone(), SortDirection::Ascending)],
            Some(status.clone()),
        );
        let database = Database::new(
            vec![DatabaseProperty::new(
                status.clone(),
                DatabasePropertyType::Select(options.clone()),
            )],
            vec![view.clone()],
        );

        let property = &database.properties()[0];
        assert_eq!(property.name(), &status);
        assert_eq!(
            property.property_type(),
            &DatabasePropertyType::Select(options)
        );
        assert_eq!(database.views(), [view]);
        let view = &database.views()[0];
        assert_eq!(view.name(), "Board");
        assert_eq!(view.layout(), DatabaseViewLayout::Board);
        assert_eq!(view.filters()[0].property().as_str(), "Price");
        assert_eq!(
            view.filters()[0].condition(),
            &DatabaseFilterCondition::NumberIsLessThan(10.0)
        );
        assert_eq!(view.sorts()[0].direction(), SortDirection::Ascending);
        assert_eq!(view.sorts()[0].property(), &status);
        assert_eq!(view.group_property(), Some(&status));
    }

    #[test]
    fn select_option_keeps_its_name_and_its_colour() {
        let option = SelectOption::new("Done", Some(ContentColour::Green));
        assert_eq!(option.name(), "Done");
        assert_eq!(option.colour(), Some(ContentColour::Green));
    }

    #[test]
    fn row_group_keeps_its_value_and_its_rows() {
        let row = DatabaseRow::new(
            PagePath::new("Tasks/Buy milk.md").unwrap(),
            vec![PageProperty::new(
                PropertyName::new("Status"),
                PropertyValue::Text(String::from("Done")),
            )],
        );
        let group = DatabaseRowGroup::new(Some(String::from("Done")), vec![row.clone()]);
        assert_eq!(group.group_value(), Some("Done"));
        assert_eq!(group.rows(), std::slice::from_ref(&row));
        assert_eq!(row.page().title(), "Buy milk");
        assert_eq!(row.properties().len(), 1);
    }

    #[test]
    fn error_message_gives_the_problem_of_the_schema() {
        let error = DatabaseError::InvalidSchema {
            problem: String::from("a property has no name"),
        };
        assert_eq!(
            error.to_string(),
            "the `_db.yml` file is not correct: a property has no name"
        );
        assert!(error.source().is_none());
    }
}
