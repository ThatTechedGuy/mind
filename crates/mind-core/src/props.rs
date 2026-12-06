//! Page properties: read and change the YAML at the top of a page with no loss of other bytes.

use std::str::FromStr;

use yaml_edit::{AsYaml, Document, Mapping, Scalar, ScalarValue, YamlFile, YamlNode, YamlValue};

use crate::contract::page_properties::{
    InvalidPropertiesYaml, PageProperty, PropertiesYamlEditor, PropertyName, PropertyValue,
};

/// The largest whole number that an `f64` holds with no rounding: 2 to the power 53.
const LARGEST_EXACT_WHOLE_NUMBER: f64 = 9_007_199_254_740_992.0;

/// Reads and changes page properties with `yaml-edit`.
///
/// `yaml-edit` changes a syntax tree that holds each byte of the text. Thus a change to one key
/// keeps the comments, the blank lines, the quotes, and the order of the other keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct LosslessPropertiesEditor;

impl PropertiesYamlEditor for LosslessPropertiesEditor {
    fn read_page_properties(
        &self,
        properties_yaml: &str,
    ) -> Result<Vec<PageProperty>, InvalidPropertiesYaml> {
        let file = parse_properties_yaml(properties_yaml)?;
        let Some(mapping) = root_mapping(&file) else {
            return Ok(Vec::new());
        };
        let properties = mapping
            .entries()
            .filter_map(|entry| {
                let name = PropertyName::new(&key_text(&entry.key_node()?));
                let value = read_property_value(entry.value_node(), properties_yaml);
                Some(PageProperty::new(name, value))
            })
            .collect();
        Ok(properties)
    }

    fn replace_page_property(
        &self,
        properties_yaml: &str,
        property: &PageProperty,
    ) -> Result<String, InvalidPropertiesYaml> {
        let file = parse_properties_yaml(properties_yaml)?;
        let value = yaml_of_property_value(property.value())?;
        let found = root_mapping(&file)
            .and_then(|mapping| Some((find_property_key(&mapping, property.name())?, mapping)));
        match found {
            Some((key, mapping)) => {
                // `yaml-edit` writes a value again with no old quotes. Thus a write of the same
                // value must not occur, because it changes the bytes.
                if read_property_value(mapping.get(&key), properties_yaml) == *property.value() {
                    return Ok(properties_yaml.to_owned());
                }
                mapping.set(&key, &*value);
            }
            // The parse step accepts only a mapping or no document, thus `set` cannot fail here.
            None => {
                file.set(property.name().as_str(), &*value);
            }
        }
        Ok(file.to_string())
    }

    fn rename_page_property(
        &self,
        properties_yaml: &str,
        name: &PropertyName,
        new_name: &PropertyName,
    ) -> Result<String, InvalidPropertiesYaml> {
        let file = parse_properties_yaml(properties_yaml)?;
        if let Some(mapping) = root_mapping(&file)
            && let Some(key) = find_property_key(&mapping, name)
        {
            mapping.rename_key(&key, new_name.as_str());
        }
        Ok(file.to_string())
    }

    fn remove_page_property(
        &self,
        properties_yaml: &str,
        name: &PropertyName,
    ) -> Result<String, InvalidPropertiesYaml> {
        let file = parse_properties_yaml(properties_yaml)?;
        if let Some(mapping) = root_mapping(&file)
            && let Some(key) = find_property_key(&mapping, name)
        {
            mapping.remove(&key);
        }
        Ok(file.to_string())
    }
}

/// Parses the properties text. Text with no YAML document, such as only comments, is correct.
fn parse_properties_yaml(properties_yaml: &str) -> Result<YamlFile, InvalidPropertiesYaml> {
    let file = YamlFile::from_str(properties_yaml)
        .map_err(|error| InvalidPropertiesYaml::new(&error.to_string().to_lowercase()))?;
    let mut documents = file.documents();
    let first_document = documents.next();
    if documents.next().is_some() {
        return Err(InvalidPropertiesYaml::new(
            "the text has more than one yaml document",
        ));
    }
    if let Some(document) = first_document {
        if document.as_sequence().is_some() {
            return Err(InvalidPropertiesYaml::new("the text is a list"));
        }
        if document.as_mapping().is_none()
            && (document.as_scalar().is_some() || document.as_tagged().is_some())
        {
            return Err(InvalidPropertiesYaml::new("the text is a single value"));
        }
    }
    Ok(file)
}

/// Returns the mapping of the properties, or `None` if the text has no properties.
fn root_mapping(file: &YamlFile) -> Option<Mapping> {
    file.document()?.as_mapping()
}

/// Returns the key of the property with this name.
///
/// The function compares the key text, because `yaml-edit` compares the YAML type also.
/// For the user, the key `2026` is a name and not a number.
fn find_property_key(mapping: &Mapping, name: &PropertyName) -> Option<YamlNode> {
    mapping.keys().find(|key| key_text(key) == name.as_str())
}

/// Returns the text of a key, with no quotes.
fn key_text(key: &YamlNode) -> String {
    match key {
        YamlNode::Scalar(scalar) => scalar.as_string(),
        other => other.to_string(),
    }
}

/// Returns the property value of one YAML value. `properties_yaml` is the full text.
fn read_property_value(value: Option<YamlNode>, properties_yaml: &str) -> PropertyValue {
    let Some(value) = value else {
        return PropertyValue::Empty;
    };
    match &value {
        YamlNode::Scalar(scalar) => read_scalar_value(scalar),
        YamlNode::Sequence(sequence) => read_text_list(sequence.values())
            .unwrap_or_else(|| read_other_yaml(&value, properties_yaml)),
        _ => read_other_yaml(&value, properties_yaml),
    }
}

/// Returns the property value of one scalar, with the types of the YAML 1.2 core schema.
fn read_scalar_value(scalar: &Scalar) -> PropertyValue {
    if scalar.is_null() {
        return PropertyValue::Empty;
    }
    // A quoted value or a block value is always a text, also `"5"` and `"true"`.
    if scalar.is_quoted() || scalar.is_block() {
        return PropertyValue::Text(scalar.as_string());
    }
    if let Some(checkbox) = scalar.as_bool() {
        return PropertyValue::Checkbox(checkbox);
    }
    if let Some(number) = scalar.as_f64() {
        return PropertyValue::Number(number);
    }
    PropertyValue::Text(scalar.as_string())
}

/// Returns a text list if each item of the list is a scalar with a value.
fn read_text_list(items: impl Iterator<Item = YamlNode>) -> Option<PropertyValue> {
    let texts = items
        .map(|item| match item {
            YamlNode::Scalar(scalar) if !scalar.is_null() => Some(scalar.as_string()),
            _ => None,
        })
        .collect::<Option<Vec<String>>>()?;
    Some(PropertyValue::TextList(texts))
}

/// Returns the text of a value that has no other property form.
///
/// The lines of a nested value start at the column of the value in the full text. The function
/// removes this indentation. Thus the text is correct YAML alone, and a write can use it again.
fn read_other_yaml(value: &YamlNode, properties_yaml: &str) -> PropertyValue {
    let start = value.byte_range().start as usize;
    let line_start = properties_yaml[..start]
        .rfind('\n')
        .map_or(0, |line_break| line_break + 1);
    let column = start - line_start;
    let text = value
        .to_string()
        .split_inclusive('\n')
        .map(|line| {
            let spaces = line.len() - line.trim_start_matches(' ').len();
            &line[spaces.min(column)..]
        })
        .collect();
    PropertyValue::OtherYaml(text)
}

/// Returns the YAML of one property value.
///
/// # Errors
///
/// Returns an error if an [`PropertyValue::OtherYaml`] text is not correct YAML.
fn yaml_of_property_value(value: &PropertyValue) -> Result<Box<dyn AsYaml>, InvalidPropertiesYaml> {
    let yaml: Box<dyn AsYaml> = match value {
        // `yaml-edit` writes a null as `null`. An empty plain value would leave a space at the end
        // of the line.
        PropertyValue::Empty => Box::new(ScalarValue::null()),
        // `yaml-edit` adds quotes when a text such as `123` or `true` needs them.
        PropertyValue::Text(text) => Box::new(text.clone()),
        PropertyValue::Number(number) => yaml_of_number(*number),
        PropertyValue::Checkbox(checkbox) => Box::new(*checkbox),
        PropertyValue::TextList(texts) => Box::new(
            texts
                .iter()
                .map(|text| YamlValue::from(text.as_str()))
                .collect::<Vec<YamlValue>>(),
        ),
        PropertyValue::OtherYaml(text) => Box::new(
            Document::from_str(text)
                .map_err(|error| InvalidPropertiesYaml::new(&error.to_string().to_lowercase()))?,
        ),
    };
    Ok(yaml)
}

/// Returns the YAML of a number. A whole number has no decimal point, as Notion shows it.
fn yaml_of_number(number: f64) -> Box<dyn AsYaml> {
    if number.fract() == 0.0 && number.abs() <= LARGEST_EXACT_WHOLE_NUMBER {
        // The value is whole and in the exact range, thus the conversion keeps it.
        Box::new(number as i64)
    } else {
        Box::new(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Page properties with comments, quotes, a blank line, and nested values.
    const TRIP_PROPERTIES: &str = "\
# The properties of the trip page.
Status: Draft # The board sets this value.
Tags: [travel, \"2026\"]
Owner:   'Ann'

Due: 2026-12-06
Budget: 1.50
Done: false
2026: year key
Links:
  - \"[[Paris]]\"
  - '[[Rome]]'
Location:
  city: Paris   # the hotel
  rooms: [1, 2]
Notes: |
  Line one
  Line two
Empty:
Nothing: ~
";

    fn property(name: &str, value: PropertyValue) -> PageProperty {
        PageProperty::new(PropertyName::new(name), value)
    }

    fn text(value: &str) -> PropertyValue {
        PropertyValue::Text(value.to_owned())
    }

    fn texts(values: &[&str]) -> PropertyValue {
        PropertyValue::TextList(values.iter().map(|value| (*value).to_owned()).collect())
    }

    /// Returns the fixture with one fragment changed. The fragment must occur one time only.
    fn trip_properties_with(old: &str, new: &str) -> String {
        assert_eq!(TRIP_PROPERTIES.matches(old).count(), 1, "{old:?}");
        TRIP_PROPERTIES.replacen(old, new, 1)
    }

    #[test]
    fn read_gives_each_property_in_the_order_of_the_text() {
        let properties = LosslessPropertiesEditor
            .read_page_properties(TRIP_PROPERTIES)
            .unwrap();
        assert_eq!(
            properties,
            vec![
                property("Status", text("Draft")),
                property("Tags", texts(&["travel", "2026"])),
                property("Owner", text("Ann")),
                property("Due", text("2026-12-06")),
                property("Budget", PropertyValue::Number(1.5)),
                property("Done", PropertyValue::Checkbox(false)),
                property("2026", text("year key")),
                property("Links", texts(&["[[Paris]]", "[[Rome]]"])),
                property(
                    "Location",
                    PropertyValue::OtherYaml(String::from(
                        "city: Paris   # the hotel\nrooms: [1, 2]\n"
                    )),
                ),
                property("Notes", text("Line one\nLine two\n")),
                property("Empty", PropertyValue::Empty),
                property("Nothing", PropertyValue::Empty),
            ]
        );
    }

    #[test]
    fn read_keeps_quoted_values_and_yaml_1_1_words_as_text() {
        let properties = LosslessPropertiesEditor
            .read_page_properties("Count: \"5\"\nAnswer: yes\nFlag: 'true'\nMixed: [a, {b: 1}]\n")
            .unwrap();
        assert_eq!(
            properties,
            vec![
                property("Count", text("5")),
                property("Answer", text("yes")),
                property("Flag", text("true")),
                property(
                    "Mixed",
                    PropertyValue::OtherYaml(String::from("[a, {b: 1}]"))
                ),
            ]
        );
    }

    #[test]
    fn change_to_one_key_keeps_all_other_bytes() {
        let changes = [
            (
                property("Status", text("Done")),
                "Status: Draft #",
                "Status: Done #",
            ),
            (
                property("Budget", PropertyValue::Number(3.0)),
                "Budget: 1.50",
                "Budget: 3",
            ),
            (
                property("Budget", PropertyValue::Number(2.25)),
                "Budget: 1.50",
                "Budget: 2.25",
            ),
            (
                property("Done", PropertyValue::Checkbox(true)),
                "Done: false",
                "Done: true",
            ),
            (
                property("Due", text("2027-01-31")),
                "Due: 2026-12-06",
                "Due: 2027-01-31",
            ),
            (
                property("2026", text("leap year")),
                "2026: year key",
                "2026: leap year",
            ),
            (
                property("Nothing", text("Something")),
                "Nothing: ~",
                "Nothing: Something",
            ),
            (
                property("Status", PropertyValue::Empty),
                "Status: Draft #",
                "Status: null #",
            ),
            (
                property("Links", texts(&["[[Oslo]]"])),
                "  - \"[[Paris]]\"\n  - '[[Rome]]'\n",
                "  - '[[Oslo]]'\n",
            ),
            (
                property(
                    "Location",
                    PropertyValue::OtherYaml(String::from("city: Rome\n")),
                ),
                "  city: Paris   # the hotel\n  rooms: [1, 2]\n",
                "  city: Rome\n",
            ),
        ];
        for (new_property, old, new) in changes {
            let changed = LosslessPropertiesEditor
                .replace_page_property(TRIP_PROPERTIES, &new_property)
                .unwrap();
            assert_eq!(changed, trip_properties_with(old, new), "{new_property:?}");
        }
    }

    #[test]
    fn replace_with_the_read_value_keeps_all_bytes() {
        let editor = LosslessPropertiesEditor;
        for name in [
            "Status", "Tags", "Owner", "Due", "Budget", "Done", "2026", "Links", "Location",
            "Notes", "Empty", "Nothing",
        ] {
            let read_property = editor
                .read_page_properties(TRIP_PROPERTIES)
                .unwrap()
                .into_iter()
                .find(|property| property.name().as_str() == name)
                .unwrap();
            let changed = editor
                .replace_page_property(TRIP_PROPERTIES, &read_property)
                .unwrap();
            assert_eq!(changed, TRIP_PROPERTIES, "{name}");
        }
    }

    #[test]
    fn written_value_reads_back_with_its_form() {
        let editor = LosslessPropertiesEditor;
        for value in [
            text("123"),
            text("true"),
            text("Paris: the city"),
            PropertyValue::Number(42.0),
            PropertyValue::Number(-0.5),
            PropertyValue::Checkbox(true),
            texts(&["a, b", "007"]),
            PropertyValue::Empty,
            PropertyValue::OtherYaml(String::from("city: Paris # the hotel\nrooms: [1, 2]\n")),
        ] {
            let changed = editor
                .replace_page_property("Value: old\n", &property("Value", value.clone()))
                .unwrap();
            let properties = editor.read_page_properties(&changed).unwrap();
            assert_eq!(properties, vec![property("Value", value)], "{changed:?}");
        }
    }

    #[test]
    fn new_property_goes_to_the_end() {
        let editor = LosslessPropertiesEditor;
        let priority = property("Priority", text("High"));
        assert_eq!(
            editor
                .replace_page_property(TRIP_PROPERTIES, &priority)
                .unwrap(),
            format!("{TRIP_PROPERTIES}Priority: High\n")
        );
        assert_eq!(
            editor.replace_page_property("", &priority).unwrap(),
            "Priority: High\n"
        );
        assert_eq!(
            editor
                .replace_page_property("# No properties yet.\n", &priority)
                .unwrap(),
            "# No properties yet.\nPriority: High\n"
        );
    }

    #[test]
    fn text_with_no_document_has_no_properties() {
        let editor = LosslessPropertiesEditor;
        assert_eq!(editor.read_page_properties("").unwrap(), Vec::new());
        assert_eq!(
            editor.read_page_properties("# Only a comment.\n").unwrap(),
            Vec::new()
        );
    }

    #[test]
    fn rename_keeps_the_value_the_position_and_all_other_bytes() {
        let editor = LosslessPropertiesEditor;
        let renamed = editor
            .rename_page_property(
                TRIP_PROPERTIES,
                &PropertyName::new("Status"),
                &PropertyName::new("State"),
            )
            .unwrap();
        assert_eq!(
            renamed,
            trip_properties_with("Status: Draft", "State: Draft")
        );

        let renamed = editor
            .rename_page_property(
                TRIP_PROPERTIES,
                &PropertyName::new("2026"),
                &PropertyName::new("Year"),
            )
            .unwrap();
        assert_eq!(renamed, trip_properties_with("2026: year", "Year: year"));
    }

    #[test]
    fn remove_keeps_all_other_bytes() {
        let editor = LosslessPropertiesEditor;
        let removals = [
            ("Done", "Done: false\n"),
            ("Status", "Status: Draft # The board sets this value.\n"),
            (
                "Location",
                "Location:\n  city: Paris   # the hotel\n  rooms: [1, 2]\n",
            ),
        ];
        for (name, old) in removals {
            let removed = editor
                .remove_page_property(TRIP_PROPERTIES, &PropertyName::new(name))
                .unwrap();
            assert_eq!(removed, trip_properties_with(old, ""), "{name}");
        }
    }

    #[test]
    fn rename_and_remove_of_a_missing_property_keep_the_text() {
        let editor = LosslessPropertiesEditor;
        let missing = PropertyName::new("Missing");
        assert_eq!(
            editor
                .rename_page_property(TRIP_PROPERTIES, &missing, &PropertyName::new("Other"))
                .unwrap(),
            TRIP_PROPERTIES
        );
        assert_eq!(
            editor
                .remove_page_property(TRIP_PROPERTIES, &missing)
                .unwrap(),
            TRIP_PROPERTIES
        );
    }

    #[test]
    fn text_that_is_not_a_mapping_gives_an_error() {
        let editor = LosslessPropertiesEditor;
        let name = PropertyName::new("Status");
        for not_a_mapping in [
            "- a\n- b\n",
            "only a value\n",
            "Tags: [a, b\n",
            "a: 1\n---\nb: 2\n",
        ] {
            assert!(editor.read_page_properties(not_a_mapping).is_err());
            assert!(
                editor
                    .replace_page_property(not_a_mapping, &property("Status", text("Done")))
                    .is_err()
            );
            assert!(editor.remove_page_property(not_a_mapping, &name).is_err());
        }
    }

    #[test]
    fn other_yaml_that_is_not_yaml_gives_an_error() {
        let result = LosslessPropertiesEditor.replace_page_property(
            "Location: Paris\n",
            &property("Location", PropertyValue::OtherYaml(String::from("[a, b"))),
        );
        assert!(result.is_err());
    }
}
