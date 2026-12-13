use crate::{
    domain::*,
    process::{self, Runtime},
};
use anyhow::{bail, ensure, Context, Result};
use roxmltree::{Document, Node};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

const PRESENTATION_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
/// The real slide list: `p:sldId` entries in the PresentationML namespace. Decks
/// that use PowerPoint sections also contain `p14:sldId` entries (same local name,
/// no relationship ID) inside the section list; those are not slides.
pub(crate) fn is_slide_reference(node: &Node<'_, '_>) -> bool {
    node.has_tag_name((PRESENTATION_NS, "sldId"))
}
fn text(node: Node<'_, '_>) -> String {
    node.descendants()
        .filter(|n| n.has_tag_name("p"))
        .map(|p| {
            p.descendants()
                .filter(|n| n.has_tag_name("t"))
                .filter_map(|n| n.text())
                .collect::<Vec<_>>()
                .join("")
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
fn attr_num(node: Node<'_, '_>, name: &str) -> f64 {
    node.attribute(name)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.)
}
fn xml_has_visuals(xml: &str) -> Result<bool> {
    let doc = Document::parse(xml)?;
    Ok(doc.descendants().any(|n| {
        [
            "pic",
            "blip",
            "graphicFrame",
            "graphicData",
            "cxnSp",
            "custGeom",
            "oleObj",
        ]
        .iter()
        .any(|tag| n.has_tag_name(*tag))
            || (n.has_tag_name("prstGeom")
                && !matches!(n.attribute("prst"), Some("rect" | "roundRect")))
    }))
}
fn pptx_has_visuals(xmls: &HashMap<String, String>, part: &str, depth: usize) -> Result<bool> {
    ensure!(depth <= 2, "Unexpected slide inheritance depth");
    if xml_has_visuals(xmls.get(part).context("Missing presentation part")?)? {
        return Ok(true);
    }
    let path = Path::new(part);
    let parent = path
        .parent()
        .context("Part directory missing")?
        .to_string_lossy()
        .replace('\\', "/");
    let rels = format!(
        "{parent}/_rels/{}.rels",
        path.file_name()
            .context("Part name missing")?
            .to_string_lossy()
    );
    if let Some(xml) = xmls.get(&rels) {
        let inherited = if part.starts_with("ppt/slides/") {
            "ppt/slideLayouts/"
        } else if part.starts_with("ppt/slideLayouts/") {
            "ppt/slideMasters/"
        } else {
            return Ok(false);
        };
        for target in relationships(xml, &parent)?
            .into_values()
            .filter(|p| p.starts_with(inherited))
        {
            if pptx_has_visuals(xmls, &target, depth + 1)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
/// Conservative PDF routing: text-only pages omit image input. Pictures, paths,
/// diagrams and unknown/undecodable content keep the rendered screenshot.
pub fn pdf_visuals(source: &Path) -> Vec<Option<bool>> {
    let Ok(doc) = lopdf::Document::load(source) else {
        return vec![];
    };
    doc.get_pages()
        .into_values()
        .map(|page| {
            let content = doc.get_page_content(page).ok()?;
            if content.len() > 8 * 1024 * 1024 {
                return None;
            }
            let operations = lopdf::content::Content::decode(&content).ok()?.operations;
            let mut rectangles = 0;
            for op in operations {
                if ["Do", "BI", "ID", "EI", "sh", "m", "l", "c", "v", "y"]
                    .contains(&op.operator.as_str())
                {
                    return Some(true);
                }
                if op.operator == "re" {
                    rectangles += 1;
                }
            }
            Some(rectangles > 1)
        })
        .collect()
}
pub fn safe_zip_name(name: &str) -> bool {
    !name.contains('\\')
        && !name.contains(':')
        && !name.starts_with('/')
        && !name.split('/').any(|part| part == "..")
}
fn rel_target(base: &str, target: &str) -> Result<String> {
    ensure!(
        !target.contains(':') && !target.contains('\\'),
        "Invalid OOXML relationship"
    );
    // OOXML permits package-root-relative part names, not filesystem absolute paths.
    let joined = if let Some(rooted) = target.strip_prefix('/') {
        PathBuf::from(rooted)
    } else {
        Path::new(base).join(target)
    };
    let mut parts = Vec::new();
    for part in joined.components() {
        match part {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            Component::ParentDir => {
                ensure!(!parts.is_empty(), "Relationship escapes package");
                parts.pop();
            }
            Component::CurDir => {}
            _ => bail!("Invalid relationship path"),
        }
    }
    Ok(parts.join("/"))
}
fn relationships(xml: &str, base: &str) -> Result<HashMap<String, String>> {
    let doc = Document::parse(xml)?;
    doc.descendants()
        .filter(|n| n.has_tag_name("Relationship") && n.attribute("TargetMode") != Some("External"))
        .map(|n| {
            Ok((
                n.attribute("Id")
                    .context("Relationship without ID")?
                    .to_string(),
                rel_target(base, n.attribute("Target").context("Missing target")?)?,
            ))
        })
        .collect()
}
pub fn extract_pptx(source: &Path) -> Result<Vec<Slide>> {
    ensure!(
        fs::metadata(source)?.len() <= 100 * 1024 * 1024,
        "IMPORT_TOO_LARGE: limit is 100 MiB"
    );
    let mut zip = zip::ZipArchive::new(fs::File::open(source)?)?;
    ensure!(zip.len() <= 10_000, "Too many ZIP entries");
    let mut total = 0u64;
    let mut xmls = HashMap::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        ensure!(
            safe_zip_name(file.name()),
            "ZIP_TRAVERSAL: unsafe entry path"
        );
        ensure!(
            !file.name().to_ascii_lowercase().contains("vbaproject"),
            "Macros are not supported"
        );
        ensure!(file.size() <= 64 * 1024 * 1024, "Oversized archive part");
        total = total
            .checked_add(file.size())
            .context("ZIP size overflow")?;
        ensure!(
            total <= 512 * 1024 * 1024 && file.size() / file.compressed_size().max(1) <= 250,
            "ZIP_BOMB: uncompressed limits exceeded"
        );
        if file.name().ends_with(".xml") || file.name().ends_with(".rels") {
            ensure!(file.size() <= 8 * 1024 * 1024, "XML part exceeds 8 MiB");
            let mut content = String::new();
            file.read_to_string(&mut content)?;
            ensure!(
                !content.contains("<!DOCTYPE") && !content.contains("<!ENTITY"),
                "DTD entities are not supported"
            );
            if file.name().ends_with(".rels") {
                let relationships = Document::parse(&content)?;
                ensure!(!relationships.descendants().any(|n|n.has_tag_name("Relationship")&&n.attribute("TargetMode")==Some("External")&&!n.attribute("Type").is_some_and(|t|t.ends_with("/hyperlink"))),"EXTERNAL_MEDIA: linked media is not fetched. Embed the media or import an exported PDF.");
            }
            xmls.insert(file.name().to_string(), content);
        }
    }
    let presentation = Document::parse(
        xmls.get("ppt/presentation.xml")
            .context("Invalid PPTX: presentation part missing")?,
    )?;
    let size = presentation
        .descendants()
        .find(|n| n.has_tag_name("sldSz"))
        .context("Slide dimensions missing")?;
    let width = attr_num(size, "cx");
    let height = attr_num(size, "cy");
    ensure!(
        width > 0. && height > 0. && width < 100_000_000. && height < 100_000_000.,
        "Invalid slide dimensions"
    );
    let rels = relationships(
        xmls.get("ppt/_rels/presentation.xml.rels")
            .context("Missing presentation relationships")?,
        "ppt",
    )?;
    let mut slides = Vec::new();
    for (index, reference) in presentation
        .descendants()
        .filter(is_slide_reference)
        .enumerate()
    {
        ensure!(index < 50, "IMPORT_TOO_MANY_SLIDES: limit is 50");
        let rid = reference
            .attributes()
            .find(|a| a.name() == "id" && a.namespace().is_some())
            .context("Missing slide relationship")?
            .value();
        let part = rels.get(rid).context("Slide relationship missing")?;
        let doc = Document::parse(xmls.get(part).context("Slide XML missing")?)?;
        let id = format!("s{:03}", index + 1);
        let mut elements = Vec::new();
        let mut warnings = Vec::new();
        for node in doc.descendants().filter(|n| {
            ["sp", "pic", "graphicFrame", "cxnSp"]
                .iter()
                .any(|tag| n.has_tag_name(*tag))
        }) {
            let sid = node
                .descendants()
                .find(|n| n.has_tag_name("cNvPr"))
                .and_then(|n| n.attribute("id"))
                .unwrap_or("unknown");
            let grouped = node.ancestors().any(|n| n.has_tag_name("grpSp"));
            let transform = node.descendants().find(|n| n.has_tag_name("xfrm"));
            let bbox = if grouped {
                None
            } else {
                transform.and_then(|x| {
                    let off = x.children().find(|n| n.has_tag_name("off"))?;
                    let ext = x.children().find(|n| n.has_tag_name("ext"))?;
                    Some(Bbox {
                        x: attr_num(off, "x") / width,
                        y: attr_num(off, "y") / height,
                        w: attr_num(ext, "cx") / width,
                        h: attr_num(ext, "cy") / height,
                    })
                })
            };
            if grouped {
                warnings.push("Grouped geometry is preserved in the raster; region targeting is disabled for this group.".into());
            }
            if node.has_tag_name("graphicFrame") {
                warnings.push(
                    "Charts, tables and SmartArt remain flattened in the original slide.".into(),
                );
            }
            elements.push(Element {
                id: format!("{id}_e{sid}"),
                kind: node.tag_name().name().into(),
                text: text(node),
                bbox,
                z_index: elements.len(),
                reveal_capability: if !grouped
                    && ["sp", "pic", "cxnSp"].contains(&node.tag_name().name())
                {
                    "staged_reveal"
                } else {
                    "highlight_only"
                }
                .into(),
            });
        }
        let slide_text = elements
            .iter()
            .map(|e| e.text.as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let rel_path = format!(
            "ppt/slides/_rels/{}.rels",
            Path::new(part).file_name().unwrap().to_string_lossy()
        );
        let notes = if let Some(xml) = xmls.get(&rel_path) {
            relationships(xml, "ppt/slides")?
                .values()
                .find(|p| p.starts_with("ppt/notesSlides/"))
                .and_then(|p| xmls.get(p))
                .map(|s| {
                    Document::parse(s).map(|d| {
                        d.descendants()
                            .filter(|n| {
                                n.has_tag_name("sp")
                                    && !n.descendants().any(|p| {
                                        p.has_tag_name("ph")
                                            && p.attribute("type") == Some("sldNum")
                                    })
                            })
                            .map(text)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                })
                .transpose()?
                .unwrap_or_default()
        } else {
            String::new()
        };
        if xmls
            .get(&rel_path)
            .is_some_and(|r| r.contains("TargetMode=\"External\""))
        {
            warnings.push("External relationships were not fetched.".into());
        }
        warnings.sort();
        warnings.dedup();
        slides.push(Slide {
            id,
            index,
            width: width as u32,
            height: height as u32,
            image: String::new(),
            needs_screenshot: pptx_has_visuals(&xmls, part, 0).ok(),
            title: slide_text.lines().next().unwrap_or("Untitled slide").into(),
            text: slide_text,
            notes,
            elements,
            warnings,
            segments: Vec::new(),
            effect: "fade".into(),
            reveal_stages: vec![],
            focus_plan: vec![],
        });
    }
    ensure!(!slides.is_empty(), "Presentation contains no slides");
    Ok(slides)
}

pub fn rasterize(
    runtime: &Runtime,
    source: &Path,
    output: &Path,
    cancel: &AtomicBool,
) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(output)?;
    let is_pdf = source
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    let pdf = if is_pdf {
        source.to_path_buf()
    } else {
        let converter = runtime.converter().context("PPTX_RENDERER_MISSING: PowerPoint files need a one-time converter. Use the \"Download PowerPoint converter\" button on this screen (or in Settings), or export the presentation as PDF and import that file. Text extraction alone cannot preserve slide appearance.")?;
        // LibreOffice's internal profile paths can exceed MAX_PATH when nested
        // under project/import UUIDs. Keep its disposable profile shallow.
        let profile =
            std::env::temp_dir().join(format!("p2v-lo-{}", uuid::Uuid::new_v4().simple()));
        let console = converter.with_extension("com");
        let mut cmd = process::command(if console.is_file() {
            console
        } else {
            converter
        });
        cmd.env("SAL_DISABLE_OPENCL", "1")
            .env("SAL_USE_VCLPLUGIN", "svp")
            .arg(format!(
                "-env:UserInstallation=file:///{}",
                profile
                    .to_string_lossy()
                    .replace('\\', "/")
                    .replace(' ', "%20")
            ))
            .args([
                "--headless",
                "--norestore",
                "--nodefault",
                "--nofirststartwizard",
                "--convert-to",
                "pdf",
                "--outdir",
            ])
            .arg(output)
            .arg(source);
        let conversion = process::run(cmd, Duration::from_secs(120), cancel);
        if let (Ok(resolved), Ok(temp_root)) =
            (profile.canonicalize(), std::env::temp_dir().canonicalize())
        {
            if resolved.starts_with(&temp_root) && resolved != temp_root {
                let _ = fs::remove_dir_all(&resolved);
            }
        }
        let details = conversion?;
        let result = output
            .join(source.file_stem().context("Invalid source")?)
            .with_extension("pdf");
        ensure!(
            result.is_file(),
            "PPTX_CONVERSION: converter returned no PDF. {}",
            details.chars().take(500).collect::<String>()
        );
        result
    };
    ensure!(pdf.is_file(), "Converter did not produce PDF");
    let mut info = process::command(runtime.tool("pdfinfo")?);
    info.arg(&pdf);
    let details = process::run(info, Duration::from_secs(20), cancel)?;
    let count: usize = details
        .lines()
        .find(|l| l.starts_with("Pages:"))
        .and_then(|l| l.split_whitespace().last())
        .and_then(|v| v.parse().ok())
        .context("PDF page count missing")?;
    ensure!((1..=50).contains(&count), "PDF must have 1–50 pages");
    let prefix = output.join("page");
    let mut cmd = process::command(runtime.tool("pdftoppm")?);
    cmd.args(["-png", "-scale-to", "1920"])
        .arg(&pdf)
        .arg(&prefix);
    process::run(cmd, Duration::from_secs(180), cancel)?;
    let mut images: Vec<_> = fs::read_dir(output)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|e| e == "png")
                && p.file_stem()
                    .is_some_and(|s| s.to_string_lossy().starts_with("page-"))
        })
        .collect();
    images.sort_by_key(|p| {
        p.file_stem()
            .unwrap()
            .to_string_lossy()
            .rsplit('-')
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0)
    });
    ensure!(
        images.len() == count
            && images
                .iter()
                .all(|p| fs::metadata(p).is_ok_and(|m| m.len() > 100)),
        "PDF render produced missing or empty pages"
    );
    Ok(images)
}

#[cfg(test)]
mod tests {
    #[test]
    fn decks_with_powerpoint_sections_import_only_their_real_slides() {
        use std::io::{Read, Write};
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/five-slides.pptx");
        let mut source = zip::ZipArchive::new(std::fs::File::open(&fixture).unwrap()).unwrap();
        let copy = std::env::temp_dir().join(format!("ppt2vid-sections-{}.pptx", uuid::Uuid::new_v4()));
        let mut out = zip::ZipWriter::new(std::fs::File::create(&copy).unwrap());
        // The section list PowerPoint writes: p14:sldId entries with no r:id.
        let sections = "<p:extLst><p:ext uri=\"{521415D9-36F7-43E2-AB2F-B90AF26B5E84}\"><p14:sectionLst xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\"><p14:section name=\"Intro\" id=\"{6F1C1E0B-0000-0000-0000-000000000001}\"><p14:sldIdLst><p14:sldId id=\"256\"/><p14:sldId id=\"257\"/></p14:sldIdLst></p14:section></p14:sectionLst></p:ext></p:extLst>";
        for i in 0..source.len() {
            let mut entry = source.by_index(i).unwrap();
            let name = entry.name().to_string();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "ppt/presentation.xml" {
                let xml = String::from_utf8(bytes).unwrap();
                let end = xml.rfind("</p:presentation>").expect("PresentationML root");
                bytes = format!("{}{sections}{}", &xml[..end], &xml[end..]).into_bytes();
            }
            out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            out.write_all(&bytes).unwrap();
        }
        out.finish().unwrap();
        let slides = super::extract_pptx(&copy).unwrap();
        assert_eq!(slides.len(), 5);
        let _ = std::fs::remove_file(copy);
    }
    #[test]
    #[ignore = "reads a real deck named by PPT2VID_PPTX"]
    fn a_real_deck_imports() {
        let path = std::path::PathBuf::from(std::env::var("PPT2VID_PPTX").unwrap());
        let slides = super::extract_pptx(&path).unwrap();
        for s in &slides {
            println!("{} | {} | {} text words | {} notes words", s.id, s.title, s.text.split_whitespace().count(), s.notes.split_whitespace().count());
        }
        assert!(!slides.is_empty());
    }
    #[test]
    fn pptx_text_only_content_omits_screenshots_but_inherited_images_do_not() {
        use std::collections::HashMap;
        let mut parts=HashMap::from([
            ("ppt/slides/slide1.xml".into(),"<sld><sp><prstGeom prst=\"rect\"/><p><t>Text only</t></p></sp></sld>".into()),
            ("ppt/slides/_rels/slide1.xml.rels".into(),"<Relationships><Relationship Id=\"layout\" Target=\"../slideLayouts/slideLayout1.xml\"/></Relationships>".into()),
            ("ppt/slideLayouts/slideLayout1.xml".into(),"<sldLayout/>".into()),
            ("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),"<Relationships><Relationship Id=\"master\" Target=\"../slideMasters/slideMaster1.xml\"/></Relationships>".into()),
            ("ppt/slideMasters/slideMaster1.xml".into(),"<sldMaster/>".into()),
        ]);
        assert!(!super::pptx_has_visuals(&parts, "ppt/slides/slide1.xml", 0).unwrap());
        parts.insert(
            "ppt/slideMasters/slideMaster1.xml".into(),
            "<sldMaster><pic><blip/></pic></sldMaster>".into(),
        );
        assert!(super::pptx_has_visuals(&parts, "ppt/slides/slide1.xml", 0).unwrap());
        for xml in [
            "<sld><pic/></sld>",
            "<sld><graphicFrame/></sld>",
            "<sld><cxnSp/></sld>",
            "<sld><prstGeom prst=\"ellipse\"/></sld>",
        ] {
            assert!(super::xml_has_visuals(xml).unwrap());
        }
    }
    #[test]
    fn pdf_text_only_pages_and_graphics_are_classified_separately() {
        use lopdf::{
            content::{Content, Operation},
            dictionary, Document, Object, Stream,
        };
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let mut kids = Vec::new();
        for visual in [false, true] {
            let mut operations = vec![
                Operation::new("BT", vec![]),
                Operation::new("Tj", vec![Object::string_literal("Slide text")]),
                Operation::new("ET", vec![]),
            ];
            if visual {
                operations.push(Operation::new("m", vec![10.into(), 10.into()]));
                operations.push(Operation::new("l", vec![100.into(), 100.into()]));
                operations.push(Operation::new("S", vec![]));
            }
            let stream = doc.add_object(Stream::new(
                dictionary! {},
                Content { operations }.encode().unwrap(),
            ));
            let page=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),640.into(),360.into()],"Contents"=>stream});
            kids.push(page.into());
        }
        doc.objects.insert(
            pages,
            dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>2}.into(),
        );
        let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
        doc.trailer.set("Root", catalog);
        let path = std::env::temp_dir().join(format!("hybrid-{}.pdf", uuid::Uuid::new_v4()));
        doc.save(&path).unwrap();
        assert_eq!(super::pdf_visuals(&path), vec![Some(false), Some(true)]);
    }
    #[test]
    fn archive_paths_reject_traversal() {
        for path in [
            "../evil",
            "/evil",
            "C:/evil",
            "ppt/../../evil",
            "ppt\\..\\evil",
        ] {
            assert!(!super::safe_zip_name(path));
        }
        assert!(super::safe_zip_name("ppt/slides/slide1.xml"));
    }
    #[test]
    fn relationships_stay_inside_package() {
        assert_eq!(
            super::rel_target("ppt/slides", "../notesSlides/notesSlide1.xml").unwrap(),
            "ppt/notesSlides/notesSlide1.xml"
        );
        assert!(super::rel_target("ppt", "../../evil").is_err());
    }
    #[test]
    fn malformed_archives_and_oversized_xml_are_rejected() {
        use std::io::Write;
        for (name, payload) in [
            ("../evil.xml", "bad".to_string()),
            (
                "ppt/presentation.xml",
                "<!DOCTYPE p [<!ENTITY a 'secret'>]><p/>".to_string(),
            ),
        ] {
            let path = std::env::temp_dir().join(format!("{}.pptx", uuid::Uuid::new_v4()));
            let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(payload.as_bytes()).unwrap();
            writer.finish().unwrap();
            assert!(super::extract_pptx(&path).is_err());
            let _ = std::fs::remove_file(path);
        }
    }
}
