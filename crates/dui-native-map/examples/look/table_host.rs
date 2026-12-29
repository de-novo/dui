//! Whole tables for the scripts of the measuring hosts: measured files in, a look out.
use super::*;
use crate::{appkit, gtk, limits, native::obj, uikit};

operation!(adwaita_table, |measured, known| input_fact(measured)
    .and_then(|measured| gtk::look::adwaita(&measured, &input_fact(known)?))
    .and_then(|look| transfer(&look)));
operation!(gtk_table, |measured| input_fact(measured)
    .and_then(|measured| gtk::look::gtk(&measured))
    .and_then(|look| transfer(&look)));
operation!(appkit_table, |measured| input_fact(measured)
    .and_then(|measured| appkit::table(&measured))
    .and_then(|look| transfer(&look)));
operation!(uikit_table, |files| input_fact(files)
    .and_then(|files| uikit::table(&files))
    .and_then(|look| transfer(&look)));
operation!(uikit_table_of_mac, |files| input_fact(files)
    .and_then(|files| uikit::table_of_mac(&files))
    .and_then(|look| transfer(&look)));
// The files that a look of UIKit is made from, and the kinds that only an iPhone shapes.
operation!(uikit_names, |_receiver| transfer(&obj! {
    files: F::Record(uikit::MEASURED.iter().map(|&(name, file)| (name.into(), F::Text(file.into()))).collect()),
    shapedByPhone: uikit::phone::SHAPED_BY_PHONE,
}));
operation!(limit_of_phone, |_f, id, one| input_fact(one).map(|one| {
    limits::of_phone(&id.text(), &one).map_or(Js::UNDEFINED, Js::str)
}));
operation!(limit_of_mac, |_f, one| input_fact(one).map(|one| {
    limits::of_mac(&one).map_or(Js::UNDEFINED, |reason| Js::str(&reason))
}));
