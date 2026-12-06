//! The signatures of the page properties module: read and change the YAML of a page (PRD S2).

use std::error::Error;
use std::fmt;

/// The name of a page property: one key of the YAML at the top of a page file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PropertyName(String);

impl PropertyName {
    /// Makes a property name.
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// Returns the name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The value of a page property, as the YAML gives it.
///
/// The YAML has no property types. The schema of a database gives the type of each property.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    /// The key has no value.
    Empty,
    /// A text. A date is also a text in the YAML, for example `2026-12-06`.
    Text(String),
    /// A number.
    Number(f64),
    /// `true` or `false`.
    Checkbox(bool),
    /// A list of texts.
    TextList(Vec<String>),
    /// YAML that has none of the other forms. The value is its exact text.
    OtherYaml(String),
}

/// One page property: a name and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct PageProperty {
    name: PropertyName,
    value: PropertyValue,
}

impl PageProperty {
    /// Makes a page property.
    pub fn new(name: PropertyName, value: PropertyValue) -> Self {
        Self { name, value }
    }

    /// Returns the name of the property.
    pub fn name(&self) -> &PropertyName {
        &self.name
    }

    /// Returns the value of the property.
    pub fn value(&self) -> &PropertyValue {
        &self.value
    }
}

/// The error for page properties that are not a YAML mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidPropertiesYaml {
    problem: String,
}

impl InvalidPropertiesYaml {
    /// Makes an error. `problem` is the message of the YAML library, in lower case.
    pub fn new(problem: &str) -> Self {
        Self {
            problem: problem.to_owned(),
        }
    }
}

impl fmt::Display for InvalidPropertiesYaml {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the page properties are not a YAML mapping: {}",
            self.problem
        )
    }
}

impl Error for InvalidPropertiesYaml {}

/// Reads and changes the YAML text of the page properties.
///
/// `properties_yaml` is the text that [`Page::properties_yaml`] returns.
/// Each implementation must keep this behaviour: a change to one key keeps all other bytes of
/// the text, also the comments and the order of the keys.
///
/// [`Page::properties_yaml`]: crate::contract::pages::Page::properties_yaml
pub trait PropertiesYamlEditor {
    /// Returns each property, in the order of the text.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a YAML mapping.
    fn read_page_properties(
        &self,
        properties_yaml: &str,
    ) -> Result<Vec<PageProperty>, InvalidPropertiesYaml>;

    /// Returns the text with a new value for one property.
    ///
    /// A property that the text does not have goes to the end of the text.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a YAML mapping.
    fn replace_page_property(
        &self,
        properties_yaml: &str,
        property: &PageProperty,
    ) -> Result<String, InvalidPropertiesYaml>;

    /// Returns the text with a new name for one property. Its value and its position stay.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a YAML mapping.
    fn rename_page_property(
        &self,
        properties_yaml: &str,
        name: &PropertyName,
        new_name: &PropertyName,
    ) -> Result<String, InvalidPropertiesYaml>;

    /// Returns the text without one property.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a YAML mapping.
    fn remove_page_property(
        &self,
        properties_yaml: &str,
        name: &PropertyName,
    ) -> Result<String, InvalidPropertiesYaml>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_gives_its_name_and_its_value() {
        let property = PageProperty::new(
            PropertyName::new("Tags"),
            PropertyValue::TextList(vec![String::from("home"), String::from("work")]),
        );
        assert_eq!(property.name().as_str(), "Tags");
        assert_eq!(
            property.value(),
            &PropertyValue::TextList(vec![String::from("home"), String::from("work")])
        );
    }

    #[test]
    fn error_message_gives_the_problem() {
        let error = InvalidPropertiesYaml::new("the text is a list");
        assert_eq!(
            error.to_string(),
            "the page properties are not a YAML mapping: the text is a list"
        );
    }
}
