use std::io::{self, Write};

use zg_engine::api::relationships::{
    Direction, GraphEdgeKind, LocatePreview, LocateRelationships, LocateResult, SymbolDefinition,
    SymbolLocation,
};

/// Write the same readable symbol navigation result for terminal and MCP clients.
///
/// # Errors
/// Returns any error from the output writer.
pub fn write_locate(mut out: impl Write, result: &LocateResult) -> io::Result<()> {
    write_result(&mut out, result)
}

fn write_result(mut out: &mut dyn Write, result: &LocateResult) -> io::Result<()> {
    match result {
        LocateResult::Batch(items) => {
            for (index, (symbol, item)) in items.iter().enumerate() {
                if index > 0 {
                    writeln!(out)?;
                }
                writeln!(out, "Symbol: {symbol}")?;
                write_result(out, item)?;
            }
        }
        LocateResult::Missing(suggestions) => {
            writeln!(out, "No matching indexed symbol.")?;
            for suggestion in suggestions {
                write_symbol(&mut out, "Suggested", suggestion, false)?;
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
            preview,
        } => {
            write_locations(&mut out, locations)?;
            if let Some(relationships) = relationships {
                if !locations.is_empty() {
                    write_graph(&mut out, relationships)?;
                }
            } else {
                writeln!(out, "Graph relationships unavailable for this index.")?;
            }
            match preview {
                Some(LocatePreview::Signature(signature)) => {
                    writeln!(out, "Signature: {signature}")?
                }
                Some(LocatePreview::Source(source)) => {
                    writeln!(out, "Source:")?;
                    write!(out, "{source}")?;
                    if !source.ends_with('\n') {
                        writeln!(out)?;
                    }
                }
                Some(LocatePreview::SourceUnavailable) => {
                    writeln!(out, "Indexed source unavailable.")?
                }
                None => {}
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
        write_symbol(out, label, &location.definition, !location.declaration)?;
    }
    Ok(())
}

fn write_symbol(
    out: &mut impl Write,
    label: &str,
    location: &SymbolDefinition,
    include_range: bool,
) -> io::Result<()> {
    write!(
        out,
        "{label}: {} — {}:{}",
        location.name,
        location.file_path.display(),
        location.start_line
    )?;
    if include_range && location.end_line > location.start_line {
        write!(out, "-{}", location.end_line)?;
    }
    writeln!(out)
}

fn write_graph(out: &mut impl Write, graph: &LocateRelationships) -> io::Result<()> {
    if let Some(owner) = &graph.owner {
        write_symbol(out, "Owner", owner, false)?;
    }
    let Some(types) = &graph.types else {
        return Ok(());
    };
    if !types.is_empty() {
        writeln!(out)?;
    } else if !graph.truncated {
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
            writeln!(out, "{heading}:")?;
        }
        for edge in edges {
            let Some(symbol) = &edge.symbol else { continue };
            write!(
                out,
                "  {} — {}:{}",
                symbol.name,
                symbol.file_path.display(),
                symbol.start_line
            )?;
            if let Some(line) = edge.line
                && (edge.file_path != symbol.file_path || line != symbol.start_line)
            {
                write!(out, " (Clause: {}:{line})", edge.file_path.display())?;
            }
            writeln!(out)?;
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
