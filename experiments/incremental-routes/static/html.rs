/// Re-extract one HTML document while retaining all other route components and edges.
/// The research caller only takes this path for a local text edit with stable markup.
pub fn route_shard(
    project: &Path,
    entry: &Path,
    path: &str,
    prev: &m::SourceModel,
) -> Result<m::SourceModel, String> {
    let src = fs::read_to_string(project.join(path)).map_err(|e| e.to_string())?;
    let hash = sha256(src.as_bytes());
    let dom = parse_html(path, src)?;
    let mut rules = Vec::new();
    for file in prev.files.iter().filter(|f| f.language == m::Language::Css) {
        rules.extend(css::parse_stylesheet(
            &file.path,
            &fs::read_to_string(project.join(&file.path)).map_err(|e| e.to_string())?,
        ));
    }
    let mut diagnostics = Vec::new();
    let (screens, components, mut edges, document) = extract_document(
        project,
        &dom,
        &Cascade::new(rules),
        &mut BTreeMap::new(),
        &mut diagnostics,
    );
    let mut model = prev.clone();
    model
        .files
        .iter_mut()
        .find(|f| f.path == path)
        .ok_or("changed file missing")?
        .sha256 = hash;
    model.components.retain(|c| c.location.file != path);
    model.components.extend(components);
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.retain(|s| s.location.file != path);
    model.screens.extend(screens);
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    let ids = model.screens.iter().map(|s| &s.id).collect::<BTreeSet<_>>();
    for edge in &mut edges {
        if let m::EdgeTarget::Screen { screen } = &edge.to
            && !ids.contains(screen)
        {
            edge.to = m::EdgeTarget::Route {
                route: screen.trim_start_matches("route:").into(),
            };
        }
    }
    model.edges.retain(|e| e.location.file != path);
    model.edges.extend(edges);
    model.edges.sort_by(|a, b| a.id.cmp(&b.id));
    model.edges.dedup_by(|a, b| a.id == b.id);
    model
        .diagnostics
        .retain(|d| d.location.as_ref().is_none_or(|l| l.file != path));
    model.diagnostics.extend(diagnostics);
    if project.join(entry) == project.join(path) {
        model.document_style = document;
    }
    Ok(model)
}
