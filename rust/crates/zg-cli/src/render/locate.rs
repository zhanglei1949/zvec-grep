use std::io::{self, Write};

use zg_engine::api::relationships::{
    Direction, GraphEdgeKind, LocateRelationships, LocateResult, SymbolDefinition, SymbolLocation,
};

/// Write the same readable symbol navigation result for terminal and MCP clients.
///
/// # Errors
/// Returns any error from the output writer.
pub fn write_locate(mut out: impl Write, result: &LocateResult) -> io::Result<()> {
    match result {
        LocateResult::Missing(suggestions) => {
            writeln!(out, "No matching indexed symbol.")?;
            for suggestion in suggestions {
                write_symbol(&mut out, "Suggested", suggestion)?;
            }
        }
        LocateResult::Ambiguous {
            locations,
            truncated,
        } => {
            writeln!(
                out,
                "Ambiguous starting symbol. Retry with a qualified name or exact file, or read a listed location."
            )?;
            write_locations(&mut out, locations)?;
            if *truncated {
                writeln!(out, "Truncated: more matching locations in the index.")?;
            }
        }
        LocateResult::Found {
            locations,
            relationships,
        } => {
            write_locations(&mut out, locations)?;
            if let Some(relationships) = relationships {
                if let Some(primary) = locations.first() {
                    write_graph(&mut out, &primary.definition.name, relationships)?;
                }
            } else {
                writeln!(out, "Graph relationships unavailable for this index.")?;
            }
        }
    }
    Ok(())
}

fn write_locations(out: &mut impl Write, locations: &[SymbolLocation]) -> io::Result<()> {
    for location in locations {
        let label = if location.declaration {
            "Declaration"
        } else {
            "Definition"
        };
        write_symbol(out, label, &location.definition)?;
    }
    Ok(())
}

fn write_symbol(out: &mut impl Write, label: &str, location: &SymbolDefinition) -> io::Result<()> {
    writeln!(
        out,
        "{label}\n  {}\n  {}:{}",
        location.name,
        location.file_path.display(),
        location.start_line
    )
}

fn write_graph(out: &mut impl Write, root: &str, graph: &LocateRelationships) -> io::Result<()> {
    if let Some(owner) = &graph.owner {
        write_symbol(out, "Owner", owner)?;
    }
    let Some(types) = &graph.types else {
        return Ok(());
    };
    if types.is_empty() && !graph.truncated {
        writeln!(out, "No resolved direct type relationships in the index.")?;
    }
    for (kind, direction, heading) in [
        (GraphEdgeKind::Extends, Direction::Out, "Base types"),
        (GraphEdgeKind::Extends, Direction::In, "Derived types"),
        (
            GraphEdgeKind::Implements,
            Direction::Out,
            "Implemented interfaces",
        ),
        (
            GraphEdgeKind::Implements,
            Direction::In,
            "Implementing types",
        ),
    ] {
        let mut edges = types
            .iter()
            .filter(|edge| edge.kind == kind && edge.direction == direction)
            .peekable();
        if edges.peek().is_some() {
            writeln!(out, "{heading}")?;
        }
        for edge in edges {
            let Some(symbol) = &edge.symbol else { continue };
            let verb = match kind {
                GraphEdgeKind::Extends => "extends",
                GraphEdgeKind::Implements => "implements",
                _ => unreachable!("type relationship"),
            };
            let (source, target) = if direction == Direction::In {
                (symbol.name.as_str(), root)
            } else {
                (root, symbol.name.as_str())
            };
            writeln!(
                out,
                "  {source} {verb} {target}\n    Definition: {}:{}",
                symbol.file_path.display(),
                symbol.start_line
            )?;
            if let Some(line) = edge.line {
                writeln!(out, "    Clause: {}:{line}", edge.file_path.display())?;
            }
        }
    }
    if graph.truncated {
        writeln!(
            out,
            "Truncated: more direct type relationships in the index."
        )?;
    }
    Ok(())
}
