//! What each module declares, imports and exports, read when a route first needs the module.
use super::{
    files::{candidates, relative},
    host::{Host, Stop},
    tree::{Field, Kind, NodeId, Tree},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// A specifier and the exported name behind it.
pub(super) type Binding = (String, String);

pub(super) struct Module {
    pub(super) tree: Tree,
    pub(super) file: String,
    /// The path below the app root, as reports show it.
    pub(super) source: String,
    /// Initializers of top-level `const` names.
    pub(super) vars: BTreeMap<String, NodeId>,
    pub(super) decls: BTreeMap<String, NodeId>,
    pub(super) imports: BTreeMap<String, Binding>,
    /// Exports that name another module.
    pub(super) exports: BTreeMap<String, Binding>,
    /// Exports of a local name.
    pub(super) local_exports: BTreeMap<String, String>,
    pub(super) star_exports: Vec<String>,
    pub(super) namespaces: BTreeMap<String, String>,
    /// Functions that return `createNavigatorFactory(…)(…)`.
    pub(super) factories: BTreeSet<String>,
}

pub(super) struct Graph {
    root: String,
    files: BTreeSet<String>,
    host: RefCell<Host>,
    modules: RefCell<BTreeMap<String, Option<Rc<Module>>>>,
    warnings: RefCell<BTreeSet<String>>,
    /// The first reason to give up. Everything found after it is discarded.
    stop: RefCell<Option<Stop>>,
}

impl Graph {
    pub(super) fn new(root: &str, files: &[String], host: Host) -> Self {
        Self {
            root: root.to_owned(),
            files: files.iter().cloned().collect(),
            host: RefCell::new(host),
            modules: RefCell::default(),
            warnings: RefCell::default(),
            stop: RefCell::default(),
        }
    }

    pub(super) fn warn(&self, text: String) {
        self.warnings.borrow_mut().insert(text);
    }

    pub(super) fn give_up(&self, stop: Stop) {
        self.stop.borrow_mut().get_or_insert(stop);
    }

    pub(super) fn has_stopped(&self) -> bool {
        self.stop.borrow().is_some()
    }

    pub(super) fn finish(self) -> Result<BTreeSet<String>, Stop> {
        match self.stop.into_inner() {
            Some(stop) => Err(stop),
            None => Ok(self.warnings.into_inner()),
        }
    }

    pub(super) fn module(&self, file: &str) -> Option<Rc<Module>> {
        if let Some(known) = self.modules.borrow().get(file) {
            return known.clone();
        }
        if self.has_stopped() {
            return None;
        }
        let parsed = self.host.borrow_mut().parse(file);
        let module = match parsed {
            Ok(Some(tree)) => Some(Rc::new(Module::new(tree, file, relative(&self.root, file)))),
            Ok(None) => {
                self.warn(format!("Cannot parse {}", relative(&self.root, file)));
                None
            }
            Err(stop) => {
                self.give_up(stop);
                None
            }
        };
        self.modules
            .borrow_mut()
            .insert(file.to_owned(), module.clone());
        module
    }

    /// The collected file that a relative specifier names.
    pub(super) fn local_file(&self, module: &Module, specifier: &str) -> Option<String> {
        if !specifier.starts_with('.') {
            return None;
        }
        candidates(&module.file, specifier).find(|file| self.files.contains(file))
    }

    pub(super) fn local_module(&self, module: &Module, specifier: &str) -> Option<Rc<Module>> {
        self.module(&self.local_file(module, specifier)?)
    }
}

impl Module {
    fn new(tree: Tree, file: &str, source: &str) -> Self {
        let mut module = Self {
            tree,
            file: file.to_owned(),
            source: source.to_owned(),
            vars: BTreeMap::new(),
            decls: BTreeMap::new(),
            imports: BTreeMap::new(),
            exports: BTreeMap::new(),
            local_exports: BTreeMap::new(),
            star_exports: Vec::new(),
            namespaces: BTreeMap::new(),
            factories: BTreeSet::new(),
        };
        let statements = module.tree.many(Tree::ROOT, Field::Statements).to_vec();
        for statement in &statements {
            let kind = module.tree.kind(*statement);
            if kind == Kind::ImportDeclaration {
                module.read_import(*statement);
            } else if kind == Kind::ExportDeclaration {
                module.read_export(*statement);
            } else if kind == Kind::ExportAssignment {
                module.read_default(*statement);
            } else if kind == Kind::FunctionDeclaration || kind == Kind::ClassDeclaration {
                module.read_declaration(*statement);
            } else if kind == Kind::VariableStatement {
                module.read_variables(*statement);
            }
        }
        module.factories = statements
            .iter()
            .filter(|statement| module.is_factory(**statement))
            .filter_map(|statement| module.tree.name(*statement))
            .map(str::to_owned)
            .collect();
        module
    }

    pub(super) fn has_modifier(&self, statement: NodeId, kind: Kind) -> bool {
        self.tree
            .many(statement, Field::Modifiers)
            .iter()
            .any(|modifier| self.tree.is(*modifier, kind))
    }

    /// The local name and the name in the other module of each `{ a as b }` that is not a type.
    fn specifiers(&self, list: NodeId) -> Vec<(String, String)> {
        let tree = &self.tree;
        tree.many(list, Field::Elements)
            .iter()
            .filter(|element| !tree.is_type_only(**element))
            .filter_map(|element| {
                let name = tree.name(*element)?;
                let property = tree.one(*element, Field::PropertyName);
                let original = property.map_or(Some(name), |property| tree.text(property))?;
                Some((name.to_owned(), original.to_owned()))
            })
            .collect()
    }

    fn specifier(&self, statement: NodeId) -> Option<String> {
        let literal = self.tree.one(statement, Field::ModuleSpecifier)?;
        self.tree.text(literal).map(str::to_owned)
    }

    fn read_import(&mut self, statement: NodeId) {
        let Some(clause) = self.tree.one(statement, Field::ImportClause) else {
            return;
        };
        let Some(specifier) = self.specifier(statement) else {
            return;
        };
        if self.tree.is_type_only(clause) {
            return;
        }
        if let Some(name) = self.tree.name(clause) {
            self.imports
                .insert(name.to_owned(), (specifier.clone(), "default".to_owned()));
        }
        let Some(named) = self.tree.one(clause, Field::NamedBindings) else {
            return;
        };
        if self.tree.is(named, Kind::NamespaceImport)
            && let Some(name) = self.tree.name(named)
        {
            self.namespaces.insert(name.to_owned(), specifier.clone());
        }
        for (name, original) in self.specifiers(named) {
            self.imports.insert(name, (specifier.clone(), original));
        }
    }

    fn read_export(&mut self, statement: NodeId) {
        if self.tree.is_type_only(statement) {
            return;
        }
        let names = self
            .tree
            .one(statement, Field::ExportClause)
            .map(|clause| self.specifiers(clause));
        match (self.specifier(statement), names) {
            (Some(specifier), None) => self.star_exports.push(specifier),
            (Some(specifier), Some(names)) => self.exports.extend(
                names
                    .into_iter()
                    .map(|(name, original)| (name, (specifier.clone(), original))),
            ),
            (None, names) => self.local_exports.extend(names.into_iter().flatten()),
        }
    }

    fn read_default(&mut self, statement: NodeId) {
        if self.tree.is_export_equals(statement) {
            return;
        }
        let expression = self.tree.one(statement, Field::Expression);
        let Some(expression) = self.tree.unwrap_component(expression) else {
            return;
        };
        let name = self.tree.identifier(expression).map(str::to_owned);
        if name.is_none() {
            self.decls.insert("default".to_owned(), expression);
        }
        self.local_exports.insert(
            "default".to_owned(),
            name.unwrap_or_else(|| "default".to_owned()),
        );
    }

    fn read_declaration(&mut self, statement: NodeId) {
        let is_default = self.has_modifier(statement, Kind::DefaultKeyword);
        let name = self.tree.name(statement).map(str::to_owned);
        if let Some(name) = &name
            && self.has_modifier(statement, Kind::ExportKeyword)
        {
            self.local_exports.insert(name.clone(), name.clone());
        }
        if name.is_none() && !is_default {
            return;
        }
        let name = name.unwrap_or_else(|| "default".to_owned());
        self.decls.insert(name.clone(), statement);
        if is_default {
            self.local_exports.insert("default".to_owned(), name);
        }
    }

    fn read_variables(&mut self, statement: NodeId) {
        let Some(list) = self.tree.one(statement, Field::DeclarationList) else {
            return;
        };
        let is_const = self.tree.is_const(list);
        let is_export = self.has_modifier(statement, Kind::ExportKeyword);
        for declaration in self.tree.many(list, Field::Declarations).to_vec() {
            let Some((name, value)) = self.variable(declaration) else {
                continue;
            };
            let name = name.to_owned();
            if is_const {
                self.vars.insert(name.clone(), value);
            }
            if let Some(component) = self.tree.unwrap_component(Some(value)) {
                self.decls.insert(name.clone(), component);
            }
            if is_export {
                self.local_exports.insert(name.clone(), name);
            }
        }
    }

    /// The plain name and the initializer of a variable declaration.
    pub(super) fn variable(&self, declaration: NodeId) -> Option<(&str, NodeId)> {
        let name = self.tree.one(declaration, Field::Name)?;
        Some((
            self.tree.identifier(name)?,
            self.tree.one(declaration, Field::Initializer)?,
        ))
    }

    /// A custom navigator often delegates to the public `createNavigatorFactory`. Only direct
    /// returns from the wrapper itself count.
    fn is_factory(&self, statement: NodeId) -> bool {
        self.tree.is(statement, Kind::FunctionDeclaration)
            && self.tree.one(statement, Field::Body).is_some_and(|body| {
                self.tree.many(body, Field::Statements).iter().any(|inner| {
                    self.tree.is(*inner, Kind::ReturnStatement)
                        && self
                            .delegates(self.tree.one(*inner, Field::Expression))
                            .is_some()
                })
            })
    }

    fn delegates(&self, returned: Option<NodeId>) -> Option<()> {
        let tree = &self.tree;
        let call = |id: Option<NodeId>| {
            tree.unwrap(id)
                .filter(|id| tree.is(*id, Kind::CallExpression))
        };
        let inner = call(tree.one(call(returned)?, Field::Expression))?;
        let callee = tree.text(tree.one(inner, Field::Expression)?)?;
        let (specifier, name) = self.imports.get(callee)?;
        (specifier == "@react-navigation/native" && name == "createNavigatorFactory").then_some(())
    }
}
