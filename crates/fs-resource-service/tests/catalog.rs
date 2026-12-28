//! The files of `catalog/` agree with the code: the forms with the catalog of forms of the contract, and the words with the labels,
//! in both languages.
//!
//! Pattern: Contract test - the files are the declaration, `fs_kernel_interfaces` the contract.

use std::collections::BTreeSet;

use fs_kernel_interfaces::forms::find_key;
use fs_resource_service::{COMMANDS, FORMS};
use serde_json::Value;

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");
/// The kind sheet (Product, ProductGroup): its labels and questions are words of the module too.
const SHEET: &str = include_str!("../../../sheet/commands.toml");

fn commands() -> Vec<Value> {
    let root: Value = serde_json::from_str(COMMANDS).unwrap();
    root["commands"].as_array().unwrap().clone()
}

#[test]
fn the_forms_are_forms_of_the_contract_and_map_their_required_channels() {
    let forms: Value = serde_json::from_str(FORMS).unwrap();
    for f in forms.as_array().unwrap() {
        let key = format!(
            "{}@{}",
            f["name"].as_str().unwrap(),
            f["version"].as_str().unwrap()
        );
        let form = find_key(&key).unwrap_or_else(|| panic!("{key} is no form of the catalog"));
        for name in f["map"].as_object().unwrap().keys() {
            assert!(
                form.channel(name).is_some(),
                "{key}: `{name}` is no channel"
            );
        }
        for c in form.required() {
            assert!(
                f["map"].get(&c.name).is_some(),
                "{key}: `{}` is not mapped",
                c.name
            );
        }
    }
}

fn ids(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
        .filter_map(|l| l.split_once(" = "))
        .inspect(|(id, word)| assert!(!word.trim().is_empty(), "empty text for {id}"))
        .map(|(id, _)| id.to_owned())
        .collect()
}

#[test]
fn the_words_pair_up_and_cover_every_label_of_the_commands_and_the_fields() {
    // `resources` and `resources.stock` name the module and the object of the commands.
    let mut labels = BTreeSet::from(["resources".to_owned(), "resources.stock".to_owned()]);
    for c in commands() {
        labels.extend(c["label"].as_str().map(str::to_owned));
        for p in c["params"].as_array().unwrap() {
            for key in ["group", "hint", "label"] {
                labels.extend(p[key].as_str().map(str::to_owned));
            }
        }
    }
    // every quoted `resources.<word>` of the kind sheet is a label or a question of it
    for line in SHEET.lines().filter(|l| !l.trim_start().starts_with('#')) {
        for part in line.split('"').skip(1).step_by(2) {
            if part.starts_with("resources.") {
                labels.insert(part.to_owned());
            }
        }
    }
    for label in [
        "resources.key",
        "resources.item",
        "resources.amount",
        "resources.from",
        "resources.until",
    ] {
        labels.insert(label.to_owned());
    }
    for (language, text) in [("en", EN), ("de", DE)] {
        let words = ids(text);
        assert_eq!(
            labels.difference(&words).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{language}: missing"
        );
        assert_eq!(
            words.difference(&labels).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{language}: left over"
        );
    }
}

#[test]
fn the_arguments_a_command_takes_are_the_parameters_of_the_file() {
    let names = |k: &str| -> Vec<String> {
        let c = commands()
            .into_iter()
            .find(|c| c["capability"] == k)
            .unwrap();
        c["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names("resources.stock.hold"),
        ["key", "item", "amount", "unit", "kind", "from", "until"]
    );
    assert_eq!(names("resources.stock.release"), ["key"]);
    assert_eq!(names("resources.stock.held"), ["key"]);
}
