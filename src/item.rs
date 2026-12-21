//! The item schema: what the Luau HttpService:JSONEncode dump must look like.
//! The importer re-serializes it as Module:Items/data.json, which Module:Item reads.

use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

/// One in-game item. Unknown fields are an error so typos in the dump don't silently vanish.
#[derive(Deserialize, Serialize, JsonSchema, Debug)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Must match the wiki page title of the item.
    #[schemars(length(min = 1))]
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[expect(
        clippy::struct_field_names,
        reason = "`type` is a keyword; serde renames it"
    )]
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub item_type: Option<ItemType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<Tier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Flavor text shown in the inventory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lore: Option<String>,
    /// Short description shown in the crafting menu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Tooltip rows in display order, values as shown ("6 studs", 120).
    /// Written to the wiki as [label, value] pairs, since Lua tables don't keep key order.
    #[serde(default, serialize_with = "as_pairs")]
    #[schemars(extend("default" = {}))]
    pub stats: IndexMap<String, Stat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passive: Option<String>,
    /// At most 3, one per keybind.
    #[serde(default)]
    #[schemars(length(max = 3))]
    pub abilities: Vec<Ability>,
}

/// Gear tier, in progression order (Encyclopedia → Tiers & Realms).
#[derive(Deserialize, Serialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
pub enum Tier {
    Rainbow,
    Epic,
    Ultimate,
    Sky,
    True,
    Destiny,
    Aureate,
}

/// The inventory filter the item is listed under.
#[derive(Deserialize, Serialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
pub enum ItemType {
    Weapon,
    Armor,
    Hat,
    Accessory,
    Utility,
    #[serde(rename = "Misc/Tools")]
    MiscTools,
    Teleporter,
    /// Buildable items, except portals (those are Teleporter)
    Furniture,
}

#[derive(Deserialize, Serialize, JsonSchema, Debug)]
#[serde(untagged)]
pub enum Stat {
    Num(serde_json::Number),
    Text(String),
}

#[derive(Deserialize, Serialize, JsonSchema, Debug)]
#[serde(deny_unknown_fields)]
pub struct Ability {
    /// The keybind slot ("key" in JSON).
    #[serde(rename = "key")]
    pub bind: Bind,
    pub name: String,
    pub kind: AbilityKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<serde_json::Number>,
    /// Seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cooldown: Option<serde_json::Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Default keybinds for Ability 1/2/3.
#[derive(Deserialize, Serialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
pub enum Bind {
    C,
    X,
    Z,
}

#[derive(Deserialize, Serialize, JsonSchema, Debug, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum AbilityKind {
    Toggle,
    Active,
}

fn as_pairs<S: Serializer>(stats: &IndexMap<String, Stat>, s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(stats.iter())
}

impl Item {
    /// Checks serde can't express: non-empty name, at most 3 abilities, no repeated binds.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("empty name".into());
        }
        if self.abilities.len() > 3 {
            return Err(format!("{}: more than 3 abilities", self.name));
        }
        for (i, a) in self.abilities.iter().enumerate() {
            if self.abilities[..i].iter().any(|b| b.bind == a.bind) {
                return Err(format!("{}: {:?} used twice", self.name, a.bind));
            }
        }
        Ok(())
    }
}

/// Validates every item and builds the data page: a JSON object keyed by item name.
pub fn data_page(items: &[Item]) -> Result<String, String> {
    let mut errors: Vec<String> = items.iter().filter_map(|i| i.validate().err()).collect();
    let mut by_name = IndexMap::new();
    for i in items {
        if by_name.insert(i.name.trim(), i).is_some() {
            errors.push(format!("{}: duplicate name", i.name));
        }
    }
    if !errors.is_empty() {
        return Err(format!(
            "{} invalid items:\n{}",
            errors.len(),
            errors.join("\n")
        ));
    }
    serde_json::to_string_pretty(&by_name).map_err(|e| e.to_string())
}

/// JSON Schema for the importer's input: an array of items.
#[expect(
    clippy::expect_used,
    reason = "a generated schema is plain JSON values, so serializing it can't fail"
)]
pub fn schema() -> String {
    serde_json::to_string_pretty(&schemars::schema_for!(Vec<Item>)).expect("schema serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Item, serde_json::Error> {
        serde_json::from_str(s)
    }

    #[test]
    fn sample_file_is_valid() {
        let items: Vec<Item> =
            serde_json::from_str(include_str!("../data/sample-items.json")).unwrap();
        data_page(&items).unwrap();
    }

    /// The schema file handed to the Luau side must match the code; regenerate with
    /// `cargo run -- schema > data/items.schema.json`.
    #[test]
    fn schema_file_is_current() {
        assert_eq!(
            include_str!("../data/items.schema.json").trim_end(),
            schema().trim_end()
        );
    }

    #[test]
    fn rejects_bad_data() {
        assert!(parse(r#"{"name":"A","typo":1}"#).is_err());
        assert!(parse(r#"{"name":"A","type":"Sword"}"#).is_err());
        assert!(parse(r#"{"name":"A","tier":"Legendary"}"#).is_err());
        assert!(parse(r#"{"name":"A","rarity":"Rare"}"#).is_err());
        assert!(
            parse(r#"{"name":"A","abilities":[{"key":"Q","name":"n","kind":"toggle"}]}"#).is_err()
        );
        let dup = parse(r#"{"name":"A","abilities":[{"key":"C","name":"a","kind":"toggle"},{"key":"C","name":"b","kind":"active"}]}"#).unwrap();
        assert!(dup.validate().is_err());
        assert!(parse(r#"{"name":"  "}"#).unwrap().validate().is_err());
        let twice = [
            parse(r#"{"name":"A"}"#).unwrap(),
            parse(r#"{"name":"A"}"#).unwrap(),
        ];
        assert!(data_page(&twice).is_err());
    }

    #[test]
    fn data_page_shape() {
        let i = parse(
            r#"{"name":"A","type":"Misc/Tools","stats":{"Range":"6 studs","Damage":120},
            "abilities":[{"key":"X","name":"Slam","kind":"active","damage":240}]}"#,
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&data_page(&[i]).unwrap()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"A": {"name": "A", "type": "Misc/Tools",
            "stats": [["Range", "6 studs"], ["Damage", 120]],
            "abilities": [{"key": "X", "name": "Slam", "kind": "active", "damage": 240}]}})
        );
    }
}
