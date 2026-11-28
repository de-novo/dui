//! Derive a populated preview for a literal resource key from reachable value declarations.
//! No application or generator code runs. Dynamic values use explicit sample provenance.
use super::{Files, field, first, literal, object_property_nodes, render, symbol, unwrap_expr};
use crate::syntax::{File, children};
use serde_json::{Map, Value, json};
use tree_sitter::Node as Ast;

pub(super) struct Sample {
    pub value: Value,
    pub evidence: String,
}

fn descendants(root: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    let mut pending = vec![root];
    std::iter::from_fn(move || {
        let node = pending.pop()?;
        pending.extend(children(node).into_iter().rev());
        Some(node)
    })
}

fn declaration<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    file.declarations().into_iter().find(|node| file.name(*node, "name") == Some(name))
}

fn property<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    object_property_nodes(file, object).into_iter().find(|(name, _)| name == key).map(|(_, value)| value)
}

fn call_args(call: Ast<'_>) -> Vec<Ast<'_>> {
    field(call, "arguments").map(children).unwrap_or_default()
}

fn tail(function: Ast<'_>) -> Option<Ast<'_>> {
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        return Some(unwrap_expr(body));
    }
    children(body).into_iter().last().filter(|node| node.kind() == "return_statement").and_then(first).map(unwrap_expr)
}

fn callee<'a>(files: &'a Files, file: &'a File, call: Ast<'a>) -> Option<(&'a File, Ast<'a>)> {
    let (target, name) = symbol(files, file, file.name(call, "function")?)?;
    Some((target, declaration(target, name)?))
}

// Require the key and the fetch callback to read the same parameter. Treating any string
// passed to a hook as a collection name would also match record IDs and mutation arguments.
fn query_method<'a>(files: &'a Files, file: &'a File, call: Ast<'a>) -> Option<&'a str> {
    let (target, hook) = callee(files, file, call)?;
    let parameter = field(hook, "parameters").and_then(first)?;
    let parameter = target.name(parameter, "pattern")?;
    let query = tail(hook)?;
    let binding = target.bindings.get(target.name(query, "function")?)?;
    if binding.0 != "@tanstack/react-query" || binding.1 != "useQuery" {
        return None;
    }
    let options = call_args(query).into_iter().next()?;
    let key = property(target, options, "queryKey")?;
    if !descendants(key).any(|n| n.kind() == "identifier" && target.text(n) == parameter) {
        return None;
    }
    let fetch = tail(property(target, options, "queryFn")?)?;
    let method = field(fetch, "function")?;
    let arg = call_args(fetch).into_iter().next()?;
    (target.text(arg) == parameter).then(|| target.name(method, "property")).flatten()
}

struct Rows<'a> {
    values: Vec<Value>,
    file: &'a File,
    source: Ast<'a>,
    generated: bool,
    missing: Vec<String>,
}

fn field_sample(file: &File, generator: Ast<'_>, field_name: &str, node: Ast<'_>, index: usize) -> Option<Value> {
    if let Some(value) = render::static_literal(file, node) {
        return Some(value);
    }
    let expr = match node.kind() {
        "identifier" | "shorthand_property_identifier" => descendants(generator)
            .filter(|n| n.kind()=="variable_declarator" && file.name(*n,"name")==Some(file.text(node)))
            .find_map(|n| field(n,"value")),
        _ => Some(node),
    }?;
    match expr.kind() {
        "template_string" => Some(format!("Sample {field_name} {index}").into()),
        "ternary_expression" => literal(file, field(expr,"consequence")?),
        "string" => Some(format!("Sample {field_name} {index}").into()),
        _ => None,
    }
}

fn generated_rows<'a>(file: &'a File, function: Ast<'a>, key: &str) -> Option<Rows<'a>> {
    let output = property(file, tail(function)?, key)?;
    let binding = file.text(output);
    let var = descendants(function).find(|n| n.kind()=="variable_declarator" && file.name(*n,"name")==Some(binding))?;
    let array = field(var, "value")?;
    if array.kind() != "array" { return None; }
    let mut pushes = descendants(function).filter(|n| {
        n.kind()=="call_expression" && field(*n,"function").is_some_and(|f|
            file.name(f,"object")==Some(binding) && file.name(f,"property")==Some("push"))
    });
    let Some(push) = pushes.next() else {
        let values=render::static_literal(file,array)?.as_array()?.clone();
        return Some(Rows{values,file,source:array,generated:false,missing:vec![]});
    };
    if pushes.next().is_some() || !children(array).is_empty() {return None;}
    let source=call_args(push).into_iter().next()?;
    let fields=object_property_nodes(file, source);
    if fields.is_empty() || children(source).len()!=fields.len(){return None;}
    let mut missing=Vec::new();
    let mut values=Vec::new();
    for index in 1..=3 {
        let mut row=Map::new();
        for (name,node) in &fields {
            if let Some(value)=field_sample(file,function,name,*node,index) {
                row.insert(name.clone(),value);
            } else if index==1 {missing.push(name.clone());}
        }
        if row.is_empty(){ return None; }
        values.push(Value::Object(row));
    }
    Some(Rows{values,file,source,generated:true,missing})
}

fn fixture_rows<'a>(files:&'a Files,file:&'a File, seed:Ast<'a>)->Option<Rows<'a>>{
    if let Some(value)=render::static_literal(file, seed) {
        let values=value.as_array()?.clone();
        return Some(Rows{values,file,source:seed,generated:false,missing:vec![]});
    }
    let seed=unwrap_expr(seed);
    let path=file.name(seed,"property")?;
    let object=file.name(seed,"object")?;
    let init=field(declaration(file,object)?,"value")?;
    let (producer, creator)=callee(files,file,init)?;
    if let Some(rows)=generated_rows(producer,creator,path){return Some(rows);}
    // Common memoized fixture factory: cached ??= build(); return cached.
    let cached=tail(creator)?;
    if cached.kind()!="identifier"{return None;}
    let body=children(field(creator,"body")?);
    if body.len()!=2{return None;}
    let assignment=first(body[0])?;
    if assignment.kind()!="augmented_assignment_expression" || producer.name(assignment,"operator")!=Some("??=")
        || producer.name(assignment,"left")!=Some(producer.text(cached)){return None;}
    let initializer=field(assignment,"right")?;
    let (target,generator)=callee(files,producer,initializer)?;
    generated_rows(target,generator,path)
}

fn response<'a>(files:&'a Files,file:&'a File, factory:Ast<'a>, method:&str, rows:&[Value])->Option<Value>{
    let (target,implementation)=callee(files,file,factory)?;
    let object=tail(implementation)?;
    let method=children(object).into_iter().find(|n| n.kind()=="method_definition" && target.name(*n,"name")==Some(method))?;
    let mut expr=tail(method)?;
    if target.name(expr,"function")==Some("structuredClone"){expr=call_args(expr).into_iter().next()?;}
    let (page_file,page_fn)=callee(files,target,expr)?;
    let object=tail(page_fn)?;
    let mut page=Map::new();
    let mut has_rows=false;
    for (key,val) in object_property_nodes(page_file,object){
        if field(val,"function").is_some_and(|n| page_file.name(n,"property")==Some("slice")){
            page.insert(key,Value::Array(rows.to_vec()));has_rows=true;
        }else if page_file.name(val,"property")==Some("length"){
            page.insert(key,rows.len().into());
        }else if matches!(key.as_str(),"page"|"pageCount"|"pageSize"){
            let n=if key=="pageSize"{rows.len().max(1)}else{1};
            page.insert(key,n.into());
        }
    }
    has_rows.then_some(Value::Object(page))
}

// A local array returned by a public query is an exact fixture candidate. Reading the
// declaration avoids executing a fetch, Promise callback or arbitrary application function.
fn literal_query(files:&Files, file:&File, call:Ast<'_>)->Option<Sample>{
    let hook=file.bindings.get(file.name(call,"function")?)?;
    if hook.0!="@tanstack/react-query" || hook.1!="useQuery"{return None;}
    let options=call_args(call).into_iter().next()?;
    let key=render::static_literal(file,property(file,options,"queryKey")?)?;
    let result=tail(property(file,options,"queryFn")?)?;
    let (target,fixture)=if result.kind()=="identifier"{
        let (target,name)=symbol(files,file,file.text(result))?;
        let decl=declaration(target,name)?;
        if !decl.parent().is_some_and(|p|p.kind()=="lexical_declaration" && target.text(p).starts_with("const ")){return None;}
        (target,field(decl,"value")?)
    }else{(file,result)};
    let value=render::static_literal(target,fixture)?;
    if !value.is_array() && !value.is_object(){return None;}
    Some(Sample{value:success_state(value),evidence:format!("Populated sample for query key {key}: literal fixture from {}:{}. The request was not executed.",target.path,target.loc(fixture).line)})
}

fn success_state(data:Value)->Value{
    json!({"data":data,"isError":false,"isPending":false,"isLoading":false,"error":null})
}

pub(super) fn for_call(files:&Files,file:&File, component:Ast<'_>,call:Ast<'_>)->Option<Sample>{
    if let Some(sample)=literal_query(files,file,call){return Some(sample);}
    let key=literal(file,call_args(call).into_iter().next()?)?;
    let key=key.as_str()?;
    let method=query_method(files,file,call)?;
    // An independent call in this component witnesses which imported local adapter
    // serves this resource family. Ambiguous adapters leave the slot external.
    let bindings:std::collections::BTreeSet<_>=descendants(component).filter(|n| n.kind()=="call_expression")
        .filter_map(|n|field(n,"function")).filter(|f|file.name(*f,"property")==Some(method))
        .filter_map(|f|file.name(f,"object")).filter(|name|file.bindings.contains_key(*name) || declaration(file,name).is_some()).collect();
    if bindings.len()!=1{return None;}
    let (adapter,binding)=symbol(files,file,bindings.first()?)?;
    let factory=field(declaration(adapter,binding)?,"value")?;
    let options=call_args(factory).into_iter().next()?;
    let seed=property(adapter,property(adapter,options,"seed")?,key)?;
    let rows=fixture_rows(files,adapter,seed)?;
    let data=response(files,adapter,factory,method,&rows.values)?;
    let location=rows.file.loc(rows.source);
    Some(Sample{
        value:success_state(data),
        evidence:format!("Populated sample for query key {key:?}, through {}#{binding}; {} rows from {}:{}; fields without source-backed values: {}. The request was not executed.", adapter.path,if rows.generated {"synthetic"} else {"literal fixture"},location.file,location.line,rows.missing.join(", ")),
    })
}
