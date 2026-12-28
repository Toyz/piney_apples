//! A hook's view as plain values, the same for both languages: a structure
//! is a table of its fields, a list a list, None nothing. Of an enum, a
//! variant with nothing in it is its name (`"Portal"`), and one with
//! something a table with its name at `what` and the rest beside it
//! (`{ what = "Floor", dungeon = 0, floor = 2, .. }`); a single plain value
//! is at `value` (`{ what = "Member", value = 3 }`). New hooks and views
//! need nothing here.

use serde::ser::{
    Error as _, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant, Serializer,
};
use serde_json::{Error, Map, Value};

/// The name a variant with something in it goes by.
const WHAT: &str = "what";
/// A variant's single plain value.
const VALUE: &str = "value";

pub(crate) fn view(v: &impl Serialize) -> Result<Value, Error> {
    v.serialize(View)
}

/// A variant as a view has it, the way serde reads one: `{ what = "Town", .. }`
/// is `{ Town = { .. } }`. Anything else stays what it is.
pub(crate) fn variant(viewed: Value) -> Value {
    let Value::Object(mut fields) = viewed else { return viewed };
    match fields.remove(WHAT) {
        Some(Value::String(name)) => {
            let inside = fields.remove(VALUE).unwrap_or(Value::Object(fields));
            Value::Object(Map::from_iter([(name, inside)]))
        }
        Some(other) => {
            fields.insert(WHAT.into(), other);
            Value::Object(fields)
        }
        None => Value::Object(fields),
    }
}

struct View;

/// A table under way: a structure's, a map's or a variant's.
struct Table {
    fields: Map<String, Value>,
    key: Option<String>,
}

struct List(Vec<Value>);

/// A variant of several plain values: they are a list at [`VALUE`].
struct Variant(&'static str, Vec<Value>);

impl Table {
    fn new(what: Option<&str>) -> Table {
        let fields = what.map(|w| (WHAT.to_string(), w.into())).into_iter().collect();
        Table { fields, key: None }
    }

    fn put<T: Serialize + ?Sized>(&mut self, key: &str, v: &T) -> Result<(), Error> {
        self.fields.insert(key.into(), v.serialize(View)?);
        Ok(())
    }
}

impl Serializer for View {
    type Ok = Value;
    type Error = Error;
    type SerializeSeq = List;
    type SerializeTuple = List;
    type SerializeTupleStruct = List;
    type SerializeTupleVariant = Variant;
    type SerializeMap = Table;
    type SerializeStruct = Table;
    type SerializeStructVariant = Table;

    fn serialize_bool(self, v: bool) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_i8(self, v: i8) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_i16(self, v: i16) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_i32(self, v: i32) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_i64(self, v: i64) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_u8(self, v: u8) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_u16(self, v: u16) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_u32(self, v: u32) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_u64(self, v: u64) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_f32(self, v: f32) -> Result<Value, Error> {
        Ok(f64::from(v).into())
    }
    fn serialize_f64(self, v: f64) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_char(self, v: char) -> Result<Value, Error> {
        Ok(v.to_string().into())
    }
    fn serialize_str(self, v: &str) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<Value, Error> {
        Ok(v.into())
    }
    fn serialize_none(self) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<Value, Error> {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, what: &'static str) -> Result<Value, Error> {
        Ok(what.into())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, v: &T) -> Result<Value, Error> {
        v.serialize(self)
    }
    /// A structure's fields go beside `what`; anything else is the value.
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        what: &'static str,
        v: &T,
    ) -> Result<Value, Error> {
        let mut table = Table::new(Some(what));
        match v.serialize(View)? {
            Value::Object(fields) if !fields.contains_key(WHAT) => table.fields.extend(fields),
            v => drop(table.fields.insert(VALUE.into(), v)),
        }
        SerializeStruct::end(table)
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<List, Error> {
        Ok(List(Vec::with_capacity(len.unwrap_or(0))))
    }
    fn serialize_tuple(self, len: usize) -> Result<List, Error> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<List, Error> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        what: &'static str,
        len: usize,
    ) -> Result<Variant, Error> {
        Ok(Variant(what, Vec::with_capacity(len)))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Table, Error> {
        Ok(Table::new(None))
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Table, Error> {
        Ok(Table::new(None))
    }
    fn serialize_struct_variant(self, _: &'static str, _: u32, what: &'static str, _: usize) -> Result<Table, Error> {
        Ok(Table::new(Some(what)))
    }
}

impl SerializeSeq for List {
    type Ok = Value;
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Error> {
        self.0.push(v.serialize(View)?);
        Ok(())
    }
    fn end(self) -> Result<Value, Error> {
        Ok(Value::Array(self.0))
    }
}

impl SerializeTuple for List {
    type Ok = Value;
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, v)
    }
    fn end(self) -> Result<Value, Error> {
        SerializeSeq::end(self)
    }
}

impl SerializeTupleStruct for List {
    type Ok = Value;
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, v)
    }
    fn end(self) -> Result<Value, Error> {
        SerializeSeq::end(self)
    }
}

impl SerializeTupleVariant for Variant {
    type Ok = Value;
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Error> {
        self.1.push(v.serialize(View)?);
        Ok(())
    }
    fn end(self) -> Result<Value, Error> {
        let mut table = Table::new(Some(self.0));
        table.fields.insert(VALUE.into(), Value::Array(self.1));
        SerializeStruct::end(table)
    }
}

impl SerializeMap for Table {
    type Ok = Value;
    type Error = Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, k: &T) -> Result<(), Error> {
        self.key = Some(match k.serialize(View)? {
            Value::String(s) => s,
            v => v.to_string(),
        });
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Error> {
        let key = self.key.take().ok_or_else(|| Error::custom("a value with no key"))?;
        self.put(&key, v)
    }
    fn end(self) -> Result<Value, Error> {
        SerializeStruct::end(self)
    }
}

impl SerializeStruct for Table {
    type Ok = Value;
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, key: &'static str, v: &T) -> Result<(), Error> {
        self.put(key, v)
    }
    fn end(self) -> Result<Value, Error> {
        Ok(Value::Object(self.fields))
    }
}

impl SerializeStructVariant for Table {
    type Ok = Value;
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, key: &'static str, v: &T) -> Result<(), Error> {
        self.put(key, v)
    }
    fn end(self) -> Result<Value, Error> {
        SerializeStruct::end(self)
    }
}

#[cfg(test)]
mod tests {
    use piney_rules::Hook;
    use piney_rules::hook::{AreaKey, Arrived, Carried, Mark, Object, Operate, Place, Target, Thing};
    use serde_json::json;

    use super::*;

    #[test]
    fn a_view_reads_as_its_words() {
        let area = AreaKey { server: 0, words: [1, 2, 3], field: 0 };
        let portal = Thing { object: Object::Portal, row: 15, floor: 0, block: 3, at: [0; 2] };
        let hook = Hook::Arrived(Arrived {
            at: Place::Floor { area, dungeon: 0, floor: 2 },
            from: None,
            hidden: vec![Mark::Thing(portal), Mark::StairsDown],
            bag: vec![Carried { cat: 13, id: 2, count: 4 }],
        });
        let area = json!({ "server": 0, "words": [1, 2, 3], "field": 0 });
        let want = json!({
            "what": "Arrived",
            "at": { "what": "Floor", "area": area, "dungeon": 0, "floor": 2 },
            "from": null,
            "hidden": [
                { "what": "Thing", "object": "Portal", "row": 15, "floor": 0, "block": 3, "at": [0, 0] },
                "StairsDown",
            ],
            "bag": [{ "cat": 13, "id": 2, "count": 4 }],
        });
        assert_eq!(view(&hook).unwrap(), want);
        let hook = Hook::Operate(Operate { target: Target::Member(3), menu: 9 });
        let want = json!({ "what": "Operate", "target": { "what": "Member", "value": 3 }, "menu": 9 });
        assert_eq!(view(&hook).unwrap(), want);
    }
}
