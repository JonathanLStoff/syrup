use boa_engine::object::JsObject;
use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue, JsVariant};
use syrup_core::json::{Map, Value};

/// How deep values and the brackets of a script may nest. Boa has no limit of its own, and an
/// overflow of the stack would end the whole DAW.
const MOST_NESTED: usize = 128;
const MOST_VALUES: usize = 100_000;
/// The largest whole number up to which `f64` holds each one exactly.
const MOST_EXACT: f64 = 9_007_199_254_740_992.0;

pub(crate) fn check_nesting(script: impl Iterator<Item = char>) -> JsResult<()> {
    let mut depth = 0_usize;
    for letter in script {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > MOST_NESTED {
            let error = JsNativeError::syntax()
                .with_message("the script has too many brackets inside each other");
            return Err(error.into());
        }
    }
    Ok(())
}

fn wrong(text: &'static str) -> JsNativeError {
    JsNativeError::typ().with_message(text)
}

/// What `JSON.stringify` would write, but `null` instead of nothing.
pub(crate) fn to_json(value: &JsValue, context: &mut Context) -> JsResult<Value> {
    let mut left = MOST_VALUES;
    Ok(convert(value, "", 0, &mut left, context)?.unwrap_or_default())
}

fn number(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() <= MOST_EXACT {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

fn convert(
    value: &JsValue,
    key: &str,
    depth: usize,
    left: &mut usize,
    context: &mut Context,
) -> JsResult<Option<Value>> {
    *left = left
        .checked_sub(1)
        .ok_or_else(|| wrong("the value is too large"))?;
    let object = match value.variant() {
        JsVariant::Null => return Ok(Some(Value::Null)),
        JsVariant::Undefined | JsVariant::Symbol(_) => return Ok(None),
        JsVariant::Boolean(value) => return Ok(Some(Value::from(value))),
        JsVariant::Integer32(value) => return Ok(Some(Value::from(value))),
        JsVariant::Float64(value) => return Ok(Some(number(value))),
        JsVariant::String(text) => return Ok(Some(Value::from(text.to_std_string_lossy()))),
        JsVariant::BigInt(_) => return Err(wrong("a BigInt cannot leave the script").into()),
        JsVariant::Object(object) if object.is_callable() => return Ok(None),
        JsVariant::Object(object) => object.clone(),
    };
    if depth == MOST_NESTED {
        return Err(wrong("the value contains itself or nests too deeply").into());
    }
    let own_form = object.get(JsString::from("toJSON"), context)?;
    if let Some(own_form) = own_form.as_callable() {
        let value = own_form.call(value, &[JsString::from(key).into()], context)?;
        return convert_plain(&value, key, depth + 1, left, context);
    }
    parts(&object, depth, left, context).map(Some)
}

/// Does not ask for `toJSON` again, as JavaScript defines it.
fn convert_plain(
    value: &JsValue,
    key: &str,
    depth: usize,
    left: &mut usize,
    context: &mut Context,
) -> JsResult<Option<Value>> {
    match value.as_object() {
        Some(object) if !object.is_callable() => {
            if depth >= MOST_NESTED {
                return Err(wrong("the value contains itself or nests too deeply").into());
            }
            parts(&object.clone(), depth, left, context).map(Some)
        }
        _ => convert(value, key, depth, left, context),
    }
}

fn parts(
    object: &JsObject,
    depth: usize,
    left: &mut usize,
    context: &mut Context,
) -> JsResult<Value> {
    if object.is_array() {
        let mut list = Vec::new();
        let length = object
            .get(JsString::from("length"), context)?
            .to_length(context)?;
        for index in 0..length {
            let part = object.get(index, context)?;
            let part = convert(&part, &index.to_string(), depth + 1, left, context)?;
            list.push(part.unwrap_or_default());
        }
        return Ok(Value::Array(list));
    }
    let list = context.intrinsics().constructors().object().constructor();
    let keys = list.get(JsString::from("keys"), context)?;
    let keys = keys
        .as_callable()
        .ok_or_else(|| wrong("`Object.keys` is missing"))?;
    let names = keys.call(&JsValue::undefined(), &[object.clone().into()], context)?;
    let names = names
        .as_object()
        .ok_or_else(|| wrong("`Object.keys` is wrong"))?;
    let count = names
        .get(JsString::from("length"), context)?
        .to_length(context)?;
    let mut map = Map::new();
    for index in 0..count {
        let name = names.get(index, context)?.to_string(context)?;
        let part = object.get(name.clone(), context)?;
        let name = name.to_std_string_lossy();
        if let Some(part) = convert(&part, &name, depth + 1, left, context)? {
            map.insert(name, part);
        }
    }
    Ok(Value::Object(map))
}
