//! One deadline and one handle scope for a logical service request. The host
//! only owns live compiler objects. Handles expire at the end of the batch.
use super::*;
use std::{cell::RefCell, collections::BTreeMap};

pub(super) type Id = u64;
pub(super) fn id(v: &Value) -> Id {
    v.as_u64().unwrap_or_default()
}
pub(super) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(super) fn name(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

pub(super) struct Api<'a> {
    service: RefCell<&'a mut TypeScriptSemanticSession>,
    failure: RefCell<Option<String>>,
    pub enums: Value,
    pub root: PathBuf,
    pub origins: RefCell<BTreeMap<Id, Option<CompilerExternalSymbol>>>,
    pub specifiers: RefCell<BTreeMap<(String, String), bool>>,
    pub libraries: RefCell<BTreeMap<String, bool>>,
}

impl TypeScriptSemanticSession {
    pub(super) fn batch(
        &mut self,
        request: Value,
        work: impl FnOnce(&Api<'_>, &mut Value) -> Result<(), String>,
    ) -> Result<Value, String> {
        self.deadline = Some(Instant::now() + self.timeout);
        let result = self.run_batch(request, work);
        self.deadline = None;
        result
    }

    fn run_batch(
        &mut self,
        request: Value,
        work: impl FnOnce(&Api<'_>, &mut Value) -> Result<(), String>,
    ) -> Result<Value, String> {
        let mut response = self.request(request)?;
        // A complete reply needs no follow-up compiler calls.
        if response.get("inputTypes").is_some() {
            return Ok(response);
        }
        let api = Api {
            enums: self.enums.clone(),
            root: self.root.clone(),
            service: RefCell::new(self),
            failure: Default::default(),
            origins: Default::default(),
            specifiers: Default::default(),
            libraries: Default::default(),
        };
        let result = work(&api, &mut response);
        let failure = api.failure.into_inner();
        let end = self.request(json!({"op":"finish"}));
        if let Some(reason) = failure {
            return Err(reason);
        }
        result?;
        response["memoryBytes"] = end?["memoryBytes"].take();
        Ok(response)
    }
}
impl Api<'_> {
    pub fn try_call(&self, action: &str, reference: Id, mut args: Value) -> Result<Value, String> {
        if let Some(error) = self.failure.borrow().as_ref() {
            return Err(error.clone());
        }
        args["op"] = "call".into();
        args["action"] = action.into();
        args["ref"] = reference.into();
        self.service
            .borrow_mut()
            .request(args)
            .map(|mut r| r["value"].take())
    }
    // Record the first required compiler failure and stop issuing calls.
    // Optional compiler APIs use try_call and choose their documented fallback.
    pub fn call(&self, action: &str, reference: Id, args: Value) -> Value {
        self.try_call(action, reference, args)
            .unwrap_or_else(|reason| {
                *self.failure.borrow_mut() = Some(reason);
                Value::Null
            })
    }
    pub fn get(&self, action: &str, reference: Id) -> Value {
        self.call(action, reference, Value::Null)
    }
    pub fn optional(&self, action: &str, reference: Id) -> Value {
        self.try_call(action, reference, Value::Null)
            .unwrap_or(Value::Null)
    }
    pub fn flag(&self, object: &Value, group: &str, key: &str) -> bool {
        id(&object["flags"]) & id(&self.enums[group][key]) != 0
    }
}
