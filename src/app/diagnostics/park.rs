use crate::app::flow::Reply;
use crate::shared::api::errors::ApiFailure;
use exact_runner::{Items, Value};
use serde_json::{json, Value as Json};

pub trait Park: Send + Sized {
    fn park(reply: &Reply) -> Option<Self>;
    fn rebuild(self) -> Reply;
}

pub struct AccessPark(Result<crate::features::auth::Access, ApiFailure>);

impl Park for AccessPark {
    fn park(reply: &Reply) -> Option<Self> {
        match reply {
            Reply::Access(result) => Some(AccessPark(result.clone())),
            _ => None,
        }
    }

    fn rebuild(self) -> Reply {
        Reply::Access(self.0)
    }
}

pub struct ValuePark(Result<Json, ApiFailure>);

impl Park for ValuePark {
    fn park(reply: &Reply) -> Option<Self> {
        match reply {
            Reply::Answer(Ok(value)) => Some(ValuePark(Ok(encode_value(value)))),
            Reply::Answer(Err(failure)) => Some(ValuePark(Err(failure.clone()))),
            _ => None,
        }
    }

    fn rebuild(self) -> Reply {
        Reply::Answer(match self.0 {
            Ok(value) => Ok(decode_value(&value).unwrap_or(Value::Unit)),
            Err(failure) => Err(failure),
        })
    }
}

fn encode_value(value: &Value) -> Json {
    match value {
        Value::Number(number) => json!(["number", number]),
        Value::Bool(boolean) => json!(["bool", boolean]),
        Value::HeapStr(_) | Value::InlineStr(_) => json!(["str", value.as_str().unwrap_or_default()]),
        Value::Unit => json!(["unit"]),
        Value::Option(None) => json!(["none"]),
        Value::Option(Some(inner)) => json!(["some", encode_value(inner)]),
        Value::List(items) => json!(["list", items.as_slice().iter().map(encode_value).collect::<Vec<_>>()]),
        Value::Record(items) => json!(["record", items.as_slice().iter().map(encode_value).collect::<Vec<_>>()]),
    }
}

fn decode_items(value: Option<&Json>) -> Option<Items> {
    Some(Items::from(value?.as_array()?.iter().map(decode_value).collect::<Option<Vec<_>>>()?))
}

fn decode_value(value: &Json) -> Option<Value> {
    let parts = value.as_array()?;
    let tag = parts.first()?.as_str()?;
    let rest = parts.get(1);
    match tag {
        "number" => Some(Value::Number(rest?.as_f64()?)),
        "bool" => Some(Value::Bool(rest?.as_bool()?)),
        "str" => Some(Value::str(rest?.as_str()?)),
        "unit" => Some(Value::Unit),
        "none" => Some(Value::Option(None)),
        "some" => Some(Value::Option(Some(std::rc::Rc::new(decode_value(rest?)?)))),
        "list" => Some(Value::List(decode_items(rest)?)),
        "record" => Some(Value::Record(decode_items(rest)?)),
        _ => None,
    }
}
