use crate::{
    domain::{RevealStage, Slide},
    import,
    process::Runtime,
    service::check_cancel,
    storage,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    path::Path,
    sync::atomic::AtomicBool,
};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSelection {
    pub segment_id: String,
    pub element_ids: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevealRequest {
    pub slide_id: String,
    pub groups: Vec<StageSelection>,
}

pub fn remove_shapes(xml: &str, ids: &HashSet<String>) -> Result<String> {
    let doc = roxmltree::Document::parse(xml)?;
    let tree = doc
        .descendants()
        .find(|n| n.has_tag_name("spTree"))
        .context("Slide shape tree missing")?;
    let mut ranges = Vec::new();
    let mut found = HashSet::new();
    for node in tree.children().filter(|n| n.is_element()) {
        if !["sp", "pic", "cxnSp"].contains(&node.tag_name().name()) {
            continue;
        }
        if let Some(id) = node
            .descendants()
            .find(|n| n.has_tag_name("cNvPr"))
            .and_then(|n| n.attribute("id"))
        {
            if ids.contains(id) {
                ranges.push(node.range());
                found.insert(id.to_string());
            }
        }
    }
    ensure!(found.len()==ids.len(),"Only top-level shapes/text/images/connectors can be staged; groups and complex objects stay flat");
    let mut result = xml.to_string();
    ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
    for range in ranges {
        result.replace_range(range, "");
    }
    Ok(result)
}
fn slide_part(zip: &mut zip::ZipArchive<fs::File>, index: usize) -> Result<String> {
    let mut presentation = String::new();
    zip.by_name("ppt/presentation.xml")?
        .read_to_string(&mut presentation)?;
    let doc = roxmltree::Document::parse(&presentation)?;
    let reference = doc
        .descendants()
        .filter(crate::import::is_slide_reference)
        .nth(index)
        .context("Slide index missing")?;
    let rid = reference
        .attributes()
        .find(|a| a.name() == "id" && a.namespace().is_some())
        .context("Slide relationship missing")?
        .value();
    let mut rels = String::new();
    zip.by_name("ppt/_rels/presentation.xml.rels")?
        .read_to_string(&mut rels)?;
    let rels = roxmltree::Document::parse(&rels)?;
    let target = rels
        .descendants()
        .find(|n| n.has_tag_name("Relationship") && n.attribute("Id") == Some(rid))
        .and_then(|n| n.attribute("Target"))
        .context("Slide part missing")?;
    let path = if target.starts_with('/') {
        target.trim_start_matches('/').to_string()
    } else {
        format!("ppt/{target}")
    };
    ensure!(crate::import::safe_zip_name(&path), "Unsafe slide part");
    Ok(path)
}
pub fn build_reveals(
    runtime: &Runtime,
    source: &Path,
    slide: &Slide,
    root: &Path,
    groups: &[StageSelection],
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<Vec<RevealStage>> {
    ensure!(
        source
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pptx")),
        "True reveals require a PPTX source. PDF remains flat."
    );
    let extracted = import::extract_pptx(source)?;
    ensure!(
        extracted.len() <= 10,
        "Staged raster mode currently supports decks up to 10 slides"
    );
    ensure!(
        !groups.is_empty() && groups.len() <= 8 && groups.len() == slide.segments.len(),
        "Assign one reveal stage per narration segment (maximum 8)"
    );
    ensure!(
        groups
            .iter()
            .zip(&slide.segments)
            .all(|(g, s)| g.segment_id == s.id),
        "Stage order must match narration order"
    );
    let eligible: HashMap<_, _> = slide
        .elements
        .iter()
        .filter(|e| ["sp", "pic", "cxnSp"].contains(&e.kind.as_str()) && e.bbox.is_some())
        .map(|e| (e.id.as_str(), e))
        .collect();
    let mut all = HashSet::new();
    for group in groups {
        ensure!(
            group.element_ids.len() <= 20,
            "Too many elements in one stage"
        );
        for id in &group.element_ids {
            ensure!(
                eligible.contains_key(id.as_str()) && all.insert(id.clone()),
                "Unknown, grouped or duplicate reveal target"
            );
        }
    }
    ensure!(
        !all.is_empty(),
        "Select at least one supported object to reveal"
    );
    let key = storage::hash(serde_json::to_vec(&(
        storage::hash_file(source)?,
        groups,
        "staged-v1",
    ))?);
    let relative = format!("reveals/{key}");
    let work = root.join(&relative);
    fs::create_dir_all(&work)?;
    let mut archive = zip::ZipArchive::new(fs::File::open(source)?)?;
    let part = slide_part(&mut archive, slide.index)?;
    let mut original_xml = String::new();
    archive.by_name(&part)?.read_to_string(&mut original_xml)?;
    let mut remaining = all;
    let mut result = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        check_cancel(cancel)?;
        for id in &group.element_ids {
            remaining.remove(id);
        }
        let raster = work.join(format!("stage-{i:02}.png"));
        if !raster.is_file() {
            let raw_ids: HashSet<_> = remaining
                .iter()
                .map(|id| {
                    id.strip_prefix(&format!("{}_e", slide.id))
                        .unwrap_or(id)
                        .to_string()
                })
                .collect();
            let xml = remove_shapes(&original_xml, &raw_ids)?;
            let pptx = work.join(format!("stage-{i:02}.pptx"));
            let mut writer = zip::ZipWriter::new(fs::File::create(&pptx)?);
            for file_index in 0..archive.len() {
                let file = archive.by_index(file_index)?;
                if file.name() == part {
                    writer.start_file(
                        &part,
                        zip::write::SimpleFileOptions::default()
                            .compression_method(zip::CompressionMethod::Deflated),
                    )?;
                    writer.write_all(xml.as_bytes())?;
                } else {
                    writer.raw_copy_file(file)?;
                }
            }
            writer.finish()?;
            let images =
                import::rasterize(runtime, &pptx, &work.join(format!("render-{i:02}")), cancel)?;
            fs::copy(
                images
                    .get(slide.index)
                    .context("Stage raster page missing")?,
                &raster,
            )?;
        }
        result.push(RevealStage {
            segment_id: group.segment_id.clone(),
            image: format!("{relative}/stage-{i:02}.png"),
            element_ids: group.element_ids.clone(),
        });
        progress(i + 1, groups.len())?;
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    #[test]
    fn future_objects_are_removed_from_the_source_xml() {
        let xml = r#"<p:sld xmlns:p="p"><p:spTree><p:sp><p:cNvPr id="1"/><p:t>First</p:t></p:sp><p:sp><p:cNvPr id="2"/><p:t>Future</p:t></p:sp></p:spTree></p:sld>"#;
        let removed = super::remove_shapes(xml, &["2".into()].into_iter().collect()).unwrap();
        assert!(removed.contains("First"));
        assert!(!removed.contains("Future"));
        assert!(super::remove_shapes(xml, &["99".into()].into_iter().collect()).is_err());
    }
}
